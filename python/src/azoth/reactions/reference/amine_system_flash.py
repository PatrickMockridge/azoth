"""``reactions.amine_system_flash`` - ``AmineSystem.runTPflash`` on the coupled slate.

Spec: ``specs/models/reactions/amine_system_flash.toml``. Python twin of
``crates/azoth-reactions/src/amine_system_flash.rs``.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.result import AmineSystemFlashResult
from azoth.core.units import Q
from azoth.core.warnings import Warning
from azoth.reactions.reference import _unported
from azoth.reactions.reference._amine_system_state import amine_system_state
from azoth.reactions.reference.amine_electrolyte_tp_flash import (
    amine_electrolyte_tp_flash,
)

MODEL_ID = "reactions.amine_system_flash"
CHEMISTRY_SUPPORTED = "mdea_co2_water"


def _spec() -> dict[str, object]:
    return _models_gen.model(MODEL_ID)


def validate_configuration(
    amine_type: str,
    h2s_loading: float | None,
    piperazine_mass_fraction: float | None,
) -> None:
    if amine_type == "mdea":
        pass
    elif amine_type == "mea":
        raise _unported.refuse("amine_type=mea")
    elif amine_type == "dea":
        raise _unported.refuse("amine_type=dea")
    elif amine_type == "amdea":
        raise _unported.refuse("amine_type=amdea")
    else:
        raise InvalidInputError(
            "amine_type",
            f"{amine_type} is not one of mea, dea, mdea or amdea",
        )
    if h2s_loading is not None:
        raise _unported.refuse("h2s_loading@amine_type=mdea")
    if piperazine_mass_fraction is not None:
        raise _unported.refuse("piperazine_mass_fraction@amine_type=mdea")


def amine_system_flash(
    amine_type: str,
    temperature: Q | None = None,
    pressure: Q | None = None,
    amine_mass_fraction: float | None = None,
    co2_loading: float | None = None,
    h2s_loading: float | None = None,
    piperazine_mass_fraction: float | None = None,
) -> AmineSystemFlashResult:
    """The ``AmineSystem.runTPflash`` state of the closed MDEA/CO2/water slate.

    Raises:
        InvalidInputError: for an unknown amine type, an unsupported configuration,
            or an invalid input shape.
        PropertyUnavailableError: for an unstable phase the screen cannot resolve,
            a second liquid, or an out-of-band pH.
        SolverNotConvergedError: when the coupled loop or a screen does not settle.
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
    flashed = amine_electrolyte_tp_flash(
        CHEMISTRY_SUPPORTED,
        list(state.components),
        list(state.moles),
        state.temperature,
        state.pressure,
    )
    warnings: list[Warning] = list(state.warnings)
    warnings.extend(flashed.warnings)
    return AmineSystemFlashResult(
        phase_count=flashed.phase_count,
        phase_type=flashed.phase_type,
        phase_fractions=flashed.phase_fractions,
        phase_moles=flashed.phase_moles,
        phase_composition=flashed.phase_composition,
        vapour_fraction=flashed.vapour_fraction,
        aqueous_ph=flashed.aqueous_ph,
        molar_enthalpy=flashed.molar_enthalpy,
        max_log_fugacity_residual=flashed.max_log_fugacity_residual,
        max_reaction_log_residual=flashed.max_reaction_log_residual,
        max_element_residual=flashed.max_element_residual,
        max_charge_moles=flashed.max_charge_moles,
        iterations=flashed.iterations,
        warnings=tuple(warnings),
    )


__all__ = ["amine_system_flash"]
