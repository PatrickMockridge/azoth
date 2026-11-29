"""``eos.brine_mass_fraction`` - a salt concentration inverted to a NaCl mass fraction.

```text
s = c / rho_b(T,P,s), fixed point from s0 = c / rho_f(T,P)
```

Spec: ``specs/calcs/eos/brine_mass_fraction.toml``. The concentration is kg per cubic
metre of solution; the correlation is evaluated in g/cm3, MPa and Celsius.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BrineMassFractionResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.brine_salinity_correction import _brine_density, _fresh_density

CALC_ID = "eos.brine_mass_fraction"


def brine_mass_fraction(
    concentration: Q, T: Q, P: Q
) -> BrineMassFractionResult:
    """The NaCl mass fraction of a concentration, by the class's fixed point.

    Args:
        concentration: salt mass concentration, kg per cubic metre of solution.
        T: temperature at which the concentration is defined.
        P: pressure at which the concentration is defined.

    Raises:
        OutOfRangeError: for a negative concentration or a result above 0.35.

    See :func:`azoth.eos.reference.brine_mass_fraction`.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "concentration": input_to_si(spec, "concentration", concentration),
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
    }
    apply_checks(checks.on_input, values.get, warnings)

    grams_per_cm3 = values["concentration"] * 1.0e-3
    t_celsius = values["T"] - 273.15
    p_mpa = values["P"] / 1.0e6
    salinity = grams_per_cm3 / _fresh_density(t_celsius, p_mpa)
    for _ in range(50):
        nxt = grams_per_cm3 / _brine_density(t_celsius, p_mpa, salinity)
        converged = abs(nxt - salinity) < 1.0e-12
        salinity = nxt
        if converged:
            break
    if not (salinity == salinity) or salinity > 0.35:  # NaN or above the limit
        raise OutOfRangeError(
            "mass_fraction",
            salinity,
            "the concentration inverts above the class's 0.35 NaCl mass-fraction limit",
        )

    apply_checks(
        checks.derived,
        lambda name: salinity if name == "mass_fraction" else None,
        warnings,
    )

    return BrineMassFractionResult(mass_fraction=salinity, warnings=tuple(warnings))
