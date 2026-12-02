"""``eos.pr_delft1998_phase`` - ``SystemPrEosDelft1998``'s phase state.

Spec: ``specs/models/eos/pr_delft1998_phase.toml``. Term 7 gives methane a fitted cubic
and every other component the PR78 Soave form. The class's two-argument constructor
never sets term 7; this is the three-argument constructor's equation.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import PrDelft1998PhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.pr_delft1998_phase"


def pr_delft1998_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> PrDelft1998PhaseResult:
    """One ``SystemPrEosDelft1998`` phase's state."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID,
        PrDelft1998PhaseResult,
        "pr",
        "delft1998",
        components,
        T,
        P,
        x,
        compressed_phase,
    )
