"""The simplified Soave-Redlich-Kwong CPA phase state, the pure-Python reference."""

from __future__ import annotations

from azoth.core.result import SrkCpaSimplifiedPhaseResult
from azoth.core.units import Q, ureg
from azoth.eos.reference._cpa_phase import cpa_phase

MODEL_ID = "eos.srk_cpa_simplified_phase"


def srk_cpa_simplified_phase(
    components: list[str],
    T: Q,
    P: Q,
    z: list[float],
    compressed_phase: str,
) -> SrkCpaSimplifiedPhaseResult:
    """One simplified SRK-CPA phase's state at a temperature, pressure and composition."""
    state = cpa_phase(
        MODEL_ID,
        "srk",
        components,
        T,
        P,
        z,
        compressed_phase,
        rdf_form="chapman",
    )
    return SrkCpaSimplifiedPhaseResult(
        z_factor=state.z_factor,
        ln_phi=state.ln_phi,
        h_res=ureg.Quantity(state.h_res, "J/mol"),
        s_res=ureg.Quantity(state.s_res, "J/(mol*K)"),
        warnings=state.warnings,
    )


__all__ = ["srk_cpa_simplified_phase"]
