"""``eos.pr_danesh_phase`` - ``SystemPrDanesh``'s phase state.

Spec: ``specs/models/eos/pr_danesh_phase.toml``. Term 9 scales the Soave ``m`` by 1.21
above the critical temperature.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import PrDaneshPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.pr_danesh_phase"


def pr_danesh_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> PrDaneshPhaseResult:
    """One ``SystemPrDanesh`` phase's state."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, PrDaneshPhaseResult, "pr", "danesh", components, T, P, x, compressed_phase
    )
