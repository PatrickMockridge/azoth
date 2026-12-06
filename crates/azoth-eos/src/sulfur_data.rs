//! NIST-JANAF sulfur species data and the Meyer vapour-pressure table.
//!
//! Shared by the five sulfur calcs: the seven `S2`-`S8` rows, the seventeen
//! vapour-pressure anchors, the `S8` Shomate integrals and the ideal-gas Gibbs energy
//! the allotrope minimisation reads. Spec: `specs/calcs/eos/sulfur_*.toml`.

use crate::pr_molar_volume::MOLAR_GAS_CONSTANT as R;

/// The reference temperature, K.
pub const REFERENCE_TEMPERATURE_K: f64 = 298.15;

/// The standard pressure, bar.
pub const STANDARD_PRESSURE_BAR: f64 = 1.0;

/// The lower end of the vapour-pressure table, K.
pub const MIN_VAPOUR_PRESSURE_TEMPERATURE_K: f64 = 312.15;

/// The upper end of the vapour-pressure table, K.
pub const MAX_VAPOUR_PRESSURE_TEMPERATURE_K: f64 = 1308.15;

/// The lower end of the `S8` Shomate fit, K.
pub const MIN_S8_TEMPERATURE_K: f64 = 298.0;

/// The upper end of the `S8` Shomate fit, K.
pub const MAX_S8_TEMPERATURE_K: f64 = 6000.0;

/// The vapour-pressure anchor temperatures, K.
pub const VAPOUR_PRESSURE_TEMPERATURE_K: [f64; 17] = [
    312.15, 331.95, 354.25, 380.05, 414.15, 459.15, 518.05, 601.15, 717.76, 768.15, 847.15, 917.15,
    994.15, 1073.15, 1106.15, 1209.15, 1308.15,
];

/// The vapour-pressure anchors, bar.
pub const VAPOUR_PRESSURE_BAR: [f64; 17] = [
    1.33322e-8, 1.33322e-7, 1.33322e-6, 1.33322e-5, 1.33322e-4, 1.33322e-3, 1.33322e-2, 1.33322e-1,
    1.01325, 2.02650, 5.06625, 10.1325, 20.2650, 40.5300, 50.6625, 101.325, 202.650,
];

/// One allotrope's NIST-JANAF reference row.
#[derive(Debug, Clone, Copy)]
pub struct Species {
    /// Number of sulfur atoms in the molecule.
    pub atoms: u32,
    /// Standard enthalpy relative to orthorhombic sulfur at 298.15 K, J/mol.
    pub enthalpy_298: f64,
    /// Absolute ideal-gas entropy at 298.15 K and 1 bar, J/(mol*K).
    pub entropy_298: f64,
    /// Reference ideal-gas heat capacity, J/(mol*K).
    pub heat_capacity: f64,
}

/// The seven `S2`-`S8` rows.
pub const SPECIES: [Species; 7] = [
    Species {
        atoms: 2,
        enthalpy_298: 128_600.0,
        entropy_298: 228.165,
        heat_capacity: 32.1,
    },
    Species {
        atoms: 3,
        enthalpy_298: 141_500.0,
        entropy_298: 269.5,
        heat_capacity: 57.8,
    },
    Species {
        atoms: 4,
        enthalpy_298: 145_800.0,
        entropy_298: 310.6,
        heat_capacity: 70.0,
    },
    Species {
        atoms: 5,
        enthalpy_298: 109_400.0,
        entropy_298: 308.6,
        heat_capacity: 89.5,
    },
    Species {
        atoms: 6,
        enthalpy_298: 101_900.0,
        entropy_298: 354.1,
        heat_capacity: 111.6,
    },
    Species {
        atoms: 7,
        enthalpy_298: 113_700.0,
        entropy_298: 407.7,
        heat_capacity: 133.5,
    },
    Species {
        atoms: 8,
        enthalpy_298: 100_420.0,
        entropy_298: 430.31,
        heat_capacity: 155.0,
    },
];

/// The `S8` Shomate heat capacity at a temperature inside 298-6000 K, J/(mol*K).
#[must_use]
pub fn s8_heat_capacity(temperature_k: f64) -> f64 {
    let t = temperature_k / 1000.0;
    180.6697 + 1.918988 * t - 0.520130 * t * t + 0.044394 * t * t * t - 2.270155 / (t * t)
}

/// The `S8` Shomate enthalpy increment from 298.15 K, J/mol.
fn s8_enthalpy_increment(temperature_k: f64) -> f64 {
    let t = temperature_k / 1000.0;
    let r = REFERENCE_TEMPERATURE_K / 1000.0;
    1000.0
        * (180.6697 * (t - r) + 1.918988 / 2.0 * (t * t - r * r)
            - 0.520130 / 3.0 * (t.powi(3) - r.powi(3))
            + 0.044394 / 4.0 * (t.powi(4) - r.powi(4))
            - 2.270155 * (1.0 / r - 1.0 / t))
}

/// The `S8` Shomate entropy increment from 298.15 K, J/(mol*K).
fn s8_entropy_increment(temperature_k: f64) -> f64 {
    let t = temperature_k / 1000.0;
    let r = REFERENCE_TEMPERATURE_K / 1000.0;
    180.6697 * (t / r).ln() + 1.918988 * (t - r) - 0.520130 / 2.0 * (t * t - r * r)
        + 0.044394 / 3.0 * (t.powi(3) - r.powi(3))
        + 2.270155 / 2.0 * (1.0 / (t * t) - 1.0 / (r * r))
}

