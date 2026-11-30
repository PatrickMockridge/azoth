"""``eos.genrtl_modified_activity_coefficients`` - the modified-NRTL gamma of a GE rule.

Spec: ``specs/models/eos/genrtl_modified_activity_coefficients.toml``. Oracle:
``validation/neqsim/captures/ge_gamma_probe.tsv``.

Mirrors ``crates/azoth-eos/src/genrtl_modified_activity_coefficients.rs`` line for line.
"""

from __future__ import annotations

import math
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import GenrtlModifiedActivityCoefficientsResult
from azoth.core.units import input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.cubic import CUBICS
from azoth.eos.reference._hv_ge import hv_ln_gamma
from azoth.eos.reference._mixture_state import reduced_parameters

MODEL_ID = "eos.genrtl_modified_activity_coefficients"

#: The reference pressure the reduced pair is evaluated at. Every ratio the gamma reads is
#: homogeneous of degree zero in the reduced pair, so the value does not depend on it.
REFERENCE_PRESSURE_PA = 1.0e5

RULES = ("huron_vidal", "wong_sandler")


def genrtl_modified_activity_coefficients(
    components: list[str],
    rule: str,
    T: Any,
    x: list[float],
) -> GenrtlModifiedActivityCoefficientsResult:
    """The modified-NRTL activity coefficients of a GE-to-EOS mixing rule.

    Raises:
        InvalidInputError: for an empty component list, an ``x`` that is not a composition,
            or a length mismatch.
        PropertyUnavailableError: if a name is not in the databank.
        OutOfRangeError: if ``T`` is not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    temperature = input_to_si(spec, "T", T)
    apply_checks(checks.on_input, {"T": temperature}.get, warnings)

    if not components:
        raise InvalidInputError(
            "components", "a mixture of zero components has no activity coefficient"
        )
    n = len(components)
    if len(x) != n:
        raise InvalidInputError(
            "x", f"the mixture has {n} component(s) but `x` has {len(x)} entries"
        )
    for index, value in enumerate(x):
        if value < 0.0:
            raise InvalidInputError(
                "x", f"x[{index}] is {value} but a mole fraction cannot be negative"
            )
    total = sum(x)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "x",
            f"the mole fractions sum to {total}, not to one. Renormalising them here would "
            "make a composition error invisible in every number downstream, so it is "
            "refused instead",
        )

    names = tuple(name.strip().lower() for name in components)
    mixture, _ = databank.mixture_of(list(names), eos="srk")
    reduced = reduced_parameters(mixture, temperature, REFERENCE_PRESSURE_PA)

    parameters: Any
    if rule == "wong_sandler":
        parameters = databank.wong_sandler_parameters(names)
    else:
        parameters = databank.huron_vidal_parameters(names)

    ln_gamma = hv_ln_gamma(
        list(x),
        temperature,
        reduced.a,
        reduced.b,
        list(parameters.kij),
        list(parameters.hv_gij),
        list(parameters.hv_gij_t),
        list(parameters.hv_alpha),
        list(parameters.hv_pairs),
        CUBICS["srk"].hv_constant(),
    )
    gamma = [math.exp(value) for value in ln_gamma]

    apply_checks(checks.derived, lambda _name: None, warnings)

    return GenrtlModifiedActivityCoefficientsResult(
        gamma=tuple(gamma),
        ln_gamma=tuple(ln_gamma),
        warnings=tuple(warnings),
    )
