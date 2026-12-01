"""``eos.ge_unifac_umrpru_phase`` - a UNIFAC-UMR-PRU liquid's fugacity coefficients.

Spec: ``specs/models/eos/ge_unifac_umrpru_phase.toml``.

Mirrors ``crates/azoth-eos/src/ge_unifac_umrpru_phase.rs`` line for line.
"""

from __future__ import annotations

from typing import Any

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import GeUnifacUmrpruPhaseResult
from azoth.core.units import from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference._ge_phase import ReferenceComposition, ge_fugacities_with_references
from azoth.eos.reference.unifac_umrpru_activity_coefficients import (
    unifac_umrpru_activity_coefficients,
)

MODEL_ID = "eos.ge_unifac_umrpru_phase"


def ge_unifac_umrpru_phase(
    components: list[str],
    parameters: str,
    T: Any,
    P: Any,
    x: list[float],
) -> GeUnifacUmrpruPhaseResult:
    """The fugacity coefficients of a liquid whose non-ideality is UNIFAC-UMR-PRU's.

    Raises:
        InvalidInputError: if ``x`` is not a composition.
        PropertyUnavailableError: for an unknown name or a reference-state refusal.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    temperature = input_to_si(spec, "T", T)
    pressure = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": temperature, "P": pressure}.get, warnings)

    names = tuple(name.strip().lower() for name in components)
    params = databank.unifac_umrpru_parameters(names, parameters)
    activity = unifac_umrpru_activity_coefficients(params, T, x)
    references = databank.ge_nrtl_phase_parameters(names)
    water = next(
        (index for index, name in enumerate(names) if name == "water"),
        None,
    )

    def reference_gamma(_solute: int, composition: ReferenceComposition) -> float:
        subset = tuple(names[index] for index in composition.indices)
        subset_params = databank.unifac_umrpru_parameters(subset, parameters)
        evaluated = unifac_umrpru_activity_coefficients(subset_params, T, list(composition.x))
        return evaluated.gamma[0]

    fugacities = ge_fugacities_with_references(
        list(activity.gamma), references, list(x), water, temperature, pressure, reference_gamma
    )
    warnings.extend(fugacities.warnings)

    return GeUnifacUmrpruPhaseResult(
        gamma=tuple(activity.gamma),
        ln_gamma=tuple(activity.ln_gamma),
        ln_phi=tuple(fugacities.ln_phi),
        p_sat=tuple(from_si(value, "Pa") for value in fugacities.p_sat),
        henry=tuple(from_si(value, "Pa") for value in fugacities.henry),
        gamma_inf=tuple(fugacities.gamma_inf),
        warnings=tuple(warnings),
    )
