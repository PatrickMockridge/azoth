"""``process.simple_amine_absorber`` - NeqSim's ``SimpleAmineAbsorber``.

Spec: ``specs/models/process/simple_amine_absorber.toml``. The Python twin of
``crates/azoth-process/src/models/simple_amine_absorber.rs``: the acid-gas removal run
and the loading, circulation, packing, demister, temperature-margin, foaming-capacity
and design-check screening methods.
"""

from __future__ import annotations

import math
from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SimpleAmineAbsorberResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning, WarningCode
from azoth.process.reference._amine_treating import (
    clamp,
    collect_stream,
    component_flows,
    find_component,
    flash_outlet,
    normalise,
    require_finite,
)

MODEL_ID = "process.simple_amine_absorber"

MAX_DEMISTER_K_FACTOR = 0.08
DEFAULT_CONCENTRATION_WT_PCT = 50.0
DEFAULT_CO2_EFFICIENCY = 0.90
DEFAULT_H2S_EFFICIENCY = 0.99
DEFAULT_FOAMING_MARGIN = 0.20
DEFAULT_MAX_PACKING_HEIGHT_M = 5.5
DEFAULT_LEAN_LOADING = 0.01
DEFAULT_APPROACH = 0.70
DEFAULT_TEMPERATURE_MARGIN_K = 6.0
DEFAULT_AMINE_TYPE = "MDEA"


def _acid_gas_moles(components: list[str], n: float, z: list[float]) -> float:
    total = 0.0
    for name in ("CO2", "H2S"):
        index = find_component(components, name)
        if index is not None:
            total += n * z[index]
    return total


def _lean_gas_and_density(
    components: list[str], z: list[float], temperature: float, pressure: float
) -> tuple[bool, float | None]:
    from azoth.core.result import Phase
    from azoth.eos import components as databank
    from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
    from azoth.eos.reference.pr_molar_volume import MOLAR_GAS_CONSTANT
    from azoth.eos.reference.pt_flash import pt_flash

    mixture, _ = databank.mixture_of(list(components), eos="pr")
    flash = pt_flash(
        mixture,
        from_si(temperature, "K"),
        from_si(pressure, "Pa"),
        list(z),
    )
    if flash.phase is not Phase.ALL_LIQUID:
        return True, None
    reduced = reduced_parameters(mixture, temperature, pressure)
    kij = mixture.effective_kij(reduced.t_kelvin)
    root = phase_state(reduced, kij, list(z), liquid=True).z
    volume = root * MOLAR_GAS_CONSTANT * temperature / pressure - mixture.volume_shift(z)
    if not volume > 0.0 or not math.isfinite(volume):
        raise InvalidInputError("density", f"the corrected lean molar volume is {volume}")
    molar_mass = 0.0
    for name, fraction in zip(components, z, strict=True):
        mass = databank.entry(name).molar_mass
        if mass is None:
            raise InvalidInputError("molar_mass", f"{name} carries no molar mass")
        molar_mass += fraction * float(mass.to("kg/mol").magnitude)
    return False, molar_mass / volume


def _spec() -> dict[str, Any]:
    from azoth._models_gen import model

    return model(MODEL_ID)


def _optional_si(spec: dict[str, Any], name: str, value: Q | None) -> float | None:
    return None if value is None else input_to_si(spec, name, value)


def _optional_float(name: str, value: float | None) -> float | None:
    if value is None:
        return None
    number = float(value)
    require_finite(name, number)
    return number


def _require_group(values: dict[str, float | None], parameter: str) -> list[float] | None:
    if all(value is None for value in values.values()):
        return None
    for name, value in values.items():
        if value is None:
            raise InvalidInputError(
                name,
                f"{parameter} takes {', '.join(values)} together",
            )
    return [float(value) for value in values.values() if value is not None]


