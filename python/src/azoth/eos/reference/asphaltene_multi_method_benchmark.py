"""``eos.asphaltene_multi_method_benchmark`` - the screening methods side by side.

Spec: ``specs/models/eos/asphaltene_multi_method_benchmark.toml``. NeqSim's
``AsphalteneMultiMethodBenchmark``: the De Boer, SARA, refractive-index and Flory-Huggins
arms, their agreement, error statistics and the seven hard-coded literature cases. The
class's CPA-EOS and Pedersen-cubic arms need a caller CPA system and Pedersen
characterisation; they are outside this id, as are the JSON, table and timing.
"""

from __future__ import annotations

import dataclasses
import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import (
    AsphalteneBenchmarkResult,
    BenchmarkAgreementRow,
    BenchmarkCurveRow,
    BenchmarkMethodRow,
    LiteratureCaseRow,
)
from azoth.core.result_base import BenchmarkConsensus, BenchmarkMethod
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.mixture import Mixture
from azoth.eos.reference.asphaltene_stability import colloidal_instability_index
from azoth.eos.reference.bubble_pressure import bubble_pressure
from azoth.eos.reference.de_boer_asphaltene_screening import de_boer_asphaltene_screening
from azoth.eos.reference.flory_huggins import (
    Config,
    oil_state,
    onset_pressures,
    precipitated_at,
    precipitated_mass_fraction,
)
from azoth.eos.reference.refractive_index_from_density import refractive_index_from_density
from azoth.eos.reference.refractive_index_onset_from_sara import refractive_index_onset_from_sara
from azoth.eos.reference.refractive_index_stability import refractive_index_stability

MODEL_ID = "eos.asphaltene_multi_method_benchmark"

#: The class's Flory-Huggins onset threshold.
FH_ONSET_THRESHOLD = 0.001

#: The class's Flory-Huggins scan step, bar.
FH_STEP_BAR = 2.0

#: The class's Flory-Huggins bisection tolerance, bar.
FH_TOLERANCE_BAR = 1.0e-3

#: The class's Flory-Huggins curve's lowest pressure, bara.
FH_CURVE_MINIMUM_BAR = 10.0

#: The class's Flory-Huggins curve's point count.
FH_CURVE_POINTS = 30

#: NeqSim's pressure unit.
BARA = 1.0e5

_DE_BOER_NAMES = {
    "no_problem": "NO_PROBLEM",
    "slight_problem": "SLIGHT_PROBLEM",
    "moderate_problem": "MODERATE_PROBLEM",
    "severe_problem": "SEVERE_PROBLEM",
}

_RI_NAMES = {
    "very_stable": "VERY_STABLE",
    "stable": "STABLE",
    "marginal": "MARGINAL",
    "unstable": "UNSTABLE",
    "highly_unstable": "HIGHLY_UNSTABLE",
}


def _sara_band(cii: float) -> str:
    """The benchmark's own SARA bands."""
    if cii < 0.7:
        return "STABLE"
    if cii < 0.9:
        return "MODERATE_RISK"
    return "HIGH_RISK"


def _configure_from_api(config: Config, api: float) -> Config:
    """The class's ``configureFromAPIGravity``."""
    molar_mass = min(max(7270.0 * math.exp(-0.0645 * api), 400.0), 3000.0)
    delta = min(max(19.0 + 0.06 * api, 19.5), 23.0)
    return dataclasses.replace(
        config,
        asphaltene_molar_mass=molar_mass,
        delta_asphaltene=delta,
        delta_temperature_coefficient=0.0,
        delta_reference_temperature=298.15,
        asphaltene_density=1100.0,
        asphalt_molar_volume_cm3=molar_mass / 1100.0 * 1000.0,
    )


