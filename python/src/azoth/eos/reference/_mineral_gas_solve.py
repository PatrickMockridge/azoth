"""The gas solve the reservoir mineral estimators share.

Mirror of ``crates/azoth-eos/src/mineral_gas_solve.rs``:
``SolidGasReactionEquilibrium.solveForGas``'s repeated flashes, the trace-mercury
content-per-fugacity sum and the two phase-rule margins. Internal to the two reservoir
reference modules; not an id.
"""

from __future__ import annotations

import math
from dataclasses import dataclass, field

from azoth.core.errors import InvalidInputError
from azoth.core.result import TpMultiflashResult
from azoth.core.units import ureg
from azoth.core.warnings import Warning, WarningCode
from azoth.eos.mixture import Mixture
from azoth.eos.reference import _mineral_thermo as table
from azoth.eos.reference.mercury_phase_equilibrium import _fluid_mixture
from azoth.eos.reference.tp_multiflash import tp_multiflash

MOLES_PER_SM3 = 42.29255785
MOLES_PER_NM3 = 44.61503
MERCURY_MOLAR_MASS = 0.20059
TRACE_MOLE_FRACTION = 1.0e-10
H2S_SEED = 1.0e-9
SOLVER_TOLERANCE = 1.0e-9
SOLVER_MAX_ITERATIONS = 100
MAX_LOG_STEP = math.log(1000.0)


@dataclass(slots=True)
class ReservoirFluid:
    """A reservoir fluid and the mixture its flashes use."""

    names: list[str]
    z: list[float]
    mixture: Mixture

    def __post_init__(self) -> None:
        """The caller's composition, checked rather than renormalised.

        The mirror of Rust's `ReservoirFluid::new`: a length, sign or finite check and
        the sum, all on field `z`, so the degenerate sweep lands both backends on the
        same refusal. A derived composition goes through here too - `with_z` and
        `at_temperature` scale one that already sums to one.
        """
        if len(self.z) != len(self.names):
            raise InvalidInputError(
                "z",
                f"a feed for {len(self.names)} components has {len(self.z)} entries",
            )
        if any(not math.isfinite(value) or value < 0.0 for value in self.z):
            raise InvalidInputError("z", "a mole fraction is finite and non-negative")
        total = sum(self.z)
        if abs(total - 1.0) > 1.0e-9:
            raise InvalidInputError(
                "z",
                f"the mole fractions sum to {total}, not to one. Renormalising them here "
                f"would make a composition error invisible in every number downstream, so "
                f"it is refused instead",
            )

    temperature: float
    pressure: float

    def index(self, name: str) -> int:
        try:
            return self.names.index(name)
        except ValueError:
            raise InvalidInputError("components", f"the fluid does not contain {name}") from None

    def has(self, name: str) -> bool:
        return name in self.names

    @property
    def pressure_bar(self) -> float:
        return self.pressure / 1.0e5

    def at_temperature(self, temperature: float) -> ReservoirFluid:
        return ReservoirFluid(self.names, self.z, self.mixture, temperature, self.pressure)

    def with_z(self, z: list[float]) -> ReservoirFluid:
        return ReservoirFluid(self.names, list(z), self.mixture, self.temperature, self.pressure)

    def reference_phase(self, flash: TpMultiflashResult) -> int:
        """The phase the fugacities are read from: the largest compressibility factor."""
        best = 0
        best_z = -math.inf
        for index, value in enumerate(flash.z_factor):
            if math.isfinite(value) and value > best_z:
                best = index
                best_z = value
        if best_z == -math.inf:
            raise InvalidInputError(
                "components",
                "the flash returned no phase with a finite compressibility factor",
            )
        if len(flash.ln_phi[best]) != len(self.names):
            raise InvalidInputError(
                "components",
                f"the reference phase has no fugacity coefficients for the fluid's "
                f"{len(self.names)} components",
            )
        return best

    def fugacity_bar(self, flash: TpMultiflashResult, phase: int, index: int) -> float:
        value = flash.x[phase][index] * math.exp(flash.ln_phi[phase][index]) * self.pressure_bar
        if not math.isfinite(value) or value <= 0.0:
            raise InvalidInputError(
                "components",
                f"the flash gives {self.names[index]} a fugacity of {value} bar; the "
                f"mineral reaction needs a positive finite one",
            )
        return value


