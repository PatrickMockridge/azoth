"""``process.lng_heat_exchanger`` - the brazed aluminium LNG exchanger's run path.

Spec: ``specs/models/process/lng_heat_exchanger.toml``. The Python twin of
``crates/azoth-process/src/kernels/lng_heat_exchanger.rs`` and its model.

``LNGHeatExchanger.run`` calls the parent ``MultiStreamHeatExchanger2.run`` for the outlet
temperatures and then ``computeRigorousZoneData``. Both are reproduced: the one- and
two-unknown outlet solves on the parent's linear composite curves, then the boundary
flashes, the mass-weighted curves, the per-zone MITA/UA/exergy/freeze/gradient, adaptive
refinement, the Manglik-Bergles j/f with the Lockhart-Martinelli multiplier, ``sizeCore``,
the cool-down transient and ``assessMercuryRisk``.

Internally the class's own units are kept - Celsius, bara and kW - so the literals
(-56.6 C, 0.01 bara, 1e-3 kW) are its own; the result crosses in SI. The parent's random
restart is not carried: a deterministic midpoint restart replaces it, and where that
cannot meet the approach the best energy-balanced state is returned as ``FALLBACK``.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass, field
from itertools import pairwise
from typing import Any

import pint

from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import (
    LngHeatExchangerResult,
    LngStreamRow,
    LngTransientRow,
    LngZoneRow,
    Phase,
)
from azoth.core.units import Q, from_si, input_records_to_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.components import mixture_of
from azoth.eos.reference._entropy_state import molar_mass_of
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference.molar_enthalpy_entropy import molar_enthalpy_entropy
from azoth.eos.reference.pt_flash import pt_flash
from azoth.eos.reference.viscosity import viscosity

MODEL_ID = "process.lng_heat_exchanger"

SOLVER_TOLERANCE = 1.0e-3
MAX_ITERATIONS = 1000
JACOBIAN_DELTA = 1.0e-4
PRESSURE_FLOOR_BARA = 0.01
CO2_FREEZE_TEMPERATURE_C = -56.6
MERCURY_SAFE_LIMIT_PPB = 10.0
INITIAL_GUESS_OFFSET_C = 5.0
FEASIBILITY_MARGIN = 1.0e-3
CLASS_GAS_CONSTANT = 8.3144621
MOLAR_GAS_CONSTANT = 8.31446261815324
SCAN_SEGMENTS = 32
SEARCH_ITERATIONS = 80
CORE_ASPECT_RATIO = 6.0
SIZING_HEAT_TRANSFER_COEFFICIENT = 400.0
ALUMINIUM_DENSITY = 2730.0
CORE_METAL_FRACTION = 0.30
ALUMINIUM_HEAT_CAPACITY = 0.9


def _spec() -> dict[str, Any]:
    from azoth._models_gen import model

    return model(MODEL_ID)


@dataclass
class FinGeometry:
    """``FinGeometry``, with the class's defaults."""

    fin_height: float = 0.006
    fin_thickness: float = 0.0003
    fin_pitch: float = 0.0016
    strip_length: float = 0.003
    plate_thickness: float = 0.0016
    fin_conductivity: float = 170.0
    fin_type: str = "offset-strip"

    def hydraulic_diameter(self) -> float:
        s = self.fin_pitch - self.fin_thickness
        h = self.fin_height - self.fin_thickness
        return (
            4.0
            * s
            * h
            * self.strip_length
            / (
                2.0
                * (
                    s * self.strip_length
                    + h * self.strip_length
                    + self.fin_thickness * h * s / self.strip_length
                )
                + self.fin_thickness * s
            )
        )

    def sigma(self) -> float:
        s = self.fin_pitch - self.fin_thickness
        h = self.fin_height - self.fin_thickness
        return s * h / (self.fin_pitch * (self.fin_height + self.plate_thickness))

    def beta(self) -> float:
        return 4.0 * self.sigma() / self.hydraulic_diameter()


@dataclass
class CoreGeometry:
    """``CoreGeometry``, with the class's defaults."""

    length: float = 0.0
    width: float = 0.0
    height: float = 0.0
    number_of_layers: int = 10
    weight: float = 0.0

    def volume(self) -> float:
        return self.length * self.width * self.height


@dataclass
class StreamRow:
    """One inlet stream, SI at the boundary and Celsius inside."""

    inlet_t: float
    inlet_p: float
    mass_flow: float
    is_hot: bool | None = None
    pressure_drop: float = 0.0
    outlet_t: float | None = None
    fin: FinGeometry | None = None


@dataclass
class Cooldown:
    target_t: float
    ambient_t: float
    steps: int
    total_hours: float


@dataclass
class Settings:
    eos: str = "srk"
    number_of_zones: int = 20
    temperature_approach: float = INITIAL_GUESS_OFFSET_C
    reference_temperature: float = 288.15
    adaptive_refinement: bool = False
    max_adaptive_zones: int = 100
    adaptive_threshold_factor: float = 2.0
    reuse_zone_flash_state: bool = True
    flow_maldistribution_factor: float = 1.0
    max_allowable_thermal_gradient: float = 5.0
    core: CoreGeometry = field(default_factory=CoreGeometry)
    core_thermal_mass: float = 0.0
    exchanger_type: str = "BAHX"
    size_core: bool = False
    cooldown: Cooldown | None = None
    mercury_ppb: float | None = None


@dataclass
class State:
    h_kj_kg: float
    s_kj_kg_k: float
    density_kg_m3: float
    vapour_fraction: float
    viscosity_pa_s: float


def _shift(eos: str, component: Any) -> float:
    value = component.volume_shift_srk if eos == "srk" else component.volume_shift
    return float(value)


def _corrected_volume(
    mixture: Any,
    composition: Sequence[float],
    z_factor: float,
    eos: str,
    t: float,
    p: float,
) -> float:
    volume = z_factor * CLASS_GAS_CONSTANT * t / p
    translation = sum(
        fraction * _shift(eos, component) * (CLASS_GAS_CONSTANT / MOLAR_GAS_CONSTANT)
        for fraction, component in zip(composition, mixture.components, strict=True)
    )
    return volume - translation


def _feed_root(mixture: Any, t: float, p: float, z: Sequence[float], phase: Phase) -> float:
    reduced = reduced_parameters(mixture, t, p)
    return phase_state(
        reduced,
        mixture.effective_kij(reduced.t_kelvin),
        list(z),
        liquid=(phase == Phase.ALL_LIQUID),
    ).z


def _state_at(
    mixture: Any,
    ideal_gas: Any,
    eos: str,
    t_c: float,
    p_bara: float,
    z: Sequence[float],
) -> State:
    t = t_c + 273.15
    p = p_bara * 1.0e5
    flash = pt_flash(mixture, from_si(t, "K"), from_si(p, "Pa"), list(z))
    molar = molar_mass_of(mixture, list(z))
    if flash.phase == Phase.TWO_PHASE:
        if flash.vapour_fraction is None:
            raise InvalidInputError("phase", "a two-phase flash reported no vapour fraction")
        beta = float(flash.vapour_fraction)
        liquid = molar_enthalpy_entropy(
            mixture,
            ideal_gas,
            from_si(t, "K"),
            from_si(p, "Pa"),
            list(flash.x),
            flash.z_liquid,
        )
        vapour = molar_enthalpy_entropy(
            mixture,
            ideal_gas,
            from_si(t, "K"),
            from_si(p, "Pa"),
            list(flash.y),
            flash.z_vapour,
        )
        liquid_volume = _corrected_volume(mixture, flash.x, flash.z_liquid, eos, t, p)
        vapour_volume = _corrected_volume(mixture, flash.y, flash.z_vapour, eos, t, p)
        volume = beta * vapour_volume + (1.0 - beta) * liquid_volume
        h = beta * float(vapour.h.to_base_units().magnitude) + (1.0 - beta) * float(
            liquid.h.to_base_units().magnitude
        )
        s = beta * float(vapour.s.to_base_units().magnitude) + (1.0 - beta) * float(
            liquid.s.to_base_units().magnitude
        )
        vapour_fraction = beta
        phase_zero = list(flash.y)
    else:
        root = _feed_root(mixture, t, p, z, flash.phase)
        state = molar_enthalpy_entropy(
            mixture, ideal_gas, from_si(t, "K"), from_si(p, "Pa"), list(z), root
        )
        volume = _corrected_volume(mixture, z, root, eos, t, p)
        h = float(state.h.to_base_units().magnitude)
        s = float(state.s.to_base_units().magnitude)
        vapour_fraction = 1.0 if flash.phase == Phase.ALL_VAPOUR else 0.0
        phase_zero = list(z)
    phase_viscosity = float(
        viscosity(mixture, from_si(t, "K"), from_si(p, "Pa"), phase_zero)
        .mu.to_base_units()
        .magnitude
    )
    return State(
        h_kj_kg=h / 1000.0 / molar,
        s_kj_kg_k=s / 1000.0 / molar,
        density_kg_m3=molar / volume,
        vapour_fraction=vapour_fraction,
        viscosity_pa_s=phase_viscosity,
    )


