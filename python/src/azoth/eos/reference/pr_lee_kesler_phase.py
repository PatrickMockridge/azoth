"""``eos.pr_lee_kesler_phase`` - ``SystemPrLeeKeslerEos``'s phase state.

Spec: ``specs/models/eos/pr_lee_kesler_phase.toml``. Term 1 is plain
``AttractiveTermPr``; the class's own javadoc says the Lee-Kesler enthalpy override is
not implemented.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import PrLeeKeslerPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.pr_lee_kesler_phase"


def pr_lee_kesler_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> PrLeeKeslerPhaseResult:
    """One ``SystemPrLeeKeslerEos`` phase's state."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, PrLeeKeslerPhaseResult, "pr", "pr", components, T, P, x, compressed_phase
    )
