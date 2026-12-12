//! The gas solve the reservoir mineral estimators share.
//!
//! `ReservoirH2SEstimator` and `ReservoirMercuryEstimator` both float a reservoir fluid,
//! read gas fugacities from the least-dense phase and solve a mineral reaction by
//! repeated flashes. `SolidGasReactionEquilibrium.solveForGas` is the H2S iteration; the
//! mercury estimator's trace flash and content-per-fugacity sum are here too. This is an
//! internal module, not an id.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, Warning, WarningCode};

use crate::mercury_phase_equilibrium::fluid_mixture;
use crate::mineral_thermo::{self as table, Reaction, SpeciesPhase};
use crate::mixture::Mixture;
use crate::results::TpMultiflashResult;
use crate::tp_multiflash::tp_multiflash;

/// Moles of ideal gas in one standard cubic metre at 15 C and 1.01325 bara.
pub(crate) const MOLES_PER_SM3: f64 = 42.29255785;
/// Moles of ideal gas in one normal cubic metre at 0 C and 1.01325 bara.
pub(crate) const MOLES_PER_NM3: f64 = 44.61503;
/// Molar mass of mercury as the estimator's conversion uses it, kg/mol.
pub(crate) const MERCURY_MOLAR_MASS: f64 = 0.20059;
/// The trace mercury mole fraction of the reference flash.
pub(crate) const TRACE_MOLE_FRACTION: f64 = 1.0e-10;
/// The H2S seed of a fluid that carries none, as a mole fraction.
pub(crate) const H2S_SEED: f64 = 1.0e-9;
/// The tolerance on the logarithm of the gas fugacity quotient.
const SOLVER_TOLERANCE: f64 = 1.0e-9;
/// The solver's iteration cap.
const SOLVER_MAX_ITERATIONS: u32 = 100;
/// The largest logarithmic step of one solve iteration.
const MAX_LOG_STEP: f64 = 6.907_755_278_982_137; // ln 1000

/// A reservoir fluid and the mixture its flashes use.
pub(crate) struct ReservoirFluid {
    /// Component names in input order.
    pub(crate) names: Vec<String>,
    /// Overall mole fractions, checked rather than renormalised.
    pub(crate) z: Vec<f64>,
    /// The mixture the flash evaluates.
    pub(crate) mixture: Mixture,
    /// Absolute temperature.
    pub(crate) temperature: ThermodynamicTemperature,
    /// Absolute pressure.
    pub(crate) pressure: Pressure,
}

impl ReservoirFluid {
    /// A fluid from names, composition, state and EOS.
    ///
    /// # Errors
    /// A composition whose length, sign or sum is not a composition; an unknown EOS; a
    /// name the databank does not carry.
    pub(crate) fn new(
        components: &[&str],
        eos: &str,
        temperature: ThermodynamicTemperature,
        pressure: Pressure,
        z: &[f64],
    ) -> Result<Self> {
        if z.len() != components.len() {
            return Err(AzothError::invalid_input(
                "z",
                format!(
                    "a feed for {} components has {} entries",
                    components.len(),
                    z.len()
                ),
            ));
        }
        if z.iter().any(|value| !value.is_finite() || *value < 0.0) {
            return Err(AzothError::invalid_input(
                "z",
                "a mole fraction is finite and non-negative",
            ));
        }
        let sum: f64 = z.iter().sum();
        if (sum - 1.0).abs() > 1.0e-9 {
            return Err(AzothError::invalid_input(
                "z",
                format!(
                    "the mole fractions sum to {sum}, not to one. Renormalising them here \
                     would make a composition error invisible in every number downstream, \
                     so it is refused instead"
                ),
            ));
        }
        let names: Vec<String> = components.iter().map(|name| (*name).to_string()).collect();
        let mixture = fluid_mixture(eos, components)?;
        Ok(Self {
            names,
            z: z.to_vec(),
            mixture,
            temperature,
            pressure,
        })
    }

    /// The index of a named component.
    pub(crate) fn index(&self, name: &str) -> Result<usize> {
        self.names
            .iter()
            .position(|candidate| candidate == name)
            .ok_or_else(|| {
                AzothError::invalid_input(
                    "components",
                    format!("the fluid does not contain {name}"),
                )
            })
    }