def _opposite(first: float, second: float) -> bool:
    return (first < 0.0 < second) or (second < 0.0 < first)


class Solver:
    """The parent's energy balance and composite curves, over the recorded streams."""

    def __init__(
        self,
        mixtures: list[Any],
        ideal_gases: list[Any],
        eos: str,
        z: list[list[float]],
        streams: list[StreamRow],
        is_hot: list[bool],
        inlet_t_c: list[float],
        inlet_p_bara: list[float],
        mass_flow: list[float],
        outlet_t_c: list[float],
        approach: float,
    ) -> None:
        self.mixtures = mixtures
        self.ideal_gases = ideal_gases
        self.eos = eos
        self.z = z
        self.streams = streams
        self.is_hot = is_hot
        self.inlet_t_c = inlet_t_c
        self.inlet_p_bara = inlet_p_bara
        self.mass_flow = mass_flow
        self.outlet_t_c = outlet_t_c
        self.approach = approach
        self.loads = [0.0] * len(streams)
        self.hot_load = 0.0
        self.cold_load = 0.0
        self.fixed_outlet_limits_approach = False
        self.maximum_feasible_approach: float | None = None

    def _state(self, index: int, t_c: float, p_bara: float) -> State:
        return _state_at(
            self.mixtures[index],
            self.ideal_gases[index],
            self.eos,
            t_c,
            p_bara,
            self.z[index],
        )

    def enthalpy(self, index: int, t_c: float) -> float:
        return self._state(index, t_c, self.inlet_p_bara[index]).h_kj_kg

    def energy_diff(self) -> float:
        self.hot_load = 0.0
        self.cold_load = 0.0
        for index in range(len(self.streams)):
            h_in = self.enthalpy(index, self.inlet_t_c[index])
            h_out = self.enthalpy(index, self.outlet_t_c[index])
            load = (h_out - h_in) * self.mass_flow[index]
            self.loads[index] = load
            if self.is_hot[index]:
                self.hot_load += load
            else:
                self.cold_load += load
        return self.hot_load + self.cold_load

    def restart_bounds(self, index: int) -> tuple[float, float]:
        coldest = min(t for t, hot in zip(self.inlet_t_c, self.is_hot, strict=True) if not hot)
        hottest = max(t for t, hot in zip(self.inlet_t_c, self.is_hot, strict=True) if hot)
        if self.is_hot[index]:
            return coldest + self.approach, self.inlet_t_c[index]
        return self.inlet_t_c[index], hottest - self.approach

    def inset_bounds(self, index: int) -> tuple[float, float] | None:
        lower, upper = self.restart_bounds(index)
        span = upper - lower
        if not math.isfinite(span):
            return None
        inset = max(1.0e-6, span * 1.0e-8)
        lower += inset
        upper -= inset
        return (lower, upper) if lower < upper else None

    def composite_curve(self, hot_side: bool) -> list[tuple[float, float]]:
        temperatures = sorted(
            {
                value
                for index in range(len(self.streams))
                if self.is_hot[index] == hot_side
                for value in (self.inlet_t_c[index], self.outlet_t_c[index])
            }
        )
        candidates = [
            self.outlet_t_c[index] if hot_side else self.inlet_t_c[index]
            for index in range(len(self.streams))
            if self.is_hot[index] == hot_side
        ]
        minimum = min(candidates) if candidates else (temperatures[0] if temperatures else 0.0)
        curve: list[tuple[float, float]] = [(0.0, minimum)]
        cumulative = 0.0
        for start, end in pairwise(temperatures):
            interval = 0.0
            for index in range(len(self.streams)):
                if self.is_hot[index] != hot_side:
                    continue
                inlet = self.inlet_t_c[index]
                outlet = self.outlet_t_c[index]
                low, high = min(inlet, outlet), max(inlet, outlet)
                if start >= low and end <= high:
                    full = abs(inlet - outlet)
                    if full >= 1.0e-8:
                        interval += abs(self.loads[index]) * abs(end - start) / full
            cumulative += interval
            curve.append((cumulative, end))
        return curve

    @staticmethod
    def interpolate(curve: list[tuple[float, float]], load: float) -> float:
        below = [point for point in curve if point[0] < load]
        above = [point for point in curve if point[0] > load]
        if not below:
            return above[0][1] if above else 0.0
        if not above:
            return below[-1][1]
        low, high = below[-1], above[0]
        span = high[0] - low[0]
        if abs(span) < 1e-300:
            return low[1]
        return low[1] + (high[1] - low[1]) * abs(load - low[0]) / abs(span)

    def pinch_details(self) -> tuple[float, list[float], list[float], list[float]]:
        self.energy_diff()
        hot = self.composite_curve(True)
        cold = self.composite_curve(False)
        loads = sorted({load for load, _ in hot} | {load for load, _ in cold})
        compressed: list[float] = []
        for load in loads:
            if not compressed or abs(load - compressed[-1]) > 1.0e-3:
                compressed.append(load)

        def exact(curve: list[tuple[float, float]], load: float) -> float | None:
            for value, temperature in curve:
                if abs(value - load) < 1.0e-3:
                    return temperature
            return None

        def temperature_at(curve: list[tuple[float, float]], load: float) -> float:
            found = exact(curve, load)
            return found if found is not None else self.interpolate(curve, load)

        hot_temperatures = [temperature_at(hot, load) for load in compressed]
        cold_temperatures = [temperature_at(cold, load) for load in compressed]
        minimum = min(
            (h - c for h, c in zip(hot_temperatures, cold_temperatures, strict=True)),
            default=math.inf,
        )
        return minimum, compressed, hot_temperatures, cold_temperatures

    def pinch(self) -> float:
        return self.pinch_details()[0]

    def balance_energy_for_index(self, index: int) -> bool:
        original = self.outlet_t_c[index]
        bounds = self.inset_bounds(index)
        if bounds is None:
            return False
        lower, upper = bounds
        self.outlet_t_c[index] = lower
        lower_residual = self.energy_diff()
        if abs(lower_residual) < SOLVER_TOLERANCE:
            return True
        self.outlet_t_c[index] = upper
        upper_residual = self.energy_diff()
        if abs(upper_residual) < SOLVER_TOLERANCE:
            return True
        if not (
            math.isfinite(lower_residual)
            and math.isfinite(upper_residual)
            and _opposite(lower_residual, upper_residual)
        ):
            self.outlet_t_c[index] = original
            return False
        for _ in range(SEARCH_ITERATIONS):
            midpoint = 0.5 * (lower + upper)
            self.outlet_t_c[index] = midpoint
            residual = self.energy_diff()
            if not math.isfinite(residual):
                self.outlet_t_c[index] = original
                return False
            if abs(residual) < SOLVER_TOLERANCE:
                return True
            if _opposite(lower_residual, residual):
                upper = midpoint
            else:
                lower = midpoint
                lower_residual = residual
        self.outlet_t_c[index] = original
        return False

    @staticmethod
    def converged(residuals: Sequence[float]) -> bool:
        return all(math.isfinite(value) and abs(value) < SOLVER_TOLERANCE for value in residuals)

    def residuals_two(self) -> tuple[float, float]:
        energy = self.energy_diff()
        pinch = self.pinch() - self.approach
        return energy, pinch

    def scan_energy_manifold(self, outer: int, inner: int) -> bool:
        bounds = self.inset_bounds(outer)
        if bounds is None:
            return False
        lower, upper = bounds
        previous_temperature = math.nan
        previous_residual = math.nan
        best: tuple[float, float, float, int] | None = None
        samples = [0.0] * (SCAN_SEGMENTS + 1)
        valid = [False] * (SCAN_SEGMENTS + 1)
        for segment in range(SCAN_SEGMENTS + 1):
            trial = lower + (upper - lower) * segment / SCAN_SEGMENTS
            samples[segment] = trial
            self.outlet_t_c[outer] = trial
            if not self.balance_energy_for_index(inner):
                continue
            residual = self.pinch() - self.approach
            if not math.isfinite(residual):
                continue
            valid[segment] = True
            if best is None or abs(residual) < abs(best[2]):
                best = (
                    self.outlet_t_c[outer],
                    self.outlet_t_c[inner],
                    residual,
                    segment,
                )
            if abs(residual) < SOLVER_TOLERANCE:
                return True
            if (
                math.isfinite(previous_residual)
                and _opposite(previous_residual, residual)
                and self.bisect_pinch(outer, inner, previous_temperature, trial, previous_residual)
            ):
                return True
            previous_temperature = trial
            previous_residual = residual
        if best is None:
            return False
        lower_segment = best[3]
        while lower_segment > 0 and not valid[lower_segment - 1]:
            lower_segment -= 1
        if lower_segment > 0:
            lower_segment -= 1
        upper_segment = best[3]
        while upper_segment < SCAN_SEGMENTS and not valid[upper_segment + 1]:
            upper_segment += 1
        if upper_segment < SCAN_SEGMENTS:
            upper_segment += 1
        if lower_segment < upper_segment and valid[lower_segment] and valid[upper_segment]:
            return self.minimize_pinch(outer, inner, samples[lower_segment], samples[upper_segment])
        self.outlet_t_c[outer] = best[0]
        self.outlet_t_c[inner] = best[1]
        return False

    def bisect_pinch(
        self,
        outer: int,
        inner: int,
        lower: float,
        upper: float,
        lower_residual: float,
    ) -> bool:
        for _ in range(SEARCH_ITERATIONS):
            midpoint = 0.5 * (lower + upper)
            self.outlet_t_c[outer] = midpoint
            if not self.balance_energy_for_index(inner):
                return False
            residual = self.pinch() - self.approach
            if not math.isfinite(residual):
                return False
            if abs(residual) < SOLVER_TOLERANCE:
                return True
            if _opposite(lower_residual, residual):
                upper = midpoint
            else:
                lower = midpoint
                lower_residual = residual
        return False

    def minimize_pinch(self, outer: int, inner: int, lower: float, upper: float) -> bool:
        golden = 0.5 * (math.sqrt(5.0) - 1.0)

        def evaluate(value: float) -> float:
            self.outlet_t_c[outer] = value
            if not self.balance_energy_for_index(inner):
                return math.nan
            return self.pinch() - self.approach

        left, right = lower, upper
        left_interior = right - golden * (right - left)
        right_interior = left + golden * (right - left)
        left_residual = evaluate(left_interior)
        left_objective = abs(left_residual) if math.isfinite(left_residual) else math.inf
        left_balanced = self.outlet_t_c[inner]
        right_residual = evaluate(right_interior)
        right_objective = abs(right_residual) if math.isfinite(right_residual) else math.inf
        right_balanced = self.outlet_t_c[inner]
        best_objective = math.inf
        best_outer = left_interior
        best_inner = left_balanced
        for _ in range(SEARCH_ITERATIONS):
            if math.isfinite(left_objective) and left_objective < best_objective:
                best_objective = left_objective
                best_outer = left_interior
                best_inner = left_balanced
            if math.isfinite(right_objective) and right_objective < best_objective:
                best_objective = right_objective
                best_outer = right_interior
                best_inner = right_balanced
            if best_objective < SOLVER_TOLERANCE:
                self.outlet_t_c[outer] = best_outer
                self.outlet_t_c[inner] = best_inner
                return True
            if left_objective <= right_objective:
                right = right_interior
                right_interior = left_interior
                right_objective = left_objective
                right_balanced = left_balanced
                left_interior = right - golden * (right - left)
                residual = evaluate(left_interior)
                left_objective = abs(residual) if math.isfinite(residual) else math.inf
                left_balanced = self.outlet_t_c[inner]
            else:
                left = left_interior
                left_interior = right_interior
                left_objective = right_objective
                left_balanced = right_balanced
                right_interior = left + golden * (right - left)
                residual = evaluate(right_interior)
                right_objective = abs(residual) if math.isfinite(residual) else math.inf
                right_balanced = self.outlet_t_c[inner]
        self.outlet_t_c[outer] = best_outer
        self.outlet_t_c[inner] = best_inner
        return False

    def refine_two_unknowns(self, unknowns: Sequence[int]) -> bool:
        first, second = unknowns
        for _ in range(MAX_ITERATIONS):
            energy, pinch = self.residuals_two()
            if self.converged([energy, pinch]):
                return True
            energy_scale = max(1.0, abs(self.hot_load), abs(self.cold_load))
            base = [self.outlet_t_c[first], self.outlet_t_c[second]]
            jacobian = [[0.0, 0.0], [0.0, 0.0]]
            failed = False
            for column, index in enumerate((first, second)):
                lower, upper = self.restart_bounds(index)
                room_below = base[column] - lower
                room_above = upper - base[column]
                if room_above >= room_below:
                    perturbation = min(JACOBIAN_DELTA, 0.5 * room_above)
                else:
                    perturbation = -min(JACOBIAN_DELTA, 0.5 * room_below)
                if not math.isfinite(perturbation) or abs(perturbation) < 1.0e-12:
                    failed = True
                    break
                self.outlet_t_c[index] = base[column] + perturbation
                perturbed_energy, perturbed_pinch = self.residuals_two()
                jacobian[0][column] = (perturbed_energy - energy) / perturbation
                jacobian[1][column] = (perturbed_pinch - pinch) / perturbation
                self.outlet_t_c[index] = base[column]
            if failed:
                return False
            delta = _solve_two_by_two(jacobian, [energy, pinch])
            if delta is None:
                return False
            current_merit = _two_unknown_merit(energy, pinch, energy_scale)
            largest = max(abs(delta[0]), abs(delta[1]))
            step_scale = 25.0 / largest if largest > 25.0 else 1.0
            applied = False
            for _ in range(16):
                changed = False
                for position, index in enumerate((first, second)):
                    lower, upper = self.restart_bounds(index)
                    candidate = min(
                        max(base[position] - step_scale * delta[position], lower), upper
                    )
                    changed = changed or abs(candidate - base[position]) > 1.0e-12
                    self.outlet_t_c[index] = candidate
                if changed:
                    try:
                        trial_energy, trial_pinch = self.residuals_two()
                    except (InvalidInputError, PropertyUnavailableError):
                        trial_energy, trial_pinch = math.nan, math.nan
                    trial_merit = _two_unknown_merit(trial_energy, trial_pinch, energy_scale)
                    if math.isfinite(trial_merit) and trial_merit < current_merit:
                        applied = True
                        break
                self.outlet_t_c[first] = base[0]
                self.outlet_t_c[second] = base[1]
                step_scale *= 0.5
            if not applied:
                return False
        return False

    def one_unknown(self, index: int) -> str:
        self.outlet_t_c[index] = (
            self.inlet_t_c[index] - self.approach
            if self.is_hot[index]
            else self.inlet_t_c[index] + self.approach
        )
        for _ in range(MAX_ITERATIONS):
            if not self.direction_and_ratio_ok([index]):
                bounds = self.inset_bounds(index)
                if bounds is None:
                    return "FALLBACK"
                self.outlet_t_c[index] = 0.5 * (bounds[0] + bounds[1])
                self.balance_energy_for_index(index)
            residual = self.energy_diff()
            if abs(residual) < SOLVER_TOLERANCE:
                return "CONVERGED"
            base = self.outlet_t_c[index]
            self.outlet_t_c[index] = base + JACOBIAN_DELTA
            perturbed = self.energy_diff()
            self.outlet_t_c[index] = base
            derivative = (perturbed - residual) / JACOBIAN_DELTA
            if not math.isfinite(derivative) or abs(derivative) < 1.0e-12:
                return "FALLBACK"
            self.outlet_t_c[index] = base - residual / derivative
        return "FALLBACK"

    def direction_and_ratio_ok(self, unknowns: Sequence[int]) -> bool:
        for index in unknowns:
            if self.is_hot[index] and self.outlet_t_c[index] >= self.inlet_t_c[index]:
                return False
            if not self.is_hot[index] and self.outlet_t_c[index] <= self.inlet_t_c[index]:
                return False
        self.energy_diff()
        if abs(self.cold_load) < 1e-300:
            return False
        ratio = abs(self.hot_load / self.cold_load)
        if not 0.7 <= ratio <= 1.3:
            return False
        _, _, hot_temperatures, cold_temperatures = self.pinch_details()
        return all(
            hot - cold > SOLVER_TOLERANCE
            for hot, cold in zip(hot_temperatures, cold_temperatures, strict=True)
        )

    def check_approach_feasibility(self) -> None:
        hottest = max(t for t, hot in zip(self.inlet_t_c, self.is_hot, strict=True) if hot)
        coldest = min(t for t, hot in zip(self.inlet_t_c, self.is_hot, strict=True) if not hot)
        limit = hottest - coldest
        self.fixed_outlet_limits_approach = False
        for index in range(len(self.streams)):
            if self.streams[index].outlet_t is None:
                continue
            room = (
                self.outlet_t_c[index] - coldest
                if self.is_hot[index]
                else hottest - self.outlet_t_c[index]
            )
            if room <= limit:
                limit = room
                self.fixed_outlet_limits_approach = True
        self.maximum_feasible_approach = limit


