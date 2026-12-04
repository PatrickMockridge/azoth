"""Shared arithmetic for the calibrated solid asphaltene model.

Mirrors ``crates/azoth-eos/src/asphaltene_solid.rs``. The fluid is assembled here
rather than by ``azoth-characterization`` - a base row resolves from the databank and a
pseudo row states its own constants - because the model only flashes, so no
heat-capacity polynomial and no Peneloux shift are carried.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, replace
from typing import Any

from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.units import ureg
from azoth.eos import components as databank
from azoth.eos.cubic import PR, SRK, Cubic
from azoth.eos.mixture import Component, Mixture
from azoth.eos.reference.pt_flash import _pt_flash
from azoth.eos.reference.srk_kappa import srk_kappa

DEFAULT_SOLID_DENSITY = 1150.0
R = 8.314462618
PRESSURE_TOLERANCE_PA = 0.05 * 1.0e5
ASPHALTENE_RICH_MASS_FRACTION = 0.5


@dataclass(frozen=True)
class Row:
    """One component of the model's fluid, in SI."""

    name: str
    pseudo_component: bool
    moles: float
    molar_mass: float | None
    critical_temperature: float | None
    critical_pressure: float | None
    acentric_factor: float | None
    attractive_m: float | None
    normal_liquid_density: float | None


def row_from_mapping(mapping: Mapping[str, Any]) -> Row:
    def number(name: str) -> float | None:
        value = mapping.get(name)
        return None if value is None else float(value)

    return Row(
        name=str(mapping["name"]),
        pseudo_component=bool(mapping["pseudo_component"]),
        moles=float(mapping["moles"]),
        molar_mass=number("molar_mass"),
        critical_temperature=number("critical_temperature"),
        critical_pressure=number("critical_pressure"),
        acentric_factor=number("acentric_factor"),
        attractive_m=number("attractive_m"),
        normal_liquid_density=number("normal_liquid_density"),
    )


def cubic_from(value: str) -> Cubic:
    if value == "pr":
        return PR
    if value == "srk":
        return SRK
    raise InvalidInputError(
        "eos",
        f"{value!r} is not a cubic the asphaltene model runs; expected `pr` or `srk`",
    )


def is_asphaltene(name: str) -> bool:
    lower = name.lower()
    return "asphalten" in lower or lower.startswith("asph_")


def size_asymmetry_kij(
    asphaltene_tc_over_pc: float, component_tc_over_pc: float, exponent: float
) -> float:
    if not (asphaltene_tc_over_pc > 0.0) or not (component_tc_over_pc > 0.0):
        return 0.0
    a = asphaltene_tc_over_pc ** (1.0 / 3.0)
    c = component_tc_over_pc ** (1.0 / 3.0)
    ratio = 2.0 * math.sqrt(a * c) / (a + c)
    return float(1.0 - ratio**exponent)


def asphaltene_index(rows: Sequence[Row], named: str | None) -> int:
    if not rows:
        raise InvalidInputError("components", "a fluid of zero components has no asphaltene")
    found = [index for index, row in enumerate(rows) if is_asphaltene(row.name)]
    if not found:
        raise InvalidInputError(
            "components", "the fluid has no asphaltene component (name containing 'asphalten')"
        )
    if named is not None:
        matches = [index for index in found if rows[index].name == named]
        if not matches:
            raise InvalidInputError(
                "asphaltene_component", f"`{named}` is not an asphaltene row of the fluid"
            )
        index = matches[0]
    elif len(found) == 1:
        index = found[0]
    else:
        raise InvalidInputError(
            "components",
            "the fluid has several asphaltene components; name the one the model is for",
        )
    if rows[index].moles <= 0.0:
        raise InvalidInputError(
            "components", f"the asphaltene row `{rows[index].name}` has no positive inventory"
        )
    if len(found) > 1:
        raise InvalidInputError(
            "components",
            f"the fluid has {len(found)} asphaltene components; the model supports one",
        )
    return index


def default_solid_molar_volume(molar_mass: float, density: float | None) -> float:
    if density is not None and 900.0 <= density <= 1400.0:
        chosen = density
    else:
        chosen = DEFAULT_SOLID_DENSITY
    return molar_mass / chosen


@dataclass
class Built:
    mixture: Mixture
    masses: list[float]
    asphaltene: int
    z: list[float]


