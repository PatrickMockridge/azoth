"""``eos.srk_volcor_phase`` - ``PhaseSrkEosvolcor``'s translated-volume state.

Spec: ``specs/models/eos/srk_volcor_phase.toml``. ``c_i`` is
``ComponentSrkvolcor.getVolumeCorrection``; the base cubic is translated by ``c_mix``.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import SrkVolcorPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._volcor_phase import volcor_result

MODEL_ID = "eos.srk_volcor_phase"


def srk_volcor_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> SrkVolcorPhaseResult:
    """One ``SystemSrkEosvolcor`` phase's state."""
    return volcor_result(  # type: ignore[no-any-return]
        MODEL_ID,
        SrkVolcorPhaseResult,
        "srk",
        "volume_shift_srk",
        components,
        T,
        P,
        x,
        compressed_phase,
    )