def _two_unknown_merit(energy: float, pinch: float, scale: float) -> float:
    return math.sqrt((energy / scale) ** 2 + (pinch / INITIAL_GUESS_OFFSET_C) ** 2)


def _solve_two_by_two(matrix: list[list[float]], rhs: Sequence[float]) -> list[float] | None:
    a = [list(row) for row in matrix]
    determinant = a[0][0] * a[1][1] - a[0][1] * a[1][0]
    if abs(determinant) < 1e-12:
        a[0][0] += 1.0e-8
        a[1][1] += 1.0e-8
        determinant = a[0][0] * a[1][1] - a[0][1] * a[1][0]
        if abs(determinant) < 1e-12:
            return None
    dx = rhs[0] * a[1][1] - rhs[1] * a[0][1]
    dy = a[0][0] * rhs[1] - a[1][0] * rhs[0]
    return [dx / determinant, dy / determinant]


def _composite_temperature(
    temperatures: list[list[float]],
    mass_flow: Sequence[float],
    is_hot: Sequence[bool],
    hot_side: bool,
    effective_zones: int,
    position: int,
) -> float:
    weighted = 0.0
    mass = 0.0
    for index in range(len(temperatures)):
        if is_hot[index] != hot_side:
            continue
        zone = effective_zones - position if hot_side else position
        weighted += mass_flow[index] * temperatures[index][zone]
        mass += mass_flow[index]
    return weighted / mass if mass > 0.0 else 0.0


