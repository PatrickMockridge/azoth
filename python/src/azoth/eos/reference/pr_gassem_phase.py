"""``eos.pr_gassem_phase`` - ``SystemPrGassemEos``'s phase state.

Spec: ``specs/models/eos/pr_gassem_phase.toml``. Term 8 is
``AttractiveTermPrGassem2001``; its ``diffdiffalphaT`` is a documented stub.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import PrGassemPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.pr_gassem_phase"


def pr_gassem_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> PrGassemPhaseResult:
    """One ``SystemPrGassemEos`` phase's state."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, PrGassemPhaseResult, "pr", "gassem2001", components, T, P, x, compressed_phase
    )
