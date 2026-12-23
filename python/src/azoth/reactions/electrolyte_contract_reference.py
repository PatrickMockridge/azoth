"""Declared reference route for the reactive-electrolyte extension.

This module is the **only** place the Python mirror of
``azoth.reactions.electrolyte_contract`` reads azoth's private reference kernels
for electrolyte phase states and reactive databank tables. It is an explicit
extension route, declared in ``specs/extensions/electrolyte_contract.toml``, and
is not a registered calculation boundary. The registered boundary for the
Fürst phase remains ``azoth.eos.furst_electrolyte_phase``; that result carries
only ``z_factor`` and ``ln_phi``, while this extension also needs the caloric
departure from the same Helmholtz evaluation.
"""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass

from azoth.eos.components import furst_mixture_of
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference.pr_molar_volume import MOLAR_GAS_CONSTANT
from azoth.reactions.reference import _tables
from azoth.reactions.reference._rand_solver import R_GAS, ThermoData, standard_potentials

__all__ = [
    "MOLAR_GAS_CONSTANT",
    "R_GAS",
    "FurstReferenceState",
    "ThermoData",
    "element_composition",
    "formation_properties",
    "furst_ideal_cp",
    "furst_phase_state",
    "ionic_charge",
    "standard_potentials",
]


@dataclass(frozen=True)
class FormationRow:
    """One component's formation properties from the declared reference route."""

    gibbs_energy_of_formation: float
    enthalpy_of_formation: float
    absolute_entropy: float


@dataclass(frozen=True)
class FurstReferenceState:
    """The electrolyte phase state from the declared reference route."""

    ln_phi: tuple[float, ...]
    z_factor: float
    h_departure_rt: float
    s_departure_r: float


def ionic_charge(component: str) -> float | None:
    """The component's ionic charge, through the extension reference route."""
    return _tables.ionic_charge(component)


def element_composition(component: str) -> tuple[tuple[str, float], ...] | None:
    """The component's element composition, through the extension reference route."""
    return _tables.element_composition(component)


def formation_properties(component: str) -> FormationRow | None:
    """The component's formation properties, through the extension reference route."""
    row = _tables.formation_properties(component)
    if row is None:
        return None
    return FormationRow(
        gibbs_energy_of_formation=row.gibbs_energy_of_formation,
        enthalpy_of_formation=row.enthalpy_of_formation,
        absolute_entropy=row.absolute_entropy,
    )


def furst_ideal_cp(components: Sequence[str]) -> tuple[tuple[float, ...], ...]:
    """The ideal-gas heat-capacity coefficients from the Fürst mixture builder."""
    _, ideal = furst_mixture_of(list(components))
    return tuple(
        (ideal.cp_a[i], ideal.cp_b[i], ideal.cp_c[i], ideal.cp_d[i], ideal.cp_e[i])
        for i in range(len(components))
    )


def furst_phase_state(
    components: Sequence[str],
    temperature: float,
    pressure: float,
    x: Sequence[float],
    *,
    liquid: bool,
) -> FurstReferenceState:
    """Evaluate one Fürst phase state on the declared extension route."""
    fluid, _ = furst_mixture_of(list(components))
    reduced = reduced_parameters(fluid, temperature, pressure)
    state = phase_state(
        reduced,
        fluid.effective_kij(reduced.t_kelvin),
        list(x),
        liquid=liquid,
    )
    return FurstReferenceState(
        ln_phi=tuple(state.ln_phi),
        z_factor=state.z,
        h_departure_rt=state.h_dep_rt,
        s_departure_r=state.s_dep_r,
    )