@dataclass(slots=True)
class GasSolve:
    """One solved buffered gas."""

    ppm: float
    fugacity_bar: float
    methane_fugacity_bar: float
    co2_fugacity_bar: float
    converged: bool
    warnings: list[Warning] = field(default_factory=list)


@dataclass(slots=True)
class BufferedH2s:
    """The pyrite-siderite buffer and the two phase-rule margins."""

    solve: GasSolve
    siderite_margin: float
    pyrite_margin: float


def gas_species(reaction_row: table.Reaction) -> list[str]:
    names: list[str] = []
    for name, _coefficient in reaction_row.components:
        row = table.species(name)
        if row is not None and row.phase == "ideal_gas":
            names.append(name)
    return names


def coefficient(reaction_row: table.Reaction, name: str) -> float:
    row = table.component(reaction_row, name)
    if row is None:
        raise InvalidInputError("buffer", f"the reaction does not carry {name}")
    return row[1]


def reaction_warnings(reaction_row: table.Reaction, temperature: float) -> list[Warning]:
    warnings: list[Warning] = []
    for name, _coefficient in reaction_row.components:
        row = table.species(name)
        if row is None:
            continue
        if not table.is_within_data_range(row, temperature):
            warnings.append(
                Warning(
                    WarningCode.OUT_OF_VALID_RANGE,
                    f"{row.name} heat capacity extrapolated at constant Cp outside "
                    f"{table.minimum_temperature(row):.1f}-"
                    f"{table.maximum_temperature(row):.1f} K "
                    f"(T = {temperature:.2f} K)",
                )
            )
        if table.uses_metastable_liquid_reference(row, temperature):
            warnings.append(
                Warning(
                    WarningCode.OUT_OF_VALID_RANGE,
                    f"{row.name} uses a metastable 1-bar liquid reference above its "
                    f"boiling point (IAPWS-IF97 Region 1 continuation)",
                )
            )
    unquantified = table.species_without_uncertainty(reaction_row)
    if unquantified:
        warnings.append(
            Warning(
                WarningCode.MISSING_EVIDENCE,
                f"Uncertainty not quantified for [{', '.join(unquantified)}]; log10 K "
                f"uncertainty is a lower bound",
            )
        )
    return warnings


def solve_for_gas(
    fluid: ReservoirFluid,
    reaction_row: table.Reaction,
    activities: tuple[tuple[str, float], ...],
    target: str,
) -> GasSolve:
    gases = gas_species(reaction_row)
    for gas in gases:
        if not fluid.has(gas):
            raise InvalidInputError(
                "components",
                f"the fluid must contain gas species {gas} of the mineral reaction",
            )
    target_index = fluid.index(target)
    target_coefficient = coefficient(reaction_row, target)
    if target_coefficient == 0.0:
        raise InvalidInputError("buffer", f"{target} has a zero coefficient in the reaction")
    moles = list(fluid.z)
    total = sum(moles)
    if not (moles[target_index] > 0.0):
        moles[target_index] = H2S_SEED * total
        total += moles[target_index]
    for gas in gases:
        if gas == target:
            continue
        index = fluid.index(gas)
        if not (moles[index] > 0.0):
            raise InvalidInputError(
                "components", f"the fluid must contain a positive amount of {gas}"
            )

    temperature = fluid.temperature
    pressure_bar = fluid.pressure_bar
    ln_target = table.ln_equilibrium_gas_fugacity_quotient(
        reaction_row, activities, temperature, pressure_bar
    )
    warnings = reaction_warnings(reaction_row, temperature)
    converged = False
    iterations = 0
    last_fugacities: list[float] = []
    while iterations < SOLVER_MAX_ITERATIONS:
        iterations += 1
        z = [value / total for value in moles]
        flash = tp_multiflash(
            fluid.mixture,
            ureg.Quantity(temperature, "K"),
            ureg.Quantity(fluid.pressure, "Pa"),
            z,
        )
        phase = fluid.reference_phase(flash)
        ln_quotient = 0.0
        last_fugacities = []
        for gas in gases:
            index = fluid.index(gas)
            fugacity = fluid.fugacity_bar(flash, phase, index)
            last_fugacities.append(fugacity)
            ln_quotient += coefficient(reaction_row, gas) * math.log(fugacity)
        residual = ln_target - ln_quotient
        if abs(residual) < SOLVER_TOLERANCE:
            converged = True
        if converged or iterations == SOLVER_MAX_ITERATIONS:
            break
        step = max(-MAX_LOG_STEP, min(MAX_LOG_STEP, residual / target_coefficient))
        updated = moles[target_index] * math.exp(step)
        total += updated - moles[target_index]
        moles[target_index] = updated
    if not converged:
        warnings.append(
            Warning(
                WarningCode.SOLVER_NOT_CONVERGED,
                "Solver did not converge; results are the last iterate",
            )
        )
    target_position = gases.index(target)
    methane_index = gases.index("methane")
    co2_index = gases.index("CO2")
    return GasSolve(
        ppm=moles[target_index] / total * 1.0e6,
        fugacity_bar=last_fugacities[target_position],
        methane_fugacity_bar=last_fugacities[methane_index],
        co2_fugacity_bar=last_fugacities[co2_index],
        converged=converged,
        warnings=warnings,
    )