def _configure_from_sara(
    config: Config, saturates: float, aromatics: float, resins: float, asphaltenes: float
) -> Config:
    """The class's ``configureFromSARA``."""
    factor = 1.0
    ratio = resins / asphaltenes if asphaltenes > 0.001 else 3.0
    if ratio > 5.0:
        factor *= 0.97
    elif ratio > 3.0:
        factor *= 0.98
    elif ratio < 1.0:
        factor *= 1.02
    sat_fraction = saturates / (saturates + aromatics + 1.0e-10)
    if sat_fraction > 0.75:
        factor *= 1.01
    return dataclasses.replace(
        config,
        asphaltene_mass_fraction=asphaltenes,
        delta_asphaltene=config.delta_asphaltene * factor,
    )


def _calibrate(
    config: Config, mixture: Mixture, temperature: float, pressure: float, z: list[float]
) -> Config:
    """The class's ``calibrateCorrelation``: the heuristic prior on ``delta_L``'s slope."""
    try:
        state = oil_state(mixture, temperature, pressure, z, config)
    except Exception:
        return config
    if state.density < 300.0 or state.density > 1200.0:
        return config
    delta = config.delta_asphaltene_at(temperature)
    low = 0.0
    high = 15.0
    state = state._replace(delta_l=delta - high)
    if precipitated_mass_fraction(state, temperature, config) <= 0.0:
        return config
    for _ in range(100):
        if high - low <= 1.0e-8:
            break
        middle = 0.5 * (low + high)
        state = state._replace(delta_l=delta - middle)
        if precipitated_mass_fraction(state, temperature, config) > 0.0:
            high = middle
        else:
            low = middle
    target_gap = 0.5 * (low + high) - 0.35
    calibrated = (delta - target_gap - config.delta_rho_b) / state.density
    if 0.005 < calibrated < 0.10:
        return dataclasses.replace(config, delta_rho_a=calibrated)
    return config


def _risks_agree(first: str, second: str) -> bool:
    """The class's broad agreement: STABLE flags or problem flags coincide."""

    def stable(risk: str) -> bool:
        return "STABLE" in risk or risk == "NO_PROBLEM" or risk == "VERY_STABLE"

    def problem(risk: str) -> bool:
        return "HIGH" in risk or "SEVERE" in risk or "UNSTABLE" in risk

    return stable(first) == stable(second) or problem(first) == problem(second)


_LITERATURE = (
    (
        "Hirschberg North Sea",
        "Hirschberg et al. (1984) SPE 11202",
        450.0,
        373.15,
        175.0,
        360.0,
        730.0,
        0.58,
        0.26,
        0.13,
        0.03,
        37.5,
        "Light undersaturated North Sea crude",
        "MODERATE_RISK",
    ),
    (
        "de Boer Oil A (Severe)",
        "de Boer et al. (1995) SPE 24987",
        690.0,
        388.15,
        170.0,
        580.0,
        710.0,
        0.66,
        0.20,
        0.10,
        0.04,
        41.0,
        "Very light crude with high undersaturation",
        "SEVERE_RISK",
    ),
    (
        "Burke Prinos (Greece)",
        "Burke et al. (1990) SPE 18273",
        197.0,
        395.15,
        105.0,
        165.0,
        825.0,
        0.42,
        0.30,
        0.18,
        0.10,
        35.0,
        "Medium crude with moderate asphaltene content",
        "MODERATE_RISK",
    ),
    (
        "Jamaluddin Middle East",
        "Jamaluddin et al. (2002) SPE 74393",
        345.0,
        394.15,
        207.0,
        310.0,
        770.0,
        0.55,
        0.24,
        0.14,
        0.07,
        32.0,
        "Medium sour crude with notable asphaltene",
        "HIGH_RISK",
    ),
    (
        "Hammami Live Oil",
        "Hammami et al. (2000) SPE 58786",
        400.0,
        373.15,
        180.0,
        347.0,
        745.0,
        0.52,
        0.28,
        0.15,
        0.05,
        36.0,
        "Light oil with moderate asphaltene content",
        "MODERATE_RISK",
    ),
    (
        "Hassi-Messaoud (Algeria)",
        "Kabour et al. (2014), Hassi-Messaoud field data",
        480.0,
        391.15,
        140.0,
        430.0,
        695.0,
        0.67,
        0.19,
        0.12,
        0.02,
        44.0,
        "Very light condensate-like oil, severe asphaltene",
        "SEVERE_RISK",
    ),
    (
        "Akbarzadeh Heavy Oil",
        "Akbarzadeh et al. (2005) SPE 95514",
        200.0,
        353.15,
        90.0,
        155.0,
        870.0,
        0.32,
        0.33,
        0.22,
        0.13,
        22.0,
        "Heavy oil with high asphaltene but good peptization",
        "LOW_RISK",
    ),
)


