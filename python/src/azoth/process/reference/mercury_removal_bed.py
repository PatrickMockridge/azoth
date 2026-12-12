"""``process.mercury_removal_bed`` - the steady guard bed.

Spec: ``specs/models/process/mercury_removal_bed.toml``. The Python twin of
``crates/azoth-process/src/models/mercury_removal_bed.rs`` and its kernel.

The class runs on the inlet stream's EOS; a palette stream carries none, so the model takes
the cubic and builds the mixture. ``TPflash`` sorts phase 0 to the least dense by
``orderByDensity``, and the density it reports is the Peneloux-translated one; both are
reproduced rather than simplified. The removal reads the system-total mercury moles (the
phase's component getter returns the total), while ``estimateBedLifetime`` mixes the phase-0
mole fraction with the total molar rate - the class's own inconsistency.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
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
) -> MercuryRemovalBedResult:
    """The steady guard bed at one feed.

    The outlet is not flashed: the moles, composition, pressure and temperature are
    published, and an outlet stream is the process layer's. The removal reads the
    system-total mercury moles; the lifetime reads the phase-0 mole fraction.
    """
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

    mixture, _ideal_gas = mixture_of(list(components), eos=eos)
    composition = [float(value) for value in inlet_z]
    flash = tp_multiflash(mixture, from_si(t_si, "K"), from_si(p_si, "Pa"), composition)
    if flash.phase_count > 1:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                f"the inlet splits into {flash.phase_count} phases; "
                "the bed reads the least dense one",
            )
        )
    phase = _least_dense_phase(mixture, flash, eos, t_si, p_si)
    x0 = [float(value) for value in flash.x[phase]]
    z_factor = float(flash.z_factor[phase])
    volume = z_factor * CLASS_GAS_CONSTANT * t_si / p_si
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
    mu = viscosity(mixture, from_si(t_si, "K"), from_si(p_si, "Pa"), x0).mu.to("Pa*s").magnitude

    area = math.pi / 4.0 * bed_diameter_m**2
    bed_volume = area * bed_length_m
    sorbent_mass = bed_volume * (1.0 - void) * bulk
    superficial_velocity = n_si / (gas_density_mol * area)
    residence = void * bed_volume / max(superficial_velocity * area, RESIDENCE_FLOOR)
    rate = rate_constant * math.exp(
        -energy / ARRHENIUS_GAS_CONSTANT * (1.0 / t_si - 1.0 / reference)
    )
    ntu = rate * residence * degradation
    efficiency = (1.0 - bypass) * (1.0 - math.exp(-ntu))

    mercury = _mercury_index(components)
    inlet_mercury = 0.0 if mercury is None else composition[mercury] * n_si
    if mercury is not None and inlet_mercury > 0.0:
        requested = min(efficiency * inlet_mercury, REMOVAL_CAP * inlet_mercury)
        removed = requested if requested > REMOVAL_FLOOR else 0.0
        outlet_n = n_si - removed if removed > 0.0 else n_si
        outlet_z = list(composition)
        if removed > 0.0:
            outlet_z = [value * n_si / outlet_n for value in composition]
            outlet_z[mercury] = (composition[mercury] * n_si - removed) / outlet_n
        removal_efficiency: float | None = 1.0 - (inlet_mercury - removed) / inlet_mercury
    else:
        removed = 0.0
        outlet_n = n_si
        outlet_z = list(composition)
        removal_efficiency = None
        if mercury is None:
            warnings.append(
                Warning(
                    WarningCode.MISSING_EVIDENCE,
                    "the fluid carries no mercury; the removal efficiency and lifetime are absent",
                )
            )

    pressure_drop = (
        _ergun(mu, gas_density, superficial_velocity, void, particle, bed_length_m)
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

    if mercury is not None and x0[mercury] > 0.0:
        feed_rate = x0[mercury] * n_si * MERCURY_MOLAR_MASS_G * 1.0e3
        if feed_rate > 0.0:
            total_capacity = (
                capacity * MG_PER_KG_PER_FRACTION * degradation * sorbent_mass * utilisation
            )
            # `total_capacity / feed_rate` is seconds; the result field is a `Q` in hours.
            bed_lifetime = from_si(total_capacity / feed_rate, "s")
        else:
            bed_lifetime = None
    else:
        bed_lifetime = None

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
        efficiency=efficiency,
        removal_efficiency=removal_efficiency,
        ntu=ntu,
        removed_moles=from_si(removed, "mol/s"),
        pressure_drop=from_si(pressure_drop, "Pa"),
        gas_density=from_si(gas_density, "kg/m**3"),
        gas_density_mol=from_si(gas_density_mol, "mol/m**3"),
        viscosity=from_si(mu, "Pa*s"),
        superficial_velocity=from_si(superficial_velocity, "m/s"),
        residence_time=from_si(residence, "s"),
        rate_constant=from_si(rate, "1/s"),
        bed_volume=from_si(bed_volume, "m**3"),
        sorbent_mass=from_si(sorbent_mass, "kg"),
        inlet_mercury_moles=from_si(inlet_mercury, "mol/s"),
        bed_lifetime=bed_lifetime,
        average_loading=0.0,
        bed_utilisation=0.0,
        mass_transfer_zone_length=from_si(0.0, "m"),
        breakthrough_occurred=False,
        breakthrough_time_hours=None,
        elapsed_time_hours=from_si(0.0, "h"),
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
