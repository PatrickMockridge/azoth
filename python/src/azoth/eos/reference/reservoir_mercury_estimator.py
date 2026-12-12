"""``eos.reservoir_mercury_estimator`` - the reservoir mercury limits.

Spec: ``specs/models/eos/reservoir_mercury_estimator.toml``. NeqSim's
``ReservoirMercuryEstimator`` treats mercury as a dilute solute: a 1e-10 trace flash gives
the mercury fugacity coefficient in each phase, a sulfide and a liquid-mercury reaction give
the limiting mercury fugacities, and their product with the summed ``beta/(phi P)`` is the
whole-fluid content at each limit.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result_gen import ReservoirMercuryEstimatorResult
from azoth.core.units import Q, from_si, input_to_si, ureg
from azoth.core.warnings import Warning, WarningCode
from azoth.eos.reference import _mineral_thermo as table
from azoth.eos.reference._mineral_gas_solve import (
    H2S_SEED,
    TRACE_MOLE_FRACTION,
    ReservoirFluid,
    buffered_h2s,
    coefficient,
    fluid_mixture,
    gas_species,
    mercury_concentration,
    reaction_warnings,
)
from azoth.eos.reference.tp_multiflash import tp_multiflash

MODEL_ID = "eos.reservoir_mercury_estimator"

KINETIC_LIMIT_TEMPERATURE = 333.15
DILUTE_LIMIT = 1.0e-3
NCS_CALIBRATED_FE_CARBONATE_ACTIVITY = 0.38


@dataclass(slots=True)
class Settings:
    """The estimator's settings, resolved from the optional inputs."""

    sulfide_phase: str
    basis: str
    mercury_sulfide_activity: float
    fe_carbonate_activity: float
    water_activity: float


@dataclass(slots=True)
class Estimate:
    """One mercury estimate."""

    sulfide_limit: float
    liquid_limit: float
    measured: float | None
    sulfide_fugacity_bar: float
    liquid_fugacity_bar: float
    mercury_fugacity_coefficient: float
    log10_uncertainty: float
    h2s_fugacity_bar: float
    h2s_ppm: float
    warnings: list[Warning]


def settings(
    sulfide_phase: str | None,
    hydrogen_sulfide_basis: str | None,
    mercury_sulfide_activity: float | None,
    fe_carbonate_activity: float | None,
    water_activity: float | None,
) -> Settings:
    """Resolves the optional enums and activities to the class's defaults."""
    phase = "cinnabar" if sulfide_phase is None else str(sulfide_phase)
    if phase not in ("cinnabar", "metacinnabar"):
        raise InvalidInputError(
            "sulfide_phase",
            f"{phase!r} is not a mercury sulfide polymorph; use 'cinnabar' or 'metacinnabar'",
        )
    basis = (
        "pyrite_siderite_buffer" if hydrogen_sulfide_basis is None else str(hydrogen_sulfide_basis)
    )
    if basis not in ("pyrite_siderite_buffer", "fluid"):
        raise InvalidInputError(
            "hydrogen_sulfide_basis",
            f"{basis!r} is not an H2S basis; use 'pyrite_siderite_buffer' or 'fluid'",
        )
    return Settings(
        sulfide_phase=phase,
        basis=basis,
        mercury_sulfide_activity=1.0
        if mercury_sulfide_activity is None
        else float(mercury_sulfide_activity),
        fe_carbonate_activity=NCS_CALIBRATED_FE_CARBONATE_ACTIVITY
        if fe_carbonate_activity is None
        else float(fe_carbonate_activity),
        water_activity=1.0 if water_activity is None else float(water_activity),
    )


