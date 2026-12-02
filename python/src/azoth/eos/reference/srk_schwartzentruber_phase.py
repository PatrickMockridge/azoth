"""``eos.srk_schwartzentruber_phase`` - ``SystemSrkSchwartzentruberEos``'s state.

Spec: ``specs/models/eos/srk_schwartzentruber_phase.toml``. Term 2 is
``AttractiveTermSchwartzentruber`` over the databank's ``schwartzentruber1..3``.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import SrkSchwartzentruberPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.srk_schwartzentruber_phase"


def srk_schwartzentruber_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> SrkSchwartzentruberPhaseResult:
    """One ``SystemSrkSchwartzentruberEos`` phase's state."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID,
        SrkSchwartzentruberPhaseResult,
        "srk",
        "schwartzentruber",
        components,
        T,
        P,
        x,
        compressed_phase,
    )
