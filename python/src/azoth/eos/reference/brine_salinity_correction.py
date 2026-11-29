"""``eos.brine_salinity_correction`` - the Batzle-Wang brine/fresh ratios.

```text
rho_b = rho_f + s(0.668 + 0.44s + 1e-6(300p - 2400ps + t(80 + 3t - 3300s - 13p + 47ps)))
mu_b  = 0.1 + 0.333s + (1.65 + 91.9s^3) exp(-(0.42(s^0.8 - 0.17)^2 + 0.045) max(t,0)^0.8)
```

Spec: ``specs/calcs/eos/brine_salinity_correction.toml``. The correlation is in g/cm3,
MPa and Celsius; the calc takes SI and converts at the boundary.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BrineSalinityCorrectionResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.brine_salinity_correction"


def _fresh_density(t: float, p: float) -> float:
    """Batzle-Wang Eq. 27a, g/cm3, temperature in Celsius and pressure in MPa."""
    return 1.0 + 1.0e-6 * (
        -80.0 * t
        - 3.3 * t * t
        + 0.00175 * t * t * t
        + 489.0 * p
        - 2.0 * t * p
        + 0.016 * t * t * p
        - 1.3e-5 * t * t * t * p
        - 0.333 * p * p
        - 0.002 * t * p * p
    )


def _brine_density(t: float, p: float, s: float) -> float:
    """Batzle-Wang Eq. 27b, g/cm3."""
    return _fresh_density(t, p) + s * (
        0.668
        + 0.44 * s
        + 1.0e-6
        * (
            300.0 * p
            - 2400.0 * p * s
            + t * (80.0 + 3.0 * t - 3300.0 * s - 13.0 * p + 47.0 * p * s)
        )
    )


def _brine_viscosity(t: float, s: float) -> float:
    """Batzle-Wang Eq. 32, cP."""
    tc = max(t, 0.0)
    shape = 0.42 * ((s**0.8 - 0.17) ** 2) + 0.045
    return 0.1 + 0.333 * s + (1.65 + 91.9 * s * s * s) * math.exp(-shape * tc**0.8)


def brine_salinity_correction(T: Q, P: Q, salinity: float) -> BrineSalinityCorrectionResult:
    """The brine-to-fresh density and viscosity ratios.

    Args:
        T: absolute temperature.
        P: absolute pressure.
        salinity: NaCl mass fraction, kg/kg solution, 0-0.35.

    Raises:
        OutOfRangeError: if the mass fraction leaves 0-0.35.

    See :func:`azoth.eos.reference.brine_salinity_correction`.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
        "salinity": salinity,
    }
    apply_checks(checks.on_input, values.get, warnings)

    t_celsius = values["T"] - 273.15
    p_mpa = values["P"] / 1.0e6
    density_ratio = _brine_density(t_celsius, p_mpa, salinity) / _fresh_density(t_celsius, p_mpa)
    viscosity_ratio = _brine_viscosity(t_celsius, salinity) / _brine_viscosity(t_celsius, 0.0)

    apply_checks(checks.derived, lambda _name: None, warnings)

    return BrineSalinityCorrectionResult(
        density_ratio=density_ratio,
        viscosity_ratio=viscosity_ratio,
        warnings=tuple(warnings),
    )
