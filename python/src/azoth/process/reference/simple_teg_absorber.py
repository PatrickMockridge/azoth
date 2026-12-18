"""``process.simple_teg_absorber`` - the three-phase TEG contactor.

Spec: ``specs/models/process/simple_teg_absorber.toml``

The Python twin of ``crates/azoth-process/src/models/simple_teg_absorber.rs``.
"""

from __future__ import annotations

import math
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SimpleTegAbsorberResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning, WarningCode
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference.hydrate_inhibitor_wt import GAS
from azoth.eos.reference.pr_molar_volume import MOLAR_GAS_CONSTANT
from azoth.eos.reference.water_dew_point_temperature import (
    water_dew_point_temperature_for_mixture,
)
from azoth.process.reference._material_state import (
    MaterialState,
    PhaseInventory,
    flash_ph_multiphase,
    flash_ph_two_phase,
    flash_tp_multiphase,
    flash_tp_two_phase,
)

MODEL_ID = "process.simple_teg_absorber"
COMPONENT_INVENTORY_RELATIVE_TOLERANCE = 1.0e-10
GLYCOL_RICH_TEG_WEIGHT_FRACTION = 0.5
DEFAULT_NUMBER_OF_STAGES = 5.0
DEFAULT_STAGE_EFFICIENCY = 0.25
DEFAULT_INTERNAL_DIAMETER = 1.0
MAX_ALLOWABLE_FS_FACTOR = 3.0
CLASS_GAS_CONSTANT = 8.3144621