def buffered_h2s(
    fluid: ReservoirFluid, fe_carbonate_activity: float, water_activity: float
) -> BufferedH2s:
    buffer = table.reaction(table.H2S_REACTIONS, "pyrite-siderite")
    if buffer is None:
        raise InvalidInputError("buffer", "the pyrite-siderite reaction is missing")
    activities = (
        ("siderite", fe_carbonate_activity),
        ("water", water_activity),
    )
    solve = solve_for_gas(fluid, buffer, activities, "H2S")

    boundary = table.reaction(table.H2S_REACTIONS, "siderite-magnetite")
    if boundary is None:
        raise InvalidInputError("buffer", "the siderite-magnetite reaction is missing")
    ln_quotient = table.ln_equilibrium_gas_fugacity_quotient(
        boundary, activities, fluid.temperature, fluid.pressure_bar
    )
    co2_boundary = math.exp((ln_quotient - math.log(solve.methane_fugacity_bar)) / 11.0)
    siderite_margin = math.log10(solve.co2_fugacity_bar / co2_boundary)

    pyrite = table.reaction(table.H2S_REACTIONS, "pyrite-pyrrhotite")
    if pyrite is None:
        raise InvalidInputError("buffer", "the pyrite-pyrrhotite reaction is missing")
    ln_boundary = table.ln_equilibrium_gas_fugacity(
        pyrite,
        "H2S",
        (("methane", solve.methane_fugacity_bar), ("CO2", solve.co2_fugacity_bar)),
        (("water", water_activity),),
        fluid.temperature,
        fluid.pressure_bar,
    )
    if ln_boundary is None:
        raise InvalidInputError(
            "buffer",
            "the pyrite-pyrrhotite boundary needs the methane and CO2 fugacities",
        )
    pyrite_margin = math.log10(solve.fugacity_bar / math.exp(ln_boundary))
    return BufferedH2s(
        solve=solve,
        siderite_margin=siderite_margin,
        pyrite_margin=pyrite_margin,
    )


def mercury_concentration(mole_fraction: float, unit: str) -> float | None:
    if unit == "ug/Sm3":
        return mole_fraction * MERCURY_MOLAR_MASS * 1.0e9 * MOLES_PER_SM3
    if unit == "ug/Nm3":
        return mole_fraction * MERCURY_MOLAR_MASS * 1.0e9 * MOLES_PER_NM3
    if unit == "ppb":
        return mole_fraction * 1.0e9
    return None


def fluid_mixture(eos: str, names: list[str]) -> Mixture:
    """The mixture a fluid model names."""
    mixture, _ = _fluid_mixture(eos, names)
    return mixture
