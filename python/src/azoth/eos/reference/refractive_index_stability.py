"""``eos.refractive_index_stability`` - the refractive-index stability screen.

Spec: ``specs/models/eos/refractive_index_stability.toml``. The classification and the
dilution ratio are ``azoth.eos.reference.refractive_index``'s.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import RefractiveIndexStabilityResult, RiStability
from azoth.core.warnings import Warning
from azoth.eos.reference.refractive_index import DESCRIPTIONS, classify, dilution_ratio

CALC_ID = "eos.refractive_index_stability"


def refractive_index_stability(
    oil_refractive_index: float | None = None,
    onset_refractive_index: float | None = None,
    heptane_fraction_at_onset: float | None = None,
) -> RefractiveIndexStabilityResult:
    """The margin, classification and critical dilution ratio of a crude.

    Every input is optional: the margin needs both refractive indices, and the dilution
    ratio needs the heptane fraction. A missing margin answers the class's conservative
    ``marginal`` band rather than refusing.

    Args:
        oil_refractive_index: the crude oil's refractive index.
        onset_refractive_index: the refractive index at the asphaltene onset.
        heptane_fraction_at_onset: the n-heptane volume fraction at onset.

    Returns:
        The margin, classification and dilution ratio.

    Raises:
        OutOfRangeError: if an input is outside the spec's hard range.

    Example:
        >>> r = refractive_index_stability(1.50, 1.47)
        >>> r.stability.value
        'very_stable'
    """
    spec = _models_gen.model(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "oil_refractive_index": oil_refractive_index,
        "onset_refractive_index": onset_refractive_index,
        "heptane_fraction_at_onset": heptane_fraction_at_onset,
    }
    apply_checks(checks.on_input, values.get, warnings)

    if oil_refractive_index is None or onset_refractive_index is None:
        margin = None
        stability = RiStability.MARGINAL
    else:
        margin = oil_refractive_index - onset_refractive_index
        stability = classify(margin)

    return RefractiveIndexStabilityResult(
        stability_margin=margin,
        stability=stability,
        stability_description=DESCRIPTIONS[stability],
        critical_dilution_ratio=dilution_ratio(heptane_fraction_at_onset),
        warnings=tuple(warnings),
    )