def simple_teg_absorber(
    fluid_package: str,
    gas_in_components: list[str],
    gas_in_n: Q,
    gas_in_z: list[float],
    gas_in_p: Q,
    gas_in_t: Q,
    solvent_in_components: list[str],
    solvent_in_n: Q,
    solvent_in_z: list[float],
    solvent_in_p: Q,
    solvent_in_t: Q,
    number_of_stages: float | None = None,
    stage_efficiency: float | None = None,
    water_in_dry_gas: float | None = None,
    hydrocarbon_liquid_routing: str | None = None,
    hydrocarbon_liquid_check: bool | None = None,
    internal_diameter: Q | None = None,
    target_dew_point: Q | None = None,
    quality_margin: Q | None = None,
) -> SimpleTegAbsorberResult:
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    n_gas = input_to_si(spec, "gas_in_n", gas_in_n)
    p_gas = input_to_si(spec, "gas_in_p", gas_in_p)
    t_gas = input_to_si(spec, "gas_in_t", gas_in_t)
    n_solvent = input_to_si(spec, "solvent_in_n", solvent_in_n)
    p_solvent = input_to_si(spec, "solvent_in_p", solvent_in_p)
    t_solvent = input_to_si(spec, "solvent_in_t", solvent_in_t)
    apply_checks(
        checks.on_input,
        {
            "gas_in_n": n_gas,
            "gas_in_p": p_gas,
            "gas_in_t": t_gas,
            "solvent_in_n": n_solvent,
            "solvent_in_p": p_solvent,
            "solvent_in_t": t_solvent,
            "number_of_stages": number_of_stages,
        }.get,
        warnings,
    )
    if (target_dew_point is None) != (quality_margin is None):
        raise InvalidInputError(
            "target_dew_point",
            "the quality-margin test needs both target_dew_point and quality_margin, or neither",
        )
    diameter = (
        DEFAULT_INTERNAL_DIAMETER
        if internal_diameter is None
        else float(input_to_si(spec, "internal_diameter", internal_diameter))
    )
    target_k = (
        None
        if target_dew_point is None
        else float(input_to_si(spec, "target_dew_point", target_dew_point))
    )
    margin_k = (
        None
        if quality_margin is None
        else float(input_to_si(spec, "quality_margin", quality_margin))
    )

    if fluid_package not in ("classic_srk", "statoil_cpa"):
        raise InvalidInputError(
            "fluid_package",
            f"{fluid_package!r} is not a fluid package; use 'classic_srk' or 'statoil_cpa'",
        )
    routing = "gas_outlet" if hydrocarbon_liquid_routing is None else hydrocarbon_liquid_routing
    if routing not in ("gas_outlet", "rich_solvent_outlet"):
        raise InvalidInputError(
            "hydrocarbon_liquid_routing",
            f"{routing!r} is not a route; use 'gas_outlet' or 'rich_solvent_outlet'",
        )
    if hydrocarbon_liquid_check is None:
        hydrocarbon_liquid_check = True

    _validate_stream("gas_in", gas_in_components, n_gas, gas_in_z, p_gas, t_gas)
    _validate_stream(
        "solvent_in",
        solvent_in_components,
        n_solvent,
        solvent_in_z,
        p_solvent,
        t_solvent,
    )

    components, gas_local, solvent_local = _merge_components(
        gas_in_components, solvent_in_components
    )
    feed_inventory = [0.0] * len(components)
    for component, index in enumerate(gas_local):
        feed_inventory[index] += n_gas * gas_in_z[component]
    for component, index in enumerate(solvent_local):
        feed_inventory[index] += n_solvent * solvent_in_z[component]
    total_feed = sum(feed_inventory)
    if not total_feed > 0.0 or not math.isfinite(total_feed):
        raise InvalidInputError("components", "the combined feed carries no positive finite moles")
    mixed_z = [value / total_feed for value in feed_inventory]
    water = _find_component(components, "water")
    if water is None:
        raise InvalidInputError("components", "the absorber needs the water component")

    gas_in_state, gas_sub = _flash_inlet(
        fluid_package, gas_in_components, gas_in_z, t_gas, p_gas, n_gas
    )
    solvent_in_state, solvent_sub = _flash_inlet(
        fluid_package, solvent_in_components, solvent_in_z, t_solvent, p_solvent, n_solvent
    )
    gas_in_enthalpy = gas_in_state.total_enthalpy()
    solvent_in_enthalpy = solvent_in_state.total_enthalpy()
    mixed_molar_enthalpy = (gas_in_enthalpy + solvent_in_enthalpy) / total_feed
    guess_temperature = (t_gas * n_gas + t_solvent * n_solvent) / total_feed

    if hydrocarbon_liquid_check:
        initial_tp = flash_tp_multiphase(
            fluid_package,
            components,
            guess_temperature,
            p_gas,
            total_feed,
            mixed_z,
        )
    else:
        initial_tp = flash_tp_two_phase(
            fluid_package,
            components,
            guess_temperature,
            p_gas,
            total_feed,
            mixed_z,
        )
    _require_inventory(initial_tp, feed_inventory, "TP flash")

    if len(initial_tp.phases) <= 2:
        two_phase = flash_ph_two_phase(
            fluid_package, components, p_gas, mixed_molar_enthalpy, total_feed, mixed_z
        )
        liquid_teg = (
            _phase_teg_weight_fraction(components, two_phase, 1)
            if len(two_phase.phases) > 1
            else None
        )
        consistent = _active_phase_sum_consistent(two_phase, feed_inventory)
        glycol_lumped = liquid_teg is not None and liquid_teg < GLYCOL_RICH_TEG_WEIGHT_FRACTION
        if consistent and not glycol_lumped:
            mixed = two_phase
        else:
            mixed = flash_ph_multiphase(
                fluid_package,
                components,
                p_gas,
                mixed_molar_enthalpy,
                total_feed,
                mixed_z,
                start_state=initial_tp,
            )
    else:
        mixed = flash_ph_multiphase(
            fluid_package,
            components,
            p_gas,
            mixed_molar_enthalpy,
            total_feed,
            mixed_z,
            start_state=initial_tp,
        )
    _require_inventory(mixed, feed_inventory, "PH flash")

    gas_index, solvent_index, hydrocarbon_indices, hydrocarbon_mole_fraction = _classify_phases(
        components, mixed
    )
    x_water_liquid = mixed.phase_composition(solvent_index)[water]
    y_water_gas = mixed.phase_composition(gas_index)[water]
    equilibrium_teg = _phase_teg_weight_fraction(components, mixed, solvent_index)
    glycol_rich = (
        True if equilibrium_teg is None else equilibrium_teg >= GLYCOL_RICH_TEG_WEIGHT_FRACTION
    )
    kwater = y_water_gas / x_water_liquid if x_water_liquid > 1.0e-10 else 1.0e-5

    stages = DEFAULT_NUMBER_OF_STAGES if number_of_stages is None else number_of_stages
    efficiency = DEFAULT_STAGE_EFFICIENCY if stage_efficiency is None else stage_efficiency
    theoretical_initial = stages * efficiency
    n_solvent_phase = mixed.phase_moles(solvent_index)
    n_gas_phase = mixed.phase_moles(gas_index)
    absorption_factor = n_solvent_phase / n_gas_phase / kwater
    power = absorption_factor ** (theoretical_initial + 1.0)
    absorption_efficiency = (power - absorption_factor) / (power - 1.0)

    solvent_phase0 = _phase_zero_index(solvent_in_state)
    solvent_water = _find_component(solvent_sub, "water")
    if solvent_water is None:
        raise InvalidInputError("components", "the solvent inlet needs a positive water component")
    solvent_in_water = solvent_in_state.phase_composition(solvent_phase0)[solvent_water]
    phi_solvent = mixed.phase_fugacity_coefficients(solvent_index)[water]
    phi_gas = mixed.phase_fugacity_coefficients(gas_index)[water]
    y0 = solvent_in_water * phi_solvent / phi_gas

    gas_phase0 = _phase_zero_index(gas_in_state)
    gas_water = _find_component(gas_sub, "water")
    y_inlet = 0.0 if gas_water is None else gas_in_state.phase_composition(gas_phase0)[gas_water]
    if water_in_dry_gas is not None:
        y1 = water_in_dry_gas
        theoretical_stages = 2.0
    else:
        y1 = y_inlet - absorption_efficiency * (y_inlet - y0)
        theoretical_stages = theoretical_initial
    y_mean = y_water_gas
    water_to_move = (y_mean - y1) * n_gas_phase

    transferred = mixed.clone()
    transferred.add_component_to_phase(gas_index, water, -water_to_move)
    transferred.add_component_to_phase(solvent_index, water, water_to_move)
    _require_inventory(transferred, feed_inventory, "phase-to-phase water transfer")
    transferred.recompute_phase_fractions()
    transferred.recompute_compositions()
    transferred.recompute_phase_fractions()
    _require_inventory(transferred, feed_inventory, "water-transfer reinitialization")

    gas_out = transferred.extract_phase(gas_index)
    solvent_out = transferred.extract_phase(solvent_index)
    hydrocarbon: MaterialState | None = None
    for index in hydrocarbon_indices:
        extracted = transferred.extract_phase(index)
        if hydrocarbon is None:
            hydrocarbon = extracted
        else:
            hydrocarbon = _combine_material_states(hydrocarbon, extracted)

    if hydrocarbon is not None:
        target = gas_out if routing == "gas_outlet" else solvent_out
        combined = _combine_for_reflash(target, hydrocarbon)
        expected = [
            a + b
            for a, b in zip(target.phases[0].amounts, hydrocarbon.phases[0].amounts, strict=True)
        ]
        _require_inventory(combined, expected, "hydrocarbon recombination")
        if routing == "gas_outlet":
            gas_out = combined
        else:
            solvent_out = combined
    _require_combined_inventory(gas_out, solvent_out, feed_inventory)

    gas = _summarize_outlet(gas_out)
    solvent = _summarize_outlet(solvent_out)
    hc_summary = None if hydrocarbon is None else _summarize_outlet(hydrocarbon)
    hydraulics = _compute_hydraulics(components, gas_out, solvent_out, diameter)
    lean_dew_point = _compute_lean_dew_point(mixed, gas_index, water, y0, warnings)
    adequate_margin = (
        None
        if target_k is None or margin_k is None
        else (
            lean_dew_point is not None
            and lean_dew_point <= target_k - margin_k
        )
    )

    ntu = math.log((y_inlet - y_mean) / (y1 - y0))

    return SimpleTegAbsorberResult(
        gas_out_n=from_si(gas["n"], "mol/s"),
        gas_out_z=tuple(gas["z"]),
        gas_out_p=from_si(gas["p"], "Pa"),
        gas_out_t=from_si(gas["t"], "K"),
        gas_out_h=from_si(gas["h"], "J/mol"),
        gas_out_phase_count=gas["phase_count"],
        solvent_out_n=from_si(solvent["n"], "mol/s"),
        solvent_out_z=tuple(solvent["z"]),
        solvent_out_p=from_si(solvent["p"], "Pa"),
        solvent_out_t=from_si(solvent["t"], "K"),
        solvent_out_h=from_si(solvent["h"], "J/mol"),
        solvent_out_phase_count=solvent["phase_count"],
        hydrocarbon_liquid_n=(None if hc_summary is None else from_si(hc_summary["n"], "mol/s")),
        hydrocarbon_liquid_z=(None if hc_summary is None else tuple(hc_summary["z"])),
        hydrocarbon_liquid_p=(None if hc_summary is None else from_si(hc_summary["p"], "Pa")),
        hydrocarbon_liquid_t=(None if hc_summary is None else from_si(hc_summary["t"], "K")),
        hydrocarbon_liquid_h=(None if hc_summary is None else from_si(hc_summary["h"], "J/mol")),
        kwater=kwater,
        absorption_factor=absorption_factor,
        absorption_efficiency=absorption_efficiency,
        number_of_theoretical_stages=theoretical_stages,
        ntu=ntu,
        equilibrium_liquid_teg_weight_fraction=equilibrium_teg,
        equilibrium_liquid_glycol_rich=glycol_rich,
        has_hydrocarbon_liquid=hydrocarbon is not None,
        hydrocarbon_liquid_mole_fraction=hydrocarbon_mole_fraction,
        lean_teg_equilibrium_water_dew_point=(
            None if lean_dew_point is None else from_si(lean_dew_point, "K")
        ),
        gas_load_factor=hydraulics["gas_load_factor"],
        fs_factor=hydraulics["fs_factor"],
        max_allowable_fs_factor=MAX_ALLOWABLE_FS_FACTOR,
        fs_factor_utilization=hydraulics["fs_factor_utilization"],
        fs_factor_within_design_limit=hydraulics["fs_factor_within_design_limit"],
        minimum_diameter_for_fs_limit=hydraulics["minimum_diameter_for_fs_limit"],
        adequate_teg_quality_margin=adequate_margin,
        warnings=tuple(warnings),
    )


