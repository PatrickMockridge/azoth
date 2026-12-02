"""``eos.pr_volcor_phase`` - ``PhasePrEosvolcor``'s translated-volume state.

Spec: ``specs/models/eos/pr_volcor_phase.toml``. ``c_i`` is
``ComponentPRvolcor.getVolumeCorrection``; PR's translation is negative on most
components.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import PrVolcorPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._volcor_phase import volcor_result

MODEL_ID = "eos.pr_volcor_phase"


def pr_volcor_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> PrVolcorPhaseResult:
    """One ``SystemPrEosvolcor`` phase's state."""
    return volcor_result(  # type: ignore[no-any-return]
        MODEL_ID,
        PrVolcorPhaseResult,
        "pr",
        "volume_shift",
        components,
        T,
        P,
        x,
        compressed_phase,
    )
