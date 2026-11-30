"""``eos.tst_phase`` - the Twu-Sim-Tassone phase state.

Spec: ``specs/models/eos/tst_phase.toml``. NeqSim's ``PhaseTSTEos`` is Peng-Robinson's
geometry with Soave's rounded Omega pair and Twu's alpha. Its ``uEOS``/``wEOS`` fields
are assigned but never read in arithmetic; the Rackett correction on ``ComponentTST``
is not read by the phase volume either.
"""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import replace
from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import TstPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.components import mixture_of
from azoth.eos.cubic import TST
from azoth.eos.reference._association import R
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

MODEL_ID = "eos.tst_phase"
_PHASES = {"liquid": True, "vapour": False}


def _spec() -> dict[str, Any]:
    from azoth import _models_gen

    return _models_gen.model(MODEL_ID)


def tst_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> TstPhaseResult:
    """One TST phase's state.

    Args:
        components: the fluid's substances, by name.
        T: absolute temperature.
        P: absolute pressure.
        x: the phase's mole fractions, checked rather than renormalised.
        compressed_phase: ``"liquid"`` or ``"vapour"``, which root to choose.

    Raises:
        InvalidInputError: for an unknown name or ion, a composition of the wrong
            length or sum, or a root spelling the model does not have.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
    """
    spec = _spec()
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks_for(spec).on_input, {"T": t_si, "P": p_si}.get, warnings)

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

    # The class takes the classic cubic kij matrix and Twu's alpha; its cubic is TST.
    mixture, _ = mixture_of(list(components), eos="srk", alpha="twu")
    mixture = replace(mixture, cubic=TST)
    reduced = reduced_parameters(mixture, t_si, p_si)
    warnings.extend(reduced.warnings)
    state = phase_state(
        reduced,
        mixture.effective_kij(t_si),
        list(x),
        liquid=_PHASES[compressed_phase],
    )

    r_t = R * t_si
    return TstPhaseResult(
        z_factor=state.z,
        ln_phi=tuple(state.ln_phi),
        h_res=from_si(state.h_dep_rt * r_t, "J/mol"),
        s_res=from_si(state.s_dep_r * R, "J/(mol*K)"),
        cp_res=from_si(state.cp_dep_r * R, "J/(mol*K)"),
        molar_volume=from_si(state.z * r_t / p_si, "m**3/mol"),
        warnings=tuple(warnings),
    )