def _flash_inlet(
    fluid_package: str,
    components: list[str],
    z: list[float],
    temperature: float,
    pressure: float,
    total_moles: float,
) -> tuple[MaterialState, list[str]]:
    keep = [index for index, value in enumerate(z) if value > 0.0]
    if not keep:
        raise InvalidInputError("components", "a stream needs at least one positive mole fraction")
    sub_components = [components[index] for index in keep]
    sub_z = [z[index] for index in keep]
    state = flash_tp_two_phase(
        fluid_package,
        sub_components,
        temperature,
        pressure,
        total_moles,
        sub_z,
    )
    return state, sub_components


def _validate_stream(
    prefix: str,
    components: list[str],
    n: float,
    z: list[float],
    p: float,
    t: float,
) -> None:
    if not components:
        raise InvalidInputError(f"{prefix}_components", "a stream needs at least one component")
    if len(z) != len(components):
        raise InvalidInputError(
            f"{prefix}_z",
            f"the composition has {len(z)} entries against {len(components)} components",
        )
    if not (math.isfinite(n) and math.isfinite(p) and math.isfinite(t)):
        raise InvalidInputError(prefix, "a stream state must be finite")
    if any(not math.isfinite(value) or value < 0.0 for value in z):
        raise InvalidInputError(f"{prefix}_z", "a mole fraction must be finite and non-negative")
    total = sum(z)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(f"{prefix}_z", f"the mole fractions sum to {total}, not to one")