    /// Whether the fluid carries a named component.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.names.iter().any(|candidate| candidate == name)
    }

    /// The pressure in bar, the scale the reaction table works in.
    pub(crate) fn pressure_bar(&self) -> f64 {
        self.pressure.value / 1.0e5
    }

    /// The same fluid at another temperature; the mixture and composition are shared.
    pub(crate) fn at_temperature(&self, temperature: ThermodynamicTemperature) -> Self {
        Self {
            names: self.names.clone(),
            z: self.z.clone(),
            mixture: self.mixture.clone(),
            temperature,
            pressure: self.pressure,
        }
    }

    /// The same mixture at another composition.
    pub(crate) fn with_z(&self, z: &[f64]) -> Self {
        Self {
            names: self.names.clone(),
            z: z.to_vec(),
            mixture: self.mixture.clone(),
            temperature: self.temperature,
            pressure: self.pressure,
        }
    }

    /// The index of the phase the fugacities are read from.
    ///
    /// The class reads phase 0; NeqSim orders phases by density, least dense first, so
    /// the equivalent here is the largest compressibility factor.
    pub(crate) fn reference_phase(&self, flash: &TpMultiflashResult) -> Result<usize> {
        let mut best = 0;
        let mut best_z = f64::NEG_INFINITY;
        for (index, value) in flash.z_factor.iter().enumerate() {
            if value.is_finite() && *value > best_z {
                best = index;
                best_z = *value;
            }
        }
        if best_z == f64::NEG_INFINITY {
            return Err(AzothError::invalid_input(
                "components",
                "the flash returned no phase with a finite compressibility factor",
            ));
        }
        if flash.ln_phi[best].len() != self.names.len() {
            return Err(AzothError::invalid_input(
                "components",
                format!(
                    "the reference phase has no fugacity coefficients for the fluid's {} \
                     components",
                    self.names.len()
                ),
            ));
        }
        Ok(best)
    }

    /// The fugacity of one gas in the reference phase, in bar.
    pub(crate) fn fugacity_bar(
        &self,
        flash: &TpMultiflashResult,
        phase: usize,
        index: usize,
    ) -> Result<f64> {
        let value = flash.x[phase][index] * flash.ln_phi[phase][index].exp() * self.pressure_bar();
        if !value.is_finite() || value <= 0.0 {
            return Err(AzothError::invalid_input(
                "components",
                format!(
                    "the flash gives {} a fugacity of {value} bar; the mineral reaction \
                     needs a positive finite one",
                    self.names[index]
                ),
            ));
        }
        Ok(value)
    }
}

/// One solved buffered gas.
pub(crate) struct GasSolve {
    /// The buffered gas's mole fraction of the whole fluid, times 1e6.
    pub(crate) ppm: f64,
    /// The buffered gas's fugacity, bar.
    pub(crate) fugacity_bar: f64,
    /// The methane fugacity at the solution, bar.
    pub(crate) methane_fugacity_bar: f64,
    /// The CO2 fugacity at the solution, bar.
    pub(crate) co2_fugacity_bar: f64,
    /// Whether the solve met its tolerance.
    pub(crate) converged: bool,
    /// Caveats of the solve.
    pub(crate) warnings: Vec<Warning>,
}

/// The reaction's own warnings: heat-capacity extrapolation, the metastable water
/// reference and the unquantified uncertainty rows.
pub(crate) fn reaction_warnings(reaction: &Reaction, temperature: f64) -> Vec<Warning> {
    let mut warnings = Vec::new();
    for component in reaction.components {
        let Some(row) = table::species(component.species) else {
            continue;
        };
        if !table::is_within_data_range(row, temperature) {
            warnings.push(Warning::new(
                WarningCode::OutOfValidRange,
                format!(
                    "{} heat capacity extrapolated at constant Cp outside {:.1}-{:.1} K \
                     (T = {:.2} K)",
                    row.name,
                    table::minimum_temperature(row),
                    table::maximum_temperature(row),
                    temperature
                ),
            ));
        }
        if table::uses_metastable_liquid_reference(row, temperature) {
            warnings.push(Warning::new(
                WarningCode::OutOfValidRange,
                format!(
                    "{} uses a metastable 1-bar liquid reference above its boiling point \
                     (IAPWS-IF97 Region 1 continuation)",
                    row.name
                ),
            ));
        }
    }
    let unquantified = table::species_without_uncertainty(reaction);
    if !unquantified.is_empty() {
        let names: Vec<&str> = unquantified.to_vec();
        warnings.push(Warning::new(
            WarningCode::MissingEvidence,
            format!(
                "Uncertainty not quantified for [{}]; log10 K uncertainty is a lower bound",
                names.join(", ")
            ),
        ));
    }
    warnings
}

