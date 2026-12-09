"""``eos.gerg_water_phase`` - ``SystemGERGwaterEos``'s phase state.

Spec: ``specs/models/eos/gerg_water_phase.toml``. Term 10 is ``AttractiveTermGERG``:
water takes the ISO 18453 coefficients and every other component is Peng-Robinson's
Soave form.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result import GergWaterPhaseResult
from azoth.core.units import Q
from azoth.eos.reference._selector_phase import selector_result

MODEL_ID = "eos.gerg_water_phase"


def gerg_water_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> GergWaterPhaseResult:
    """One ``SystemGERGwaterEos`` phase's state at a temperature, pressure and composition."""
    return selector_result(  # type: ignore[no-any-return]
        MODEL_ID, GergWaterPhaseResult, "pr", "gerg_water", components, T, P, x, compressed_phase
    )