def _find_component(components: list[str], name: str) -> int | None:
    key = name.strip().lower()
    for index, component in enumerate(components):
        if component.strip().lower() == key:
            return index
    return None


def _merge_components(gas: list[str], solvent: list[str]) -> tuple[list[str], list[int], list[int]]:
    merged: list[str] = []
    gas_map: list[int] = []
    for name in gas:
        index = _find_component(merged, name)
        if index is None:
            merged.append(name)
            index = len(merged) - 1
        gas_map.append(index)
    solvent_map: list[int] = []
    for name in solvent:
        index = _find_component(merged, name)
        if index is None:
            merged.append(name)
            index = len(merged) - 1
        solvent_map.append(index)
    return merged, gas_map, solvent_map


def _phase_zero_index(state: MaterialState) -> int:
    for index, phase in enumerate(state.phases):
        if phase.kind == GAS:
            return index
    if len(state.phases) == 1:
        return 0
    raise InvalidInputError(
        "phases",
        "an inlet with several phases and no gas phase has no phase zero for its water composition",
    )


def _molar_masses(mixture: Any) -> list[float]:
    masses: list[float] = []
    for index, component in enumerate(mixture.components):
        if component.molar_mass is None:
            raise InvalidInputError(
                "molar_mass",
                f"component {index} carries no molar mass and a weight fraction needs it",
            )
        masses.append(float(component.molar_mass.to("kg/mol").magnitude))
    return masses


