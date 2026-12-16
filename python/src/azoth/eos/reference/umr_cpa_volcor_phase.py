"""The volume-translated UMR-CPA phase state, the pure-Python reference.

The second, independent expression of the physics the Rust
``azoth_eos::umr_cpa_volcor_phase`` computes: a Peng-Robinson cubic whose attraction is
mixed by the UMR universal rule over the UNIFAC-UMR-PRU activity coefficients, with a
consistent per-component Peneloux translation in the cubic Helmholtz primitives and the
Wertheim association contribution on the translated molar volume.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import UmrCpaVolcorPhaseResult
from azoth.core.units import Q, input_to_si, ureg
from azoth.core.warnings import Warning
from azoth.eos.components import umr_cpa_volcor_mixture_of
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

MODEL_ID = "eos.umr_cpa_volcor_phase"

#: NeqSim's gas constant, in J/(mol*K).
R = 8.3144621

_PHASES = {"liquid": True, "vapour": False, "vapor": False}


def umr_cpa_volcor_phase(
    components: list[str],
    T: Q,
    P: Q,
    z: Sequence[float],
    compressed_phase: str,
) -> UmrCpaVolcorPhaseResult:
    """One volume-translated UMR-CPA phase's state at T, P and composition."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    if len(components) != len(z):
        raise InvalidInputError(
            "z", f"{len(components)} components but {len(z)} fractions; the two must match"
        )
    total = sum(z)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the mole fractions sum to {total}, not to one. Renormalising them here "
            "would make a composition error invisible in every number downstream, so "
            "it is refused instead",
        )
    if compressed_phase not in _PHASES:
        raise InvalidInputError(
            "compressed_phase",
            f"is {compressed_phase!r}; the roots this model has are {sorted(_PHASES)}",
        )

    fluid, _ = umr_cpa_volcor_mixture_of(list(components))
    reduced = reduced_parameters(fluid, t_si, p_si)
    warnings.extend(reduced.warnings)
    state = phase_state(
        reduced, fluid.effective_kij(reduced.t_kelvin), list(z), liquid=_PHASES[compressed_phase]
    )

    r_t = R * t_si
    translation = sum(
        value * shift for value, shift in zip(z, fluid.volume_translation, strict=True)
    )
    return UmrCpaVolcorPhaseResult(
        z_factor=state.z,
        ln_phi=tuple(state.ln_phi),
        h_res=ureg.Quantity(state.h_dep_rt * r_t, "J/mol"),
        s_res=ureg.Quantity(state.s_dep_r * R, "J/(mol*K)"),
        molar_volume=ureg.Quantity(state.z * r_t / p_si, "m**3/mol"),
        translation=ureg.Quantity(translation, "m**3/mol"),
        warnings=tuple(warnings),
    )


__all__ = ["umr_cpa_volcor_phase"]
