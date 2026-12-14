"""``process.simple_amine_regenerator`` - NeqSim's ``SimpleAmineRegenerator``.

Spec: ``specs/models/process/simple_amine_regenerator.toml``. The Python twin of
``crates/azoth-process/src/models/simple_amine_regenerator.rs``: the CO2/H2S stripping
run, outlet records, loadings and the reboiler-duty split.
"""

from __future__ import annotations

from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SimpleAmineRegeneratorResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._amine_absorption import co2_heat
from azoth.process.reference._amine_treating import (
    clamp,
    collect_stream,
    component_flows,
    find_component,
    flash_outlet,
    is_amine_component,
    mass_flow,
    normalise,
    require_finite,
)

MODEL_ID = "process.simple_amine_regenerator"

DEFAULT_CONCENTRATION_WT_PCT = 50.0
DEFAULT_LEAN_LOADING_TARGET = 0.01
DEFAULT_REGENERATION_EFFICIENCY = 0.95
DEFAULT_REBOILER_TEMPERATURE_K = 393.15
DEFAULT_CONDENSER_TEMPERATURE_K = 323.15
DEFAULT_STRIPPING_STEAM_MOL_RATIO = 1.5
CO2_MOLAR_MASS_KG_PER_MOL = 0.04401
OVERHEAD_WATER_MOL_RATIO = 0.10
AMINE_CP_J_PER_KG_K = 3800.0
WATER_LATENT_HEAT_J_PER_MOL = 40700.0


def _spec() -> dict[str, Any]:
    from azoth._models_gen import model

    return model(MODEL_ID)


def _heat_family(amine_type: str) -> str:
    upper = amine_type.strip().upper()
    if upper.startswith("MEA"):
        return "mea"
    if upper.startswith("DEA"):
        return "dea"
    if upper.startswith("AMDEA"):
        return "amdea"
    return "mdea"


def _optional_float(name: str, value: float | None) -> float | None:
    if value is None:
        return None
    number = float(value)
    require_finite(name, number)
    return number


