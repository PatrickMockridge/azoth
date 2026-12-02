"""The translated-volume phase state shared by the two volcor mirrors.

``PhaseSrkEosvolcor`` and ``PhasePrEosvolcor`` write the base cubic in ``u = v + C/n``;
on the databank path ``Ci = c_i``, ``Cij = 0`` and ``CT = CTT = 0``, so the state is the
base state translated by ``c_mix = sum x_i c_i`` - see ``crates/azoth-eos/src/
volcor_phase.rs`` for the behaviour table and the probe that checks it.
"""

from __future__ import annotations

from collections.abc import Sequence
from typing import Any

from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.components import mixture_of
from azoth.eos.reference._association import R
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

_PHASES = {"liquid": True, "vapour": False}


def volcor_result(
    model_id: str,
    result_type: Any,
    eos: str,
    shift_field: str,
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> Any:
    """One translated phase's state, in the model's own result type.

    ``shift_field`` is the component field holding ``c_i`` in ``m**3/mol`` -
    ``volume_shift_srk`` for SRK and ``volume_shift`` for PR.
    """
    from azoth import _models_gen

    spec = _models_gen.model(model_id)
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
        raise InvalidInputError("x", f"the mole fractions sum to {total}, not to one")

    mixture, _ = mixture_of(list(components), eos=eos)
    reduced = reduced_parameters(mixture, t_si, p_si)
    warnings.extend(reduced.warnings)
    state = phase_state(
        reduced,
        mixture.effective_kij(t_si),
        list(x),
        liquid=_PHASES[compressed_phase],
    )

    r_t = R * t_si
    translation = sum(
        xi * getattr(component, shift_field)
        for xi, component in zip(x, mixture.components, strict=True)
    )
    molar_volume = state.z * r_t / p_si - translation
    if not molar_volume > 0.0:
        raise OutOfRangeError(
            "molar_volume",
            molar_volume,
            "the translated molar volume is not positive at this state; the class refuses "
            "a non-positive result",
        )
    return result_type(
        z_factor=p_si * molar_volume / r_t,
        ln_phi=tuple(
            value - p_si * getattr(component, shift_field) / r_t
            for value, component in zip(state.ln_phi, mixture.components, strict=True)
        ),
        h_res=from_si(state.h_dep_rt * r_t - p_si * translation, "J/mol"),
        s_res=from_si(state.s_dep_r * R, "J/(mol*K)"),
        cp_res=from_si(state.cp_dep_r * R, "J/(mol*K)"),
        molar_volume=from_si(molar_volume, "m**3/mol"),
        translation=from_si(translation, "m**3/mol"),
        warnings=tuple(warnings),
    )