/// The gas species of a reaction, in insertion order.
pub(crate) fn gas_species(reaction: &Reaction) -> Vec<&'static str> {
    reaction
        .components
        .iter()
        .filter(|component| {
            table::species(component.species).is_some_and(|row| row.phase == SpeciesPhase::IdealGas)
        })
        .map(|component| component.species)
        .collect()
}

/// The coefficient of a named species.
pub(crate) fn coefficient(reaction: &Reaction, name: &str) -> Result<f64> {
    table::component(reaction, name)
        .map(|component| component.coefficient)
        .ok_or_else(|| {
            AzothError::invalid_input("buffer", format!("the reaction does not carry {name}"))
        })
}

/// Solves one gas of a reaction against the fluid by repeated flashes.
///
/// # Errors
/// A gas species missing from the fluid, a non-positive amount of a gas other than the
/// target, or whatever the flash refuses.
pub(crate) fn solve_for_gas(
    fluid: &ReservoirFluid,
    reaction: &Reaction,
    activities: &[(&str, f64)],
    target: &str,
) -> Result<GasSolve> {
    let gases = gas_species(reaction);
    for gas in &gases {
        if !fluid.has(gas) {
            return Err(AzothError::invalid_input(
                "components",
                format!("the fluid must contain gas species {gas} of the mineral reaction"),
            ));
        }
    }
    let target_index = fluid.index(target)?;
    let target_coefficient = coefficient(reaction, target)?;
    if target_coefficient == 0.0 {
        return Err(AzothError::invalid_input(
            "buffer",
            format!("{target} has a zero coefficient in the reaction"),
        ));
    }
    let mut moles = fluid.z.clone();
    let mut total: f64 = moles.iter().sum();
    if moles[target_index].is_nan() || moles[target_index] <= 0.0 {
        moles[target_index] = H2S_SEED * total;
        total += moles[target_index];
    }
    for gas in &gases {
        if *gas == target {
            continue;
        }
        let index = fluid.index(gas)?;
        if moles[index].is_nan() || moles[index] <= 0.0 {
            return Err(AzothError::invalid_input(
                "components",
                format!("the fluid must contain a positive amount of {gas}"),
            ));
        }
    }

    let temperature = fluid.temperature.value;
    let pressure_bar = fluid.pressure_bar();
    let ln_target = table::ln_equilibrium_gas_fugacity_quotient(
        reaction,
        activities,
        temperature,
        pressure_bar,
    );

    let mut warnings = reaction_warnings(reaction, temperature);
    let mut converged = false;
    let mut iterations = 0;
    let mut last_fugacities: Vec<f64> = Vec::new();
    while iterations < SOLVER_MAX_ITERATIONS {
        iterations += 1;
        let z: Vec<f64> = moles.iter().map(|value| value / total).collect();
        let flash = tp_multiflash(&fluid.mixture, fluid.temperature, fluid.pressure, &z)?;
        let phase = fluid.reference_phase(&flash)?;
        let mut ln_quotient = 0.0;
        last_fugacities.clear();
        for gas in &gases {
            let index = fluid.index(gas)?;
            let fugacity = fluid.fugacity_bar(&flash, phase, index)?;
            last_fugacities.push(fugacity);
            ln_quotient += coefficient(reaction, gas)? * fugacity.ln();
        }
        let residual = ln_target - ln_quotient;
        if residual.abs() < SOLVER_TOLERANCE {
            converged = true;
        }
        if converged || iterations == SOLVER_MAX_ITERATIONS {
            break;
        }
        let step = (residual / target_coefficient).clamp(-MAX_LOG_STEP, MAX_LOG_STEP);
        let updated = moles[target_index] * step.exp();
        total += updated - moles[target_index];
        moles[target_index] = updated;
    }
    if !converged {
        warnings.push(Warning::new(
            WarningCode::SolverNotConverged,
            "Solver did not converge; results are the last iterate",
        ));
    }

    let target_position = gases.iter().position(|gas| *gas == target).ok_or_else(|| {
        AzothError::invalid_input("buffer", format!("{target} is not a gas of the reaction"))
    })?;
    let methane_index = gases
        .iter()
        .position(|gas| *gas == "methane")
        .ok_or_else(|| AzothError::invalid_input("buffer", "the reaction carries no methane"))?;
    let co2_index = gases
        .iter()
        .position(|gas| *gas == "CO2")
        .ok_or_else(|| AzothError::invalid_input("buffer", "the reaction carries no CO2"))?;

    Ok(GasSolve {
        ppm: moles[target_index] / total * 1.0e6,
        fugacity_bar: last_fugacities[target_position],
        methane_fugacity_bar: last_fugacities[methane_index],
        co2_fugacity_bar: last_fugacities[co2_index],
        converged,
        warnings,
    })
}