def _uniform_fractions(zones: int) -> list[float]:
    return [z / zones for z in range(zones + 1)]


def _adaptive_fractions(
    solver: Solver,
    uniform: Sequence[float],
    threshold_factor: float,
    max_adaptive_zones: int,
) -> list[float]:
    points = len(uniform)
    intervals = points - 1
    refine = [False] * intervals
    for index, stream in enumerate(solver.streams):
        inlet = solver.inlet_t_c[index]
        outlet = solver.outlet_t_c[index]
        drop = stream.pressure_drop / 1.0e5
        enthalpy = []
        for fraction in uniform:
            temperature = inlet + fraction * (outlet - inlet)
            pressure = max(solver.inlet_p_bara[index] - fraction * drop, PRESSURE_FLOOR_BARA)
            enthalpy.append(solver._state(index, temperature, pressure).h_kj_kg)
        gradients = [abs(b - a) for a, b in pairwise(enthalpy)]
        average = sum(gradients) / intervals
        if average <= 1.0e-12:
            continue
        for z, gradient in enumerate(gradients):
            if gradient > threshold_factor * average:
                refine[z] = True
    refined = [uniform[0]]
    for z in range(intervals):
        required = len(refined) + points - z
        if refine[z] and required <= max_adaptive_zones + 1:
            refined.append(0.5 * (uniform[z] + uniform[z + 1]))
        refined.append(uniform[z + 1])
    return refined


def manglik_bergles(reynolds: float, fin: FinGeometry) -> tuple[float, float]:
    re = max(reynolds, 1.0)
    s = fin.fin_pitch - fin.fin_thickness
    h = fin.fin_height - fin.fin_thickness
    t = fin.fin_thickness
    ls = fin.strip_length
    alpha = s / h
    delta = t / ls
    gamma = t / s
    j = (
        0.6522
        * re**-0.5403
        * alpha**-0.1541
        * delta**0.1499
        * gamma**-0.0678
        * (1.0 + 5.269e-5 * re**1.340 * alpha**0.504 * delta**0.456 * gamma**-1.055) ** 0.1
    )
    f = (
        9.6243
        * re**-0.7422
        * alpha**-0.1856
        * delta**0.3053
        * gamma**-0.2659
        * (1.0 + 7.669e-8 * re**4.429 * alpha**0.920 * delta**3.767 * gamma**0.236) ** 0.1
    )
    return j, f


def lockhart_martinelli(x: float, rho_l: float, rho_g: float, mu_l: float, mu_g: float) -> float:
    if x <= 0.001 or x >= 0.999:
        return 1.0
    if rho_g < 0.01 or mu_g < 1e-10 or mu_l < 1e-10:
        return 1.0
    xtt: float = ((1.0 - x) / x) ** 0.9 * (rho_g / rho_l) ** 0.5 * (mu_l / mu_g) ** 0.1
    return float(1.0 + 20.0 / xtt + 1.0 / (xtt * xtt))


@dataclass
class ZoneData:
    ua: list[float]
    mita: list[float]
    exergy: list[float]
    gradient: list[float]
    freeze: list[bool]
    zone_hot: list[float]
    zone_cold: list[float]
    hot_curve: list[tuple[float, float]]
    cold_curve: list[tuple[float, float]]
    mita_c: float
    mita_zone: int
    total_exergy: float
    second_law: float
    stress_warning: bool
    computed_dp_bar: list[float]
    j_factor: list[float]
    f_factor: list[float]


