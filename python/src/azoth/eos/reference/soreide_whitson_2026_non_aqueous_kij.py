"""``eos.soreide_whitson_2026_non_aqueous_kij`` - the published non-aqueous constant.

Spec: ``specs/calcs/eos/soreide_whitson_2026_non_aqueous_kij.toml``, which records the
eight constants and the two unsupported pairs the source refuses.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SoreideWhitson2026NonAqueousKijResult
from azoth.core.warnings import Warning

CALC_ID = "eos.soreide_whitson_2026_non_aqueous_kij"

#: The published constants, ``SoreideWhitson2026ParameterSet.java:31-39``.
CONSTANTS: dict[str, float] = {
    "co2": 0.1896,
    "h2s": 0.1610,
    "methane": 0.4850,
    "nitrogen": 0.4778,
    "hydrogen": 0.4680,
    "ethane": 0.4920,
    "propane": 0.5525,
    "n_butane": 0.5091,
}


def soreide_whitson_2026_non_aqueous_kij(
    gas: str,
) -> SoreideWhitson2026NonAqueousKijResult:
    """The published non-aqueous gas-water interaction parameter.

    Args:
        gas: one of the eight supported water-gas pairs.

    Returns:
        The published constant.

    Raises:
        InvalidInputError: if ``gas`` is not one of the eight.

    Example:
        >>> soreide_whitson_2026_non_aqueous_kij("co2").kij
        0.1896
    """
    try:
        kij = CONSTANTS[gas]
    except KeyError:
        raise InvalidInputError(
            "gas", f"unknown gas {gas!r}; expected one of {sorted(CONSTANTS)}"
        ) from None

    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    apply_checks(checks.on_input, lambda _: None, warnings)
    apply_checks(checks.derived, lambda name: kij if name == "kij" else None, warnings)

    return SoreideWhitson2026NonAqueousKijResult(kij=kij, warnings=tuple(warnings))
