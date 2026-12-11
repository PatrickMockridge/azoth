"""``eos.asphaltene_method_comparison`` - De Boer against the thermodynamic screening.

Spec: ``specs/models/eos/asphaltene_method_comparison.toml``. NeqSim's
``AsphalteneMethodComparison``: it computes the bubble point and the in-situ density,
screens them with the De Boer plot, reads the SARA index and the analyzer's risk, and
searches the onset from the reservoir pressure. The verdict is the three problem flags.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AsphalteneMethodComparisonResult
from azoth.core.result_base import (
    AsphalteneComparisonConfidence,
    AsphalteneComparisonVerdict,
    AsphalteneOnsetStatus,
    AsphalteneRisk,
)
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference.asphaltene_onset_pressure import asphaltene_onset_pressure
from azoth.eos.reference.asphaltene_stability import (
    colloidal_instability_index,
    resin_asphaltene_ratio,
    sara_band,
)
from azoth.eos.reference.bubble_pressure import bubble_pressure
from azoth.eos.reference.de_boer_asphaltene_screening import de_boer_asphaltene_screening
from azoth.eos.reference.flory_huggins import make_config, oil_state

MODEL_ID = "eos.asphaltene_method_comparison"

#: NeqSim's pressure unit.
BARA = 1.0e5

#: The class's default pressure-flash minimum, bara.
DEFAULT_MINIMUM_PRESSURE = 1.0

#: The class's default pressure step, bara.
DEFAULT_STEP = 5.0

#: The class's default pressure tolerance, bara.
DEFAULT_TOLERANCE = 0.1

#: The Flory-Huggins model's default configuration, read only for the oil's density.
_DENSITY_CONFIG = make_config(
    682.0e-6,
    21.0,
    0.750,
    1100.0,
    0.05,
    17.347e-3,
    2.904,
    298.15,
    0.0,
    "density_correlation",
    True,
    1.0,
    2.5,
)


def _de_boer_band(risk: str) -> AsphalteneRisk:
    """The De Boer bands mapped onto the analyzer's five."""
    return {
        "no_problem": AsphalteneRisk.STABLE,
        "slight_problem": AsphalteneRisk.LOW_RISK,
        "moderate_problem": AsphalteneRisk.MODERATE_RISK,
        "severe_problem": AsphalteneRisk.HIGH_RISK,
    }[risk]


def asphaltene_method_comparison(
    components: Sequence[str],
    reservoir_temperature: Q,
    reservoir_pressure: Q,
    z: Sequence[float],
    eos: str = "srk",
    sara_saturates: float | None = None,
    sara_aromatics: float | None = None,
    sara_resins: float | None = None,
    sara_asphaltenes: float | None = None,
) -> AsphalteneMethodComparisonResult:
    """De Boer, SARA and the thermodynamic onset side by side.

    Raises:
        InvalidInputError: for a partial SARA group, a composition that does not sum to
            one, or a non-positive reservoir state.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t = input_to_si(spec, "reservoir_temperature", reservoir_temperature)
    p = input_to_si(spec, "reservoir_pressure", reservoir_pressure)
    apply_checks(
        checks_for(spec).on_input,
        {"reservoir_temperature": t, "reservoir_pressure": p}.get,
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
        sara_risk = sara_band(cii)
    else:
        cii = None
        cii_value = None
        ratio_value = None
        sara_risk = AsphalteneRisk.MODERATE_RISK

    mixture, _ = databank.mixture_of(names, eos=eos)
    try:
        bubble = bubble_pressure(mixture, from_si(t, "K"), values).pressure
    except Exception:
        bubble = None
    try:
        density = oil_state(mixture, t, p, values, _DENSITY_CONFIG).density
    except Exception:
        density = None

    screening = None
    if bubble is not None and density is not None:
        try:
            screening = de_boer_asphaltene_screening(
                from_si(p, "Pa"),
                bubble,
                from_si(density, "kg/m**3"),
                sara[3],
            )
        except Exception:
            screening = None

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
        onset_pressure = onset.onset_pressure
        onset_status = (
            AsphalteneOnsetStatus.CONVERGED
            if onset_pressure is not None
            else AsphalteneOnsetStatus.NOT_FOUND
        )
    except Exception:
        onset_pressure = None
        onset_status = AsphalteneOnsetStatus.UNAVAILABLE

    de_boer_band = _de_boer_band(screening.risk) if screening is not None else None
    de_boer_problem = de_boer_band is not None and de_boer_band != AsphalteneRisk.STABLE
    cpa_problem = sara_risk != AsphalteneRisk.STABLE
    sara_problem = cii is not None and cii >= 0.7
    problem_count = int(de_boer_problem) + int(cpa_problem) + int(sara_problem)
    verdict = (
        AsphalteneComparisonVerdict.ALL_LOW_RISK
        if problem_count == 0
        else AsphalteneComparisonVerdict.ALL_HIGH_RISK
        if problem_count == 3
        else AsphalteneComparisonVerdict.DISAGREE
    )
    confidence = (
        AsphalteneComparisonConfidence.HIGH
        if problem_count in (0, 3)
        else AsphalteneComparisonConfidence.MODERATE
    )

    return AsphalteneMethodComparisonResult(
        bubble_point_pressure=bubble,
        in_situ_density=None if density is None else from_si(density, "kg/m**3"),
        api_gravity=None if screening is None else screening.api_gravity,
        de_boer_risk=de_boer_band,
        de_boer_index=None if screening is None else screening.risk_index,
        cii=cii_value,
        resin_ratio=ratio_value,
        sara_risk=sara_risk,
        onset_pressure=onset_pressure,
        onset_status=onset_status,
        verdict=verdict,
        confidence=confidence,
        warnings=tuple(warnings),
    )


__all__ = ["asphaltene_method_comparison"]
