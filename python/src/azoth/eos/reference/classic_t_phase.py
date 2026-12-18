"""``eos.classic_t_phase`` - the classic temperature-dependent mixing-rule phase state.

Spec: ``specs/models/eos/classic_t_phase.toml``. ``EosMixingRuleHandler$ClassicSRKT`` for
``SystemSrkEos`` or ``SystemPrEos``, at one root of the cubic, no flash.
"""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import replace

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ClassicTPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as _components
from azoth.eos.reference._association import R
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

MODEL_ID = "eos.classic_t_phase"
_PHASES = {"liquid": True, "vapour": False}
_FORMS = {
    "relative_temperature": "relative",
    "inverse_temperature": "inverse",
}


def classic_t_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    cubic: str,
    form: str,
    compressed_phase: str,
) -> ClassicTPhaseResult:
    """One classic-T phase's state at a temperature, pressure and composition."""
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks_for(spec).on_input, {"T": t_si, "P": p_si}.get, warnings)

    if cubic not in ("srk", "pr"):
        raise InvalidInputError(
            "cubic", f"is {cubic!r}; the cubics this model has are ['pr', 'srk']"
        )
    if form not in _FORMS:
        raise InvalidInputError(
            "form",
            f"is {form!r}; the forms this model has are {sorted(_FORMS)}",
        )
    if compressed_phase not in _PHASES:
        raise InvalidInputError(
            "compressed_phase",
            f"is {compressed_phase!r}; the roots this model has are {sorted(_PHASES)}",
        )
    n = len(components)
    if len(x) != n:
        raise InvalidInputError(
            "x", f"a mixture of {n} components needs {n} mole fractions, but x has {len(x)}"
        )
    if any(value < 0.0 for value in x):
        raise InvalidInputError("x", "a mole fraction cannot be negative")
    total = sum(x)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "x",
            f"the mole fractions sum to {total}, not to one. Renormalising them here would "
            "make a composition error invisible in every number downstream, so it is "
            "refused instead",
        )

    names = tuple(name.strip().lower() for name in components)
    mixture, _ = _components.mixture_of(list(components), eos=cubic)
    slopes = tuple(
        tuple(_components.classic_kij_t_for(names[i], names[j], cubic) for j in range(n))
        for i in range(n)
    )
    mixture = replace(mixture, kij_t=slopes, kij_t_form=_FORMS[form])
    reduced = reduced_parameters(mixture, t_si, p_si)
    warnings.extend(reduced.warnings)
    state = phase_state(
        reduced,
        mixture.effective_kij(t_si),
        list(x),
        liquid=_PHASES[compressed_phase],
    )

    r_t = R * t_si
    return ClassicTPhaseResult(
        z_factor=state.z,
        ln_phi=tuple(state.ln_phi),
        h_res=from_si(state.h_dep_rt * r_t, "J/mol"),
        s_res=from_si(state.s_dep_r * R, "J/(mol*K)"),
        cp_res=from_si(state.cp_dep_r * R, "J/(mol*K)"),
        molar_volume=from_si(state.z * r_t / p_si, "m**3/mol"),
        warnings=tuple(warnings),
    )
