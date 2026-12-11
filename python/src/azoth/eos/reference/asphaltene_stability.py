"""``eos.asphaltene_stability`` - the stability analyzer's screening and its onset evidence.

Spec: ``specs/models/eos/asphaltene_stability.toml``. NeqSim's
``AsphalteneStabilityAnalyzer``: the SARA Colloidal Instability Index and its bands, the
De Boer delegation, the solid onset pressure and temperature, the bubble point, and the
precipitation envelope the three build. A failing piece is an absent value, not a failed
analysis.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AsphalteneEnvelopeRow, AsphalteneStabilityResult
from azoth.core.result_base import AsphalteneRisk
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference.asphaltene_onset_pressure import asphaltene_onset_pressure
from azoth.eos.reference.asphaltene_onset_temperature import asphaltene_onset_temperature
from azoth.eos.reference.bubble_pressure import bubble_pressure
from azoth.eos.reference.de_boer_asphaltene_screening import de_boer_asphaltene_screening

MODEL_ID = "eos.asphaltene_stability"

#: The class's ``CII_STABLE_LIMIT``.
CII_STABLE_LIMIT = 0.7

#: The class's ``CII_UNSTABLE_LIMIT``.
CII_UNSTABLE_LIMIT = 0.9

#: The class's severe band's own limit.
CII_SEVERE_LIMIT = 1.1

#: NeqSim's pressure unit.
BARA = 1.0e5

#: The class's default pressure-flash minimum, bara.
DEFAULT_MINIMUM_PRESSURE = 1.0

#: The class's default pressure step, bara.
DEFAULT_STEP = 5.0

#: The class's default pressure tolerance, bara.
DEFAULT_TOLERANCE = 0.1


def colloidal_instability_index(
    saturates: float, aromatics: float, resins: float, asphaltenes: float
) -> float:
    """The Colloidal Instability Index, ``(S + A) / (Ar + R)``."""
    denominator = aromatics + resins
    return math.inf if denominator < 1.0e-10 else (saturates + asphaltenes) / denominator


def resin_asphaltene_ratio(resins: float, asphaltenes: float) -> float:
    """The resin-to-asphaltene ratio, ``R / A``."""
    return math.inf if asphaltenes < 1.0e-10 else resins / asphaltenes


def sara_band(cii: float) -> AsphalteneRisk:
    """The class's ``evaluateSARAStability`` bands."""
    if not math.isfinite(cii):
        return AsphalteneRisk.MODERATE_RISK
    if cii < CII_STABLE_LIMIT:
        return AsphalteneRisk.STABLE
    if cii < CII_UNSTABLE_LIMIT:
        return AsphalteneRisk.MODERATE_RISK
    if cii < CII_SEVERE_LIMIT:
        return AsphalteneRisk.HIGH_RISK
    return AsphalteneRisk.SEVERE_RISK


def _de_boer_band(
    reservoir: float, saturation: float, density: float
) -> tuple[AsphalteneRisk, float | None]:
    """The class's ``deBoerScreening``: LOW_RISK below saturation, else the plot's bands."""
    if reservoir - saturation < 0.0:
        return AsphalteneRisk.LOW_RISK, None
    screening = de_boer_asphaltene_screening(
        from_si(reservoir, "Pa"),
        from_si(saturation, "Pa"),
        from_si(density, "kg/m**3"),
        None,
    )
    mapping = {
        "no_problem": AsphalteneRisk.STABLE,
        "slight_problem": AsphalteneRisk.LOW_RISK,
        "moderate_problem": AsphalteneRisk.MODERATE_RISK,
        "severe_problem": AsphalteneRisk.HIGH_RISK,
    }
    return mapping[screening.risk], screening.risk_index


