"""``eos.srk_matcop_phase`` - ``SystemSrkMathiasCopeman``'s phase state.

Spec: ``specs/models/eos/srk_matcop_phase.toml``. Term 4 is ``AttractiveTermMatCop``
over ``MC1..3`` - the same term ``eos.psrk_phase`` carries.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import SrkMatcopPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.srk_matcop_phase"


def srk_matcop_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> SrkMatcopPhaseResult:
    """One ``SystemSrkMathiasCopeman`` phase's state."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, SrkMatcopPhaseResult, "srk", "matcop", components, T, P, x, compressed_phase
    )