def _sulfide_reaction(settings: Settings) -> table.Reaction:
    key = {
        ("metacinnabar", "pyrite_siderite_buffer"): "metacinnabar-pyrite-siderite",
        ("metacinnabar", "fluid"): "metacinnabar-methane",
        ("cinnabar", "pyrite_siderite_buffer"): "cinnabar-pyrite-siderite",
        ("cinnabar", "fluid"): "cinnabar-methane",
    }[(settings.sulfide_phase, settings.basis)]
    reaction_row = table.reaction(table.HG_REACTIONS, key)
    if reaction_row is None:
        raise InvalidInputError("components", "the mercury reaction is missing")
    return reaction_row


def _concentration(value: float, unit: str) -> float:
    result = mercury_concentration(value, unit)
    if result is None:
        raise InvalidInputError("components", f"{unit} is not a concentration unit")
    return result


def _seed_component(names: list[str], composition: list[float], name: str, amount: float) -> None:
    """Seeds an absent or zero component at a trace amount, renormalising the rest."""
    if name in names:
        index = names.index(name)
        if composition[index] == 0.0:
            scale = 1.0 / (1.0 + amount)
            for position in range(len(composition)):
                composition[position] *= scale
            composition[index] = amount * scale
    else:
        scale = 1.0 / (1.0 + amount)
        for position in range(len(composition)):
            composition[position] *= scale
        names.append(name)
        composition.append(amount * scale)


def _positive_components(
    components: Sequence[str], z: Sequence[float]
) -> tuple[list[str], list[float]]:
    """The caller's components with zero fractions dropped.

    A zero-fraction component contributes nothing, and a UMR-PRU-MC mixture is undefined
    with one.
    """
    if len(z) != len(components):
        raise InvalidInputError(
            "z", f"a feed for {len(components)} components has {len(z)} entries"
        )
    names: list[str] = []
    composition: list[float] = []
    for name, value in zip(components, z, strict=True):
        if float(value) > 0.0:
            names.append(str(name))
            composition.append(float(value))
    return names, composition


def measurement_components(
    components: Sequence[str], z: Sequence[float]
) -> tuple[list[str], list[float]]:
    """The trace flash's composition: the caller's positive components plus mercury."""
    names, composition = _positive_components(components, z)
    _seed_component(names, composition, "mercury", TRACE_MOLE_FRACTION)
    return names, composition


def buffer_components(
    components: Sequence[str], z: Sequence[float]
) -> tuple[list[str], list[float]]:
    """The nested H2S buffer solve's composition: the measurement one plus H2S."""
    names, composition = _positive_components(components, z)
    _seed_component(names, composition, "mercury", TRACE_MOLE_FRACTION)
    _seed_component(names, composition, "H2S", H2S_SEED)
    return names, composition


def caller_measured(components: Sequence[str], z: Sequence[float]) -> float | None:
    """The caller's mercury content, before the work composition seeds a trace."""
    names = [str(name) for name in components]
    if len(z) != len(names):
        raise InvalidInputError("z", f"a feed for {len(names)} components has {len(z)} entries")
    if "mercury" not in names:
        return None
    index = names.index("mercury")
    value = float(z[index])
    if value <= 0.0:
        return None
    return value / sum(float(entry) for entry in z)


