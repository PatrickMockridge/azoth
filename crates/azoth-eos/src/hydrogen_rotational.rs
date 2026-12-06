//! The rigid-rotor partition sums and screening correlations shared by the eight
//! `eos.parahydrogen_*` calculations.
//!
//! One transcription of the para/ortho class's loop, its finite-difference heat
//! capacity, its conductivity factor and its catalyst table.

use azoth_core::{AzothError, Result};

/// The molar gas constant, J/(mol*K).
pub(crate) const GAS_CONSTANT: f64 = 8.314_462_618;
/// The hydrogen rotational temperature, K.
pub(crate) const ROTATIONAL_TEMPERATURE: f64 = 85.3;
/// The room-temperature normal para fraction.
pub(crate) const NORMAL_PARA_FRACTION: f64 = 0.25;
/// The ortho family's nuclear-spin weight.
pub(crate) const ORTHO_SPIN_WEIGHT: f64 = 3.0;
/// The highest rotational quantum number the class sums.
pub(crate) const MAX_ROTATIONAL_QUANTUM_NUMBER: u32 = 80;
/// The hydrogen molar mass, kg/mol.
pub(crate) const MOLAR_MASS_H2: f64 = 2.015_88e-3;
/// The catalyst table's reference temperature, K.
pub(crate) const REFERENCE_CONVERSION_TEMPERATURE: f64 = 77.0;
/// The conductivity factor's coefficient.
pub(crate) const CONDUCTIVITY_COEFFICIENT: f64 = 0.08;
/// The conductivity factor's logistic midpoint, K.
pub(crate) const CONDUCTIVITY_MIDPOINT: f64 = 120.0;
/// The conductivity factor's logistic scale, K.
pub(crate) const CONDUCTIVITY_SCALE: f64 = 20.0;
/// The conductivity factor's lower clamp.
pub(crate) const CONDUCTIVITY_MIN_FACTOR: f64 = 0.90;
/// The conductivity factor's upper clamp.
pub(crate) const CONDUCTIVITY_MAX_FACTOR: f64 = 1.04;
/// The heat capacity's step floor, K.
pub(crate) const CP_STEP_FLOOR: f64 = 0.01;
/// The heat capacity's relative step.
pub(crate) const CP_STEP_RELATIVE: f64 = 1.0e-4;
/// The equilibration time's lower clamp, s.
pub(crate) const MIN_CONVERSION_TIME: f64 = 1.0;
/// The equilibration time's upper clamp, s.
pub(crate) const MAX_CONVERSION_TIME: f64 = 1.0e12;

/// One spin-isomer family's partition sum and average rotational energy.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Partition {
    /// The rotational partition function.
    pub(crate) q: f64,
    /// The average rotational energy, J/mol.
    pub(crate) average_energy: f64,
}

/// The class's partition sum over even (para) or odd (ortho) `j`.
pub(crate) fn partition(temperature: f64, para: bool) -> Partition {
    let mut q = 0.0;
    let mut energy_weighted = 0.0;
    let mut j = if para { 0 } else { 1 };
    while j <= MAX_ROTATIONAL_QUANTUM_NUMBER {
        let jf = f64::from(j);
        let j_term = jf * (jf + 1.0);
        let degeneracy = 2.0 * jf + 1.0;
        let boltzmann = (-ROTATIONAL_TEMPERATURE * j_term / temperature).exp();
        let weight = degeneracy * boltzmann;
        q += weight;
        energy_weighted += weight * GAS_CONSTANT * ROTATIONAL_TEMPERATURE * j_term;
        j += 2;
    }
    Partition {
        q,
        average_energy: energy_weighted / q,
    }
}

/// The equilibrium para fraction at `temperature`.
pub(crate) fn equilibrium_para_fraction(temperature: f64) -> f64 {
    let para = partition(temperature, true).q;
    let ortho = partition(temperature, false).q;
    para / (para + ORTHO_SPIN_WEIGHT * ortho)
}

/// The rotational energy of a mixture at a fixed para fraction, J/mol.
pub(crate) fn rotational_energy(temperature: f64, para_fraction: f64) -> f64 {
    let para = partition(temperature, true).average_energy;
    let ortho = partition(temperature, false).average_energy;
    para_fraction * para + (1.0 - para_fraction) * ortho
}

/// The class's finite-difference rotational heat capacity, J/(kg*K).
pub(crate) fn rotational_cp(temperature: f64, equilibrium: bool) -> f64 {
    let delta = CP_STEP_FLOOR.max(temperature * CP_STEP_RELATIVE);
    let energy = |state: f64| {
        let fraction = if equilibrium {
            equilibrium_para_fraction(state)
        } else {
            NORMAL_PARA_FRACTION
        };
        rotational_energy(state, fraction)
    };
    if temperature - delta <= 0.0 {
        (energy(temperature + delta) - energy(temperature)) / delta / MOLAR_MASS_H2
    } else {
        (energy(temperature + delta) - energy(temperature - delta)) / (2.0 * delta) / MOLAR_MASS_H2
    }
}

/// The bounded thermal-conductivity correction factor.
pub(crate) fn conductivity_factor(temperature: f64, para_fraction: f64) -> f64 {
    let cryogenic_weight =
        1.0 / (1.0 + ((temperature - CONDUCTIVITY_MIDPOINT) / CONDUCTIVITY_SCALE).exp());
    let enrichment = (para_fraction - NORMAL_PARA_FRACTION) / (1.0 - NORMAL_PARA_FRACTION);
    let factor = 1.0 - CONDUCTIVITY_COEFFICIENT * cryogenic_weight * enrichment;
    factor.clamp(CONDUCTIVITY_MIN_FACTOR, CONDUCTIVITY_MAX_FACTOR)
}

/// The three finite catalyst families the class carries.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Catalyst {
    /// Activated charcoal or charcoal bed.
    ActivatedCharcoal,
    /// Hydrous ferric oxide.
    HydrousFerricOxide,
    /// A generic paramagnetic oxide.
    ParamagneticOxide,
}

/// Map an enum name to its catalyst row.
pub(crate) fn catalyst(name: &str) -> Result<Catalyst> {
    match name {
        "activated_charcoal" => Ok(Catalyst::ActivatedCharcoal),
        "hydrous_ferric_oxide" => Ok(Catalyst::HydrousFerricOxide),
        "paramagnetic_oxide" => Ok(Catalyst::ParamagneticOxide),
        other => Err(AzothError::invalid_input(
            "catalyst",
            format!(
                "{other} is not one of activated_charcoal, hydrous_ferric_oxide or paramagnetic_oxide; \
                 the class's no-catalyst family answers an infinite time and is not published"
            ),
        )),
    }
}

/// The class's first-order equilibration time, s.
pub(crate) fn equilibration_time(temperature: f64, catalyst: Catalyst) -> f64 {
    let (reference_time, activation_temperature) = match catalyst {
        Catalyst::ActivatedCharcoal => (1800.0, 180.0),
        Catalyst::HydrousFerricOxide => (600.0, 140.0),
        Catalyst::ParamagneticOxide => (300.0, 120.0),
    };
    let exponent =
        activation_temperature * (1.0 / temperature - 1.0 / REFERENCE_CONVERSION_TEMPERATURE);
    (reference_time * exponent.exp()).clamp(MIN_CONVERSION_TIME, MAX_CONVERSION_TIME)
}