def simple_amine_regenerator(
    rich_amine_components: list[str],
    rich_amine_n: Q,
    rich_amine_z: list[float],
    rich_amine_p: Q,
    rich_amine_t: Q,
    amine_type: str | None = None,
    amine_concentration_wt_pct: float | None = None,
    lean_loading_target: float | None = None,
    regeneration_efficiency: float | None = None,
    reboiler_temperature: Q | None = None,
    condenser_temperature: Q | None = None,
    stripping_steam_mol_ratio: float | None = None,
) -> SimpleAmineRegeneratorResult:
    """Strip CO2/H2S from a rich amine and split the reboiler duty.

    Raises:
        InvalidInputError: for a partial group, mismatched component and composition
            lengths, or a non-finite input.
        OutOfRangeError: from the declared input ranges.
    """
    spec = _spec()
    checks = checks_for(spec)
    warnings: list[Warning] = []

    n = input_to_si(spec, "rich_amine_n", rich_amine_n)
    p = input_to_si(spec, "rich_amine_p", rich_amine_p)
    t = input_to_si(spec, "rich_amine_t", rich_amine_t)
    reboiler_in = (
        None
        if reboiler_temperature is None
        else input_to_si(spec, "reboiler_temperature", reboiler_temperature)
    )
    condenser_in = (
        None
        if condenser_temperature is None
        else input_to_si(spec, "condenser_temperature", condenser_temperature)
    )
    concentration_in = _optional_float("amine_concentration_wt_pct", amine_concentration_wt_pct)
    target_in = _optional_float("lean_loading_target", lean_loading_target)
    efficiency_in = _optional_float("regeneration_efficiency", regeneration_efficiency)
    ratio_in = _optional_float("stripping_steam_mol_ratio", stripping_steam_mol_ratio)

    apply_checks(
        checks.on_input,
        {
            "rich_amine_n": n,
            "rich_amine_p": p,
            "rich_amine_t": t,
            "reboiler_temperature": reboiler_in,
            "condenser_temperature": condenser_in,
        }.get,
        warnings,
    )

    for name, value in [
        ("rich_amine_n", n),
        ("rich_amine_p", p),
        ("rich_amine_t", t),
        ("amine_concentration_wt_pct", concentration_in),
        ("lean_loading_target", target_in),
        ("regeneration_efficiency", efficiency_in),
        ("reboiler_temperature", reboiler_in),
        ("condenser_temperature", condenser_in),
        ("stripping_steam_mol_ratio", ratio_in),
    ]:
        if value is not None:
            require_finite(name, value)

    rich = collect_stream(rich_amine_components, n, rich_amine_z, p, t, "rich_amine")
    if rich is None:
        raise InvalidInputError(
            "rich_amine_components", "a regenerator needs its rich amine stream"
        )

    amine_label = "MDEA" if amine_type is None else amine_type
    concentration = clamp(
        DEFAULT_CONCENTRATION_WT_PCT if concentration_in is None else concentration_in, 10.0, 60.0
    )
    lean_target = max(0.0, DEFAULT_LEAN_LOADING_TARGET if target_in is None else target_in)
    efficiency = clamp(
        DEFAULT_REGENERATION_EFFICIENCY if efficiency_in is None else efficiency_in, 0.0, 1.0
    )
    reboiler = DEFAULT_REBOILER_TEMPERATURE_K if reboiler_in is None else reboiler_in
    condenser = DEFAULT_CONDENSER_TEMPERATURE_K if condenser_in is None else condenser_in
    stripping_ratio = max(
        0.0,
        DEFAULT_STRIPPING_STEAM_MOL_RATIO if ratio_in is None else ratio_in,
    )

    flows = component_flows(rich)
    amine_moles = sum(
        flows[index] for index, name in enumerate(rich.components) if is_amine_component(name)
    )
    co2_index = find_component(rich.components, "co2")
    h2s_index = find_component(rich.components, "h2s")
    co2_moles = 0.0 if co2_index is None else flows[co2_index]
    h2s_moles = 0.0 if h2s_index is None else flows[h2s_index]

    if amine_moles > 0.0 and co2_moles > 0.0:
        target_moles = lean_target * amine_moles
        co2_to_strip = max(0.0, co2_moles - target_moles) * efficiency
    else:
        co2_to_strip = 0.0
    h2s_to_strip = h2s_moles * efficiency

    rich_loading = co2_moles / amine_moles if amine_moles > 0.0 else 0.0
    lean_loading = (co2_moles - co2_to_strip) / amine_moles if amine_moles > 0.0 else 0.0

    lean_flows = list(flows)
    if co2_index is not None and co2_to_strip > 0.0:
        lean_flows[co2_index] = max(0.0, lean_flows[co2_index] - co2_to_strip)
    if h2s_index is not None and h2s_to_strip > 0.0:
        lean_flows[h2s_index] = max(0.0, lean_flows[h2s_index] - h2s_to_strip)
    lean_normalised = normalise(lean_flows)
    if lean_normalised is None:
        raise InvalidInputError(
            "rich_amine_components",
            "the lean amine outlet would have no positive total moles",
        )
    lean_n, lean_z = lean_normalised
    lean_stream = flash_outlet(rich.components, lean_z, lean_n, rich.p, reboiler)
    if lean_stream is None:
        raise InvalidInputError(
            "rich_amine_components",
            "the lean amine outlet would have no positive total moles",
        )

    acid_flows = [0.0] * len(rich.components)
    if co2_index is not None and co2_to_strip > 0.0:
        acid_flows[co2_index] = co2_to_strip
    if h2s_index is not None and h2s_to_strip > 0.0:
        acid_flows[h2s_index] = h2s_to_strip
    water_index = find_component(rich.components, "water")
    if water_index is not None and co2_to_strip > 0.0:
        acid_flows[water_index] = co2_to_strip * OVERHEAD_WATER_MOL_RATIO
    acid_normalised = normalise(acid_flows)
    acid_stream = None
    if acid_normalised is not None:
        acid_n, acid_z = acid_normalised
        acid_stream = flash_outlet(rich.components, acid_z, acid_n, rich.p, condenser)

    if co2_to_strip > 0.0:
        co2_strip_mol_per_s = co2_to_strip
        heat_kj_per_mol = co2_heat(
            _heat_family(amine_label),
            concentration / 100.0,
            max(lean_target, rich_loading),
            reboiler,
        )
        desorption_w = abs(heat_kj_per_mol) * 1000.0 * co2_strip_mol_per_s
        mass_flow_kg_per_s = mass_flow(rich.components, rich.z, rich.n)
        delta_t = reboiler - rich.t
        sensible_w = (
            mass_flow_kg_per_s * AMINE_CP_J_PER_KG_K * delta_t
            if delta_t > 0.0 and mass_flow_kg_per_s > 0.0
            else 0.0
        )
        stripping_w = stripping_ratio * WATER_LATENT_HEAT_J_PER_MOL * co2_strip_mol_per_s
        total_w = desorption_w + sensible_w + stripping_w
        co2_mass_rate = co2_strip_mol_per_s * CO2_MOLAR_MASS_KG_PER_MOL
        specific = total_w / co2_mass_rate if co2_mass_rate > 0.0 else 0.0
    else:
        desorption_w = 0.0
        sensible_w = 0.0
        stripping_w = 0.0
        total_w = 0.0
        specific = 0.0

    return SimpleAmineRegeneratorResult(
        rich_loading=rich_loading,
        lean_loading=lean_loading,
        lean_amine_n=from_si(lean_stream.n, "mol/s"),
        lean_amine_z=tuple(lean_stream.z),
        lean_amine_p=from_si(lean_stream.p, "Pa"),
        lean_amine_t=from_si(lean_stream.t, "K"),
        lean_amine_h=from_si(lean_stream.h, "J/mol"),
        acid_gas_n=None if acid_stream is None else from_si(acid_stream.n, "mol/s"),
        acid_gas_z=None if acid_stream is None else tuple(acid_stream.z),
        acid_gas_p=None if acid_stream is None else from_si(acid_stream.p, "Pa"),
        acid_gas_t=None if acid_stream is None else from_si(acid_stream.t, "K"),
        acid_gas_h=None if acid_stream is None else from_si(acid_stream.h, "J/mol"),
        desorption_duty=from_si(desorption_w, "W"),
        sensible_duty=from_si(sensible_w, "W"),
        stripping_duty=from_si(stripping_w, "W"),
        reboiler_duty=from_si(total_w, "W"),
        specific_reboiler_duty=from_si(specific, "J/kg"),
        warnings=tuple(warnings),
    )