def _zone_pass(solver: Solver, settings: Settings, flow: Sequence[float]) -> ZoneData:
    count = len(solver.streams)
    uniform = _uniform_fractions(settings.number_of_zones)
    fractions = uniform
    if settings.adaptive_refinement:
        refined = _adaptive_fractions(
            solver, uniform, settings.adaptive_threshold_factor, settings.max_adaptive_zones
        )
        if len(refined) - 1 <= settings.max_adaptive_zones:
            fractions = refined
    effective_zones = len(fractions) - 1
    points = len(fractions)

    enthalpy = [[0.0] * points for _ in range(count)]
    entropy = [[0.0] * points for _ in range(count)]
    temperatures = [[0.0] * points for _ in range(count)]
    vapour_fraction = [[0.0] * points for _ in range(count)]
    density = [[0.0] * points for _ in range(count)]
    viscosity_values = [[0.0] * points for _ in range(count)]
    for index in range(count):
        inlet = solver.inlet_t_c[index]
        outlet = solver.outlet_t_c[index]
        drop = solver.streams[index].pressure_drop / 1.0e5
        for z, fraction in enumerate(fractions):
            temperature = inlet + fraction * (outlet - inlet)
            pressure = max(solver.inlet_p_bara[index] - fraction * drop, PRESSURE_FLOOR_BARA)
            state = solver._state(index, temperature, pressure)
            enthalpy[index][z] = state.h_kj_kg
            entropy[index][z] = state.s_kj_kg_k
            temperatures[index][z] = temperature
            vapour_fraction[index][z] = state.vapour_fraction
            density[index][z] = state.density_kg_m3
            viscosity_values[index][z] = state.viscosity_pa_s

    zone_hot = [0.0] * points
    zone_cold = [0.0] * points
    hot_curve = [(0.0, 0.0)] * points
    cold_curve = [(0.0, 0.0)] * points
    zone_hot[0] = _composite_temperature(
        temperatures, flow, solver.is_hot, True, effective_zones, 0
    )
    zone_cold[0] = _composite_temperature(
        temperatures, flow, solver.is_hot, False, effective_zones, 0
    )
    hot_curve[0] = (0.0, zone_hot[0])
    cold_curve[0] = (0.0, zone_cold[0])
    cumulative_hot = 0.0
    cumulative_cold = 0.0
    for position in range(1, effective_zones + 1):
        hot_previous = effective_zones - position + 1
        hot_current = effective_zones - position
        cold_previous = position - 1
        cold_current = position
        hot_zone = 0.0
        cold_zone = 0.0
        for index in range(count):
            if solver.is_hot[index]:
                hot_zone += flow[index] * (
                    enthalpy[index][hot_current] - enthalpy[index][hot_previous]
                )
            else:
                cold_zone += flow[index] * (
                    enthalpy[index][cold_current] - enthalpy[index][cold_previous]
                )
        cumulative_hot += hot_zone
        cumulative_cold += cold_zone
        zone_hot[position] = _composite_temperature(
            temperatures, flow, solver.is_hot, True, effective_zones, position
        )
        zone_cold[position] = _composite_temperature(
            temperatures, flow, solver.is_hot, False, effective_zones, position
        )
        hot_curve[position] = (cumulative_hot, zone_hot[position])
        cold_curve[position] = (cumulative_cold, zone_cold[position])

    ua = [0.0] * effective_zones
    mita = [0.0] * effective_zones
    exergy = [0.0] * effective_zones
    gradient = [0.0] * effective_zones
    freeze = [False] * effective_zones
    mita_c = math.inf
    mita_zone = -1
    stress_warning = False
    for zone in range(effective_zones):
        hot1, cold1 = hot_curve[zone][1], cold_curve[zone][1]
        hot2, cold2 = hot_curve[zone + 1][1], cold_curve[zone + 1][1]
        dt1, dt2 = hot1 - cold1, hot2 - cold2
        approach = min(dt1, dt2)
        if settings.flow_maldistribution_factor < 1.0:
            approach *= settings.flow_maldistribution_factor
        mita[zone] = approach
        if approach < mita_c:
            mita_c = approach
            mita_zone = zone
        zone_duty = hot_curve[zone + 1][0] - hot_curve[zone][0]
        if dt1 > 0.01 and dt2 > 0.01:
            lmtd = 0.5 * (dt1 + dt2) if abs(dt1 - dt2) < 0.01 else (dt1 - dt2) / math.log(dt1 / dt2)
            ua[zone] = abs(zone_duty) * 1000.0 / lmtd * settings.flow_maldistribution_factor
        entropy_generation = 0.0
        for index in range(count):
            if solver.is_hot[index]:
                from_index, to_index = effective_zones - zone - 1, effective_zones - zone
            else:
                from_index, to_index = zone, zone + 1
            entropy_generation += flow[index] * (
                entropy[index][to_index] - entropy[index][from_index]
            )
        exergy[zone] = settings.reference_temperature * abs(entropy_generation)
        minimum = min(hot1, hot2, cold1, cold2)
        freeze[zone] = minimum < CO2_FREEZE_TEMPERATURE_C
        if settings.core.length > 0.0:
            zone_length = settings.core.length / effective_zones
            maximum = max(abs(hot2 - hot1), abs(cold2 - cold1))
            gradient[zone] = maximum / zone_length
            if gradient[zone] > settings.max_allowable_thermal_gradient:
                stress_warning = True

    exergy_input = 0.0
    exergy_output = 0.0
    for index in range(count):
        dh = enthalpy[index][points - 1] - enthalpy[index][0]
        ds = entropy[index][points - 1] - entropy[index][0]
        change = flow[index] * (dh - settings.reference_temperature * ds)
        if change < 0.0:
            exergy_input += abs(change)
        else:
            exergy_output += change
    second_law = exergy_output / exergy_input if exergy_input > 1e-6 else 0.0

    computed_dp_bar = [0.0] * count
    j_factor = [0.0] * count
    f_factor = [0.0] * count
    frontal = (
        settings.core.width * settings.core.height
        if settings.core.width > 0.0 and settings.core.height > 0.0
        else 1.0
    )
    for index in range(count):
        fin = solver.streams[index].fin
        if fin is None:
            continue
        dh = fin.hydraulic_diameter()
        sigma = fin.sigma()
        free_flow = sigma * frontal
        mass_velocity = flow[index] / free_flow
        total = 0.0
        j_sum = 0.0
        f_sum = 0.0
        for zone in range(effective_zones):
            rho = 0.5 * (density[index][zone] + density[index][zone + 1])
            mu = 0.5 * (viscosity_values[index][zone] + viscosity_values[index][zone + 1])
            if rho < 0.01 or mu < 1e-12:
                continue
            j, f = manglik_bergles(mass_velocity * dh / mu, fin)
            j_sum += j
            f_sum += f
            zone_length = (
                settings.core.length / effective_zones
                if settings.core.length > 0.0
                else 1.0 / effective_zones
            )
            drop = 2.0 * f * (zone_length / dh) * mass_velocity * mass_velocity / rho
            quality = 0.5 * (vapour_fraction[index][zone] + vapour_fraction[index][zone + 1])
            if 0.001 < quality < 0.999:
                drop *= lockhart_martinelli(
                    quality, rho / (1.0 - quality + 0.001), rho * 0.1, mu, mu * 0.05
                )
            total += drop
        computed_dp_bar[index] = total / 1.0e5
        j_factor[index] = j_sum / effective_zones
        f_factor[index] = f_sum / effective_zones

    return ZoneData(
        ua=ua,
        mita=mita,
        exergy=exergy,
        gradient=gradient,
        freeze=freeze,
        zone_hot=zone_hot,
        zone_cold=zone_cold,
        hot_curve=hot_curve,
        cold_curve=cold_curve,
        mita_c=mita_c,
        mita_zone=mita_zone,
        total_exergy=sum(exergy),
        second_law=second_law,
        stress_warning=stress_warning,
        computed_dp_bar=computed_dp_bar,
        j_factor=j_factor,
        f_factor=f_factor,
    )


def _size_core(
    settings: Settings, zone: ZoneData, streams: Sequence[StreamRow]
) -> tuple[CoreGeometry, float]:
    total_ua = sum(zone.ua)
    if total_ua <= 0.0:
        return settings.core, settings.core_thermal_mass
    reference_index: int | None = None
    reference_fin = FinGeometry()
    for index, stream in enumerate(streams):
        if stream.fin is not None:
            reference_index = index
            reference_fin = stream.fin
            break
    _j_average = (
        zone.j_factor[reference_index]
        if reference_index is not None and reference_index < len(zone.j_factor)
        else 0.003
    )
    required_area = total_ua / SIZING_HEAT_TRANSFER_COEFFICIENT
    beta = reference_fin.beta()
    if beta < 1.0:
        beta = 1000.0
    volume = required_area / beta
    wh = (volume / CORE_ASPECT_RATIO) ** (1.0 / 3.0)
    length = CORE_ASPECT_RATIO * wh
    weight = volume * CORE_METAL_FRACTION * ALUMINIUM_DENSITY
    layers = max(1, int(wh / (reference_fin.fin_height + reference_fin.plate_thickness)))
    core = CoreGeometry(
        length=length,
        width=wh,
        height=wh,
        number_of_layers=layers,
        weight=weight,
    )
    return core, weight * ALUMINIUM_HEAT_CAPACITY * 1000.0


