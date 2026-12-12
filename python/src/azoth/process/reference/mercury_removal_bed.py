"""``process.mercury_removal_bed`` - the guard bed, steady and transient.

Spec: ``specs/models/process/mercury_removal_bed.toml``. The Python twin of
``crates/azoth-process/src/models/mercury_removal_bed.rs`` and its three kernels.

The class runs on the inlet stream's EOS; a palette stream carries none, so the model takes
the cubic and builds the mixture. ``TPflash`` sorts phase 0 to the least dense by
``orderByDensity``, and the density it reports is the Peneloux-translated one; both are
reproduced rather than simplified. The removal reads the system-total mercury moles (the
phase's component getter returns the total), while ``estimateBedLifetime`` mixes the phase-0
mole fraction with the total molar rate - the class's own inconsistency.

The transient step is stateless: the grid, elapsed clock and breakthrough state are inputs
and outputs, so a second step is a second call with the first call's vectors.
``preload_fraction`` is ``preloadBed``; absent carried state is ``initialiseTransientGrid``.
The contaminant screen needs only the contaminant's ``Tc``, ``Vc``, ``omega``, ``parachor``
and molar mass on the saturation-mole-fraction basis; the class's saturation pressure and
total pore volume are not read.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import (
    MercuryRemovalBedResult,
    MercuryRemovalBomRow,
    TpMultiflashResult,
)
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning, WarningCode
from azoth.eos.components import mixture_of
from azoth.eos.mixture import Mixture
from azoth.eos.reference._entropy_state import molar_mass_of
from azoth.eos.reference.parachor_surface_tension import parachor_surface_tension
from azoth.eos.reference.tp_multiflash import tp_multiflash
from azoth.eos.reference.viscosity import viscosity

MODEL_ID = "process.mercury_removal_bed"

MOLAR_GAS_CONSTANT = 8.31446261815324
CLASS_GAS_CONSTANT = 8.3144621
ARRHENIUS_GAS_CONSTANT = 8.314
MERCURY_MOLAR_MASS_G = 200.59
MG_PER_KG_PER_FRACTION = 1.0e6
REMOVAL_CAP = 0.9999
REMOVAL_FLOOR = 1.0e-20
RESIDENCE_FLOOR = 1.0e-12

BREAKTHROUGH_THRESHOLD = 0.01
CFL_FACTOR = 0.8
INTERSTITIAL_FLOOR = 1.0e-10
MAX_SUB_STEPS = 10_000_000.0
CONCENTRATION_FLOOR = 1.0e-15
MTZ_LOW = 0.05
MTZ_HIGH = 0.95
KELVIN_VALIDITY_RADIUS_NM = 2.0
MICROPORE_BLOCKING_FRACTION = 0.05
PORE_GEOMETRY_FACTORS = {
    "cylindrical": 2.0,
    "slit": 1.0,
    "spherical": 2.0,
    "ink_bottle": 2.0,
}

DEFAULT_BED_DIAMETER_M = 1.5
DEFAULT_BED_LENGTH_M = 4.0
DEFAULT_VOID_FRACTION = 0.40
DEFAULT_SORBENT_BULK_DENSITY_KG_M3 = 1100.0
DEFAULT_PARTICLE_DIAMETER_M = 0.004
DEFAULT_MAX_MERCURY_CAPACITY_FRACTION = 0.1
DEFAULT_REACTION_RATE_CONSTANT_PER_S = 0.5
DEFAULT_ACTIVATION_ENERGY_J_MOL = 25_000.0
DEFAULT_REFERENCE_TEMPERATURE_K = 298.15
DEFAULT_DEGRADATION_FACTOR = 1.0
DEFAULT_BYPASS_FRACTION = 0.0
DEFAULT_REPLACEMENT_UTILISATION = 0.50
DEFAULT_MAX_OPERATION_PRESSURE_PA = 100.0e5
DEFAULT_NUMBER_OF_CELLS = 50
DEFAULT_PORE_RADIUS_M = 6.0e-9
DEFAULT_DUBININ_ENERGY_J_MOL = 8000.0
DEFAULT_DUBININ_AFFINITY = 1.0

ALLOWABLE_STRESS_MPA = 137.9
JOINT_EFFICIENCY = 0.85
MIN_WALL_MM = 6.0
PRESSURE_FACTOR = 1.1
PASCALS_PER_BAR = 1.0e5
MPA_PER_BAR = 0.1
SHELL_WEIGHT_COEFFICIENT = 0.032
INTERNALS_FRACTION = 0.05
INTERNALS_FLOOR_KG = 150.0
NOZZLE_FRACTION = 0.05
PIPING_FRACTION = 0.40
STRUCTURAL_FRACTION = 0.10
ELECTRICAL_FRACTION = 0.08


def _mercury_index(components: Sequence[str]) -> int | None:
    for index, name in enumerate(components):
        if name.lower() in {"mercury", "hg"}:
            return index
    return None


def _clamp(value: float, low: float, high: float) -> float:
    return max(low, min(high, value))


def _ergun(
    viscosity_pa_s: float,
    density_kg_m3: float,
    velocity_m_s: float,
    void_fraction: float,
    particle_diameter_m: float,
    length_m: float,
) -> float:
    void_cubed = void_fraction**3
    viscous = (
        150.0
        * viscosity_pa_s
        * velocity_m_s
        * (1.0 - void_fraction) ** 2
        / (void_cubed * particle_diameter_m**2)
    )
    inertial = (
        1.75
        * density_kg_m3
        * velocity_m_s**2
        * (1.0 - void_fraction)
        / (void_cubed * particle_diameter_m)
    )
    return (viscous + inertial) * length_m


def _least_dense_phase(
    mixture: Mixture,
    flash: TpMultiflashResult,
    eos: str,
    temperature: float,
    pressure: float,
) -> int:
    best: tuple[int, float] | None = None
    for index, (composition, z_factor) in enumerate(zip(flash.x, flash.z_factor, strict=True)):
        if not (math.isfinite(z_factor) and z_factor > 0.0):
            continue
        volume = z_factor * CLASS_GAS_CONSTANT * temperature / pressure
        shift = sum(
            fraction
            * (component.volume_shift_srk if eos == "srk" else component.volume_shift)
            * (CLASS_GAS_CONSTANT / MOLAR_GAS_CONSTANT)
            for fraction, component in zip(composition, mixture.components, strict=True)
        )
        corrected = volume - shift
        if not (math.isfinite(corrected) and corrected > 0.0):
            continue
        density = molar_mass_of(mixture, list(composition)) / corrected
        if math.isfinite(density) and density > 0.0 and (best is None or density < best[1]):
            best = (index, density)
    if best is None:
        raise InvalidInputError("tp_multiflash", "no phase carries a finite corrected mass density")
    return best[0]


def _prepare_inlet(
    components: Sequence[str],
    eos: str,
    composition: Sequence[float],
    temperature: float,
    pressure: float,
) -> tuple[dict[str, Any], list[Warning]]:
    mixture, _ideal_gas = mixture_of(list(components), eos=eos)
    flash = tp_multiflash(
        mixture, from_si(temperature, "K"), from_si(pressure, "Pa"), list(composition)
    )
    warnings: list[Warning] = []
    if flash.phase_count > 1:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                f"the inlet splits into {flash.phase_count} phases; "
                "the bed reads the least dense one",
            )
        )
    phase = _least_dense_phase(mixture, flash, eos, temperature, pressure)
    x0 = [float(value) for value in flash.x[phase]]
    z_factor = float(flash.z_factor[phase])
    volume = z_factor * CLASS_GAS_CONSTANT * temperature / pressure
    shift = sum(
        fraction
        * (component.volume_shift_srk if eos == "srk" else component.volume_shift)
        * (CLASS_GAS_CONSTANT / MOLAR_GAS_CONSTANT)
        for fraction, component in zip(x0, mixture.components, strict=True)
    )
    molar_volume = volume - shift
    if not (math.isfinite(molar_volume) and molar_volume > 0.0):
        raise InvalidInputError(
            "molar_volume", f"the translated phase-0 molar volume is not positive: {molar_volume}"
        )
    gas_density_mol = 1.0 / molar_volume
    molar_mass = molar_mass_of(mixture, x0)
    gas_density = gas_density_mol * molar_mass
    mu = (
        viscosity(mixture, from_si(temperature, "K"), from_si(pressure, "Pa"), x0)
        .mu.to("Pa*s")
        .magnitude
    )
    return (
        {
            "flash": flash,
            "phase": phase,
            "x0": x0,
            "gas_density_mol": gas_density_mol,
            "gas_density": gas_density,
            "mu": mu,
        },
        warnings,
    )


def _design(
    bed_diameter_m: float,
    bed_length_m: float,
    sorbent_mass_kg: float,
    max_operation_pressure_pa: float,
    sorbent_type: str,
    material_grade: str,
    design_standard_code: str,
) -> dict[str, Any]:
    _ = design_standard_code  # reported by no output; the class stores it and reads no formula
    design_pressure_bara = max_operation_pressure_pa / PASCALS_PER_BAR * PRESSURE_FACTOR
    design_pressure_mpa = design_pressure_bara * MPA_PER_BAR
    denominator = 2.0 * ALLOWABLE_STRESS_MPA * JOINT_EFFICIENCY - design_pressure_mpa
    if not denominator > 0.0:
        raise InvalidInputError(
            "max_operation_pressure",
            f"the design pressure {design_pressure_mpa} MPa leaves no positive wall denominator",
        )
    wall_mm = max(design_pressure_mpa * bed_diameter_m * 1000.0 / denominator, MIN_WALL_MM)
    wall_m = wall_mm / 1000.0
    diameter_mm = bed_diameter_m * 1000.0
    tantan_length = bed_length_m + bed_diameter_m
    vessel_shell = SHELL_WEIGHT_COEFFICIENT * wall_mm * diameter_mm * tantan_length
    internals = INTERNALS_FRACTION * sorbent_mass_kg + INTERNALS_FLOOR_KG
    nozzles = vessel_shell * NOZZLE_FRACTION
    piping = vessel_shell * PIPING_FRACTION
    structural = vessel_shell * STRUCTURAL_FRACTION
    electrical = vessel_shell * ELECTRICAL_FRACTION
    dry = vessel_shell + internals + nozzles
    total = dry + piping + structural + electrical
    return {
        "design_pressure_pa": design_pressure_bara * PASCALS_PER_BAR,
        "wall_thickness_m": wall_m,
        "outer_diameter_m": bed_diameter_m + 2.0 * wall_m,
        "tantan_length_m": tantan_length,
        "vessel_shell_weight_kg": vessel_shell,
        "internals_weight_kg": internals,
        "sorbent_charge_weight_kg": sorbent_mass_kg,
        "nozzle_weight_kg": nozzles,
        "piping_weight_kg": piping,
        "structural_weight_kg": structural,
        "electrical_weight_kg": electrical,
        "dry_weight_kg": dry,
        "total_skid_weight_kg": total,
        "module_width_m": bed_diameter_m * 2.0,
        "module_length_m": bed_diameter_m * 2.5,
        "module_height_m": tantan_length + 1.0,
        "bill_of_materials": (
            MercuryRemovalBomRow(
                item="Pressure Vessel Shell",
                material=material_grade,
                weight_kg=from_si(vessel_shell, "kg"),
            ),
            MercuryRemovalBomRow(
                item=f"Sorbent Charge ({sorbent_type})",
                material=sorbent_type,
                weight_kg=from_si(sorbent_mass_kg, "kg"),
            ),
            MercuryRemovalBomRow(
                item="Support Grids and Distribution Plates",
                material="SS316L",
                weight_kg=from_si(internals, "kg"),
            ),
            MercuryRemovalBomRow(
                item="Inlet/Outlet Nozzles",
                material=material_grade,
                weight_kg=from_si(nozzles, "kg"),
            ),
        ),
    }


def _pore_geometry_factor(pore_type: str) -> float:
    try:
        return PORE_GEOMETRY_FACTORS[pore_type]
    except KeyError:
        raise InvalidInputError(
            "pore_type",
            f"{pore_type!r} is not a pore geometry; use cylindrical, slit, spherical or ink_bottle",
        ) from None


def _micropore_filling(
    relative_saturation: float,
    temperature: float,
    characteristic_energy: float,
    affinity: float,
) -> float:
    if not (temperature > 0.0 and characteristic_energy > 0.0 and affinity > 0.0):
        raise InvalidInputError(
            "dubinin_energy",
            "temperature, characteristic energy and affinity are all positive",
        )
    if relative_saturation <= 0.0:
        return 0.0
    if relative_saturation >= 1.0:
        return 1.0
    potential = CLASS_GAS_CONSTANT * temperature * math.log(1.0 / relative_saturation)
    exponent = potential / (affinity * characteristic_energy)
    return math.exp(-exponent * exponent)


def _assess_contaminant(
    components: Sequence[str],
    eos: str,
    outlet_z: Sequence[float],
    outlet_t: float,
    outlet_p: float,
    contaminant: str,
    saturation_mole_fraction: float,
    pore_radius_m: float,
    pore_type: str,
    dubinin_energy_j_mol: float,
    dubinin_affinity: float,
) -> dict[str, Any]:
    if not (0.0 < saturation_mole_fraction <= 1.0):
        raise InvalidInputError(
            "contaminant_saturation_mole_fraction",
            f"a saturation mole fraction is in (0, 1], and {saturation_mole_fraction} is not",
        )
    if not (math.isfinite(pore_radius_m) and pore_radius_m > 0.0):
        raise InvalidInputError(
            "pore_radius", f"a pore radius is positive, and {pore_radius_m} is not"
        )
    if not (math.isfinite(dubinin_energy_j_mol) and dubinin_energy_j_mol > 0.0):
        raise InvalidInputError("dubinin_energy", "a Dubinin characteristic energy is positive")
    if not (math.isfinite(dubinin_affinity) and dubinin_affinity > 0.0):
        raise InvalidInputError("dubinin_affinity", "a Dubinin affinity coefficient is positive")
    geometry = _pore_geometry_factor(pore_type)

    mixture, _ideal_gas = mixture_of(list(components), eos=eos)
    flash = tp_multiflash(mixture, from_si(outlet_t, "K"), from_si(outlet_p, "Pa"), list(outlet_z))
    phase = _least_dense_phase(mixture, flash, eos, outlet_t, outlet_p)
    composition = [float(value) for value in flash.x[phase]]
    try:
        index = list(components).index(contaminant)
    except ValueError:
        raise InvalidInputError(
            "contaminant", f"the component {contaminant!r} is not present in the fluid"
        ) from None
    mole_fraction = composition[index]
    relative_saturation = mole_fraction / saturation_mole_fraction

    component = mixture.components[index]
    critical_temperature = component.Tc.to("K").magnitude
    if component.critical_volume is None:
        raise PropertyUnavailableError(
            "a mercury bed's contaminant",
            "critical_volume",
            "the databank entry carries no critical volume, which the Rackett volume reads",
        )
    critical_volume = component.critical_volume.to("m**3/mol").magnitude
    if component.molar_mass is None:
        raise PropertyUnavailableError(
            "a mercury bed's contaminant",
            "molar_mass",
            "the databank entry carries no molar mass, which the surface tension reads",
        )
    molar_mass = component.molar_mass.to("kg/mol").magnitude
    reduced_temperature = outlet_t / critical_temperature
    rackett = 0.29056 - 0.08775 * component.omega
    liquid_molar_volume = (
        critical_volume * rackett ** ((1.0 - reduced_temperature) ** (2.0 / 7.0))
        if reduced_temperature < 1.0
        else critical_volume
    )
    if component.parachor > 0.0 and reduced_temperature < 1.0 and liquid_molar_volume > 1.0e-20:
        surface_tension = (
            parachor_surface_tension(
                component.parachor,
                from_si(molar_mass / liquid_molar_volume, "kg/m**3"),
                from_si(0.0, "kg/m**3"),
                from_si(molar_mass, "kg/mol"),
            )
            .sigma.to("N/m")
            .magnitude
        )
    else:
        surface_tension = 0.02 * max(0.0, 1.0 - reduced_temperature) ** 1.26

    radius_nm = pore_radius_m * 1.0e9
    kelvin_onset = (
        0.0
        if radius_nm <= 0.0
        else math.exp(
            -geometry
            * surface_tension
            * liquid_molar_volume
            / (CLASS_GAS_CONSTANT * outlet_t * radius_nm * 1.0e-9)
        )
    )
    max_allowable = (
        1.0
        if kelvin_onset <= 0.0 or kelvin_onset >= 1.0
        else kelvin_onset * saturation_mole_fraction
    )

    if radius_nm < KELVIN_VALIDITY_RADIUS_NM:
        filling = _micropore_filling(
            relative_saturation, outlet_t, dubinin_energy_j_mol, dubinin_affinity
        )
        limiting = math.exp(
            -dubinin_affinity
            * dubinin_energy_j_mol
            / (CLASS_GAS_CONSTANT * outlet_t)
            * math.sqrt(-math.log(MICROPORE_BLOCKING_FRACTION))
        )
        max_allowable = saturation_mole_fraction * limiting
        mechanism = "micropore-filling"
        condensation_expected = filling > MICROPORE_BLOCKING_FRACTION
    else:
        filling = 1.0 if relative_saturation >= kelvin_onset else 0.0
        mechanism = "kelvin"
        condensation_expected = relative_saturation >= kelvin_onset

    return {
        "component": contaminant,
        "mole_fraction": mole_fraction,
        "saturation_mole_fraction": saturation_mole_fraction,
        "relative_saturation": relative_saturation,
        "kelvin_onset": kelvin_onset,
        "max_allowable_mole_fraction": max_allowable,
        "pore_filling_fraction": filling,
        "mechanism": mechanism,
        "condensation_expected": condensation_expected,
        "applied_degradation": _clamp(1.0 - filling, 0.0, 1.0),
    }


def mercury_removal_bed(
    components: Sequence[str],
    eos: str,
    inlet_n: Q,
    inlet_z: Sequence[float],
    inlet_p: Q,
    inlet_t: Q,
    bed_diameter: Q | None = None,
    bed_length: Q | None = None,
    void_fraction: float | None = None,
    sorbent_bulk_density: Q | None = None,
    particle_diameter: Q | None = None,
    max_mercury_capacity: float | None = None,
    reaction_rate_constant: float | None = None,
    activation_energy: Q | None = None,
    reference_temperature: Q | None = None,
    degradation_factor: float | None = None,
    bypass_fraction: float | None = None,
    replacement_utilisation: float | None = None,
    calculate_pressure_drop: bool | None = None,
    mechanical_design: bool | None = None,
    sorbent_type: str | None = None,
    max_operation_pressure: Q | None = None,
    material_grade: str | None = None,
    design_standard_code: str | None = None,
    time_step: Q | None = None,
    number_of_cells: float | None = None,
    preload_fraction: float | None = None,
    cell_loading: Sequence[float] | None = None,
    cell_mercury_concentration: Sequence[Q] | None = None,
    elapsed_time_hours: Q | None = None,
    breakthrough_occurred: bool | None = None,
    breakthrough_time_hours: Q | None = None,
    contaminant: str | None = None,
    contaminant_saturation_mole_fraction: float | None = None,
    pore_radius: Q | None = None,
    pore_type: str | None = None,
    dubinin_energy: Q | None = None,
    dubinin_affinity: float | None = None,
) -> MercuryRemovalBedResult:
    """The guard bed at one feed: the steady ``run`` or one transient step."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    design_requested = bool(mechanical_design)
    for name, stated in (
        ("sorbent_type", sorbent_type is not None),
        ("max_operation_pressure", max_operation_pressure is not None),
        ("material_grade", material_grade is not None),
        ("design_standard_code", design_standard_code is not None),
    ):
        if stated and not design_requested:
            raise InvalidInputError(name, "a design input is stated without `mechanical_design`")

    transient_stated = any(
        value is not None
        for value in (
            number_of_cells,
            preload_fraction,
            cell_loading,
            cell_mercury_concentration,
            elapsed_time_hours,
            breakthrough_occurred,
            breakthrough_time_hours,
        )
    )
    if transient_stated and time_step is None:
        raise InvalidInputError("time_step", "a transient input is stated without `time_step`")
    contaminant_stated = any(
        value is not None
        for value in (
            contaminant_saturation_mole_fraction,
            pore_radius,
            pore_type,
            dubinin_energy,
            dubinin_affinity,
        )
    )
    if contaminant_stated and contaminant is None:
        raise InvalidInputError(
            "contaminant", "a pore or Dubinin input is stated without `contaminant`"
        )
    if contaminant is not None and contaminant_saturation_mole_fraction is None:
        raise InvalidInputError(
            "contaminant_saturation_mole_fraction",
            "a contaminant screen needs its bulk saturation mole fraction",
        )
    if number_of_cells is not None and not (
        math.isfinite(float(number_of_cells))
        and abs(float(number_of_cells) - round(float(number_of_cells))) <= 1.0e-9
    ):
        raise InvalidInputError(
            "number_of_cells", f"a cell count is a whole number, and {number_of_cells} is not"
        )

    n_si = input_to_si(spec, "inlet_n", inlet_n)
    t_si = input_to_si(spec, "inlet_t", inlet_t)
    p_si = input_to_si(spec, "inlet_p", inlet_p)
    diameter_si = None if bed_diameter is None else input_to_si(spec, "bed_diameter", bed_diameter)
    length_si = None if bed_length is None else input_to_si(spec, "bed_length", bed_length)
    bulk_si = (
        None
        if sorbent_bulk_density is None
        else input_to_si(spec, "sorbent_bulk_density", sorbent_bulk_density)
    )
    particle_si = (
        None
        if particle_diameter is None
        else input_to_si(spec, "particle_diameter", particle_diameter)
    )
    energy_si = (
        None
        if activation_energy is None
        else input_to_si(spec, "activation_energy", activation_energy)
    )
    reference_si = (
        None
        if reference_temperature is None
        else input_to_si(spec, "reference_temperature", reference_temperature)
    )
    pressure_si = (
        None
        if max_operation_pressure is None
        else input_to_si(spec, "max_operation_pressure", max_operation_pressure)
    )
    step_si = None if time_step is None else input_to_si(spec, "time_step", time_step)
    pore_si = None if pore_radius is None else input_to_si(spec, "pore_radius", pore_radius)
    dubinin_energy_si = (
        None if dubinin_energy is None else input_to_si(spec, "dubinin_energy", dubinin_energy)
    )
    elapsed_si = (
        None
        if elapsed_time_hours is None
        else input_to_si(spec, "elapsed_time_hours", elapsed_time_hours)
    )
    breakthrough_time_si = (
        None
        if breakthrough_time_hours is None
        else input_to_si(spec, "breakthrough_time_hours", breakthrough_time_hours)
    )
    concentration_si = (
        None
        if cell_mercury_concentration is None
        else [
            input_to_si(spec, "cell_mercury_concentration", value)
            for value in cell_mercury_concentration
        ]
    )
    apply_checks(
        checks.on_input,
        {
            "inlet_t": t_si,
            "inlet_p": p_si,
            "bed_diameter": diameter_si,
            "bed_length": length_si,
            "void_fraction": void_fraction,
            "max_mercury_capacity": max_mercury_capacity,
            "degradation_factor": degradation_factor,
            "bypass_fraction": bypass_fraction,
            "replacement_utilisation": replacement_utilisation,
            "max_operation_pressure": pressure_si,
            "time_step": step_si,
            "number_of_cells": number_of_cells,
            "preload_fraction": preload_fraction,
            "contaminant_saturation_mole_fraction": contaminant_saturation_mole_fraction,
            "pore_radius": pore_si,
            "dubinin_energy": dubinin_energy_si,
            "dubinin_affinity": dubinin_affinity,
        }.get,
        warnings,
    )
    if eos not in {"pr", "srk"}:
        raise InvalidInputError("eos", f"{eos!r} is not a cubic this model has; use 'pr' or 'srk'")

    bed_diameter_m = DEFAULT_BED_DIAMETER_M if diameter_si is None else diameter_si
    bed_length_m = DEFAULT_BED_LENGTH_M if length_si is None else length_si
    void = DEFAULT_VOID_FRACTION if void_fraction is None else float(void_fraction)
    bulk = DEFAULT_SORBENT_BULK_DENSITY_KG_M3 if bulk_si is None else bulk_si
    particle = DEFAULT_PARTICLE_DIAMETER_M if particle_si is None else particle_si
    capacity = (
        DEFAULT_MAX_MERCURY_CAPACITY_FRACTION
        if max_mercury_capacity is None
        else float(max_mercury_capacity)
    )
    rate_constant = (
        DEFAULT_REACTION_RATE_CONSTANT_PER_S
        if reaction_rate_constant is None
        else float(reaction_rate_constant)
    )
    energy = DEFAULT_ACTIVATION_ENERGY_J_MOL if energy_si is None else energy_si
    reference = DEFAULT_REFERENCE_TEMPERATURE_K if reference_si is None else reference_si
    degradation = _clamp(
        DEFAULT_DEGRADATION_FACTOR if degradation_factor is None else float(degradation_factor),
        0.0,
        1.0,
    )
    bypass = _clamp(
        DEFAULT_BYPASS_FRACTION if bypass_fraction is None else float(bypass_fraction),
        0.0,
        0.99,
    )
    utilisation = _clamp(
        DEFAULT_REPLACEMENT_UTILISATION
        if replacement_utilisation is None
        else float(replacement_utilisation),
        0.01,
        1.0,
    )
    calculate_drop = True if calculate_pressure_drop is None else bool(calculate_pressure_drop)

    for name, value in (
        ("bed_diameter", bed_diameter_m),
        ("bed_length", bed_length_m),
        ("sorbent_bulk_density", bulk),
        ("particle_diameter", particle),
        ("max_mercury_capacity", capacity),
        ("reaction_rate_constant", rate_constant),
        ("reference_temperature", reference),
    ):
        if not (math.isfinite(value) and value > 0.0):
            raise InvalidInputError(name, f"a mercury bed's {name} is positive, and {value} is not")
    if not (0.0 < void < 1.0):
        raise InvalidInputError(
            "void_fraction",
            f"a bed's void fraction is strictly between zero and one, and {void} is not",
        )

    composition = [float(value) for value in inlet_z]
    inlet, inlet_warnings = _prepare_inlet(components, eos, composition, t_si, p_si)
    warnings.extend(inlet_warnings)
    x0 = inlet["x0"]

    area = math.pi / 4.0 * bed_diameter_m**2
    bed_volume = area * bed_length_m
    sorbent_mass = bed_volume * (1.0 - void) * bulk
    superficial_velocity = n_si / (inlet["gas_density_mol"] * area)
    residence = void * bed_volume / max(superficial_velocity * area, RESIDENCE_FLOOR)
    rate = rate_constant * math.exp(
        -energy / ARRHENIUS_GAS_CONSTANT * (1.0 / t_si - 1.0 / reference)
    )
    mercury = _mercury_index(components)

    if step_si is not None:
        cells = round(number_of_cells) if number_of_cells is not None else DEFAULT_NUMBER_OF_CELLS
        cells = max(2, cells)
        carried = cell_loading is not None or concentration_si is not None
        if carried:
            if cell_loading is None or concentration_si is None:
                raise InvalidInputError(
                    "cell_loading",
                    "a carried transient state needs both `cell_loading` and "
                    "`cell_mercury_concentration`",
                )
            if len(cell_loading) != cells or len(concentration_si) != cells:
                raise InvalidInputError(
                    "number_of_cells",
                    f"the carried vectors are {len(cell_loading)} and {len(concentration_si)} "
                    f"long, and `number_of_cells` is {cells}",
                )
            loading = [float(value) * MG_PER_KG_PER_FRACTION for value in cell_loading]
            concentration = [float(value) / 1.0e-9 for value in concentration_si]
            if any(not math.isfinite(value) or value < 0.0 for value in loading):
                raise InvalidInputError(
                    "cell_loading", "a carried cell loading is finite and non-negative"
                )
            if any(not math.isfinite(value) or value < 0.0 for value in concentration):
                raise InvalidInputError(
                    "cell_mercury_concentration",
                    "a carried cell concentration is finite and non-negative",
                )
            elapsed = 0.0 if elapsed_si is None else elapsed_si / 3600.0
            if not (math.isfinite(elapsed) and elapsed >= 0.0):
                raise InvalidInputError(
                    "elapsed_time_hours", "a carried elapsed clock is finite and non-negative"
                )
            breakthrough = False if breakthrough_occurred is None else bool(breakthrough_occurred)
            breakthrough_time = (
                None if breakthrough_time_si is None else breakthrough_time_si / 3600.0
            )
        else:
            if (
                elapsed_si is not None
                or breakthrough_occurred is not None
                or breakthrough_time_si is not None
            ):
                raise InvalidInputError(
                    "cell_loading",
                    "a carried elapsed or breakthrough state needs both grid vectors; a call "
                    "without them starts from the class's zero grid",
                )
            loading = [0.0] * cells
            concentration = [0.0] * cells
            elapsed = 0.0
            breakthrough = False
            breakthrough_time = None
        effective_capacity = capacity * MG_PER_KG_PER_FRACTION * degradation
        if preload_fraction is not None:
            preload = float(preload_fraction)
            if not (0.0 <= preload <= 1.0):
                raise InvalidInputError(
                    "preload_fraction",
                    f"a preload fraction is in [0, 1], and {preload} is not",
                )
            loading = [preload * effective_capacity] * cells
        elapsed_after = elapsed + step_si / 3600.0

        if mercury is None:
            warnings.append(
                Warning(
                    WarningCode.MISSING_EVIDENCE,
                    "the fluid carries no mercury; the removal efficiency and lifetime are absent",
                )
            )
            warnings.append(
                Warning(
                    WarningCode.FALLBACK_TO_INPUT,
                    "the no-mercury `runTransient` path computes no Ergun drop and the class "
                    "keeps its prior `pressureDrop` field; this stateless call publishes zero",
                )
            )
            removed = 0.0
            outlet_n = n_si
            outlet_z = list(composition)
            removal_efficiency = None
            pressure_drop = 0.0
            outlet_p = p_si
            inlet_mercury = 0.0
            average_loading = sum(loading) / cells / MG_PER_KG_PER_FRACTION
            bed_utilisation = (
                (sum(loading) / cells / effective_capacity) if effective_capacity > 0.0 else 0.0
            )
            mtz = 0.0
        else:
            cell_length = bed_length_m / cells
            cell_volume = area * cell_length
            cell_void_volume = cell_volume * void
            cell_sorbent_mass = cell_volume * (1.0 - void) * bulk
            inlet_concentration = (
                x0[mercury] * inlet["gas_density_mol"] * MERCURY_MOLAR_MASS_G * 1.0e6
            )
            interstitial_velocity = superficial_velocity / void
            max_dt = CFL_FACTOR * cell_length / max(interstitial_velocity, INTERSTITIAL_FLOOR)
            sub_steps = max(1.0, math.ceil(step_si / max_dt))
            if not (math.isfinite(sub_steps) and sub_steps <= MAX_SUB_STEPS):
                raise InvalidInputError(
                    "time_step",
                    f"the CFL step needs {sub_steps} sub-steps, above the {MAX_SUB_STEPS} "
                    "safety ceiling; lower the step or coarsen the grid",
                )
            sub_steps = int(sub_steps)
            sub_dt = step_si / sub_steps
            current = concentration
            next_buffer = [0.0] * cells
            for _ in range(sub_steps):
                upstream = inlet_concentration * (1.0 - bypass)
                for cell in range(cells):
                    flux = interstitial_velocity * (upstream - current[cell]) / cell_length
                    next_buffer[cell] = current[cell] + sub_dt * flux
                    upstream = current[cell]
                for cell in range(cells):
                    remaining = max(0.0, effective_capacity - loading[cell])
                    if not remaining > 0.0:
                        continue
                    theta = min(loading[cell] / effective_capacity, 1.0)
                    reaction_rate = rate * next_buffer[cell] * (1.0 - theta)
                    removed_cell = min(next_buffer[cell], sub_dt * reaction_rate)
                    capacity_concentration = (
                        remaining * cell_sorbent_mass / cell_void_volume * 1.0e3
                    )
                    removed_cell = min(removed_cell, capacity_concentration)
                    loading[cell] += removed_cell * cell_void_volume / cell_sorbent_mass * 1.0e-3
                    next_buffer[cell] = max(0.0, next_buffer[cell] - removed_cell)
                current, next_buffer = next_buffer, current
            concentration = current
            outlet_concentration = concentration[cells - 1] + inlet_concentration * bypass
            if inlet_concentration > CONCENTRATION_FLOOR:
                ratio = outlet_concentration / inlet_concentration
                if ratio > BREAKTHROUGH_THRESHOLD and not breakthrough:
                    breakthrough = True
                    breakthrough_time = elapsed
            inlet_mercury = composition[mercury] * n_si
            if inlet_mercury > 0.0:
                fraction = (
                    1.0 - min(outlet_concentration / inlet_concentration, 1.0)
                    if inlet_concentration > 0.0
                    else 0.0
                )
                requested = min(fraction * inlet_mercury, REMOVAL_CAP * inlet_mercury)
                removed = requested if requested > REMOVAL_FLOOR else 0.0
                outlet_n = n_si - removed
                outlet_z = list(composition)
                if removed > 0.0:
                    outlet_z = [value * n_si / outlet_n for value in composition]
                    outlet_z[mercury] = (composition[mercury] * n_si - removed) / outlet_n
                removal_efficiency = 1.0 - (inlet_mercury - removed) / inlet_mercury
            else:
                removed = 0.0
                outlet_n = n_si
                outlet_z = list(composition)
                removal_efficiency = None
            pressure_drop = (
                _ergun(
                    inlet["mu"],
                    inlet["gas_density"],
                    superficial_velocity,
                    void,
                    particle,
                    bed_length_m,
                )
                if calculate_drop
                else 0.0
            )
            if calculate_drop and p_si - pressure_drop > 0.0:
                outlet_p = p_si - pressure_drop
            else:
                outlet_p = p_si
                if calculate_drop:
                    warnings.append(
                        Warning(
                            WarningCode.FALLBACK_TO_INPUT,
                            f"the {pressure_drop} Pa Ergun drop reaches zero pressure; the "
                            "outlet is held at the inlet pressure",
                        )
                    )
            average_loading = sum(loading) / cells / MG_PER_KG_PER_FRACTION
            bed_utilisation = (
                (sum(loading) / cells / effective_capacity) if effective_capacity > 0.0 else 0.0
            )
            mtz = 0.0
            if cells >= 2:
                reference_concentration = (
                    concentration[0]
                    if concentration[0] >= CONCENTRATION_FLOOR
                    else inlet_concentration
                )
                if reference_concentration >= CONCENTRATION_FLOOR:
                    low: int | None = None
                    high: int | None = None
                    for cell, value in enumerate(concentration):
                        normalised = value / reference_concentration
                        if normalised >= MTZ_LOW and low is None:
                            low = cell
                        if normalised >= MTZ_HIGH and high is None:
                            high = cell
                    if low is not None and high is not None and high > low:
                        mtz = (high - low) * cell_length
        efficiency_out = None
        ntu_out = None
        residence_out = None
        cell_loading_out = tuple(value / MG_PER_KG_PER_FRACTION for value in loading)
        cell_concentration_out = tuple(
            from_si(value * 1.0e-9, "kg/m**3") for value in concentration
        )
        breakthrough_out = breakthrough
        breakthrough_time_out = (
            None if breakthrough_time is None else from_si(breakthrough_time * 3600.0, "h")
        )
        elapsed_out = from_si(elapsed_after * 3600.0, "h")
    else:
        ntu = rate * residence * degradation
        efficiency = (1.0 - bypass) * (1.0 - math.exp(-ntu))
        inlet_mercury = 0.0 if mercury is None else composition[mercury] * n_si
        if mercury is not None and inlet_mercury > 0.0:
            requested = min(efficiency * inlet_mercury, REMOVAL_CAP * inlet_mercury)
            removed = requested if requested > REMOVAL_FLOOR else 0.0
            outlet_n = n_si - removed if removed > 0.0 else n_si
            outlet_z = list(composition)
            if removed > 0.0:
                outlet_z = [value * n_si / outlet_n for value in composition]
                outlet_z[mercury] = (composition[mercury] * n_si - removed) / outlet_n
            removal_efficiency = 1.0 - (inlet_mercury - removed) / inlet_mercury
        else:
            removed = 0.0
            outlet_n = n_si
            outlet_z = list(composition)
            removal_efficiency = None
            if mercury is None:
                warnings.append(
                    Warning(
                        WarningCode.MISSING_EVIDENCE,
                        "the fluid carries no mercury; the removal efficiency and lifetime are "
                        "absent",
                    )
                )
        pressure_drop = (
            _ergun(
                inlet["mu"],
                inlet["gas_density"],
                superficial_velocity,
                void,
                particle,
                bed_length_m,
            )
            if calculate_drop
            else 0.0
        )
        if calculate_drop and p_si - pressure_drop > 0.0:
            outlet_p = p_si - pressure_drop
        else:
            outlet_p = p_si
            if calculate_drop:
                warnings.append(
                    Warning(
                        WarningCode.FALLBACK_TO_INPUT,
                        f"the {pressure_drop} Pa Ergun drop reaches zero pressure; "
                        "the outlet is held at the inlet pressure",
                    )
                )
        efficiency_out = efficiency
        ntu_out = ntu
        residence_out = from_si(residence, "s")
        cell_loading_out = ()
        cell_concentration_out = ()
        average_loading = 0.0
        bed_utilisation = 0.0
        mtz = 0.0
        breakthrough_out = False
        breakthrough_time_out = None
        elapsed_out = from_si(0.0, "h")

    if mercury is not None and x0[mercury] > 0.0:
        feed_rate = x0[mercury] * n_si * MERCURY_MOLAR_MASS_G * 1.0e3
        if feed_rate > 0.0:
            total_capacity = (
                capacity * MG_PER_KG_PER_FRACTION * degradation * sorbent_mass * utilisation
            )
            bed_lifetime = from_si(total_capacity / feed_rate, "s")
        else:
            bed_lifetime = None
    else:
        bed_lifetime = None

    assessment = None
    if contaminant is not None:
        saturation = contaminant_saturation_mole_fraction
        if saturation is None:
            raise InvalidInputError(
                "contaminant_saturation_mole_fraction",
                "a contaminant screen needs its bulk saturation mole fraction",
            )
        assessment = _assess_contaminant(
            components,
            eos,
            outlet_z,
            t_si,
            outlet_p,
            contaminant,
            float(saturation),
            DEFAULT_PORE_RADIUS_M if pore_si is None else pore_si,
            "cylindrical" if pore_type is None else pore_type,
            DEFAULT_DUBININ_ENERGY_J_MOL if dubinin_energy_si is None else dubinin_energy_si,
            DEFAULT_DUBININ_AFFINITY if dubinin_affinity is None else float(dubinin_affinity),
        )

    design = None
    if design_requested:
        design = _design(
            bed_diameter_m,
            bed_length_m,
            sorbent_mass,
            DEFAULT_MAX_OPERATION_PRESSURE_PA if pressure_si is None else pressure_si,
            sorbent_type or "PuraSpec",
            material_grade or "SA-516-70",
            design_standard_code or "ASME-VIII-Div1",
        )

    return MercuryRemovalBedResult(
        outlet_n=from_si(outlet_n, "mol/s"),
        outlet_z=tuple(outlet_z),
        outlet_p=from_si(outlet_p, "Pa"),
        outlet_t=from_si(t_si, "K"),
        efficiency=efficiency_out,
        removal_efficiency=removal_efficiency,
        ntu=ntu_out,
        removed_moles=from_si(removed, "mol/s"),
        pressure_drop=from_si(pressure_drop, "Pa"),
        gas_density=from_si(inlet["gas_density"], "kg/m**3"),
        gas_density_mol=from_si(inlet["gas_density_mol"], "mol/m**3"),
        viscosity=from_si(inlet["mu"], "Pa*s"),
        superficial_velocity=from_si(superficial_velocity, "m/s"),
        residence_time=residence_out,
        rate_constant=from_si(rate, "1/s"),
        bed_volume=from_si(bed_volume, "m**3"),
        sorbent_mass=from_si(sorbent_mass, "kg"),
        inlet_mercury_moles=from_si(inlet_mercury, "mol/s"),
        bed_lifetime=bed_lifetime,
        average_loading=average_loading,
        bed_utilisation=bed_utilisation,
        mass_transfer_zone_length=from_si(mtz, "m"),
        breakthrough_occurred=breakthrough_out,
        breakthrough_time_hours=breakthrough_time_out,
        elapsed_time_hours=elapsed_out,
        cell_loading=cell_loading_out,
        cell_mercury_concentration=cell_concentration_out,
        contaminant_component=None if assessment is None else assessment["component"],
        contaminant_mole_fraction=None if assessment is None else assessment["mole_fraction"],
        contaminant_saturation_mole_fraction=(
            None if assessment is None else assessment["saturation_mole_fraction"]
        ),
        contaminant_relative_saturation=(
            None if assessment is None else assessment["relative_saturation"]
        ),
        contaminant_kelvin_onset=(None if assessment is None else assessment["kelvin_onset"]),
        contaminant_max_allowable_mole_fraction=(
            None if assessment is None else assessment["max_allowable_mole_fraction"]
        ),
        contaminant_pore_filling_fraction=(
            None if assessment is None else assessment["pore_filling_fraction"]
        ),
        contaminant_mechanism=None if assessment is None else assessment["mechanism"],
        contaminant_condensation_expected=(
            None if assessment is None else assessment["condensation_expected"]
        ),
        contaminant_max_allowable_ppm=(
            None if assessment is None else assessment["max_allowable_mole_fraction"] * 1.0e6
        ),
        contaminant_applied_degradation=(
            None if assessment is None else assessment["applied_degradation"]
        ),
        design_pressure=None if design is None else from_si(design["design_pressure_pa"], "Pa"),
        wall_thickness=None if design is None else from_si(design["wall_thickness_m"], "m"),
        outer_diameter=None if design is None else from_si(design["outer_diameter_m"], "m"),
        tantan_length=None if design is None else from_si(design["tantan_length_m"], "m"),
        vessel_shell_weight=None
        if design is None
        else from_si(design["vessel_shell_weight_kg"], "kg"),
        internals_weight=None if design is None else from_si(design["internals_weight_kg"], "kg"),
        sorbent_charge_weight=None
        if design is None
        else from_si(design["sorbent_charge_weight_kg"], "kg"),
        nozzle_weight=None if design is None else from_si(design["nozzle_weight_kg"], "kg"),
        piping_weight=None if design is None else from_si(design["piping_weight_kg"], "kg"),
        structural_weight=None if design is None else from_si(design["structural_weight_kg"], "kg"),
        electrical_weight=None if design is None else from_si(design["electrical_weight_kg"], "kg"),
        dry_weight=None if design is None else from_si(design["dry_weight_kg"], "kg"),
        total_skid_weight=None if design is None else from_si(design["total_skid_weight_kg"], "kg"),
        module_width=None if design is None else from_si(design["module_width_m"], "m"),
        module_length=None if design is None else from_si(design["module_length_m"], "m"),
        module_height=None if design is None else from_si(design["module_height_m"], "m"),
        bill_of_materials=() if design is None else design["bill_of_materials"],
        warnings=tuple(warnings),
    )
