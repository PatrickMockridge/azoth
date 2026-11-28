"""``eos.katz_firoozabadi_bip`` - the Katz-Firoozabadi methane-C7+ interaction parameter.

Spec: ``specs/calcs/eos/katz_firoozabadi_bip.toml``, which records the fixed fallback
exponent and the 86 g/mol boundary.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import KatzFiroozabadiBipResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.katz_firoozabadi_bip"


def katz_firoozabadi_bip(molar_mass: Q, Vc_methane: Q, Vc_heavy: Q) -> KatzFiroozabadiBipResult:
    """The Katz-Firoozabadi methane-heavy interaction parameter.

    Args:
        molar_mass: the heavy component's molar mass.
        Vc_methane: methane's critical volume, for the fallback branch.
        Vc_heavy: the heavy component's critical volume, for the fallback branch.

    Returns:
        The estimated methane-heavy binary interaction parameter.

    Raises:
        OutOfRangeError: if the molar mass or either critical volume is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = katz_firoozabadi_bip(
        ...     q(0.14, "kg/mol"), q(9.9e-5, "m**3/mol"), q(5.1092534967992185e-4, "m**3/mol")
        ... )
        >>> round(r.kij, 12)
        0.344149329896
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "molar_mass": input_to_si(spec, "molar_mass", molar_mass),
        "Vc_methane": input_to_si(spec, "Vc_methane", Vc_methane),
        "Vc_heavy": input_to_si(spec, "Vc_heavy", Vc_heavy),
    }
    apply_checks(checks.on_input, values.get, warnings)

    mw = values["molar_mass"] * 1000.0
    if mw <= 86.0:
        # The source's fallback is its two-argument Chueh-Prausnitz, whose exponent is
        # the class's DEFAULT_CHUEH_PRAUSNITZ_EXPONENT and not a caller's.
        r1 = values["Vc_methane"] ** (1.0 / 3.0)
        r2 = values["Vc_heavy"] ** (1.0 / 3.0)
        ratio = 2.0 * math.sqrt(r1 * r2) / (r1 + r2)
        kij = 1.0 - ratio**3
    else:
        kij = 0.0289 + 0.0429 * math.sqrt(mw - 86.0)

    apply_checks(checks.derived, lambda name: kij if name == "kij" else None, warnings)

    return KatzFiroozabadiBipResult(kij=kij, warnings=tuple(warnings))
