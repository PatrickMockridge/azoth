"""``eos.srk_surface_tension_influence`` - ``ComponentSrk``'s influence parameter.

Spec: ``specs/calcs/eos/srk_surface_tension_influence.toml``. The value is in NeqSim's
own unit; the class states no dimension and this library does not invent one.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SrkSurfaceTensionInfluenceResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._association import R

CALC_ID = "eos.srk_surface_tension_influence"

_INFLUENCE = (-0.7708158524, 0.4990571549, 0.8645478315, -0.3509810630, -0.1611763157)
_AVOGADRO = 6.023e23


def srk_surface_tension_influence(
    tc: Q,
    pc: Q,
    omega: float,
    T: Q,
    component_role: str,
) -> SrkSurfaceTensionInfluenceResult:
    """The gradient-theory influence parameter ``ComponentSrk`` derives."""
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    tc_si = input_to_si(spec, "tc", tc)
    pc_si = input_to_si(spec, "pc", pc)
    t_si = input_to_si(spec, "T", T)
    apply_checks(checks.on_input, {"tc": tc_si, "pc": pc_si, "T": t_si}.get, warnings)
    if component_role not in ("default", "co2", "water", "meg", "teg"):
        raise InvalidInputError(
            "component_role",
            f"is {component_role!r}; it is 'default', 'co2', 'water', 'meg' or 'teg'",
        )

    if component_role == "water":
        return SrkSurfaceTensionInfluenceResult(
            influence_parameter=1.9939776242117276e-20, warnings=tuple(warnings)
        )
    if component_role == "meg":
        return SrkSurfaceTensionInfluenceResult(
            influence_parameter=9.784248343727627e-20, warnings=tuple(warnings)
        )
    if component_role == "teg":
        return SrkSurfaceTensionInfluenceResult(
            influence_parameter=9.01662233371129e-19, warnings=tuple(warnings)
        )

    root = 2.0 ** (1.0 / 3.0)
    a = 1.0 / (9.0 * (root - 1.0)) * R * R * tc_si * tc_si / pc_si
    b = (root - 1.0) / 3.0 * R * tc_si / pc_si
    m = 0.48 + 1.574 * omega - 0.176 * omega * omega
    alpha = (1.0 + m * (1.0 - math.sqrt(t_si / tc_si))) ** 2
    a_t = a * alpha

    tr = 1.0 - t_si / tc_si
    if tr < 0.0:
        tr = 0.1 if component_role == "co2" else 0.6
    aa = _INFLUENCE[0] + _INFLUENCE[1] * omega
    bb = _INFLUENCE[2] + _INFLUENCE[3] * omega + _INFLUENCE[4] * omega * omega
    influence = a_t * (b ** (2.0 / 3.0)) * (aa * tr + bb) / _AVOGADRO ** (2.0 / 3.0)
    return SrkSurfaceTensionInfluenceResult(influence_parameter=influence, warnings=tuple(warnings))
