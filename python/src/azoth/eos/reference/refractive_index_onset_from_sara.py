"""``eos.refractive_index_onset_from_sara`` - the onset refractive index from SARA fractions.

Spec: ``specs/models/eos/refractive_index_onset_from_sara.toml``. The correlation is
``azoth.eos.reference.refractive_index``'s.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import RefractiveIndexOnsetFromSaraResult
from azoth.core.warnings import Warning
from azoth.eos.reference.refractive_index import onset_from_sara as _onset_from_sara

CALC_ID = "eos.refractive_index_onset_from_sara"


def refractive_index_onset_from_sara(
    saturates: float,
    aromatics: float,
    resins: float,
    asphaltenes: float,
) -> RefractiveIndexOnsetFromSaraResult:
    """The onset refractive index estimated from four SARA mass fractions.

    The fractions are used as given; the class does not renormalise them.

    Args:
        saturates: the saturates mass fraction.
        aromatics: the aromatics mass fraction.
        resins: the resins mass fraction.
        asphaltenes: the asphaltenes mass fraction.

    Returns:
        The onset refractive index, clamped to ``[1.42, 1.55]``.

    Raises:
        OutOfRangeError: if an input is outside the spec's hard range.

    Example:
        >>> r = refractive_index_onset_from_sara(0.45, 0.25, 0.20, 0.10)
        >>> round(r.onset_refractive_index, 12)
        1.471142857156
    """
    spec = _models_gen.model(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "saturates": saturates,
        "aromatics": aromatics,
        "resins": resins,
        "asphaltenes": asphaltenes,
    }
    apply_checks(checks.on_input, values.get, warnings)

    return RefractiveIndexOnsetFromSaraResult(
        onset_refractive_index=_onset_from_sara(saturates, aromatics, resins, asphaltenes),
        warnings=tuple(warnings),
    )