def estimate(
    input_fluid: ReservoirFluid,
    buffer_fluid: ReservoirFluid,
    settings_row: Settings,
    measured: float | None,
) -> Estimate:
    """The class's estimate, with the fluid built from the caller's composition."""
    for name in ("methane", "CO2"):
        if not input_fluid.has(name):
            raise InvalidInputError("components", "Fluid must contain methane and CO2")
    mercury = input_fluid.index("mercury")
    if settings_row.basis == "fluid" and (
        not input_fluid.has("H2S") or not (input_fluid.z[input_fluid.index("H2S")] > 0.0)
    ):
        raise InvalidInputError(
            "components",
            "Fluid must contain H2S when the H2S basis is the fluid; use the "
            "pyrite-siderite buffer otherwise",
        )
    # The trace replacement keeps the other components' amounts and sets mercury to
    # `TRACE * (N - n_Hg)` on the unit basis; the work composition stays normalised so
    # every fraction is positive, which UMR-PRU-MC requires.
    measured_z = 0.0 if measured is None else measured
    other_total = 1.0 - measured_z
    trace_moles = TRACE_MOLE_FRACTION * other_total
    total = other_total + trace_moles
    other_sum = sum(value for index, value in enumerate(input_fluid.z) if index != mercury)
    trace_z = [
        0.0 if index == mercury else value / other_sum * other_total / total
        for index, value in enumerate(input_fluid.z)
    ]
    trace_z[mercury] = trace_moles / total
    work = input_fluid.with_z(trace_z)

    flash = tp_multiflash(
        work.mixture,
        ureg.Quantity(work.temperature, "K"),
        ureg.Quantity(work.pressure, "Pa"),
        work.z,
    )
    reference = work.reference_phase(flash)

    fugacities: dict[str, float] = {}
    for gas in ("methane", "CO2", "H2S"):
        if gas == "H2S" and settings_row.basis != "fluid":
            continue
        index = work.index(gas)
        fugacities[gas] = work.fugacity_bar(flash, reference, index)

    mercury_phi = math.exp(flash.ln_phi[reference][mercury])
    if not math.isfinite(mercury_phi) or mercury_phi <= 0.0:
        raise InvalidInputError(
            "components",
            f"the trace flash gives mercury a fugacity coefficient of {mercury_phi}; "
            f"a positive finite one is needed",
        )
    pressure_bar = work.pressure_bar
    content_per_fugacity = 0.0
    for phase in range(flash.phase_count):
        row = flash.ln_phi[phase]
        if len(row) <= mercury:
            raise InvalidInputError(
                "components", "a flashed phase has no mercury fugacity coefficient"
            )
        phi = math.exp(row[mercury])
        if not math.isfinite(phi) or phi <= 0.0:
            raise InvalidInputError(
                "components",
                f"the trace flash gives phase {phase} a mercury fugacity coefficient "
                f"of {phi}; a positive finite one is needed",
            )
        content_per_fugacity += flash.phase_fractions[phase] / (phi * pressure_bar)

    sulfide = _sulfide_reaction(settings_row)
    activities: list[tuple[str, float]] = []
    if settings_row.basis == "pyrite_siderite_buffer":
        activities.append(("siderite", settings_row.fe_carbonate_activity))
    activities.append(("water", settings_row.water_activity))
    activities.append((settings_row.sulfide_phase, settings_row.mercury_sulfide_activity))
    others: list[tuple[str, float]] = []
    for gas in gas_species(sulfide):
        if gas == "mercury":
            continue
        if gas not in fugacities:
            raise InvalidInputError(
                "components",
                f"the sulfide limit needs the {gas} fugacity of the fluid",
            )
        others.append((gas, fugacities[gas]))
    sulfide_ln_fugacity = table.ln_equilibrium_gas_fugacity(
        sulfide,
        "mercury",
        tuple(others),
        tuple(activities),
        work.temperature,
        pressure_bar,
    )
    if sulfide_ln_fugacity is None:
        raise InvalidInputError(
            "components", "the sulfide limit has no mercury answer at this state"
        )
    sulfide_fugacity_bar = math.exp(sulfide_ln_fugacity)

    liquid = table.reaction(table.HG_REACTIONS, "liquid-mercury")
    if liquid is None:
        raise InvalidInputError("components", "the liquid reaction is missing")
    liquid_ln_fugacity = table.ln_equilibrium_gas_fugacity(
        liquid, "mercury", (), (), work.temperature, pressure_bar
    )
    if liquid_ln_fugacity is None:
        raise InvalidInputError("components", "the liquid-mercury limit has no answer")
    liquid_fugacity_bar = math.exp(liquid_ln_fugacity)

    sulfide_limit = sulfide_fugacity_bar * content_per_fugacity
    liquid_limit = liquid_fugacity_bar * content_per_fugacity

    if settings_row.basis == "fluid":
        h2s_fugacity_bar = fugacities["H2S"]
        h2s_ppm = input_fluid.z[input_fluid.index("H2S")] * 1.0e6
        buffer_consistent = True
    else:
        buffered = buffered_h2s(
            buffer_fluid,
            settings_row.fe_carbonate_activity,
            settings_row.water_activity,
        )
        buffer_consistent = buffered.siderite_margin > 0.0 and buffered.pyrite_margin > 0.0
        h2s_fugacity_bar = buffered.solve.fugacity_bar
        h2s_ppm = buffered.solve.ppm

    temperature = work.temperature
    warnings = reaction_warnings(sulfide, temperature)
    if settings_row.basis == "pyrite_siderite_buffer" and not buffer_consistent:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                "Pyrite and Fe-carbonate are not both stable at these conditions: the "
                "buffered H2S fugacity, and with it the sulfide limit, does not apply",
            )
        )
    if sulfide_limit > liquid_limit:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                "Mercury sulfide is not stable relative to liquid mercury at these "
                "conditions: the liquid mercury limit applies",
            )
        )
    if min(sulfide_limit, liquid_limit) > DILUTE_LIMIT:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                "Mercury limit above 0.1 mol %: the dilute-solution treatment is approximate",
            )
        )
    if temperature < KINETIC_LIMIT_TEMPERATURE:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                "Below about 60 C the sulfide equilibrium is slow; a fluid that cooled "
                "after charge can hold more mercury than the sulfide limit at the "
                "present temperature",
            )
        )
    warnings.append(
        Warning(
            WarningCode.OUT_OF_VALID_RANGE,
            "The sulfide and liquid values are upper limits; the actual mercury content "
            "is at or below the lower limit and is set by supply from the source rock "
            "when the limit is high",
        )
    )

    log10_uncertainty = table.log10_k_uncertainty(sulfide, temperature) / abs(
        coefficient(sulfide, "mercury")
    )

    return Estimate(
        sulfide_limit=sulfide_limit,
        liquid_limit=liquid_limit,
        measured=measured,
        sulfide_fugacity_bar=sulfide_fugacity_bar,
        liquid_fugacity_bar=liquid_fugacity_bar,
        mercury_fugacity_coefficient=mercury_phi,
        log10_uncertainty=log10_uncertainty,
        h2s_fugacity_bar=h2s_fugacity_bar,
        h2s_ppm=h2s_ppm,
        warnings=warnings,
    )


