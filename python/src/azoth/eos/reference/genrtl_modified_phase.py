"""``eos.genrtl_modified_phase`` - the modified-NRTL liquid's fugacity coefficients.

Spec: ``specs/models/eos/genrtl_modified_phase.toml``. Oracle:
``validation/neqsim/captures/ge_gamma_probe.tsv``.

Mirrors ``crates/azoth-eos/src/genrtl_modified_phase.rs`` line for line.
"""

from __future__ import annotations

import math
from typing import Any

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import GenrtlModifiedPhaseResult
from azoth.core.units import from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference._ge_phase import ReferenceComposition, ge_fugacities_with_references
from azoth.eos.reference.genrtl_modified_activity_coefficients import (
    genrtl_modified_activity_coefficients,
)

MODEL_ID = "eos.genrtl_modified_phase"


def genrtl_modified_phase(
    components: list[str],
    rule: str,
    T: Any,
    P: Any,
    x: list[float],
) -> GenrtlModifiedPhaseResult:
    """The fugacity coefficients of a liquid whose non-ideality is the modified NRTL.

    Raises:
        InvalidInputError: if ``x`` is not a composition or the names do not resolve.
        PropertyUnavailableError: for the reference-state refusals the generic GE phase
            makes.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    temperature = input_to_si(spec, "T", T)
    pressure = input_to_si(spec, "P", P)
    values = {"T": temperature, "P": pressure}
    apply_checks(checks.on_input, values.get, warnings)

    activity = genrtl_modified_activity_coefficients(components, rule, T, x)
    warnings.extend(activity.warnings)

    names = tuple(name.strip().lower() for name in components)
    params = databank.ge_nrtl_phase_parameters(names)
    water = next(
        (index for index, name in enumerate(params.names) if name.strip().lower() == "water"),
        None,
    )

    def reference_gamma(_solute: int, composition: ReferenceComposition) -> float:
        subset = [components[index] for index in composition.indices]
        evaluated = genrtl_modified_activity_coefficients(subset, rule, T, list(composition.x))
        return evaluated.gamma[0]

    fugacities = ge_fugacities_with_references(
        list(activity.gamma), params, list(x), water, temperature, pressure, reference_gamma
    )
    warnings.extend(fugacities.warnings)

    ln_gamma = [math.log(value) for value in activity.gamma]

    apply_checks(checks.derived, lambda _name: None, warnings)

    return GenrtlModifiedPhaseResult(
        gamma=tuple(activity.gamma),
        ln_gamma=tuple(ln_gamma),
        ln_phi=tuple(fugacities.ln_phi),
        p_sat=tuple(from_si(value, "Pa") for value in fugacities.p_sat),
        henry=tuple(from_si(value, "Pa") for value in fugacities.henry),
        gamma_inf=tuple(fugacities.gamma_inf),
        warnings=tuple(warnings),
    )
