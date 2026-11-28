"""``eos.chueh_prausnitz_bip`` - the Chueh-Prausnitz binary interaction parameter.

Spec: ``specs/calcs/eos/chueh_prausnitz_bip.toml``, which records the source's ``0.0``
sentinel and why a non-positive critical volume is refused here.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ChuehPrausnitzBipResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.chueh_prausnitz_bip"


def chueh_prausnitz_bip(Vc1: Q, Vc2: Q, exponent: float | None = None) -> ChuehPrausnitzBipResult:
    """The Chueh-Prausnitz binary interaction parameter for a pair of components.

    Args:
        Vc1: critical volume of the first component.
        Vc2: critical volume of the second component.
        exponent: the correlation's ``n``; ``None`` is the source's two-argument
            form, ``3.0``.

    Returns:
        The estimated binary interaction parameter.

    Raises:
        OutOfRangeError: if either critical volume is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> round(chueh_prausnitz_bip(q(9.9e-5, "m**3/mol"), q(4.32e-4, "m**3/mol")).kij, 15)
        0.085655971514413
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "Vc1": input_to_si(spec, "Vc1", Vc1),
        "Vc2": input_to_si(spec, "Vc2", Vc2),
    }
    apply_checks(checks.on_input, values.get, warnings)

    n = 3.0 if exponent is None else exponent
    r1 = values["Vc1"] ** (1.0 / 3.0)
    r2 = values["Vc2"] ** (1.0 / 3.0)
    ratio = 2.0 * math.sqrt(r1 * r2) / (r1 + r2)
    kij = 1.0 - ratio**n

    apply_checks(checks.derived, lambda name: kij if name == "kij" else None, warnings)

    return ChuehPrausnitzBipResult(kij=kij, warnings=tuple(warnings))