def asphaltene_stability(
    components: Sequence[str],
    temperature: Q,
    pressure: Q,
    z: Sequence[float],
    eos: str = "srk",
    sara_saturates: float | None = None,
    sara_aromatics: float | None = None,
    sara_resins: float | None = None,
    sara_asphaltenes: float | None = None,
    reservoir_pressure: Q | None = None,
    saturation_pressure: Q | None = None,
    in_situ_density: Q | None = None,
    envelope_min_temperature: Q | None = None,
    envelope_max_temperature: Q | None = None,
    envelope_points: float | None = None,
) -> AsphalteneStabilityResult:
    """The stability analyzer's answer.

    Raises:
        InvalidInputError: for a partial SARA or envelope group, a composition that does
            not sum to one, or a non-positive envelope range.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t = input_to_si(spec, "temperature", temperature)
    p = input_to_si(spec, "pressure", pressure)
    apply_checks(checks_for(spec).on_input, {"temperature": t, "pressure": p}.get, warnings)

    names = [str(name) for name in components]
    values = [float(value) for value in z]
    n = len(names)
    if len(values) != n:
        raise InvalidInputError("z", f"a feed for {n} components has {len(values)} entries")
    if any(value < 0.0 for value in values):
        raise InvalidInputError("z", "a mole fraction cannot be negative")
    total = sum(values)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError("z", "the mole fractions do not sum to one")

    sara = [sara_saturates, sara_aromatics, sara_resins, sara_asphaltenes]
    provided = sum(value is not None for value in sara)
    if provided not in (0, 4):
        raise InvalidInputError(
            "sara_saturates", "the four SARA fractions are set together or not at all"
        )
    if provided == 4:
        cii = colloidal_instability_index(sara[0], sara[1], sara[2], sara[3])  # type: ignore[arg-type]
        ratio = resin_asphaltene_ratio(sara[2], sara[3])  # type: ignore[arg-type]
        cii_value = cii if math.isfinite(cii) else None
        ratio_value = ratio if math.isfinite(ratio) else None
        risk = sara_band(cii)
    else:
        cii_value = None
        ratio_value = None
        risk = AsphalteneRisk.MODERATE_RISK

    de_boer_band = None
    de_boer_index = None
    if (
        reservoir_pressure is not None
        and saturation_pressure is not None
        and in_situ_density is not None
    ):
        de_boer_band, de_boer_index = _de_boer_band(
            input_to_si(spec, "reservoir_pressure", reservoir_pressure),
            input_to_si(spec, "saturation_pressure", saturation_pressure),
            input_to_si(spec, "in_situ_density", in_situ_density),
        )

    mixture, _ = databank.mixture_of(names, eos=eos)
    try:
        bubble = bubble_pressure(mixture, from_si(t, "K"), values).pressure
    except Exception:
        bubble = None

    try:
        onset = asphaltene_onset_pressure(
            names,
            from_si(p, "Pa"),
            from_si(t, "K"),
            values,
            min_pressure=from_si(DEFAULT_MINIMUM_PRESSURE * BARA, "Pa"),
            pressure_step=from_si(DEFAULT_STEP * BARA, "Pa"),
            pressure_tolerance=from_si(DEFAULT_TOLERANCE * BARA, "Pa"),
            search_lower_onset=True,
            eos=eos,
        )
    except Exception:
        onset = None

    try:
        onset_temperature = asphaltene_onset_temperature(
            names,
            from_si(t, "K"),
            from_si(p, "Pa"),
            values,
            eos=eos,
        ).onset_temperature
    except Exception:
        onset_temperature = None

    if (
        envelope_min_temperature is None
        and envelope_max_temperature is None
        and envelope_points is None
    ):
        envelope: tuple[AsphalteneEnvelopeRow, ...] = ()
    elif (
        envelope_min_temperature is None
        or envelope_max_temperature is None
        or envelope_points is None
    ):
        raise InvalidInputError(
            "envelope_points", "the envelope's range is set together or not at all"
        )
    else:
        minimum = input_to_si(spec, "envelope_min_temperature", envelope_min_temperature)
        maximum = input_to_si(spec, "envelope_max_temperature", envelope_max_temperature)
        if not points_are_whole(envelope_points):
            raise InvalidInputError(
                "envelope_points", "the envelope needs a whole number of points, at least one"
            )
        if not (maximum >= minimum) or not (minimum > 0.0):
            raise InvalidInputError(
                "envelope_min_temperature",
                f"the range [{minimum}, {maximum}] K is not a positive interval",
            )
        count = int(envelope_points)
        step = (maximum - minimum) / (count - 1.0) if count > 1 else 0.0
        rows = []
        for index in range(count):
            row_temperature = minimum + index * step
            try:
                row_onset = asphaltene_onset_pressure(
                    names,
                    from_si(p, "Pa"),
                    from_si(row_temperature, "K"),
                    values,
                    min_pressure=from_si(DEFAULT_MINIMUM_PRESSURE * BARA, "Pa"),
                    pressure_step=from_si(DEFAULT_STEP * BARA, "Pa"),
                    pressure_tolerance=from_si(DEFAULT_TOLERANCE * BARA, "Pa"),
                    search_lower_onset=True,
                    eos=eos,
                )
                upper = row_onset.onset_pressure
                lower = row_onset.lower_onset_pressure
            except Exception:
                upper = None
                lower = None
            try:
                row_bubble = bubble_pressure(
                    mixture, from_si(row_temperature, "K"), values
                ).pressure
            except Exception:
                row_bubble = None
            rows.append(
                AsphalteneEnvelopeRow(
                    temperature=from_si(row_temperature, "K"),
                    upper_onset=upper,
                    lower_onset=lower,
                    bubble_point=row_bubble,
                )
            )
        envelope = tuple(rows)

    return AsphalteneStabilityResult(
        cii=cii_value,
        resin_ratio=ratio_value,
        sara_risk=risk,
        de_boer_risk=de_boer_band,
        de_boer_index=de_boer_index,
        onset_pressure=None if onset is None else onset.onset_pressure,
        lower_onset_pressure=None if onset is None else onset.lower_onset_pressure,
        onset_temperature=onset_temperature,
        bubble_point_pressure=bubble,
        envelope=envelope,
        warnings=tuple(warnings),
    )


def points_are_whole(value: float) -> bool:
    """Whether a point count is a whole number of at least one."""
    return math.isfinite(value) and value >= 1.0 and abs(value - round(value)) <= 1.0e-9


__all__ = [
    "asphaltene_stability",
    "colloidal_instability_index",
    "points_are_whole",
    "resin_asphaltene_ratio",
    "sara_band",
]