def build(rows: Sequence[Row], cubic: Cubic, exponent: float, asphaltene: int) -> Built:
    comps: list[Component] = []
    masses: list[float] = []
    for row in rows:
        if row.pseudo_component:
            tc = row.critical_temperature
            pc = row.critical_pressure
            omega = row.acentric_factor
            molar_mass = row.molar_mass
            if tc is None or pc is None or omega is None or molar_mass is None:
                raise InvalidInputError(
                    "components",
                    f"the pseudo row `{row.name}` states no "
                    + ("critical temperature" if tc is None else "critical constants"),
                )
            fitted = row.attractive_m
            if fitted is None:
                fitted = srk_kappa(omega).kappa
            comps.append(
                Component(
                    Tc=ureg.Quantity(tc, "K"),
                    Pc=ureg.Quantity(pc, "Pa"),
                    omega=omega,
                    molar_mass=ureg.Quantity(molar_mass, "kg/mol"),
                    alpha_params=(fitted,),
                )
            )
            masses.append(molar_mass)
        else:
            base = databank.component(row.name)
            if base.molar_mass is None:
                raise PropertyUnavailableError(
                    row.name,
                    "molar mass",
                    "the asphaltene mass fraction reads every component's molar mass",
                )
            fitted = row.attractive_m
            if fitted is None:
                fitted = srk_kappa(base.omega).kappa
            comps.append(replace(base, alpha_params=(fitted,)))
            masses.append(float(base.molar_mass.to("kg/mol").magnitude))

    n = len(comps)
    kij = [[0.0] * n for _ in range(n)]
    # NeqSim's `setMixingRule("classic")` is rule 2, the database's pairs.
    pairs = databank.kij_for(tuple(row.name for row in rows), eos="srk" if cubic is SRK else "pr")
    for (first, second), value in pairs.items():
        if rows[first].pseudo_component or rows[second].pseudo_component:
            continue
        kij[first][second] = value
        kij[second][first] = value
    asph = rows[asphaltene]
    asph_tc = asph.critical_temperature
    asph_pc = asph.critical_pressure
    if asph_tc is None or asph_pc is None:
        raise InvalidInputError("components", "the asphaltene row states no critical constants")
    for k in range(n):
        if k == asphaltene or rows[k].name.lower() == "water":
            continue
        tc = rows[k].critical_temperature
        pc = rows[k].critical_pressure
        if tc is None or pc is None:
            entry = databank.entry(rows[k].name)
            tc = entry.Tc.to("K").magnitude if tc is None else tc
            pc = entry.Pc.to("Pa").magnitude if pc is None else pc
        value = size_asymmetry_kij(asph_tc / asph_pc, tc / pc, exponent)
        kij[asphaltene][k] = value
        kij[k][asphaltene] = value

    total = sum(row.moles for row in rows)
    z = [row.moles / total for row in rows]
    mixture = Mixture(
        components=tuple(comps),
        kij=tuple(tuple(row) for row in kij),
        cubic=cubic,
        alpha="srk_fitted" if cubic is SRK else "pr",
    )
    return Built(mixture=mixture, masses=masses, asphaltene=asphaltene, z=z)


def _phase_candidates(
    result: Any,
    mixture: Mixture,
    temperature_k: float,
    pressure_pa: float,
    zinc: Sequence[float],
) -> list[tuple[Sequence[float], Sequence[float]]]:
    """The phase compositions a flash leaves: two for a split, and **the feed** for a
    single-phase answer, whose fugacity coefficients are re-evaluated at `z`."""
    phase = getattr(result.phase, "value", str(result.phase))
    if phase == "two_phase":
        return [
            (result.x, result.ln_phi_liquid),
            (result.y, result.ln_phi_vapour),
        ]
    from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

    state = phase_state(
        reduced_parameters(mixture, temperature_k, pressure_pa),
        mixture.kij,
        list(zinc),
        liquid=phase != "all_vapour",
    )
    return [(list(zinc), state.ln_phi)]


def ln_asphaltene_fugacity(
    built: Built, temperature_k: float, pressure_pa: float
) -> tuple[float, bool]:
    # The class's TPflash does not raise on a non-converged iterate; it reads the phases
    # anyway, so the scan can pass through a state a strict flash would refuse.
    result, _converged = _pt_flash(
        built.mixture,
        ureg.Quantity(temperature_k, "K"),
        ureg.Quantity(pressure_pa, "Pa"),
        built.z,
        strict=False,
    )
    candidates = _phase_candidates(result, built.mixture, temperature_k, pressure_pa, built.z)
    split = False
    best_x = -1.0
    ln_f = math.nan
    for x, ln_phi in candidates:
        total_mass = sum(x[i] * built.masses[i] for i in range(len(x)))
        asphaltene_mass = x[built.asphaltene] * built.masses[built.asphaltene]
        if (
            len(candidates) > 1
            and total_mass > 0.0
            and asphaltene_mass / total_mass > ASPHALTENE_RICH_MASS_FRACTION
        ):
            split = True
        x_asph = x[built.asphaltene]
        phi = math.exp(ln_phi[built.asphaltene])
        if x_asph > best_x and x_asph > 0.0 and phi > 0.0 and math.isfinite(phi):
            best_x = x_asph
            ln_f = math.log(x_asph) + math.log(phi) + math.log(pressure_pa / 1.0e5)
    if not math.isfinite(ln_f):
        raise PropertyUnavailableError(
            "asphaltene",
            "fugacity",
            f"no finite asphaltene fugacity at {temperature_k} K and {pressure_pa} Pa",
        )
    return ln_f, split


def ln_solid_fugacity(
    ln_reference_fugacity: float,
    solid_molar_volume: float,
    solid_enthalpy: float,
    temperature_k: float,
    pressure_pa: float,
    reference_temperature: float,
    reference_pressure: float,
) -> float:
    return (
        ln_reference_fugacity
        + solid_molar_volume * (pressure_pa - reference_pressure) / (R * temperature_k)
        - solid_enthalpy / R * (1.0 / temperature_k - 1.0 / reference_temperature)
    )


