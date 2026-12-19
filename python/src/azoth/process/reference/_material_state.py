"""Phase-inventory material states for the process models.

The Python twin of ``crates/azoth-process/src/material_state.rs`` and the shared
multiphase PH temperature in ``crates/azoth-eos/src/multiphase_ph_flash.rs``.
"""

from __future__ import annotations

import copy
import dataclasses
import math
from dataclasses import dataclass
from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.result import Phase
from azoth.core.units import from_si
from azoth.eos import components as _components
from azoth.eos.reference._association import RDF_CHAPMAN
from azoth.eos.reference._mixture_state import (
    phase_state,
    phase_state_at,
    reduced_parameters,
)
from azoth.eos.reference.hydrate_inhibitor_wt import GAS, phase_label
from azoth.eos.reference.molar_enthalpy_entropy import molar_enthalpy_entropy
from azoth.eos.reference.ph_flash import ph_flash
from azoth.eos.reference.pt_flash import pt_flash
from azoth.eos.reference.tp_multiflash import tp_multiflash

PACKAGES = ("classic_srk", "statoil_cpa")


@dataclass
class PhaseInventory:
    amounts: list[float]
    composition: list[float]
    beta: float
    kind: str
    status: str = "equilibrium"
    compressibility: float | None = None


@dataclass
class MaterialState:
    package: str
    components: list[str]
    phases: list[PhaseInventory]
    temperature: float
    pressure: float

    def clone(self) -> MaterialState:
        return copy.deepcopy(self)

    def mixture(self) -> tuple[Any, Any]:
        return mixture_for(self.package, self.components)

    def component_index(self, name: str) -> int | None:
        key = name.strip().lower()
        for index, component in enumerate(self.components):
            if component.lower() == key:
                return index
        return None

    def total_moles(self) -> float:
        return sum(sum(phase.amounts) for phase in self.phases)

    def phase_moles(self, index: int) -> float:
        return sum(self.phases[index].amounts)

    def phase_composition(self, index: int) -> list[float]:
        return list(self.phases[index].composition)

    def component_total(self, index: int) -> float:
        return sum(phase.amounts[index] for phase in self.phases)

    def add_component_to_phase(self, phase_index: int, component: int, delta: float) -> None:
        if not math.isfinite(delta):
            raise InvalidInputError("delta", "a component transfer must be finite")
        phase = self.phases[phase_index]
        value = phase.amounts[component] + delta
        if not math.isfinite(value) or value < 0.0:
            raise InvalidInputError(
                "delta",
                f"phase {phase_index} component {component} would become {value} mol",
            )
        phase.amounts[component] = value

    def transfer_component(
        self, from_phase: int, to_phase: int, component: int, delta: float
    ) -> None:
        if not math.isfinite(delta) or delta < 0.0:
            raise InvalidInputError("delta", "a transfer amount must be finite and non-negative")
        available = self.phases[from_phase].amounts[component]
        if delta > available:
            raise InvalidInputError(
                "delta",
                f"transfer {delta} mol exceeds the {available} mol in phase {from_phase}",
            )
        if from_phase != to_phase:
            self.add_component_to_phase(from_phase, component, -delta)
            self.add_component_to_phase(to_phase, component, delta)

    def recompute_compositions(self) -> None:
        for phase in self.phases:
            total = sum(phase.amounts)
            if total > 0.0:
                phase.composition = [value / total for value in phase.amounts]
            else:
                phase.composition = [0.0] * len(self.components)
            phase.compressibility = None

    def recompute_phase_fractions(self) -> None:
        total = self.total_moles()
        if total == 0.0:
            for phase in self.phases:
                phase.beta = 0.0
            return
        for phase in self.phases:
            phase.beta = sum(phase.amounts) / total
            phase.compressibility = None

    def _phase_state(self, index: int) -> tuple[Any, Any, Any]:
        mixture, ideal_gas = self.mixture()
        reduced = reduced_parameters(mixture, self.temperature, self.pressure)
        phase = self.phases[index]
        composition = list(phase.composition)
        kij = mixture.phase_kij(reduced, composition)
        if phase.compressibility is not None:
            root = phase.compressibility
        else:
            root = phase_state(reduced, kij, composition, liquid=phase.kind != GAS).z
        state = phase_state_at(reduced, kij, composition, root)
        return mixture, ideal_gas, (reduced, composition, state)

    def phase_enthalpy(self, index: int) -> float:
        mixture, ideal_gas, (_, composition, state) = self._phase_state(index)
        result = molar_enthalpy_entropy(
            mixture,
            ideal_gas,
            from_si(self.temperature, "K"),
            from_si(self.pressure, "Pa"),
            composition,
            state.z,
        )
        return float(result.h.to_base_units().magnitude)

    def phase_fugacity_coefficients(self, index: int) -> list[float]:
        _, _, (_, _, state) = self._phase_state(index)
        return [math.exp(value) for value in state.ln_phi]

    def total_enthalpy(self) -> float:
        total = 0.0
        for index in range(len(self.phases)):
            total += self.phase_moles(index) * self.phase_enthalpy(index)
        return total

    def phase_heat_capacity(self, index: int) -> float:
        mixture, ideal_gas, (_, composition, state) = self._phase_state(index)
        result = molar_enthalpy_entropy(
            mixture,
            ideal_gas,
            from_si(self.temperature, "K"),
            from_si(self.pressure, "Pa"),
            composition,
            state.z,
        )
        return float(result.cp.to_base_units().magnitude)

    def total_heat_capacity(self) -> float:
        return sum(
            self.phase_moles(index) * self.phase_heat_capacity(index)
            for index in range(len(self.phases))
        )

    def extract_phase(self, index: int) -> MaterialState:
        phase = copy.deepcopy(self.phases[index])
        phase.beta = 1.0
        return MaterialState(
            package=self.package,
            components=list(self.components),
            phases=[phase],
            temperature=self.temperature,
            pressure=self.pressure,
        )

    @classmethod
    def from_flash_result(
        cls,
        package: str,
        components: list[str],
        temperature: float,
        pressure: float,
        total_moles: float,
        flash: Any,
        kinds: list[str],
    ) -> MaterialState:
        phases = [
            PhaseInventory(
                amounts=[
                    value * flash.phase_fractions[index] * total_moles for value in flash.x[index]
                ],
                composition=list(flash.x[index]),
                beta=flash.phase_fractions[index],
                kind=kinds[index],
                compressibility=flash.z_factor[index],
            )
            for index in range(flash.phase_count)
        ]
        return cls(
            package=package,
            components=list(components),
            phases=phases,
            temperature=temperature,
            pressure=pressure,
        )


