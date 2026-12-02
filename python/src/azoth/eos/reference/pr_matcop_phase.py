"""``eos.pr_matcop_phase`` - ``SystemPrMathiasCopeman``'s phase state.

Spec: ``specs/models/eos/pr_matcop_phase.toml``. Term 13 reads ``MCPR1..3``, overrides
water and TEG by name, and falls back to Soave above ``Tr = 1``.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import PrMatcopPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.pr_matcop_phase"


def pr_matcop_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> PrMatcopPhaseResult:
    """One ``SystemPrMathiasCopeman`` phase's state."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, PrMatcopPhaseResult, "pr", "matcop_pr", components, T, P, x, compressed_phase
    )
