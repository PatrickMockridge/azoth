"""The Statoil Soave-Redlich-Kwong CPA phase state, the pure-Python reference."""

from __future__ import annotations

from azoth.core.result import SrkCpaStatoilPhaseResult
from azoth.core.units import Q, ureg
from azoth.eos.reference._cpa_phase import cpa_phase

MODEL_ID = "eos.srk_cpa_statoil_phase"


def srk_cpa_statoil_phase(
    components: list[str],
    T: Q,
    P: Q,
    z: list[float],
    compressed_phase: str,
) -> SrkCpaStatoilPhaseResult:
    """One Statoil SRK-CPA phase's state at a temperature, pressure and composition."""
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
    )
    return SrkCpaStatoilPhaseResult(
        z_factor=state.z_factor,
        ln_phi=state.ln_phi,
        h_res=ureg.Quantity(state.h_res, "J/mol"),
        s_res=ureg.Quantity(state.s_res, "J/(mol*K)"),
        warnings=state.warnings,
    )


__all__ = ["srk_cpa_statoil_phase"]