def _weight_fraction(masses: list[float], composition: list[float], component: int) -> float:
    total = sum(value * mass for value, mass in zip(composition, masses, strict=True))
    if not math.isfinite(total) or total <= 0.0:
        raise InvalidInputError(
            "composition", "a phase weight fraction needs a positive molar mass"
        )
    return composition[component] * masses[component] / total


def _phase_teg_weight_fraction(
    components: list[str], state: MaterialState, phase_index: int
) -> float | None:
    teg = _find_component(components, "TEG")
    if teg is None:
        return None
    mixture, _ = state.mixture()
    masses = _molar_masses(mixture)
    composition = state.phase_composition(phase_index)
    return _weight_fraction(masses, composition, teg)


def _phase_polar_weight_fraction(
    components: list[str], masses: list[float], composition: list[float]
) -> float:
    fraction = 0.0
    for name in ("water", "TEG", "DEG", "MEG", "methanol"):
        index = _find_component(components, name)
        if index is not None:
            fraction += _weight_fraction(masses, composition, index)
    return fraction


def _richest_solvent_phase(components: list[str], state: MaterialState) -> int | None:
    mixture, _ = state.mixture()
    masses = _molar_masses(mixture)
    best_score = -math.inf
    selected: int | None = None
    teg = _find_component(components, "TEG")
    for index, phase in enumerate(state.phases):
        if phase.kind == GAS:
            continue
        if teg is not None:
            score = _weight_fraction(masses, phase.composition, teg)
        else:
            score = _phase_polar_weight_fraction(components, masses, phase.composition)
        if score > best_score:
            best_score = score
            selected = index
    return selected


def _classify_phases(
    components: list[str], state: MaterialState
) -> tuple[int, int, list[int], float]:
    if len(state.phases) < 2:
        raise InvalidInputError("flash", "the contactor flash produced fewer than two phases")
    gas = 0
    for index, phase in enumerate(state.phases):
        if phase.kind == GAS:
            gas = index
            break
    solvent = _richest_solvent_phase(components, state)
    if solvent is None:
        raise InvalidInputError(
            "flash", "the contactor flash has no liquid solvent phase to classify"
        )
    hydrocarbon: list[int] = []
    hydrocarbon_fraction = 0.0
    for index, phase in enumerate(state.phases):
        if index != gas and index != solvent:
            hydrocarbon.append(index)
            hydrocarbon_fraction += phase.beta
    return gas, solvent, hydrocarbon, hydrocarbon_fraction


