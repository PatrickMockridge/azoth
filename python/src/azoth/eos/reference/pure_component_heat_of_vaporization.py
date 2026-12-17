"""``eos.pure_component_heat_of_vaporization`` - NeqSim's pure-component latent heat
from the active component databank.

The Python mirror of ``crates/azoth-eos/src/pure_component_heat_of_vaporization.rs``.
NeqSim's ``Component.getPureComponentHeatOfVaporization`` reads the active component
row's ``HEATOFVAPORIZATIONCOEFS1``-``4`` and critical temperature and evaluates
``1e-3 * c0 * (1 - Tr)**(c1 + c2*Tr + c3*Tr**2)``.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, OutOfRangeError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import PureComponentHeatOfVaporizationResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank

MODEL_ID = "eos.pure_component_heat_of_vaporization"


def pure_component_heat_of_vaporization(
    components: list[str],
    T: Q,
) -> PureComponentHeatOfVaporizationResult:
    """The pure-component heat of vaporisation at a temperature, from the active table."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    apply_checks(checks.on_input, {"T": t_si}.get, warnings)

    if len(components) != 1:
        raise InvalidInputError(
            "components",
            f"a pure-component heat of vaporization takes exactly one component, not "
            f"{len(components)}",
        )
    name = components[0].strip().lower()
    entry = databank.entry(name)
    tc = float(entry.Tc.to("K").magnitude)
    if not (tc > 0.0 and tc == tc and tc != float("inf")):
        raise PropertyUnavailableError(
            name,
            "critical temperature",
            f"the active component table gives Tc = {tc}, which is not a critical temperature",
        )
    reduced = t_si / tc
    apply_checks(
        checks.derived,
        lambda quantity: reduced if quantity == "t_over_tc" else None,
        warnings,
    )
    c0, c1, c2, c3 = entry.heat_of_vaporization_coefs
    if not all(value == value and abs(value) != float("inf") for value in (c0, c1, c2, c3)) or (
        c0 <= 0.0
    ):
        raise PropertyUnavailableError(
            name,
            "heat of vaporization coefficients",
            f"the active component table gives coefficients {[c0, c1, c2, c3]!r}; the "
            f"class requires a positive finite c0 and finite coefficients",
        )
    exponent = c1 + reduced * (c2 + reduced * c3)
    if not (exponent > 0.0 and exponent != float("inf")):
        raise OutOfRangeError(
            "exponent",
            exponent,
            "the class's exponent `c1 + c2 Tr + c3 Tr**2` is not positive and finite, so "
            "it returns NaN for this state",
        )
    hov = 1.0e-3 * c0 * (1.0 - reduced) ** exponent
    if not (hov > 0.0 and hov != float("inf")):
        raise OutOfRangeError(
            "hov",
            hov,
            "the correlation gives a non-positive or non-finite latent heat for this state",
        )

    return PureComponentHeatOfVaporizationResult(
        hov=from_si(hov, "J/mol"),
        warnings=tuple(warnings),
    )


__all__ = ["pure_component_heat_of_vaporization"]