/// The pyrite-siderite buffer's H2S and the two phase-rule margins.
pub(crate) struct BufferedH2s {
    /// The solved buffer.
    pub(crate) solve: GasSolve,
    /// `log10(f_CO2 / f_CO2,boundary)`; positive means siderite is stable.
    pub(crate) siderite_margin: f64,
    /// `log10(f_H2S / f_H2S,boundary)`; positive means pyrite is stable.
    pub(crate) pyrite_margin: f64,
}

/// Buffers a fluid's H2S with pyrite and siderite and checks the two phase-rule boundaries.
pub(crate) fn buffered_h2s(
    fluid: &ReservoirFluid,
    fe_carbonate_activity: f64,
    water_activity: f64,
) -> Result<BufferedH2s> {
    let buffer = table::reaction(&table::H2S_REACTIONS, "pyrite-siderite").ok_or_else(|| {
        AzothError::invalid_input("buffer", "the pyrite-siderite reaction is missing")
    })?;
    let activities = [
        ("siderite", fe_carbonate_activity),
        ("water", water_activity),
    ];
    let solve = solve_for_gas(fluid, buffer, &activities, "H2S")?;

    let boundary =
        table::reaction(&table::H2S_REACTIONS, "siderite-magnetite").ok_or_else(|| {
            AzothError::invalid_input("buffer", "the siderite-magnetite reaction is missing")
        })?;
    let ln_quotient = table::ln_equilibrium_gas_fugacity_quotient(
        boundary,
        &activities,
        fluid.temperature.value,
        fluid.pressure_bar(),
    );
    let co2_boundary = ((ln_quotient - solve.methane_fugacity_bar.ln()) / 11.0).exp();
    let siderite_margin = (solve.co2_fugacity_bar / co2_boundary).log10();

    let pyrite = table::reaction(&table::H2S_REACTIONS, "pyrite-pyrrhotite").ok_or_else(|| {
        AzothError::invalid_input("buffer", "the pyrite-pyrrhotite reaction is missing")
    })?;
    let other = [
        ("methane", solve.methane_fugacity_bar),
        ("CO2", solve.co2_fugacity_bar),
    ];
    let ln_boundary = table::ln_equilibrium_gas_fugacity(
        pyrite,
        "H2S",
        &other,
        &[("water", water_activity)],
        fluid.temperature.value,
        fluid.pressure_bar(),
    )
    .ok_or_else(|| {
        AzothError::invalid_input(
            "buffer",
            "the pyrite-pyrrhotite boundary needs the methane and CO2 fugacities",
        )
    })?;
    let pyrite_margin = (solve.fugacity_bar / ln_boundary.exp()).log10();

    Ok(BufferedH2s {
        solve,
        siderite_margin,
        pyrite_margin,
    })
}

/// A mercury mole fraction at one of the class's concentration units.
#[must_use]
pub(crate) fn mercury_concentration(mole_fraction: f64, unit: &str) -> Option<f64> {
    match unit {
        "ug/Sm3" => Some(mole_fraction * MERCURY_MOLAR_MASS * 1.0e9 * MOLES_PER_SM3),
        "ug/Nm3" => Some(mole_fraction * MERCURY_MOLAR_MASS * 1.0e9 * MOLES_PER_NM3),
        "ppb" => Some(mole_fraction * 1.0e9),
        _ => None,
    }
}
