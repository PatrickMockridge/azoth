"""``eos.srk_twucoon_phase`` - ``SystemSrkTwuCoonEos``'s phase state.

Spec: ``specs/models/eos/srk_twucoon_phase.toml``. Term 11 is
``AttractiveTermTwuCoon``, whose ``m`` is the acentric factor.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import SrkTwuCoonPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.srk_twucoon_phase"


def srk_twucoon_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> SrkTwuCoonPhaseResult:
    """One ``SystemSrkTwuCoonEos`` phase's state."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, SrkTwuCoonPhaseResult, "srk", "twucoon", components, T, P, x, compressed_phase
    )
