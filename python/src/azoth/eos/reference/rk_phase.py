"""``eos.rk_phase`` - ``SystemRKEos``'s Redlich-Kwong phase state.

Spec: ``specs/models/eos/rk_phase.toml``. Term 5 is ``AttractiveTermRk`` and the phase
is ``PhaseRK``; the Omega pair is SRK's, so the difference is the alpha alone.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import RkPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.rk_phase"


def rk_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> RkPhaseResult:
    """One ``SystemRKEos`` phase's state."""
    # `RkAlpha` is the cubic's own; the alpha name is not one the registry carries.
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, RkPhaseResult, "rk", "pr", components, T, P, x, compressed_phase
    )