def mixture_for(package: str, components: list[str]) -> tuple[Any, Any]:
    if package not in PACKAGES:
        raise InvalidInputError(
            "fluid_package",
            f"{package!r} is not a fluid package; use 'classic_srk' or 'statoil_cpa'",
        )
    if package == "classic_srk":
        return _components.mixture_of(list(components), eos="srk")
    mixture, ideal_gas = _components.mixture_of(list(components), eos="srk", associating=True)
    mixture = dataclasses.replace(mixture, rdf_form=RDF_CHAPMAN, cpa_alpha="statoil")
    return mixture, ideal_gas


def flash_tp_multiphase(
    package: str,
    components: list[str],
    temperature: float,
    pressure: float,
    total_moles: float,
    z: list[float],
) -> MaterialState:
    mixture, _ = mixture_for(package, components)
    reduced = reduced_parameters(mixture, temperature, pressure)
    flash = tp_multiflash(mixture, from_si(temperature, "K"), from_si(pressure, "Pa"), list(z))
    kinds = [
        phase_label(mixture, reduced, list(flash.x[index]), flash.z_factor[index])
        for index in range(flash.phase_count)
    ]
    return MaterialState.from_flash_result(
        package, components, temperature, pressure, total_moles, flash, kinds
    )


def _single_state(
    package: str,
    components: list[str],
    temperature: float,
    pressure: float,
    total_moles: float,
    composition: list[float],
    compressibility: float,
    kind: str,
) -> MaterialState:
    return MaterialState(
        package=package,
        components=list(components),
        phases=[
            PhaseInventory(
                amounts=[value * total_moles for value in composition],
                composition=list(composition),
                beta=1.0,
                kind=kind,
                compressibility=compressibility,
            )
        ],
        temperature=temperature,
        pressure=pressure,
    )


