"""``eos.silica_scale_saturation`` - NeqSim's silica saturation index.

Spec: ``specs/models/eos/silica_scale_saturation.toml``. A *direct* model: the index
is three logarithms, so no algorithm block.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SilicaScaleSaturationResult
from azoth.core.warnings import Warning

MODEL_ID = "eos.silica_scale_saturation"


def silica_scale_saturation(
    log10_silicic_acid_activity: float,
    log10_water_activity: float,
    log10_dissolution_constant: float,
) -> SilicaScaleSaturationResult:
    """The silica saturation index at a stated equilibrium constant.

    ``log10 a(H4SiO4) - 2 log10 a(H2O) - log10 K``, the class's own three-term
    arithmetic. A ``-inf`` silicic-acid activity - a water with no dissolved silicon -
    answers ``-inf``; a NaN or ``+inf`` one is refused, as are a non-finite water
    activity and a non-finite log K.

    Raises:
        InvalidInputError: for a non-finite activity or constant, other than the
            permitted ``-inf`` silicic-acid activity.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    apply_checks(checks_for(spec).on_input, lambda _quantity: None, warnings)

    if not (math.isfinite(log10_silicic_acid_activity) or log10_silicic_acid_activity == -math.inf):
        raise InvalidInputError(
            "log10_silicic_acid_activity",
            "silica saturation requires a finite acid activity or -inf for absent silica",
        )
    if not math.isfinite(log10_water_activity):
        raise InvalidInputError(
            "log10_water_activity",
            "silica saturation requires a finite water activity",
        )
    if not math.isfinite(log10_dissolution_constant):
        raise InvalidInputError(
            "log10_dissolution_constant",
            "silica saturation requires a finite dissolution constant",
        )

    return SilicaScaleSaturationResult(
        saturation_index=(
            log10_silicic_acid_activity - 2.0 * log10_water_activity - log10_dissolution_constant
        ),
        warnings=tuple(warnings),
    )