def _cooldown(
    ua_per_zone: Sequence[float], core_thermal_mass: float, call: Cooldown
) -> list[tuple[float, float, float, float]]:
    if core_thermal_mass <= 0.0:
        raise InvalidInputError(
            "core_thermal_mass", "the cool-down needs a positive core thermal mass"
        )
    total_ua_w_per_k = sum(ua_per_zone)
    if total_ua_w_per_k <= 0.0:
        raise PropertyUnavailableError(
            "lng_heat_exchanger",
            "UA",
            "the cool-down needs the steady-state zone UA, and no zone carries any",
        )
    total_ua_kw_per_k = total_ua_w_per_k / 1000.0
    dt_hours = call.total_hours / call.steps
    dt_seconds = dt_hours * 3600.0
    metal = call.ambient_t - 273.15
    fluid = call.target_t - 273.15
    points = [(0.0, metal, fluid, 0.0)]
    for step in range(1, call.steps + 1):
        duty = total_ua_kw_per_k * (metal - fluid)
        metal += -duty * dt_seconds / (core_thermal_mass / 1000.0)
        fluid_out = fluid + duty / (total_ua_kw_per_k + 1e-10)
        points.append((step * dt_hours, metal, fluid_out, duty))
        if metal <= fluid + 1.0:
            break
    return points


def _assess_mercury(exchanger_type: str, ppb: float) -> tuple[bool, str]:
    if exchanger_type.lower() == "bahx" and ppb > MERCURY_SAFE_LIMIT_PPB:
        message = (
            f"CRITICAL: Mercury concentration {ppb:.1f} ppb exceeds safe limit "
            f"{MERCURY_SAFE_LIMIT_PPB:.1f} ppb for aluminium BAHX. Risk of liquid metal "
            "embrittlement (LME). Install mercury removal unit (activated carbon or metal "
            "sulfide bed) upstream, or consider stainless steel PCHE alternative."
        )
        return True, message
    return False, ""


def _dimensionless(spec: dict[str, Any], name: str, value: Q | float) -> float:
    """A dimensionless input: a quantity or the bare number a case carries."""
    if isinstance(value, pint.Quantity):
        return float(input_to_si(spec, name, value))
    return float(value)


def _whole(name: str, value: float) -> int:
    if not (math.isfinite(value) and abs(value - round(value)) <= 1.0e-9 and value >= 0.0):
        raise InvalidInputError(name, f"a count is a non-negative whole number, and {value} is not")
    return round(value)


def _fin_of(stream: dict[str, Any], index: int) -> FinGeometry | None:
    if not bool(stream["fin_enabled"]):
        carries = any(
            stream.get(key) is not None
            for key in (
                "fin_height",
                "fin_thickness",
                "fin_pitch",
                "strip_length",
                "plate_thickness",
                "fin_conductivity",
                "fin_type",
            )
        )
        if carries:
            raise InvalidInputError(
                "streams.fin_enabled",
                f"stream {index} carries fin fields with fin_enabled false",
            )
        return None
    default = FinGeometry()

    def number(key: str, fallback: float) -> float:
        value = stream.get(key)
        return fallback if value is None else float(value)

    def label() -> str:
        value = stream.get("fin_type")
        return default.fin_type if value is None else str(value)

    fin = FinGeometry(
        fin_height=number("fin_height", default.fin_height),
        fin_thickness=number("fin_thickness", default.fin_thickness),
        fin_pitch=number("fin_pitch", default.fin_pitch),
        strip_length=number("strip_length", default.strip_length),
        plate_thickness=number("plate_thickness", default.plate_thickness),
        fin_conductivity=number("fin_conductivity", default.fin_conductivity),
        fin_type=label(),
    )
    if fin.fin_height <= fin.fin_thickness or fin.fin_pitch <= fin.fin_thickness:
        raise InvalidInputError(
            "streams.fin_height",
            f"stream {index}'s fin height and pitch must exceed its thickness",
        )
    return fin


def _kelvin(value: float, name: str) -> float:
    if not (math.isfinite(value) and value > 0.0):
        raise InvalidInputError(name, f"a temperature is positive and finite, and {value} is not")
    return value


def _positive(value: float, name: str) -> float:
    if not (math.isfinite(value) and value > 0.0):
        raise InvalidInputError(name, f"a pressure is positive and finite, and {value} is not")
    return value