def _two_phase_state(
    package: str,
    components: list[str],
    mixture: Any,
    reduced: Any,
    temperature: float,
    pressure: float,
    total_moles: float,
    phase: Any,
    x: list[float],
    y: list[float],
    vapour_fraction: float | None,
    z_liquid: float,
    z_vapour: float,
    feed_z: list[float],
) -> MaterialState | None:
    if phase == Phase.TWO_PHASE:
        if vapour_fraction is None:
            raise InvalidInputError("flash", "a two-phase split reported no vapour fraction")
        beta = float(vapour_fraction)
        vapour_kind = phase_label(mixture, reduced, list(y), z_vapour)
        liquid_kind = phase_label(mixture, reduced, list(x), z_liquid)
        return MaterialState(
            package=package,
            components=list(components),
            phases=[
                PhaseInventory(
                    amounts=[value * beta * total_moles for value in y],
                    composition=list(y),
                    beta=beta,
                    kind=vapour_kind,
                    compressibility=z_vapour,
                ),
                PhaseInventory(
                    amounts=[value * (1.0 - beta) * total_moles for value in x],
                    composition=list(x),
                    beta=1.0 - beta,
                    kind=liquid_kind,
                    compressibility=z_liquid,
                ),
            ],
            temperature=temperature,
            pressure=pressure,
        )
    if phase == Phase.ALL_VAPOUR:
        kij = mixture.phase_kij(reduced, list(feed_z))
        root = phase_state(reduced, kij, list(feed_z), liquid=False).z
        kind = phase_label(mixture, reduced, list(feed_z), root)
        return _single_state(
            package, components, temperature, pressure, total_moles, feed_z, root, kind
        )
    if phase == Phase.ALL_LIQUID:
        kij = mixture.phase_kij(reduced, list(feed_z))
        root = phase_state(reduced, kij, list(feed_z), liquid=True).z
        kind = phase_label(mixture, reduced, list(feed_z), root)
        return _single_state(
            package, components, temperature, pressure, total_moles, feed_z, root, kind
        )
    return None


def flash_tp_two_phase(
    package: str,
    components: list[str],
    temperature: float,
    pressure: float,
    total_moles: float,
    z: list[float],
) -> MaterialState:
    mixture, _ = mixture_for(package, components)
    reduced = reduced_parameters(mixture, temperature, pressure)
    flash = pt_flash(mixture, from_si(temperature, "K"), from_si(pressure, "Pa"), list(z))
    state = _two_phase_state(
        package,
        components,
        mixture,
        reduced,
        temperature,
        pressure,
        total_moles,
        flash.phase,
        list(flash.x),
        list(flash.y),
        flash.vapour_fraction,
        flash.z_liquid,
        flash.z_vapour,
        list(z),
    )
    if state is not None:
        return state
    return flash_tp_multiphase(package, components, temperature, pressure, total_moles, z)


def flash_ph_two_phase(
    package: str,
    components: list[str],
    pressure: float,
    target: float,
    total_moles: float,
    z: list[float],
) -> MaterialState:
    mixture, ideal_gas = mixture_for(package, components)
    result = ph_flash(
        mixture,
        ideal_gas,
        from_si(pressure, "Pa"),
        from_si(target, "J/mol"),
        list(z),
    )
    temperature = float(result.T.to("K").magnitude)
    reduced = reduced_parameters(mixture, temperature, pressure)
    state = _two_phase_state(
        package,
        components,
        mixture,
        reduced,
        temperature,
        pressure,
        total_moles,
        result.phase,
        list(result.x),
        list(result.y),
        result.vapour_fraction,
        result.z_liquid,
        result.z_vapour,
        list(z),
    )
    if state is not None:
        return state
    return flash_tp_multiphase(package, components, temperature, pressure, total_moles, z)


def _multiphase_evaluate(
    mixture: Any,
    ideal_gas: Any,
    pressure: float,
    z: list[float],
    temperature: float,
) -> tuple[float, float, Any]:
    flash = tp_multiflash(mixture, from_si(temperature, "K"), from_si(pressure, "Pa"), list(z))
    enthalpy = 0.0
    heat_capacity = 0.0
    for index in range(flash.phase_count):
        state = molar_enthalpy_entropy(
            mixture,
            ideal_gas,
            from_si(temperature, "K"),
            from_si(pressure, "Pa"),
            list(flash.x[index]),
            flash.z_factor[index],
        )
        fraction = flash.phase_fractions[index]
        enthalpy += fraction * float(state.h.to_base_units().magnitude)
        heat_capacity += fraction * float(state.cp.to_base_units().magnitude)
    return enthalpy, heat_capacity, flash