def reservoir_mercury_estimator(
    components: Sequence[str],
    eos: str,
    T: Q,
    P: Q,
    z: Sequence[float],
    sulfide_phase: str | None = None,
    hydrogen_sulfide_basis: str | None = None,
    mercury_sulfide_activity: float | None = None,
    fe_carbonate_activity: float | None = None,
    water_activity: float | None = None,
) -> ReservoirMercuryEstimatorResult:
    """The mercury limits of a reservoir fluid.

    Args:
        components: the substances by name; the fluid must contain methane and CO2.
        eos: the fluid model the trace flash and the buffer solve use.
        T: absolute temperature.
        P: absolute pressure.
        z: overall mole fractions; a positive mercury entry is the measured content.
        sulfide_phase: ``cinnabar`` or ``metacinnabar``; ``None`` is cinnabar.
        hydrogen_sulfide_basis: ``pyrite_siderite_buffer`` or ``fluid``; ``None`` is the
            buffer.
        mercury_sulfide_activity: the HgS activity; ``None`` is 1.
        fe_carbonate_activity: the FeCO3 activity; ``None`` is 0.38.
        water_activity: the water activity; ``None`` is 1.

    Returns:
        The sulfide, liquid and controlling limits, the saturation indices of a measured
        content, the fugacities and the warnings.

    Raises:
        InvalidInputError: the fluid lacks methane or CO2, lacks H2S on the fluid basis,
            an enum is unknown, or a name is not in the databank.
        OutOfRangeError: a non-positive temperature or pressure, or an activity outside
            ``(0, 1]``.
    """
    spec = _models_gen.model(MODEL_ID)
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    settings_row = settings(
        sulfide_phase,
        hydrogen_sulfide_basis,
        None if mercury_sulfide_activity is None else float(mercury_sulfide_activity),
        None if fe_carbonate_activity is None else float(fe_carbonate_activity),
        None if water_activity is None else float(water_activity),
    )
    checks = checks_for(spec)
    warnings: list[Warning] = []
    apply_checks(
        checks.on_input,
        {
            "T": t_si,
            "P": p_si,
            "mercury_sulfide_activity": settings_row.mercury_sulfide_activity,
            "fe_carbonate_activity": settings_row.fe_carbonate_activity,
            "water_activity": settings_row.water_activity,
        }.get,
        warnings,
    )
    measured = caller_measured(components, z)
    measure_names, measure_z = measurement_components(components, z)
    buffer_names, buffer_z = buffer_components(components, z)
    measure_fluid = ReservoirFluid(
        measure_names, measure_z, fluid_mixture(eos, measure_names), t_si, p_si
    )
    buffer_fluid = ReservoirFluid(
        buffer_names, buffer_z, fluid_mixture(eos, buffer_names), t_si, p_si
    )
    estimate_row = estimate(measure_fluid, buffer_fluid, settings_row, measured)
    result_warnings = list(estimate_row.warnings) + warnings

    controlling_phase = (
        "liquid_mercury"
        if estimate_row.liquid_limit < estimate_row.sulfide_limit
        else settings_row.sulfide_phase
    )
    limit = min(estimate_row.sulfide_limit, estimate_row.liquid_limit)
    measured = estimate_row.measured
    return ReservoirMercuryEstimatorResult(
        sulfide_limit=estimate_row.sulfide_limit,
        liquid_limit=estimate_row.liquid_limit,
        limit=limit,
        controlling_phase=controlling_phase,
        has_measured=measured is not None,
        measured=measured,
        sulfide_saturation_index=(
            None if measured is None else math.log10(measured / estimate_row.sulfide_limit)
        ),
        liquid_saturation_index=(
            None if measured is None else math.log10(measured / estimate_row.liquid_limit)
        ),
        apparent_hgs_activity=(
            None
            if measured is None
            else settings_row.mercury_sulfide_activity * measured / estimate_row.sulfide_limit
        ),
        sulfide_mercury_fugacity=from_si(estimate_row.sulfide_fugacity_bar * 1.0e5, "Pa"),
        liquid_mercury_fugacity=from_si(estimate_row.liquid_fugacity_bar * 1.0e5, "Pa"),
        mercury_fugacity_coefficient=estimate_row.mercury_fugacity_coefficient,
        sulfide_limit_log10_uncertainty=estimate_row.log10_uncertainty,
        h2s_fugacity=from_si(estimate_row.h2s_fugacity_bar * 1.0e5, "Pa"),
        h2s_ppm=estimate_row.h2s_ppm,
        mercury_sulfide_activity=settings_row.mercury_sulfide_activity,
        sulfide_limit_ug_sm3=_concentration(estimate_row.sulfide_limit, "ug/Sm3"),
        sulfide_limit_ug_nm3=_concentration(estimate_row.sulfide_limit, "ug/Nm3"),
        sulfide_limit_ppb=_concentration(estimate_row.sulfide_limit, "ppb"),
        liquid_limit_ug_sm3=_concentration(estimate_row.liquid_limit, "ug/Sm3"),
        liquid_limit_ug_nm3=_concentration(estimate_row.liquid_limit, "ug/Nm3"),
        liquid_limit_ppb=_concentration(estimate_row.liquid_limit, "ppb"),
        limit_ug_sm3=_concentration(limit, "ug/Sm3"),
        limit_ug_nm3=_concentration(limit, "ug/Nm3"),
        limit_ppb=_concentration(limit, "ppb"),
        warnings=tuple(result_warnings),
    )