def _literature() -> tuple[LiteratureCaseRow, ...]:
    """The seven literature cases, ``getLiteratureCases``."""
    return tuple(
        LiteratureCaseRow(
            label=label,
            reference=reference,
            reservoir_pressure=from_si(reservoir * BARA, "Pa"),
            reservoir_temperature=from_si(temperature, "K"),
            bubble_point=from_si(bubble * BARA, "Pa"),
            measured_onset=from_si(onset * BARA, "Pa"),
            in_situ_density=from_si(density, "kg/m**3"),
            sara_saturates=saturates,
            sara_aromatics=aromatics,
            sara_resins=resins,
            sara_asphaltenes=asphaltenes,
            api_gravity=api,
            oil_description=description,
            field_observation=observation,
        )
        for (
            label,
            reference,
            reservoir,
            temperature,
            bubble,
            onset,
            density,
            saturates,
            aromatics,
            resins,
            asphaltenes,
            api,
            description,
            observation,
        ) in _LITERATURE
    )


def asphaltene_multi_method_benchmark(
    components: Sequence[str],
    reservoir_temperature: Q,
    reservoir_pressure: Q,
    pressure: Q,
    z: Sequence[float],
    eos: str = "srk",
    in_situ_density: Q | None = None,
    sara_saturates: float | None = None,
    sara_aromatics: float | None = None,
    sara_resins: float | None = None,
    sara_asphaltenes: float | None = None,
    measured_onset_pressure: Q | None = None,
    measured_ri: float | None = None,
    measured_ri_onset: float | None = None,
    api_gravity: float | None = None,
) -> AsphalteneBenchmarkResult:
    """The four screening arms, their agreement, statistics and literature table.

    Raises:
        InvalidInputError: for a partial SARA group, a composition that does not sum to
            one, or a non-positive state.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t = input_to_si(spec, "reservoir_temperature", reservoir_temperature)
    reservoir = input_to_si(spec, "reservoir_pressure", reservoir_pressure)
    p = input_to_si(spec, "pressure", pressure)
    apply_checks(
        checks_for(spec).on_input,
        {
            "reservoir_temperature": t,
            "reservoir_pressure": reservoir,
            "pressure": p,
            "in_situ_density": None
            if in_situ_density is None
            else input_to_si(spec, "in_situ_density", in_situ_density),
            "measured_onset_pressure": None
            if measured_onset_pressure is None
            else input_to_si(spec, "measured_onset_pressure", measured_onset_pressure),
        }.get,
        warnings,
    )

    names = [str(name) for name in components]
    values = [float(value) for value in z]
    n = len(names)
    if len(values) != n:
        raise InvalidInputError("z", f"a feed for {n} components has {len(values)} entries")
    if any(value < 0.0 for value in values):
        raise InvalidInputError("z", "a mole fraction cannot be negative")
    total = sum(values)
    if not math.isfinite(total) or abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError("z", "the mole fractions do not sum to one")

    sara = [sara_saturates, sara_aromatics, sara_resins, sara_asphaltenes]
    provided = sum(value is not None for value in sara)
    if provided not in (0, 4):
        raise InvalidInputError(
            "sara_saturates", "the four SARA fractions are set together or not at all"
        )
    sara_set = provided == 4
    sara_values = [value if value is not None else 0.0 for value in sara]
    density = (
        None if in_situ_density is None else input_to_si(spec, "in_situ_density", in_situ_density)
    )
    measured = (
        None
        if measured_onset_pressure is None
        else input_to_si(spec, "measured_onset_pressure", measured_onset_pressure)
    )

    mixture, _ = databank.mixture_of(names, eos=eos)
    try:
        bubble = bubble_pressure(mixture, from_si(t, "K"), values).pressure
    except Exception:
        bubble = None

    rows: list[BenchmarkMethodRow] = []

    if density is not None and bubble is not None:
        screening = de_boer_asphaltene_screening(
            from_si(reservoir, "Pa"),
            bubble,
            from_si(density, "kg/m**3"),
            sara_values[3] if sara_set else None,
        )
        rows.append(
            BenchmarkMethodRow(
                method="de_boer",
                risk=_DE_BOER_NAMES[screening.risk],
                onset_pressure=None,
                bubble_point_pressure=bubble,
                absolute_error=None,
                relative_error=None,
            )
        )

    if sara_set:
        cii = colloidal_instability_index(*sara_values)
        rows.append(
            BenchmarkMethodRow(
                method="sara_cii",
                risk=_sara_band(cii),
                onset_pressure=None,
                bubble_point_pressure=None,
                absolute_error=None,
                relative_error=None,
            )
        )

    oil_ri = measured_ri
    if oil_ri is None and density is not None:
        try:
            oil_ri = refractive_index_from_density(from_si(density, "kg/m**3")).refractive_index
        except Exception:
            oil_ri = None
    onset_ri = measured_ri_onset
    if onset_ri is None and sara_set:
        try:
            onset_ri = refractive_index_onset_from_sara(*sara_values).onset_refractive_index
        except Exception:
            onset_ri = None
    if oil_ri is not None and onset_ri is not None:
        try:
            stability = refractive_index_stability(oil_ri, onset_ri, None)
            rows.append(
                BenchmarkMethodRow(
                    method="refractive_index",
                    risk=_RI_NAMES[stability.stability],
                    onset_pressure=None,
                    bubble_point_pressure=None,
                    absolute_error=None,
                    relative_error=None,
                )
            )
        except Exception:
            pass

    config = Config(
        asphalt_molar_volume_cm3=682.0,
        delta_asphaltene=21.0,
        delta_temperature_coefficient=0.0,
        delta_reference_temperature=298.15,
        asphaltene_molar_mass=750.0,
        asphaltene_density=1100.0,
        asphaltene_mass_fraction=0.05,
        delta_rho_a=17.347e-3,
        delta_rho_b=2.904,
        use_eos=False,
        live_oil_basis=True,
        fractions=1,
        shape=2.5,
    )
    if api_gravity is not None:
        config = _configure_from_api(config, api_gravity)
    if sara_set:
        config = _configure_from_sara(config, *sara_values)
    if sara_set:
        config = dataclasses.replace(config, asphaltene_mass_fraction=sara_values[3])
    config = _calibrate(config, mixture, t, p, values)
    upper, _lower = onset_pressures(
        mixture,
        t,
        p,
        FH_CURVE_MINIMUM_BAR * BARA,
        values,
        config,
        FH_STEP_BAR,
        FH_ONSET_THRESHOLD,
        FH_TOLERANCE_BAR,
    )
    fh_risk = (
        "STABLE"
        if upper is None or reservoir > upper + 50.0 * BARA
        else "MODERATE_RISK"
        if reservoir > upper
        else "HIGH_RISK"
    )
    rows.append(
        BenchmarkMethodRow(
            method="flory_huggins",
            risk=fh_risk,
            onset_pressure=None if upper is None else from_si(upper, "Pa"),
            bubble_point_pressure=None,
            absolute_error=None,
            relative_error=None,
        )
    )

    step = (
        (reservoir - FH_CURVE_MINIMUM_BAR * BARA) / (FH_CURVE_POINTS - 1.0)
        if FH_CURVE_POINTS > 1
        else 0.0
    )
    curves = []
    for index in range(FH_CURVE_POINTS):
        curve_pressure = reservoir - index * step
        fraction = precipitated_at(mixture, t, curve_pressure, values, config)
        curves.append(
            BenchmarkCurveRow(
                method="flory_huggins",
                pressure=from_si(curve_pressure, "Pa"),
                precipitated_wt_percent=(0.0 if fraction is None else fraction) * 100.0,
            )
        )

    if measured is not None:
        updated = []
        for row in rows:
            if row.onset_pressure is None:
                updated.append(row)
                continue
            value = row.onset_pressure.to_base_units().magnitude
            error = abs(value - measured)
            updated.append(
                dataclasses.replace(
                    row,
                    absolute_error=from_si(error, "Pa"),
                    relative_error=error / measured * 100.0,
                )
            )
        rows = updated

    agreement = tuple(
        BenchmarkAgreementRow(
            method_a=first.method,
            method_b=second.method,
            agrees=i == j or _risks_agree(first.risk, second.risk),
        )
        for i, first in enumerate(rows)
        for j, second in enumerate(rows)
    )

    stable_count = 0.0
    moderate_count = 0.0
    high_count = 0.0
    for row in rows:
        if "STABLE" in row.risk or row.risk == "NO_PROBLEM" or row.risk == "VERY_STABLE":
            stable_count += 1.0
        elif "HIGH" in row.risk or "SEVERE" in row.risk or "UNSTABLE" in row.risk:
            high_count += 1.0
        else:
            moderate_count += 1.0
    count_total = stable_count + moderate_count + high_count
    consensus = None
    if count_total > 0.0:
        if stable_count >= count_total * 0.6:
            consensus = BenchmarkConsensus.STABLE
        elif high_count >= count_total * 0.6:
            consensus = BenchmarkConsensus.HIGH_RISK
        else:
            consensus = BenchmarkConsensus.INCONCLUSIVE

    with_onset = [
        row for row in rows if row.onset_pressure is not None and row.absolute_error is not None
    ]
    methods_with_onset: float | None = None
    aad: float | None = None
    aard: float | None = None
    rmsd: float | None = None
    max_error: float | None = None
    best_method: BenchmarkMethod | None = None
    best_error: Q | None = None
    worst_method: BenchmarkMethod | None = None
    worst_error: Q | None = None
    if measured is not None and with_onset:
        scored = []
        for row in with_onset:
            field_error = row.absolute_error
            field_relative = row.relative_error
            if field_error is None or field_relative is None:
                continue
            scored.append((row, field_error.to_base_units().magnitude, field_relative))
        errors = [value for _, value, _ in scored]
        relatives = [value for _, _, value in scored]
        count = float(len(errors))
        methods_with_onset = count
        aad = sum(errors) / count
        aard = sum(relatives) / count
        rmsd = math.sqrt(sum(error * error for error in errors) / count)
        max_error = max(errors)
        best_row = min(scored, key=lambda item: item[1])[0]
        worst_row = max(scored, key=lambda item: item[1])[0]
        best_method = BenchmarkMethod(best_row.method)
        best_error = best_row.absolute_error
        worst_method = BenchmarkMethod(worst_row.method)
        worst_error = worst_row.absolute_error

    return AsphalteneBenchmarkResult(
        methods=tuple(rows),
        agreement=agreement,
        curves=tuple(curves),
        stable_count=stable_count,
        moderate_count=moderate_count,
        high_risk_count=high_count,
        consensus=consensus,
        methods_with_onset=methods_with_onset,
        aad=None if aad is None else from_si(aad, "Pa"),
        aard=aard,
        rmsd=None if rmsd is None else from_si(rmsd, "Pa"),
        max_error=None if max_error is None else from_si(max_error, "Pa"),
        best_method=best_method,
        best_method_error=best_error,
        worst_method=worst_method,
        worst_method_error=worst_error,
        literature_cases=_literature(),
        warnings=tuple(warnings),
    )


__all__ = ["asphaltene_multi_method_benchmark"]