def _multiphase_ph_state(
    mixture: Any,
    ideal_gas: Any,
    pressure: float,
    target: float,
    z: list[float],
    *,
    start_temperature: float | None = None,
    start_enthalpy: float | None = None,
    start_heat_capacity: float | None = None,
) -> tuple[float, Any]:
    scale = abs(target) if target != 0.0 else 1.0
    if start_temperature is not None and start_enthalpy is not None:
        temperature = start_temperature
        value = start_enthalpy
        heat_capacity = start_heat_capacity or 100.0
        flash = None
    else:
        seed = ph_flash(
            mixture,
            ideal_gas,
            from_si(pressure, "Pa"),
            from_si(target, "J/mol"),
            list(z),
        )
        temperature = float(seed.T.to("K").magnitude)
        value, heat_capacity, flash = _multiphase_evaluate(
            mixture, ideal_gas, pressure, z, temperature
        )

    iterations = 1
    error = 1.0
    error_old = 1.0e10
    factor = 0.8
    correct_factor = True
    retries = 0
    previous_inverse_temperature: float | None = None
    previous_residual: float | None = None
    best_error = math.inf
    without_improvement = 0

    while True:
        if abs(error) > abs(error_old) and factor > 0.1 and correct_factor:
            factor *= 0.5
        elif abs(error) < abs(error_old) and correct_factor:
            factor = iterations / (iterations + 1.0)
        iterations += 1

        old_inverse = 1.0 / temperature
        residual = (value - target) / scale
        derivative = -temperature * temperature * heat_capacity / scale
        if not math.isfinite(derivative) or derivative == 0.0:
            derivative = -temperature * temperature * 100.0 / scale
        correction = factor * residual / derivative
        if (
            previous_residual is not None
            and previous_inverse_temperature is not None
            and old_inverse != previous_inverse_temperature
            and abs(residual) < abs(previous_residual)
        ):
            secant = (residual - previous_residual) / (old_inverse - previous_inverse_temperature)
            if math.isfinite(secant) and secant < 0.0:
                ratio = secant / derivative
                if 0.1 <= ratio <= 10.0:
                    correction = residual / secant
        previous_inverse_temperature = old_inverse
        previous_residual = residual

        new_inverse = old_inverse - correction
        if not math.isfinite(new_inverse) or new_inverse <= 0.0:
            candidate = temperature + 10.0 if residual < 0.0 else max(temperature - 10.0, 0.1)
            correct_factor = False
        else:
            candidate = 1.0 / new_inverse
            if not math.isfinite(candidate) or candidate <= 0.0:
                candidate = max(temperature - 10.0, 0.1)
                correct_factor = False
            elif abs(temperature - candidate) > 10.0:
                candidate = temperature - math.copysign(10.0, temperature - candidate)
                correct_factor = False
            else:
                correct_factor = True
        candidate = min(max(candidate, 0.1), 1.0e10)

        while True:
            try:
                new_value, new_cp, new_flash = _multiphase_evaluate(
                    mixture, ideal_gas, pressure, z, candidate
                )
                break
            except Exception:
                retries += 1
                if retries > 15:
                    raise
                candidate = 0.5 * (candidate + temperature)
                if abs(candidate - temperature) < 1.0e-9:
                    raise

        temperature = candidate
        value = new_value
        heat_capacity = new_cp
        flash = new_flash
        error_old = error
        error = abs((value - target) / scale)

        if error + error_old <= 1.0e-8 and iterations >= 3:
            break
        if error < best_error:
            best_error = error
            without_improvement = 0
        else:
            without_improvement += 1
        if without_improvement >= 15 and error < 1.0e-6:
            break
        if iterations >= 200:
            break

    if flash is None:
        value, heat_capacity, flash = _multiphase_evaluate(
            mixture, ideal_gas, pressure, z, temperature
        )
    return temperature, flash


def multiphase_ph_temperature(
    mixture: Any,
    ideal_gas: Any,
    pressure: float,
    target: float,
    z: list[float],
) -> float:
    temperature, _ = _multiphase_ph_state(mixture, ideal_gas, pressure, target, list(z))
    return temperature


def flash_ph_multiphase(
    package: str,
    components: list[str],
    pressure: float,
    target: float,
    total_moles: float,
    z: list[float],
    start_state: MaterialState | None = None,
) -> MaterialState:
    mixture, ideal_gas = mixture_for(package, components)
    start_temperature = None if start_state is None else start_state.temperature
    start_enthalpy = None
    start_heat_capacity = None
    if start_state is not None:
        total = start_state.total_moles()
        start_enthalpy = start_state.total_enthalpy() / total
        start_heat_capacity = start_state.total_heat_capacity() / total
    temperature, flash = _multiphase_ph_state(
        mixture,
        ideal_gas,
        pressure,
        target,
        list(z),
        start_temperature=start_temperature,
        start_enthalpy=start_enthalpy,
        start_heat_capacity=start_heat_capacity,
    )
    reduced = reduced_parameters(mixture, temperature, pressure)
    kinds = [
        phase_label(mixture, reduced, list(flash.x[index]), flash.z_factor[index])
        for index in range(flash.phase_count)
    ]
    return MaterialState.from_flash_result(
        package, components, temperature, pressure, total_moles, flash, kinds
    )
