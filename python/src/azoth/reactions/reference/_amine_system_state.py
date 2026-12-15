"""The ``AmineSystem`` builder slate shared by the flash and bubble-point accessors."""

from __future__ import annotations

from dataclasses import dataclass

from azoth.core.units import Q
from azoth.core.warnings import Warning
from azoth.eos.reference.amine_system import amine_system as _builder


@dataclass(frozen=True, slots=True)
class AmineSystemState:
    components: tuple[str, ...]
    moles: tuple[Q, ...]
    temperature: Q
    pressure: Q
    warnings: tuple[Warning, ...]


def amine_system_state(
    amine_type: str,
    temperature: Q | None,
    pressure: Q | None,
    amine_mass_fraction: float | None,
    co2_loading: float | None,
    h2s_loading: float | None,
    piperazine_mass_fraction: float | None,
) -> AmineSystemState:
    built = _builder(
        amine_type,
        temperature=temperature,
        pressure=pressure,
        amine_mass_fraction=amine_mass_fraction,
        co2_loading=co2_loading,
        h2s_loading=h2s_loading,
        piperazine_mass_fraction=piperazine_mass_fraction,
    )
    return AmineSystemState(
        components=built.components,
        moles=built.component_moles,
        temperature=built.temperature,
        pressure=built.pressure,
        warnings=built.warnings,
    )
