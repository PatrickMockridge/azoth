"""``reactions.amine_system_bubble_point`` - ``AmineSystem.calcBubblePointPressure``.

Spec: ``specs/models/reactions/amine_system_bubble_point.toml``. Python twin of
``crates/azoth-reactions/src/amine_system_bubble_point.rs``.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.errors import (
    InvalidInputError,
    PropertyUnavailableError,
    SolverNotConvergedError,
)
from azoth.core.result import AmineSystemBubblePointResult
from azoth.core.units import Q, from_si
from azoth.core.warnings import Warning
from azoth.reactions.reference._amine_system_state import amine_system_state
from azoth.reactions.reference.amine_electrolyte_bubble_pressure import (
    amine_electrolyte_bubble_pressure,
)
from azoth.reactions.reference.amine_system_flash import validate_configuration

MODEL_ID = "reactions.amine_system_bubble_point"
CHEMISTRY_SUPPORTED = "mdea_co2_water"


def _spec() -> dict[str, object]:
    return _models_gen.model(MODEL_ID)


def _optional_pressure(value: Q | None) -> Q | None:
    if value is None:
        return None
    return from_si(float(value.to("Pa").magnitude), "Pa")


def amine_system_bubble_point(
    amine_type: str,
    temperature: Q | None = None,
    pressure: Q | None = None,
    amine_mass_fraction: float | None = None,
    co2_loading: float | None = None,
    h2s_loading: float | None = None,
    piperazine_mass_fraction: float | None = None,
) -> AmineSystemBubblePointResult:
    """The bubble point and rigorous CO2 partial pressure of the closed slate.

    Raises:
        InvalidInputError: for an unknown amine type, an unsupported configuration,
            or an invalid input shape.
        OutOfRangeError: from the declared input ranges.
    """
    validate_configuration(amine_type, h2s_loading, piperazine_mass_fraction)
    state = amine_system_state(
        amine_type,
        temperature,
        pressure,
        amine_mass_fraction,
        co2_loading,
        h2s_loading,
        piperazine_mass_fraction,
    )
    try:
        result = amine_electrolyte_bubble_pressure(
            CHEMISTRY_SUPPORTED,
            list(state.components),
            list(state.moles),
            state.temperature,
        )
    except (PropertyUnavailableError, SolverNotConvergedError):
        return AmineSystemBubblePointResult(
            bubble_pressure=None,
            co2_partial_pressure_rigorous=None,
            warnings=tuple(state.warnings),
        )
    try:
        co2 = state.components.index("CO2")
    except ValueError as exc:
        raise InvalidInputError("components", "the slate does not carry `CO2`") from exc
    pressure_pa = float(result.bubble_pressure.to("Pa").magnitude)
    co2_pressure = pressure_pa * float(result.incipient_vapour_composition[co2])
    warnings: list[Warning] = list(state.warnings)
    warnings.extend(result.warnings)
    return AmineSystemBubblePointResult(
        bubble_pressure=_optional_pressure(result.bubble_pressure),
        co2_partial_pressure_rigorous=from_si(co2_pressure, "Pa"),
        warnings=tuple(warnings),
    )


__all__ = ["amine_system_bubble_point"]