def _cpa_volume_correction(component: Any, temperature: float) -> float:
    association = getattr(component, "association", None)
    if association is None:
        return 0.0
    if abs(association.racket_z) < 1.0e-10:
        return 0.0
    constant = (
        0.40768
        * (0.29441 - association.racket_z)
        * CLASS_GAS_CONSTANT
        * float(component.Tc.to("K").magnitude)
        / float(component.Pc.to("Pa").magnitude)
    )
    return constant + association.volume_correction * 1.0e-5 * (temperature - 288.15)


def _corrected_density_and_volume(state: MaterialState, phase_index: int) -> tuple[float, float]:
    phase = state.phases[phase_index]
    mixture, _ = state.mixture()
    reduced = reduced_parameters(mixture, state.temperature, state.pressure)
    kij = mixture.effective_kij(state.temperature)
    root = phase_state(
        reduced, kij, list(phase.composition), liquid=phase.kind != GAS
    ).z
    untranslated = root * CLASS_GAS_CONSTANT * state.temperature / state.pressure
    if state.package == "classic_srk":
        shift = sum(
            fraction
            * component.volume_shift_srk
            * (CLASS_GAS_CONSTANT / MOLAR_GAS_CONSTANT)
            for fraction, component in zip(phase.composition, mixture.components, strict=True)
        )
    else:
        shift = sum(
            fraction * _cpa_volume_correction(component, state.temperature)
            for fraction, component in zip(phase.composition, mixture.components, strict=True)
        )
    molar_volume = untranslated - shift
    if not molar_volume > 0.0 or not math.isfinite(molar_volume):
        raise InvalidInputError(
            "molar_volume", f"the corrected phase molar volume is {molar_volume}"
        )
    masses = _molar_masses(mixture)
    mass = sum(
        fraction * component_mass
        for fraction, component_mass in zip(phase.composition, masses, strict=True)
    )
    return mass / molar_volume, molar_volume


def _compute_hydraulics(
    components: list[str],
    gas_out: MaterialState,
    solvent_out: MaterialState,
    internal_diameter: float,
) -> dict[str, Any]:
    gas_phase = next(
        (index for index, phase in enumerate(gas_out.phases) if phase.kind == GAS), None
    )
    if gas_phase is None:
        capacity = 0.0
        gas_density = 0.0
    else:
        gas_density, gas_molar_volume = _corrected_density_and_volume(gas_out, gas_phase)
        volume_flow = gas_out.phase_moles(gas_phase) * gas_molar_volume
        capacity = volume_flow * math.sqrt(gas_density)
    area = math.pi * internal_diameter * internal_diameter / 4.0
    fs_factor = capacity / area if area > 0.0 and math.isfinite(area) else 0.0
    utilization = fs_factor / MAX_ALLOWABLE_FS_FACTOR
    minimum_diameter = math.sqrt(
        4.0 * capacity / (math.pi * MAX_ALLOWABLE_FS_FACTOR)
    )
    liquid_phase = _richest_solvent_phase(components, solvent_out)
    gas_load_factor = 0.0
    if gas_phase is not None and liquid_phase is not None:
        liquid_density, _ = _corrected_density_and_volume(solvent_out, liquid_phase)
        difference = liquid_density - gas_density
        if difference > 0.0 and math.isfinite(difference):
            gas_load_factor = fs_factor / math.sqrt(difference)
    return {
        "gas_load_factor": gas_load_factor,
        "fs_factor": fs_factor,
        "fs_factor_utilization": utilization,
        "fs_factor_within_design_limit": fs_factor <= MAX_ALLOWABLE_FS_FACTOR,
        "minimum_diameter_for_fs_limit": minimum_diameter,
    }


