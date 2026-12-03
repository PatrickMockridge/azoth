"""``eos.letsou_stiel_viscosity`` - the Letsou-Stiel saturated-liquid viscosity.

Spec: ``specs/calcs/eos/letsou_stiel_viscosity.toml``. The class accepts the liquid
phase kinds and refuses a gas; it checks neither pressure nor saturation.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import LetsouStielViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.letsou_stiel_viscosity"


def letsou_stiel_viscosity(
    molar_mass: Q, tc: Q, pc: Q, omega: float, T: Q, phase_type: str
) -> LetsouStielViscosityResult:
    """The saturated-liquid viscosity of a pure component.

    Args:
        molar_mass: the pure component's molar mass.
        tc: its critical temperature.
        pc: its critical pressure.
        omega: its acentric factor.
        T: absolute temperature.
        phase_type: the phase's NeqSim type; a gas is refused.

    Returns:
        The saturated-liquid viscosity estimate, in ``Pa*s``.

    Raises:
        InvalidInputError: if the phase is a gas or ``T/Tc`` is outside 0.76-0.98.
        OutOfRangeError: if ``T``, ``tc`` or ``pc`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = letsou_stiel_viscosity(
        ...     q(0.078114, "kg/mol"), q(562.16, "K"), q(4.898e6, "Pa"), 0.2108,
        ...     q(500.0, "K"), "oil")
        >>> round(r.mu.magnitude, 16)
        9.6736449821557e-05
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    m_si = input_to_si(spec, "molar_mass", molar_mass)
    tc_si = input_to_si(spec, "tc", tc)
    pc_si = input_to_si(spec, "pc", pc)
    t_si = input_to_si(spec, "T", T)
    apply_checks(
        checks.on_input,
        {"T": t_si, "tc": tc_si, "pc": pc_si}.get,
        warnings,
    )

    if phase_type == "gas":
        raise InvalidInputError("phase_type", "Letsou-Stiel requires a liquid phase")
    if phase_type not in ("oil", "aqueous", "liquid"):
        raise InvalidInputError(
            "phase_type", f"`{phase_type}` is not one of gas, oil, aqueous or liquid"
        )
    if m_si <= 0.0 or not math.isfinite(m_si):
        raise InvalidInputError("molar_mass", "Letsou-Stiel requires a finite positive molar mass")
    if not math.isfinite(omega):
        raise InvalidInputError("omega", "Letsou-Stiel requires a finite acentric factor")

    tr = t_si / tc_si
    if tr < 0.76 or tr > 0.98:
        raise InvalidInputError("T", f"Letsou-Stiel requires 0.76 <= T/Tc <= 0.98, got T/Tc = {tr}")
    xi0 = (1.5174 - tr * (2.135 - 0.75 * tr)) * 1.0e-5
    xi1 = (4.2552 - tr * (7.674 - 3.4 * tr)) * 1.0e-5
    xi = (
        2173.424
        * math.pow(tc_si, 1.0 / 6.0)
        / (math.sqrt(m_si * 1000.0) * math.pow(pc_si, 2.0 / 3.0))
    )
    mu = (xi0 + omega * xi1) / xi
    if not math.isfinite(mu) or mu <= 0.0:
        raise InvalidInputError(
            "molar_mass", "Letsou-Stiel parameters produce a nonpositive or nonfinite viscosity"
        )
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return LetsouStielViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
