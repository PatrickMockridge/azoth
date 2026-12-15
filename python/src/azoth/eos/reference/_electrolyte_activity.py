"""Reference fugacities for the electrolyte-CPA activity coefficients.

The Python twin of ``crates/azoth-eos/src/electrolyte_activity.rs``. ``Phase`` chooses a
pure phase for a ``solvent`` component and a ``1e-10`` mol / ``10`` mol water binary for
everything else, both on the liquid root at the same ``T`` and ``P``.
"""

from __future__ import annotations

from azoth.eos.components import electrolyte_cpa_statoil_mixture_of
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

DILUTE_MOLES = 1.0e-10
SOLVENT_MOLES = 10.0


def pure_log_fugacity(name: str, t_si: float, p_si: float) -> float:
    """``ln phi`` of one component in a phase of itself."""
    fluid, _ = electrolyte_cpa_statoil_mixture_of([name])
    reduced = reduced_parameters(fluid, t_si, p_si)
    state = phase_state(reduced, fluid.effective_kij(t_si), [1.0], liquid=True)
    return state.ln_phi[0]


def infinite_dilute_log_fugacity(name: str, solvent: str, t_si: float, p_si: float) -> float:
    """``ln phi`` of one component at infinite dilution in ``solvent``."""
    total = DILUTE_MOLES + SOLVENT_MOLES
    x = [DILUTE_MOLES / total, SOLVENT_MOLES / total]
    fluid, _ = electrolyte_cpa_statoil_mixture_of([name, solvent])
    reduced = reduced_parameters(fluid, t_si, p_si)
    state = phase_state(reduced, fluid.effective_kij(t_si), x, liquid=True)
    return state.ln_phi[0]