def _compute_lean_dew_point(
    mixed: MaterialState,
    gas_index: int,
    water: int,
    y0: float,
    warnings: list[Warning],
) -> float | None:
    if not math.isfinite(y0) or y0 <= 0.0 or y0 >= 1.0:
        return None
    base = mixed.phase_composition(gas_index)
    dry = 1.0 - base[water]
    if not math.isfinite(dry) or dry <= 0.0:
        warnings.append(
            Warning(
                code=WarningCode.SOLVER_NOT_CONVERGED,
                message="the lean-TEG equilibrium dew point has no positive dry-gas fraction",
                field=None,
            )
        )
        return None
    scale = (1.0 - y0) / dry
    composition = [value * scale for value in base]
    composition[water] = y0
    mixture, _ = mixed.mixture()
    try:
        return water_dew_point_temperature_for_mixture(
            mixture, mixed.components, composition, mixed.pressure
        )
    except Exception as error:
        warnings.append(
            Warning(
                code=WarningCode.SOLVER_NOT_CONVERGED,
                message=f"the lean-TEG equilibrium water dew point failed: {error}",
                field=None,
            )
        )
        return None


def _active_phase_moles(state: MaterialState, component: int) -> float:
    return sum(phase.amounts[component] for phase in state.phases)


def _close(expected: float, actual: float) -> bool:
    tolerance = COMPONENT_INVENTORY_RELATIVE_TOLERANCE * max(1.0, abs(expected))
    return math.isfinite(actual) and abs(expected - actual) <= tolerance


def _active_phase_sum_consistent(state: MaterialState, inventory: list[float]) -> bool:
    return all(
        _close(expected, _active_phase_moles(state, component))
        for component, expected in enumerate(inventory)
    )


def _require_inventory(state: MaterialState, inventory: list[float], step: str) -> None:
    for component, expected in enumerate(inventory):
        actual = _active_phase_moles(state, component)
        if not _close(expected, actual):
            raise InvalidInputError(
                "inventory",
                f"component {component} inventory changed during {step}: "
                f"expected {expected} mol, found {actual} mol",
            )


def _require_combined_inventory(
    first: MaterialState, second: MaterialState, inventory: list[float]
) -> None:
    for component, expected in enumerate(inventory):
        actual = _active_phase_moles(first, component) + _active_phase_moles(second, component)
        if not _close(expected, actual):
            raise InvalidInputError(
                "inventory",
                f"combined outlet component {component} inventory changed: "
                f"expected {expected} mol, found {actual} mol",
            )


def _combine_material_states(first: MaterialState, second: MaterialState) -> MaterialState:
    if first.components != second.components:
        raise InvalidInputError(
            "phases", "hydrocarbon liquid states carry different component slates"
        )
    phase = PhaseInventory(
        amounts=[
            a + b for a, b in zip(first.phases[0].amounts, second.phases[0].amounts, strict=True)
        ],
        composition=list(first.phases[0].composition),
        beta=1.0,
        kind=first.phases[0].kind,
        status=first.phases[0].status,
        compressibility=None,
    )
    total = sum(phase.amounts)
    phase.composition = (
        [value / total for value in phase.amounts] if total > 0.0 else [0.0] * len(first.components)
    )
    return MaterialState(
        package=first.package,
        components=list(first.components),
        phases=[phase],
        temperature=first.temperature,
        pressure=first.pressure,
    )


def _combine_for_reflash(target: MaterialState, addition: MaterialState) -> MaterialState:
    amounts = [
        a + b for a, b in zip(target.phases[0].amounts, addition.phases[0].amounts, strict=True)
    ]
    total = sum(amounts)
    if not total > 0.0 or not math.isfinite(total):
        raise InvalidInputError("inventory", "a recombination carries no positive finite moles")
    z = [value / total for value in amounts]
    return flash_tp_multiphase(
        target.package,
        target.components,
        target.temperature,
        target.pressure,
        total,
        z,
    )


def _summarize_outlet(state: MaterialState) -> dict[str, Any]:
    n = state.total_moles()
    if not n > 0.0 or not math.isfinite(n):
        raise InvalidInputError("outlet", "an outlet carries no positive finite moles")
    z = [_active_phase_moles(state, component) / n for component in range(len(state.components))]
    h = state.total_enthalpy() / n
    return {
        "n": n,
        "z": z,
        "p": state.pressure,
        "t": state.temperature,
        "h": h,
        "phase_count": float(len(state.phases)),
    }
