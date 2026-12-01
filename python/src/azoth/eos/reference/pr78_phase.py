"""``eos.pr78_phase`` - ``SystemPrEos1978``'s Peng-Robinson 1978 phase state.

Spec: ``specs/models/eos/pr78_phase.toml``. Term 6 is ``AttractiveTermPr1978``.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import Pr78PhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.pr78_phase"


def pr78_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> Pr78PhaseResult:
    """One ``SystemPrEos1978`` phase's state at a temperature, pressure and composition."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, Pr78PhaseResult, "pr", "pr78", components, T, P, x, compressed_phase
    )