def lng_heat_exchanger(
    components: list[str],
    eos: str,
    stream_z: list[list[float]],
    streams: list[dict[str, Any]],
    number_of_zones: Q | float | None = None,
    temperature_approach: Q | float | None = None,
    reference_temperature: Q | float | None = None,
    adaptive_refinement: bool | None = None,
    max_adaptive_zones: Q | float | None = None,
    adaptive_threshold_factor: Q | float | None = None,
    reuse_zone_flash_state: bool | None = None,
    flow_maldistribution_factor: Q | float | None = None,
    max_allowable_thermal_gradient: Q | float | None = None,
    core_length: Q | float | None = None,
    core_width: Q | float | None = None,
    core_height: Q | float | None = None,
    core_thermal_mass: Q | float | None = None,
    exchanger_type: str | None = None,
    size_core: bool | None = None,
    cooldown_target_t: Q | float | None = None,
    cooldown_ambient_t: Q | float | None = None,
    cooldown_steps: Q | float | None = None,
    cooldown_hours: Q | float | None = None,
    mercury_ppb: Q | float | None = None,
) -> LngHeatExchangerResult:
    """The LNG exchanger's run: zone pass, sizing, cool-down and mercury screen."""
    spec = _spec()
    checks = checks_for(spec)
    warnings: list[Warning] = []
    if eos not in {"srk", "pr"}:
        raise InvalidInputError("eos", f"{eos!r} is not a cubic this model has")
    settings = Settings(eos=eos)
    if number_of_zones is not None:
        zones = _whole("number_of_zones", _dimensionless(spec, "number_of_zones", number_of_zones))
        if zones < 1:
            raise InvalidInputError("number_of_zones", "the zone count is at least one")
        settings.number_of_zones = zones
    approach_si = (
        None
        if temperature_approach is None
        else float(input_to_si(spec, "temperature_approach", temperature_approach))
    )
    apply_checks(
        checks.on_input,
        {"temperature_approach": approach_si}.get,
        warnings,
    )
    if approach_si is not None:
        settings.temperature_approach = approach_si
    if reference_temperature is not None:
        settings.reference_temperature = float(
            input_to_si(spec, "reference_temperature", reference_temperature)
        )
    if adaptive_refinement is not None:
        settings.adaptive_refinement = bool(adaptive_refinement)
    if max_adaptive_zones is not None:
        settings.max_adaptive_zones = _whole(
            "max_adaptive_zones", _dimensionless(spec, "max_adaptive_zones", max_adaptive_zones)
        )
    if adaptive_threshold_factor is not None:
        settings.adaptive_threshold_factor = float(
            _dimensionless(spec, "adaptive_threshold_factor", adaptive_threshold_factor)
        )
    if reuse_zone_flash_state is not None:
        settings.reuse_zone_flash_state = bool(reuse_zone_flash_state)
    if flow_maldistribution_factor is not None:
        factor = float(
            _dimensionless(spec, "flow_maldistribution_factor", flow_maldistribution_factor)
        )
        if not (math.isfinite(factor) and 0.0 < factor <= 1.0):
            raise InvalidInputError(
                "flow_maldistribution_factor", "a maldistribution factor is in (0, 1]"
            )
        settings.flow_maldistribution_factor = factor
    if max_allowable_thermal_gradient is not None:
        settings.max_allowable_thermal_gradient = float(
            input_to_si(spec, "max_allowable_thermal_gradient", max_allowable_thermal_gradient)
        )
    if core_length is not None:
        settings.core.length = float(input_to_si(spec, "core_length", core_length))
    if core_width is not None:
        settings.core.width = float(input_to_si(spec, "core_width", core_width))
    if core_height is not None:
        settings.core.height = float(input_to_si(spec, "core_height", core_height))
    if core_thermal_mass is not None:
        settings.core_thermal_mass = float(
            input_to_si(spec, "core_thermal_mass", core_thermal_mass)
        )
    if exchanger_type is not None:
        settings.exchanger_type = exchanger_type
    if size_core is not None:
        settings.size_core = bool(size_core)
    cooldown_values = (cooldown_target_t, cooldown_ambient_t, cooldown_steps, cooldown_hours)
    if any(value is not None for value in cooldown_values) and (
        cooldown_target_t is None
        or cooldown_ambient_t is None
        or cooldown_steps is None
        or cooldown_hours is None
    ):
        raise InvalidInputError(
            "cooldown_target_t",
            "the cool-down needs its target, ambient, steps and hours together",
        )
    if (
        cooldown_target_t is not None
        and cooldown_ambient_t is not None
        and cooldown_steps is not None
        and cooldown_hours is not None
    ):
        steps = _whole("cooldown_steps", _dimensionless(spec, "cooldown_steps", cooldown_steps))
        if steps < 1:
            raise InvalidInputError("cooldown_steps", "the cool-down needs at least one step")
        settings.cooldown = Cooldown(
            target_t=_kelvin(
                float(input_to_si(spec, "cooldown_target_t", cooldown_target_t)),
                "cooldown_target_t",
            ),
            ambient_t=_kelvin(
                float(input_to_si(spec, "cooldown_ambient_t", cooldown_ambient_t)),
                "cooldown_ambient_t",
            ),
            steps=steps,
            total_hours=float(input_to_si(spec, "cooldown_hours", cooldown_hours)) / 3600.0,
        )
    settings.mercury_ppb = (
        None if mercury_ppb is None else _dimensionless(spec, "mercury_ppb", mercury_ppb)
    )

    records: list[dict[str, Any]] = input_records_to_si(spec, "streams", streams)
    if len(stream_z) != len(records):
        raise InvalidInputError(
            "stream_z", f"{len(stream_z)} compositions for {len(records)} streams"
        )
    rows = [
        StreamRow(
            inlet_t=_kelvin(float(record["inlet_t"]), "streams.inlet_t"),
            inlet_p=_positive(float(record["inlet_p"]), "streams.inlet_p"),
            mass_flow=float(record["mass_flow"]),
            is_hot=record.get("is_hot"),
            pressure_drop=0.0
            if record.get("pressure_drop") is None
            else float(record["pressure_drop"]),
            outlet_t=None
            if record.get("outlet_t") is None
            else _kelvin(float(record["outlet_t"]), "streams.outlet_t"),
            fin=_fin_of(record, index),
        )
        for index, record in enumerate(records)
    ]

    mixtures = []
    ideal_gases = []
    z_rows: list[list[float]] = []
    for index, composition in enumerate(stream_z):
        if len(composition) != len(components):
            raise InvalidInputError(
                "stream_z",
                f"stream {index} has {len(composition)} entries for {len(components)} components",
            )
        if any(not math.isfinite(value) or value < 0.0 for value in composition):
            raise InvalidInputError(
                "stream_z", f"stream {index} carries a negative or non-finite mole fraction"
            )
        total = sum(composition)
        if abs(total - 1.0) > 1.0e-9:
            raise InvalidInputError("stream_z", f"stream {index} sums to {total} rather than one")
        names = [
            name for name, fraction in zip(components, composition, strict=True) if fraction != 0.0
        ]
        mixture, ideal_gas = mixture_of(names, eos=eos)
        mixtures.append(mixture)
        ideal_gases.append(ideal_gas)
        z_rows.append([fraction for fraction in composition if fraction != 0.0])

    inlet_t_c = [row.inlet_t - 273.15 for row in rows]
    mean = sum(inlet_t_c) / len(inlet_t_c)
    tie = len(rows) == 2 and abs(inlet_t_c[0] - inlet_t_c[1]) < 0.01
    is_hot = [
        row.is_hot if row.is_hot is not None else (index == 0 if tie else inlet_t_c[index] >= mean)
        for index, row in enumerate(rows)
    ]
    outlet_t_c: list[float] = []
    unknown: list[int] = []
    for index, row in enumerate(rows):
        if row.outlet_t is None:
            outlet_t_c.append(math.nan)
            unknown.append(index)
        else:
            outlet_t_c.append(row.outlet_t - 273.15)
    if len(unknown) > 2:
        raise InvalidInputError(
            "streams.outlet_t",
            f"{len(unknown)} unknown outlet temperatures; at most two can be solved",
        )

    solver = Solver(
        mixtures=mixtures,
        ideal_gases=ideal_gases,
        eos=eos,
        z=z_rows,
        streams=rows,
        is_hot=is_hot,
        inlet_t_c=inlet_t_c,
        inlet_p_bara=[row.inlet_p / 1.0e5 for row in rows],
        mass_flow=[row.mass_flow for row in rows],
        outlet_t_c=outlet_t_c,
        approach=settings.temperature_approach,
    )

    status = "NOT_RUN"
    message = ""
    if not unknown:
        residual = solver.energy_diff()
        status = "CONVERGED" if abs(residual) < SOLVER_TOLERANCE else "FALLBACK"
        if status == "FALLBACK":
            message = (
                f"active specifications were not met (energy residual {residual:.3e} kW). "
                "Returning a best-effort result; energy balance is not guaranteed."
            )
    elif len(unknown) == 1:
        status = solver.one_unknown(unknown[0])
        if status == "FALLBACK":
            residual = solver.energy_diff()
            message = (
                f"active specifications were not met (energy residual {residual:.3e} kW). "
                "Returning a best-effort result; energy balance is not guaranteed."
            )
    else:
        solver.check_approach_feasibility()
        if solver.maximum_feasible_approach is not None and solver.approach > (
            solver.maximum_feasible_approach + FEASIBILITY_MARGIN
        ):
            status = "INFEASIBLE"
            message = (
                f"specified approach temperature {solver.approach:.3f} C cannot be met; the "
                "hottest hot inlet and the coldest cold inlet, with the fixed outlets, leave "
                f"only {solver.maximum_feasible_approach:.3f} C. Maximum feasible approach is at "
                f"most {solver.maximum_feasible_approach:.3f} C."
            )
        converged = solver.scan_energy_manifold(
            unknown[0], unknown[1]
        ) or solver.scan_energy_manifold(unknown[1], unknown[0])
        best = [solver.outlet_t_c[unknown[0]], solver.outlet_t_c[unknown[1]]]
        if not converged and status != "INFEASIBLE":
            converged = solver.refine_two_unknowns(unknown)
        if not converged:
            solver.outlet_t_c[unknown[0]] = best[0]
            solver.outlet_t_c[unknown[1]] = best[1]
            solver.balance_energy_for_index(unknown[1])
        energy, pinch = solver.residuals_two()
        if status == "INFEASIBLE":
            message += (
                f" Best-effort result: achieved approach {pinch + solver.approach:.3f} C, "
                f"energy residual {energy:.3e} kW."
            )
        elif not solver.converged([energy, pinch]):
            status = "FALLBACK"
            message = (
                f"solver did not meet the specified approach temperature {solver.approach:.3f} C "
                f"(achieved {pinch + solver.approach:.3f} C, energy residual {energy:.3e} kW). "
                "Returning a best-effort result; inspect both residuals."
            )
        elif (
            solver.fixed_outlet_limits_approach
            and solver.maximum_feasible_approach is not None
            and abs(solver.maximum_feasible_approach - solver.approach) < SOLVER_TOLERANCE
            and _pinch_set_by_fixed_streams(solver, unknown)
        ):
            status = "DEGENERATE"
            message = (
                f"the approach temperature {solver.approach:.3f} C is limited by fixed outlets "
                "and locally insensitive along the energy balance; the solved outlet temperatures "
                "are not unique within numerical tolerance."
            )
        else:
            status = "CONVERGED"

    energy_residual_kw = solver.energy_diff()
    duty_w = max(abs(solver.hot_load), abs(solver.cold_load)) * 1000.0
    pinch_c = solver.pinch()
    ua_w_per_k = _solver_ua(solver)
    outlet_t_c = list(solver.outlet_t_c)
    loads = list(solver.loads)
    zone = _zone_pass(solver, settings, solver.mass_flow)

    core = settings.core
    core_thermal_mass = settings.core_thermal_mass
    if settings.size_core:
        core, core_thermal_mass = _size_core(settings, zone, rows)

    transient = (
        _cooldown(zone.ua, core_thermal_mass, settings.cooldown)
        if settings.cooldown is not None
        else []
    )
    mercury_risk, mercury_message = (
        _assess_mercury(settings.exchanger_type, settings.mercury_ppb)
        if settings.mercury_ppb is not None
        else (False, "")
    )

    return LngHeatExchangerResult(
        duty=from_si(duty_w, "W"),
        energy_residual=from_si(energy_residual_kw * 1000.0, "W"),
        pinch=from_si(pinch_c, "K"),
        specified_approach=from_si(settings.temperature_approach, "K"),
        maximum_feasible_approach=None
        if solver.maximum_feasible_approach is None
        else from_si(solver.maximum_feasible_approach, "K"),
        ua=from_si(ua_w_per_k, "W/K"),
        outlet_temperatures=tuple(from_si(value + 273.15, "K") for value in outlet_t_c),
        mita=from_si(zone.mita_c, "K"),
        mita_zone_index=float(zone.mita_zone),
        number_of_effective_zones=float(len(zone.ua)),
        ua_per_zone=tuple(from_si(value, "W/K") for value in zone.ua),
        mita_per_zone=tuple(from_si(value, "K") for value in zone.mita),
        exergy_destruction_per_zone=tuple(from_si(value * 1000.0, "W") for value in zone.exergy),
        total_exergy_destruction=from_si(zone.total_exergy * 1000.0, "W"),
        second_law_efficiency=zone.second_law,
        has_freeze_out_risk=any(zone.freeze),
        thermal_stress_warning=zone.stress_warning,
        thermal_gradient_per_zone=tuple(from_si(value, "K/m") for value in zone.gradient),
        zone_temperature_hot=tuple(from_si(value + 273.15, "K") for value in zone.zone_hot),
        zone_temperature_cold=tuple(from_si(value + 273.15, "K") for value in zone.zone_cold),
        hot_curve_duty=tuple(from_si(load * 1000.0, "W") for load, _ in zone.hot_curve),
        hot_curve_temperature=tuple(from_si(t + 273.15, "K") for _, t in zone.hot_curve),
        cold_curve_duty=tuple(from_si(load * 1000.0, "W") for load, _ in zone.cold_curve),
        cold_curve_temperature=tuple(from_si(t + 273.15, "K") for _, t in zone.cold_curve),
        stream_results=tuple(
            _stream_result(index, rows, is_hot, solver, outlet_t_c, loads, zone)
            for index in range(len(rows))
        ),
        zones=tuple(
            LngZoneRow(
                index=float(index),
                ua=from_si(zone.ua[index], "W/K"),
                mita=from_si(zone.mita[index], "K"),
                exergy_destruction=from_si(zone.exergy[index] * 1000.0, "W"),
                thermal_gradient=from_si(zone.gradient[index], "K/m"),
                freeze_out_risk=zone.freeze[index],
            )
            for index in range(len(zone.ua))
        ),
        transient_points=tuple(
            LngTransientRow(
                time=from_si(time * 3600.0, "h"),
                metal_temperature=from_si(metal + 273.15, "K"),
                fluid_outlet_temperature=from_si(fluid + 273.15, "K"),
                duty=from_si(duty * 1000.0, "W"),
            )
            for time, metal, fluid, duty in transient
        ),
        core_length=from_si(core.length, "m"),
        core_width=from_si(core.width, "m"),
        core_height=from_si(core.height, "m"),
        core_layers=float(core.number_of_layers),
        core_weight=from_si(core.weight, "kg"),
        core_volume=from_si(core.volume(), "m**3"),
        core_thermal_mass=from_si(core_thermal_mass, "J/K"),
        solver_status=status,
        solver_message=message,
        mercury_risk_present=mercury_risk,
        mercury_risk_message=mercury_message,
        exchanger_type=settings.exchanger_type,
        warnings=tuple(warnings),
    )


