"""The site-reduced implicit coupled Statoil SRK-CPA phase state, the pure-Python reference."""

from __future__ import annotations

from azoth.core.result import SrkCpaStatoilFullyImplicitReducedPhaseResult
from azoth.core.units import Q, ureg
from azoth.eos.reference._cpa_phase import cpa_phase

MODEL_ID = "eos.srk_cpa_statoil_fully_implicit_reduced_phase"


def srk_cpa_statoil_fully_implicit_reduced_phase(
    components: list[str],
    T: Q,
    P: Q,
    z: list[float],
    compressed_phase: str,
) -> SrkCpaStatoilFullyImplicitReducedPhaseResult:
    """One site-reduced implicit coupled Statoil SRK-CPA phase's state."""
    state = cpa_phase(
        MODEL_ID,
        "srk",
        components,
        T,
        P,
        z,
        compressed_phase,
        rdf_form="chapman",
        cpa_alpha="statoil",
        site_solver="fully_implicit_reduced",
    )
    return SrkCpaStatoilFullyImplicitReducedPhaseResult(
        z_factor=state.z_factor,
        ln_phi=state.ln_phi,
        h_res=ureg.Quantity(state.h_res, "J/mol"),
        s_res=ureg.Quantity(state.s_res, "J/(mol*K)"),
        warnings=state.warnings,
    )


__all__ = ["srk_cpa_statoil_fully_implicit_reduced_phase"]