@dataclass
class State:
    ln_fluid: float
    ln_solid: float
    supersaturation: float
    split: bool


def state(
    rows: Sequence[Row],
    cubic: Cubic,
    exponent: float,
    asphaltene: int,
    temperature_k: float,
    pressure_pa: float,
    ln_reference_fugacity: float,
    solid_molar_volume: float,
    solid_enthalpy: float,
    reference_temperature: float,
    reference_pressure: float,
) -> State:
    built = build(rows, cubic, exponent, asphaltene)
    ln_fluid, split = ln_asphaltene_fugacity(built, temperature_k, pressure_pa)
    ln_solid = ln_solid_fugacity(
        ln_reference_fugacity,
        solid_molar_volume,
        solid_enthalpy,
        temperature_k,
        pressure_pa,
        reference_temperature,
        reference_pressure,
    )
    return State(
        ln_fluid=ln_fluid,
        ln_solid=ln_solid,
        supersaturation=ln_fluid - ln_solid,
        split=split,
    )


def precipitated_fraction(
    rows: Sequence[Row],
    cubic: Cubic,
    exponent: float,
    asphaltene: int,
    temperature_k: float,
    pressure_pa: float,
    ln_reference_fugacity: float,
    solid_molar_volume: float,
    solid_enthalpy: float,
    reference_temperature: float,
    reference_pressure: float,
) -> float:
    current = state(
        rows,
        cubic,
        exponent,
        asphaltene,
        temperature_k,
        pressure_pa,
        ln_reference_fugacity,
        solid_molar_volume,
        solid_enthalpy,
        reference_temperature,
        reference_pressure,
    )
    if current.supersaturation <= 0.0:
        return 0.0
    total = rows[asphaltene].moles
    low = 0.0
    high = total
    for _ in range(50):
        if high - low <= 1.0e-6 * total:
            break
        mid = 0.5 * (low + high)
        trial = list(rows)
        trial[asphaltene] = replace(trial[asphaltene], moles=trial[asphaltene].moles - mid)
        built = build(trial, cubic, exponent, asphaltene)
        ln_fluid, _ = ln_asphaltene_fugacity(built, temperature_k, pressure_pa)
        if ln_fluid > current.ln_solid:
            low = mid
        else:
            high = mid
    return 0.5 * (low + high) / total


def onset_pressures(
    rows: Sequence[Row],
    cubic: Cubic,
    exponent: float,
    asphaltene: int,
    temperature_k: float,
    maximum_pressure: float,
    minimum_pressure: float,
    step: float,
    ln_reference_fugacity: float,
    solid_molar_volume: float,
    solid_enthalpy: float,
    reference_temperature: float,
    reference_pressure: float,
) -> tuple[float | None, float | None, bool]:
    if not (step > 0.0):
        raise InvalidInputError("pressure_step", "the pressure step must be positive")
    if not (minimum_pressure > 0.0):
        raise InvalidInputError("minimum_pressure", "the minimum pressure must be positive")
    if not (maximum_pressure > minimum_pressure):
        raise InvalidInputError("maximum_pressure", "the maximum pressure must exceed the minimum")

    def saturation(pressure: float) -> float:
        return state(
            rows,
            cubic,
            exponent,
            asphaltene,
            temperature_k,
            pressure,
            ln_reference_fugacity,
            solid_molar_volume,
            solid_enthalpy,
            reference_temperature,
            reference_pressure,
        ).supersaturation

    def bisect(low: float, high: float) -> float:
        low_positive = saturation(low) > 0.0
        for _ in range(60):
            if high - low <= PRESSURE_TOLERANCE_PA:
                break
            mid = 0.5 * (low + high)
            if (saturation(mid) > 0.0) == low_positive:
                low = mid
            else:
                high = mid
        return 0.5 * (low + high)

    previous_pressure = maximum_pressure
    previous = saturation(previous_pressure)
    unstable_at_maximum = previous > 0.0
    upper: float | None = None
    lower: float | None = None
    while previous_pressure > minimum_pressure:
        pressure = max(minimum_pressure, previous_pressure - step)
        value = saturation(pressure)
        if previous <= 0.0 and value > 0.0 and upper is None:
            upper = bisect(pressure, previous_pressure)
        elif previous > 0.0 and value <= 0.0 and (upper is not None or unstable_at_maximum):
            lower = bisect(pressure, previous_pressure)
            break
        previous = value
        previous_pressure = pressure
    return upper, lower, unstable_at_maximum


def same_composition(a: Sequence[Row], b: Sequence[Row]) -> bool:
    if len(a) != len(b):
        return False
    total_a = sum(row.moles for row in a)
    total_b = sum(row.moles for row in b)
    return all(
        left.name == right.name and abs(left.moles / total_a - right.moles / total_b) <= 1.0e-9
        for left, right in zip(a, b, strict=True)
    )