def simple_amine_absorber(
    sour_gas_components: list[str] | None = None,
    sour_gas_n: Q | None = None,
    sour_gas_z: list[float] | None = None,
    sour_gas_p: Q | None = None,
    sour_gas_t: Q | None = None,
    lean_amine_components: list[str] | None = None,
    lean_amine_n: Q | None = None,
    lean_amine_z: list[float] | None = None,
    lean_amine_p: Q | None = None,
    lean_amine_t: Q | None = None,
    amine_concentration_wt_pct: float | None = None,
    co2_removal_efficiency: float | None = None,
    h2s_removal_efficiency: float | None = None,
    foaming_design_margin: float | None = None,
    max_packing_height_per_section: Q | None = None,
    lean_amine_loading: float | None = None,
    approach_to_equilibrium: float | None = None,
    amine_temperature_margin: Q | None = None,
    equilibrium_loading: float | None = None,
    acid_gas_mol_flow: Q | None = None,
    amine_solution_density: Q | None = None,
    amine_molar_mass: Q | None = None,
    htu: Q | None = None,
    ntu: float | None = None,
    gas_velocity: Q | None = None,
    gas_density: Q | None = None,
    liquid_density: Q | None = None,
    gas_feed_temperature: Q | None = None,
    amine_inlet_temperature: Q | None = None,
    design_gas_flow: Q | None = None,
    amine_type: str | None = None,
) -> SimpleAmineAbsorberResult:
    """Run the simple amine absorber and its design screen.

    Raises:
        InvalidInputError: for a partial stream or screening group, mismatched component
            and composition lengths, a non-finite input, or a refused maximum packing
            height.
        OutOfRangeError: from the declared input ranges.
    """
    spec = _spec()
    checks = checks_for(spec)
    warnings: list[Warning] = []

    sour_n = _optional_si(spec, "sour_gas_n", sour_gas_n)
    sour_p = _optional_si(spec, "sour_gas_p", sour_gas_p)
    sour_t = _optional_si(spec, "sour_gas_t", sour_gas_t)
    lean_n = _optional_si(spec, "lean_amine_n", lean_amine_n)
    lean_p = _optional_si(spec, "lean_amine_p", lean_amine_p)
    lean_t = _optional_si(spec, "lean_amine_t", lean_amine_t)
    concentration_in = _optional_float("amine_concentration_wt_pct", amine_concentration_wt_pct)
    co2_eff_in = _optional_float("co2_removal_efficiency", co2_removal_efficiency)
    h2s_eff_in = _optional_float("h2s_removal_efficiency", h2s_removal_efficiency)
    foaming_in = _optional_float("foaming_design_margin", foaming_design_margin)
    max_packing_in = _optional_si(
        spec, "max_packing_height_per_section", max_packing_height_per_section
    )
    lean_loading_in = _optional_float("lean_amine_loading", lean_amine_loading)
    approach_in = _optional_float("approach_to_equilibrium", approach_to_equilibrium)
    margin_in = _optional_si(spec, "amine_temperature_margin", amine_temperature_margin)
    equilibrium_in = _optional_float("equilibrium_loading", equilibrium_loading)
    acid_flow_in = _optional_si(spec, "acid_gas_mol_flow", acid_gas_mol_flow)
    solution_density_in = _optional_si(spec, "amine_solution_density", amine_solution_density)
    molar_mass_in = _optional_si(spec, "amine_molar_mass", amine_molar_mass)
    htu_in = _optional_si(spec, "htu", htu)
    ntu_in = _optional_float("ntu", ntu)
    velocity_in = _optional_si(spec, "gas_velocity", gas_velocity)
    gas_density_in = _optional_si(spec, "gas_density", gas_density)
    liquid_density_in = _optional_si(spec, "liquid_density", liquid_density)
    gas_feed_in = _optional_si(spec, "gas_feed_temperature", gas_feed_temperature)
    amine_inlet_in = _optional_si(spec, "amine_inlet_temperature", amine_inlet_temperature)
    design_flow_in = _optional_si(spec, "design_gas_flow", design_gas_flow)

    apply_checks(
        checks.on_input,
        {
            "sour_gas_n": sour_n,
            "sour_gas_p": sour_p,
            "sour_gas_t": sour_t,
            "lean_amine_n": lean_n,
            "lean_amine_p": lean_p,
            "lean_amine_t": lean_t,
            "max_packing_height_per_section": max_packing_in,
            "gas_density": gas_density_in,
            "liquid_density": liquid_density_in,
        }.get,
        warnings,
    )

    for name, value in [
        ("sour_gas_n", sour_n),
        ("sour_gas_p", sour_p),
        ("sour_gas_t", sour_t),
        ("lean_amine_n", lean_n),
        ("lean_amine_p", lean_p),
        ("lean_amine_t", lean_t),
        ("amine_concentration_wt_pct", concentration_in),
        ("co2_removal_efficiency", co2_eff_in),
        ("h2s_removal_efficiency", h2s_eff_in),
        ("foaming_design_margin", foaming_in),
        ("max_packing_height_per_section", max_packing_in),
        ("lean_amine_loading", lean_loading_in),
        ("approach_to_equilibrium", approach_in),
        ("amine_temperature_margin", margin_in),
        ("equilibrium_loading", equilibrium_in),
        ("acid_gas_mol_flow", acid_flow_in),
        ("amine_solution_density", solution_density_in),
        ("amine_molar_mass", molar_mass_in),
        ("htu", htu_in),
        ("ntu", ntu_in),
        ("gas_velocity", velocity_in),
        ("gas_density", gas_density_in),
        ("liquid_density", liquid_density_in),
        ("gas_feed_temperature", gas_feed_in),
        ("amine_inlet_temperature", amine_inlet_in),
        ("design_gas_flow", design_flow_in),
    ]:
        if value is not None:
            require_finite(name, value)

    sour_gas = collect_stream(
        sour_gas_components,
        sour_n,
        sour_gas_z,
        sour_p,
        sour_t,
        "sour_gas",
    )
    lean_amine = collect_stream(
        lean_amine_components,
        lean_n,
        lean_amine_z,
        lean_p,
        lean_t,
        "lean_amine",
    )

    concentration = clamp(
        DEFAULT_CONCENTRATION_WT_PCT if concentration_in is None else concentration_in, 10.0, 60.0
    )
    co2_eff = clamp(DEFAULT_CO2_EFFICIENCY if co2_eff_in is None else co2_eff_in, 0.0, 1.0)
    h2s_eff = clamp(DEFAULT_H2S_EFFICIENCY if h2s_eff_in is None else h2s_eff_in, 0.0, 1.0)
    foaming = clamp(DEFAULT_FOAMING_MARGIN if foaming_in is None else foaming_in, 0.0, 0.5)
    lean_loading = max(0.0, DEFAULT_LEAN_LOADING if lean_loading_in is None else lean_loading_in)
    approach = clamp(DEFAULT_APPROACH if approach_in is None else approach_in, 0.1, 1.0)
    max_packing = DEFAULT_MAX_PACKING_HEIGHT_M if max_packing_in is None else max_packing_in
    if max_packing <= 0.0:
        raise InvalidInputError(
            "max_packing_height_per_section",
            "calcPackingHeight divides by the maximum packing height per section",
        )
    temperature_margin = DEFAULT_TEMPERATURE_MARGIN_K if margin_in is None else margin_in
    amine_type_name = DEFAULT_AMINE_TYPE if amine_type is None else amine_type

    rich_loading = (
        0.0 if equilibrium_in is None else lean_loading + (equilibrium_in - lean_loading) * approach
    )

    circulation = _require_group(
        {
            "acid_gas_mol_flow": acid_flow_in,
            "amine_solution_density": solution_density_in,
            "amine_molar_mass": molar_mass_in,
        },
        "calcRequiredCirculationRate",
    )
    circulation_rate_m3h = 0.0
    if circulation is not None:
        acid_flow, density, molar_mass = circulation
        net = rich_loading - lean_loading
        if not (net <= 0.0 or density <= 0.0 or molar_mass <= 0.0):
            amine_mol_per_m3 = density * (concentration / 100.0) / molar_mass
            circulation_rate_m3h = (acid_flow * 3600.0) / (amine_mol_per_m3 * net)

    packing = _require_group(
        {"htu": htu_in, "ntu": ntu_in},
        "calcPackingHeight",
    )
    packing_height = 0.0
    packing_sections = 1
    if packing is not None:
        htu_value, ntu_value = packing
        packing_height = htu_value * ntu_value
        require_finite("required_packing_height", packing_height)
        ratio = packing_height / max_packing
        if math.isnan(ratio):
            packing_sections = 1
        else:
            ceiled = (
                math.ceil(ratio) if math.isfinite(ratio) else (2**31 - 1 if ratio > 0 else -(2**31))
            )
            java = max(-(2**31), min(2**31 - 1, ceiled))
            packing_sections = max(1, java)

    demister = _require_group(
        {
            "gas_velocity": velocity_in,
            "gas_density": gas_density_in,
            "liquid_density": liquid_density_in,
        },
        "calcDemisterKFactor",
    )
    calculated_k = 0.0
    if demister is not None:
        velocity, gas_density_value, liquid_density_value = demister
        if liquid_density_value <= gas_density_value:
            calculated_k = 0.0
        else:
            calculated_k = velocity * math.sqrt(
                gas_density_value / (liquid_density_value - gas_density_value)
            )

    temperature_pair = _require_group(
        {
            "gas_feed_temperature": gas_feed_in,
            "amine_inlet_temperature": amine_inlet_in,
        },
        "checkAmineTemperatureMargin",
    )
    temperature_adequate = False
    if temperature_pair is not None:
        gas_feed, amine_inlet = temperature_pair
        temperature_adequate = (amine_inlet - gas_feed) >= temperature_margin

    effective_capacity = None if design_flow_in is None else design_flow_in * (1.0 + foaming)

    check_packing_height = (
        packing_height / packing_sections <= max_packing if packing_height > 0.0 else None
    )
    demister_within = calculated_k <= MAX_DEMISTER_K_FACTOR

    sweet_gas = None
    rich_amine = None
    if sour_gas is not None:
        flows = component_flows(sour_gas)
        co2_index = find_component(sour_gas.components, "co2")
        if co2_index is not None:
            flows[co2_index] *= 1.0 - co2_eff
        h2s_index = find_component(sour_gas.components, "h2s")
        if h2s_index is not None:
            flows[h2s_index] *= 1.0 - h2s_eff
        normalised = normalise(flows)
        if normalised is not None:
            n, z = normalised
            sweet_gas = flash_outlet(sour_gas.components, z, n, sour_gas.p, sour_gas.t)
        if lean_amine is not None:
            rich_flows = component_flows(lean_amine)
            if co2_index is not None:
                removed = sour_gas.n * sour_gas.z[co2_index] * co2_eff
                rich_index = find_component(lean_amine.components, "co2")
                if rich_index is not None:
                    rich_flows[rich_index] += removed
                elif removed > 0.0:
                    warnings.append(
                        Warning(
                            code=WarningCode.OUT_OF_VALID_RANGE,
                            message=(
                                "Lean amine stream has no CO2 component; removed CO2 is left "
                                "out of the rich amine stream"
                            ),
                            field=None,
                        )
                    )
            if h2s_index is not None:
                removed = sour_gas.n * sour_gas.z[h2s_index] * h2s_eff
                rich_index = find_component(lean_amine.components, "h2s")
                if rich_index is not None:
                    rich_flows[rich_index] += removed
                elif removed > 0.0:
                    warnings.append(
                        Warning(
                            code=WarningCode.OUT_OF_VALID_RANGE,
                            message=(
                                "Lean amine stream has no H2S component; removed H2S is left "
                                "out of the rich amine stream"
                            ),
                            field=None,
                        )
                    )
            normalised = normalise(rich_flows)
            if normalised is not None:
                n, z = normalised
                rich_amine = flash_outlet(lean_amine.components, z, n, lean_amine.p, lean_amine.t)
    elif lean_amine is not None:
        rich_amine = flash_outlet(
            lean_amine.components, lean_amine.z, lean_amine.n, lean_amine.p, lean_amine.t
        )

    auto_circulation = 0.0
    if sour_gas is not None and lean_amine is not None and rich_amine is not None:
        amine_index = find_component(lean_amine.components, amine_type_name)
        if amine_index is not None:
            amine_moles = rich_amine.n * rich_amine.z[amine_index]
            if math.isfinite(amine_moles) and amine_moles > 0.0:
                acid = _acid_gas_moles(lean_amine.components, rich_amine.n, rich_amine.z)
                auto_loading = acid / amine_moles
                if equilibrium_in is None:
                    rich_loading = auto_loading
                pickup = acid - _acid_gas_moles(lean_amine.components, lean_amine.n, lean_amine.z)
                if pickup > 0.0:
                    has_gas, lean_density = _lean_gas_and_density(
                        lean_amine.components,
                        lean_amine.z,
                        lean_amine.t,
                        lean_amine.p,
                    )
                    if not has_gas and lean_density is not None and lean_density > 0.0:
                        from azoth.eos import components as databank

                        amine = databank.entry(amine_type_name).molar_mass
                        if amine is None:
                            raise InvalidInputError(
                                "molar_mass",
                                f"{amine_type_name} carries no molar mass",
                            )
                        molar_mass = float(amine.to("kg/mol").magnitude)
                        net = auto_loading - lean_loading
                        if net > 0.0 and molar_mass > 0.0:
                            amine_mol_per_m3 = lean_density * (concentration / 100.0) / molar_mass
                            auto_circulation = (pickup * 3600.0) / (amine_mol_per_m3 * net)
    if circulation is not None:
        acid_flow, density, molar_mass = circulation
        net = rich_loading - lean_loading
        circulation_rate_m3h = (
            0.0
            if net <= 0.0 or density <= 0.0 or molar_mass <= 0.0
            else (acid_flow * 3600.0) / (density * (concentration / 100.0) / molar_mass * net)
        )
    else:
        circulation_rate_m3h = auto_circulation

    return SimpleAmineAbsorberResult(
        sweet_gas_n=None if sweet_gas is None else from_si(sweet_gas.n, "mol/s"),
        sweet_gas_z=None if sweet_gas is None else tuple(sweet_gas.z),
        sweet_gas_p=None if sweet_gas is None else from_si(sweet_gas.p, "Pa"),
        sweet_gas_t=None if sweet_gas is None else from_si(sweet_gas.t, "K"),
        sweet_gas_h=None if sweet_gas is None else from_si(sweet_gas.h, "J/mol"),
        rich_amine_n=None if rich_amine is None else from_si(rich_amine.n, "mol/s"),
        rich_amine_z=None if rich_amine is None else tuple(rich_amine.z),
        rich_amine_p=None if rich_amine is None else from_si(rich_amine.p, "Pa"),
        rich_amine_t=None if rich_amine is None else from_si(rich_amine.t, "K"),
        rich_amine_h=None if rich_amine is None else from_si(rich_amine.h, "J/mol"),
        rich_amine_loading=rich_loading,
        required_circulation_rate=from_si(circulation_rate_m3h / 3600.0, "m**3/h"),
        required_packing_height=from_si(packing_height, "m"),
        number_of_packing_sections=packing_sections,
        calculated_demister_k_factor=from_si(calculated_k, "m/s"),
        demister_within_limit=demister_within,
        amine_temperature_adequate=temperature_adequate,
        effective_gas_capacity=(
            None if effective_capacity is None else from_si(effective_capacity, "m**3/s")
        ),
        check_foaming_margin=foaming >= 0.10,
        check_packing_height=check_packing_height,
        check_approach_to_equilibrium=approach <= 0.80,
        check_demister_kfactor=(demister_within if calculated_k > 0.0 else None),
        check_amine_temperature=temperature_adequate,
        warnings=tuple(warnings),
    )
