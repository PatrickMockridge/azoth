"""``eos.high_pressure_diffusivity`` - the Riazi-Whitson correction on a base matrix.

Spec: ``specs/models/eos/high_pressure_diffusivity.toml``. The base matrix is the
wrapped Hayduk-Minhas result; this id applies the correction.
"""

from __future__ import annotations

from collections.abc import Sequence
from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HighPressureDiffusivityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "eos.high_pressure_diffusivity"


def _si(value: Any) -> float:
    return value.to("m**2/s").magnitude if hasattr(value, "to") else float(value)


def high_pressure_diffusivity(
    base_binary: Sequence[Sequence[Q]],
    T: Q,
    P: Q,
    density: Q,
    x: Sequence[float],
    tc: Sequence[Q],
    critical_volume: Sequence[Q],
    molar_mass: Sequence[Q],
) -> HighPressureDiffusivityResult:
    """The corrected binary matrix and the correction applied.

    Args:
        base_binary: the base low-pressure binary matrix.
        T: absolute temperature.
        P: absolute pressure.
        density: the phase's own mass density.
        x: the phase's mole fractions.
        tc: each component's critical temperature.
        critical_volume: each component's critical volume.
        molar_mass: each component's molar mass.

    Returns:
        The corrected matrix and the correction, in ``m**2/s`` and dimensionless.

    Raises:
        InvalidInputError: if a vector is not one entry per component, the base matrix
            is not square, or ``x`` is not a composition.
        OutOfRangeError: if ``T``, ``P`` or ``density`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = high_pressure_diffusivity(
        ...     [[q(2.8473413692631263e-09, "m**2/s"), q(2.478391394628124e-09, "m**2/s")],
        ...      [q(2.170919051925649e-09, "m**2/s"), q(1.8800813367387298e-09, "m**2/s")]],
        ...     q(313.15, "K"), q(1.0e7, "Pa"), q(597.0682721419851, "kg/m**3"), [0.5, 0.5],
        ...     [q(v, "K") for v in (507.59999999999997, 617.7)],
        ...     [q(v, "m**3/mol") for v in (3.7e-4, 6.03e-4)],
        ...     [q(v, "kg/mol") for v in (0.086177, 0.142285)])
        >>> round(r.pressure_correction_factor, 16)
        0.1
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    rho = input_to_si(spec, "density", density)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si, "density": rho}.get, warnings)

    count = len(x)
    base = [[_si(value) for value in row] for row in base_binary]
    if len(base) != count or any(len(row) != count for row in base):
        raise InvalidInputError(
            "base_binary",
            "the base matrix must be one row per component, one column per component",
        )
    if len(tc) != count or len(critical_volume) != count or len(molar_mass) != count:
        raise InvalidInputError("x", "every component vector must have one entry per component")
    if any(value < 0.0 for value in x) or abs(sum(x) - 1.0) > 1.0e-9:
        raise InvalidInputError("x", "mole fractions must be non-negative and sum to one")

    tc_si = [input_to_si(spec, "tc", value) for value in tc]
    vc_si = [input_to_si(spec, "critical_volume", value) for value in critical_volume]
    mass_si = [input_to_si(spec, "molar_mass", value) for value in molar_mass]

    pressure_bar = p_si / 1.0e5
    if pressure_bar < 10.0:
        factor = 1.0
    else:
        tc_mix = sum(x[index] * tc_si[index] for index in range(count))
        rho_crit_mix = 0.0
        for index in range(count):
            vc = vc_si[index] * 1.0e6
            if vc > 0.0 and mass_si[index] > 0.0:
                rho_crit_mix += x[index] * mass_si[index] / vc
        tr = t_si / tc_mix if tc_mix > 0.0 else 1.0
        rho_r = rho / rho_crit_mix if rho_crit_mix > 0.0 else 1.0
        if rho_r < 0.3:
            factor = 1.0
        else:
            factor = (0.3 / rho_r) ** 1.0
            if tr < 1.0:
                factor *= tr**0.3
            factor = min(1.0, max(0.1, factor))
    d_binary = tuple(tuple(from_si(value * factor, "m**2/s") for value in row) for row in base)
    apply_checks(
        checks.derived,
        lambda name: factor if name == "pressure_correction_factor" else None,
        warnings,
    )

    return HighPressureDiffusivityResult(
        d_binary=d_binary,
        pressure_correction_factor=factor,
        warnings=tuple(warnings),
    )