/// The ideal-gas Gibbs energy of one allotrope at `temperature_k`, J/mol.
#[must_use]
pub fn gibbs_energy(species: &Species, temperature_k: f64) -> f64 {
    let (enthalpy, entropy) = if species.atoms == 8 {
        #[allow(clippy::manual_clamp)] // the source's `max(298, min(6000, T))`
        let bounded = temperature_k
            .min(MAX_S8_TEMPERATURE_K)
            .max(MIN_S8_TEMPERATURE_K);
        (
            species.enthalpy_298 + s8_enthalpy_increment(bounded),
            species.entropy_298 + s8_entropy_increment(bounded),
        )
    } else {
        (
            species.enthalpy_298
                + species.heat_capacity * (temperature_k - REFERENCE_TEMPERATURE_K),
            species.entropy_298
                + species.heat_capacity * (temperature_k / REFERENCE_TEMPERATURE_K).ln(),
        )
    };
    enthalpy - temperature_k * entropy
}

/// The stable log-sum-exp of the seven species activities at a chemical potential.
#[must_use]
pub fn log_sum_of_species_activities(temperature_k: f64, chemical_potential: f64) -> f64 {
    let mut exponents = [0.0_f64; 7];
    let mut maximum = f64::NEG_INFINITY;
    for (slot, species) in exponents.iter_mut().zip(SPECIES.iter()) {
        let exponent = (f64::from(species.atoms) * chemical_potential
            - gibbs_energy(species, temperature_k))
            / (R * temperature_k);
        *slot = exponent;
        maximum = maximum.max(exponent);
    }
    let scaled_sum: f64 = exponents.iter().map(|e| (e - maximum).exp()).sum();
    maximum + scaled_sum.ln()
}

/// The equilibrium mole fractions of `S2`-`S8` and the mean atom count.
///
/// The pressure is the elemental-sulfur partial pressure in bar. The 200-step
/// bisection on the atomic chemical potential is the source class's own.
#[must_use]
pub fn allotrope_distribution(temperature_k: f64, pressure_bar: f64) -> ([f64; 7], f64) {
    let target_log_pressure = (pressure_bar / STANDARD_PRESSURE_BAR).ln();
    let mut lower = -1.0e6;
    let mut upper = 1.0e6;
    for _ in 0..200 {
        let chemical_potential = 0.5 * (lower + upper);
        if log_sum_of_species_activities(temperature_k, chemical_potential) > target_log_pressure {
            upper = chemical_potential;
        } else {
            lower = chemical_potential;
        }
    }
    let chemical_potential = 0.5 * (lower + upper);
    let normalization = log_sum_of_species_activities(temperature_k, chemical_potential);
    let mut fractions = [0.0_f64; 7];
    let mut mean = 0.0;
    for (slot, species) in fractions.iter_mut().zip(SPECIES.iter()) {
        let exponent = (f64::from(species.atoms) * chemical_potential
            - gibbs_energy(species, temperature_k))
            / (R * temperature_k);
        *slot = (exponent - normalization).exp();
        mean += f64::from(species.atoms) * *slot;
    }
    (fractions, mean)
}

/// The sulfur vapour pressure at a temperature inside the table, bar.
///
/// Linear in `ln P` against `1/T` between anchors. The caller has refused a
/// temperature outside the table, so the final anchor is unreachable.
#[must_use]
pub fn vapour_pressure_bar(temperature_k: f64) -> f64 {
    for i in 0..VAPOUR_PRESSURE_TEMPERATURE_K.len() - 1 {
        let lower_temperature = VAPOUR_PRESSURE_TEMPERATURE_K[i];
        let upper_temperature = VAPOUR_PRESSURE_TEMPERATURE_K[i + 1];
        if temperature_k <= upper_temperature {
            let inverse_temperature = 1.0 / temperature_k;
            let inverse_lower = 1.0 / lower_temperature;
            let inverse_upper = 1.0 / upper_temperature;
            let fraction = (inverse_temperature - inverse_lower) / (inverse_upper - inverse_lower);
            let log_pressure = VAPOUR_PRESSURE_BAR[i].ln()
                + fraction * (VAPOUR_PRESSURE_BAR[i + 1].ln() - VAPOUR_PRESSURE_BAR[i].ln());
            return log_pressure.exp();
        }
    }
    VAPOUR_PRESSURE_BAR[VAPOUR_PRESSURE_BAR.len() - 1]
}

/// The sulfur dew point at a partial pressure inside the table, K.
///
/// The source class's 100-step bisection between the table ends.
#[must_use]
pub fn dew_point_temperature_k(pressure_bar: f64) -> f64 {
    let mut lower = MIN_VAPOUR_PRESSURE_TEMPERATURE_K;
    let mut upper = MAX_VAPOUR_PRESSURE_TEMPERATURE_K;
    for _ in 0..100 {
        let trial = 0.5 * (lower + upper);
        if vapour_pressure_bar(trial) > pressure_bar {
            upper = trial;
        } else {
            lower = trial;
        }
    }
    0.5 * (lower + upper)
}