def _stream_result(
    index: int,
    rows: Sequence[StreamRow],
    is_hot: Sequence[bool],
    solver: Solver,
    outlet_t_c: Sequence[float],
    loads: Sequence[float],
    zone: ZoneData,
) -> LngStreamRow:
    fin = rows[index].fin
    return LngStreamRow(
        index=float(index),
        is_hot=is_hot[index],
        inlet_t=from_si(solver.inlet_t_c[index] + 273.15, "K"),
        outlet_t=from_si(outlet_t_c[index] + 273.15, "K"),
        inlet_p=from_si(solver.inlet_p_bara[index] * 1.0e5, "Pa"),
        duty=from_si(loads[index] * 1000.0, "W"),
        computed_dp=from_si(zone.computed_dp_bar[index] * 1.0e5, "Pa"),
        j_factor=zone.j_factor[index],
        f_factor=zone.f_factor[index],
        fin_hydraulic_diameter=None if fin is None else from_si(fin.hydraulic_diameter(), "m"),
        fin_sigma=None if fin is None else fin.sigma(),
        fin_beta=None if fin is None else from_si(fin.beta(), "1/m"),
    )


def _pinch_set_by_fixed_streams(solver: Solver, unknowns: Sequence[int]) -> bool:
    base_pinch = solver.pinch()
    temperatures = [solver.outlet_t_c[unknowns[0]], solver.outlet_t_c[unknowns[1]]]
    for position in range(2):
        index = unknowns[position]
        balanced = unknowns[1 - position]
        lower, upper = solver.restart_bounds(index)
        step = max(1.0e-2, (upper - lower) * 1.0e-4)
        for direction in (-1.0, 1.0):
            solver.outlet_t_c[unknowns[0]] = temperatures[0]
            solver.outlet_t_c[unknowns[1]] = temperatures[1]
            trial = temperatures[position] + direction * step
            if trial <= lower or trial >= upper:
                continue
            solver.outlet_t_c[index] = trial
            if solver.balance_energy_for_index(balanced):
                energy, pinch = solver.residuals_two()
                if solver.converged([energy, pinch]) and abs(solver.pinch() - base_pinch) < 1.0e-6:
                    solver.outlet_t_c[unknowns[0]] = temperatures[0]
                    solver.outlet_t_c[unknowns[1]] = temperatures[1]
                    return True
    solver.outlet_t_c[unknowns[0]] = temperatures[0]
    solver.outlet_t_c[unknowns[1]] = temperatures[1]
    return False


def _solver_ua(solver: Solver) -> float:
    _, loads, hot_temperatures, cold_temperatures = solver.pinch_details()
    total = 0.0
    for interval in range(1, len(loads)):
        delta_t1 = hot_temperatures[interval - 1] - cold_temperatures[interval - 1]
        delta_t2 = hot_temperatures[interval] - cold_temperatures[interval]
        delta_q = loads[interval] - loads[interval - 1]
        if abs(delta_t1 - delta_t2) < 1e-4:
            lmtd = 0.5 * (delta_t1 + delta_t2)
            if lmtd != 0.0:
                total += 1000.0 * delta_q / lmtd
        elif delta_t2 != 0.0:
            lmtd = (delta_t1 - delta_t2) / math.log(delta_t1 / delta_t2)
            if lmtd >= 0.01:
                total += 1000.0 * delta_q / lmtd
    return abs(total)
