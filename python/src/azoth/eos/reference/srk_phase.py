"""``eos.srk_phase`` - ``SystemSrkEos``'s Soave-Redlich-Kwong phase state.

Spec: ``specs/models/eos/srk_phase.toml``. Term 0 is ``AttractiveTermSrk`` on every
component and ``PhaseSrkEos``; the state is one root of the cubic, no flash.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import SrkPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.srk_phase"


def srk_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> SrkPhaseResult:
    """One ``SystemSrkEos`` phase's state at a temperature, pressure and composition."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, SrkPhaseResult, "srk", "srk", components, T, P, x, compressed_phase
    )
