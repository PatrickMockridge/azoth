//! The arithmetic `FloryHugginsAsphalteneModel` shares between its state and its scan.
//!
//! The class is a Flory-Huggins regular-solution model for asphaltene precipitation,
//! not an equation of state: it flashes the oil to read its density and molar volume,
//! derives a solubility parameter from that density (or from the phase's cohesive energy
//! density), and solves `ln(phi) + (1 - r)(1 - phi) + chi (1 - phi)^2 = 0` for the
//! asphaltene volume fraction the oil can hold. The precipitated mass fraction is what
//! exceeds that limit.
//!
//! **The class's gas constant is `8.314`, not the physical `8.3144621`** - a literal in
//! `FloryHugginsAsphalteneModel.R_GAS` - and the port carries it.
//!
//! Specs: `specs/models/eos/flory_huggins_asphaltene.toml` (the state) and
//! `specs/models/eos/flory_huggins_asphaltene_onset.toml` (the scan). Oracle:
//! `validation/neqsim/captures/flory_huggins_probe.tsv`.

use azoth_core::units::{kelvins, pascals};
use azoth_core::{AzothError, Result};

use crate::mixture::{Mixture, RootSide};
use crate::pt_flash::pt_flash_impl;
use crate::results::Phase;

/// `FloryHugginsAsphalteneModel.R_GAS`, the class's own literal.
pub(crate) const R_GAS: f64 = 8.314;

/// The gas constant NeqSim's `Phase.getMolarVolume()` uses (`ThermodynamicConstantsInterface.R`).
pub(crate) const R_THERMO: f64 = 8.314_462_1;

/// The class's bisection cap.
pub(crate) const ONSET_BISECTIONS: u32 = 50;

/// The gamma split's midpoint grid, `PedersenAsphalteneCharacterization.gammaSplit`.
const GAMMA_GRID: usize = 20_000;

/// The model's configuration, one struct so the state and the scan cannot disagree about
/// a default.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Config {
    /// The asphaltene's molar volume, cm3/mol.
    pub asphalt_molar_volume_cm3: f64,
    /// The asphaltene solubility parameter at the reference temperature, MPa^0.5.
    pub delta_asphaltene: f64,
    /// Its linear temperature coefficient, MPa^0.5/K.
    pub delta_temperature_coefficient: f64,
    /// The temperature the coefficient is referred to, K.
    pub delta_reference_temperature: f64,
    /// The asphaltene's molar mass, g/mol.
    pub asphaltene_molar_mass: f64,
    /// The asphaltene's density, kg/m3.
    pub asphaltene_density: f64,
    /// The mass fraction of asphaltene in the oil.
    pub asphaltene_mass_fraction: f64,
    /// `delta_L = A rho + B`'s `A`, MPa^0.5/(kg/m3).
    pub delta_rho_a: f64,
    /// The correlation's `B`, MPa^0.5.
    pub delta_rho_b: f64,
    /// Whether `delta_L` comes from the phase's cohesive energy density instead.
    pub use_eos: bool,
    /// Whether the asphaltene follows the oil phase's mass below the bubble point.
    pub live_oil_basis: bool,
    /// The number of gamma-distributed asphaltene slices.
    pub fractions: usize,
    /// The gamma distribution's shape.
    pub shape: f64,
}

impl Config {
    /// The asphaltene solubility parameter at a temperature, MPa^0.5.
    pub(crate) fn delta_asphaltene_at(&self, temperature: f64) -> f64 {
        self.delta_asphaltene
            + self.delta_temperature_coefficient * (temperature - self.delta_reference_temperature)
    }
}

/// The oil-phase state `FloryHugginsAsphalteneModel.oilState` collects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OilState {
    /// The oil phase's density, kg/m3.
    pub density: f64,
    /// Its molar volume, cm3/mol.
    pub molar_volume_cm3: f64,
    /// `delta_L` at that density (or from the EOS), MPa^0.5.
    pub delta_l: f64,
    /// Total mass over oil-phase mass.
    pub mass_ratio: f64,
    /// The oil's molar mass, kg/mol.
    pub molar_mass: f64,
    /// The phase's `Z`.
    pub z_factor: f64,
    /// The phase's departure enthalpy over `R T`.
    pub h_dep_rt: f64,
}

/// The oil phase at `(T, P)`: the flashed liquid, else the feed at the root the flash
/// reported, which is what the class's `flashOilPhase` does.
pub(crate) fn oil_state(
    mixture: &Mixture,
    temperature: f64,
    pressure: f64,
    z: &[f64],
    config: &Config,
) -> Result<OilState> {
    // **The non-strict flash**, as NeqSim's `TPflash` returns its last iterate at the cap:
    // the model's own `flashOilPhase` catches a failed `initProperties` and the class's
    // state is whatever the flash last held, not an exception. `eos.pt_flash`'s strict
    // raising is that id's contract.
    let (flash, _) = pt_flash_impl(
        mixture,
        kelvins(temperature),
        pascals(pressure),
        z,
        &crate::model_gen::PT_FLASH_SPEC,
        None,
        Some(false),
    )?;
    let (x, side) = match flash.phase {
        Phase::TwoPhase => (flash.x.clone(), RootSide::Liquid),
        Phase::AllLiquid | Phase::Trivial => (z.to_vec(), RootSide::Liquid),
        Phase::AllVapour => (z.to_vec(), RootSide::Vapour),
    };
    let reduced = mixture.reduced_parameters(kelvins(temperature), pascals(pressure))?;
    let state = mixture.phase_state(&reduced, &x, side)?;

    let molar_mass: f64 = mixture
        .components()
        .iter()
        .zip(&x)
        .map(|(component, fraction)| fraction * component.molar_mass.unwrap_or(0.0))
        .sum();
    if !molar_mass.is_finite() || molar_mass <= 0.0 {
        return Err(AzothError::property_unavailable(
            "mixture".to_owned(),
            "molar mass".to_owned(),
            "the oil phase's components carry no molar mass".to_owned(),
        ));
    }
    let volume_eos = state.z * R_THERMO * temperature / pressure;
    if !volume_eos.is_finite() || volume_eos <= 0.0 {
        return Err(AzothError::property_unavailable(
            "oil".to_owned(),
            "molar volume".to_owned(),
            format!("the cubic root {0} gives no positive volume", state.z),
        ));
    }
    // NeqSim's physical-properties density is the Peneloux-corrected one:
    // `v_corr = v - sum_i x_i c_i`, with the SRK or PR shift by the phase's class. The
    // EOS solubility parameter below keeps the uncorrected volume, because the class
    // reads `phase.getVolume("m3")`.
    // The databank's shifts are built with CODATA's `R`; NeqSim's `ComponentSrk` and
    // `ComponentPR` use the class literal `8.3144621`, and the shift is linear in `R`,
    // so the ratio converts one to the other exactly.
    let ratio = R_THERMO / crate::pr_molar_volume::MOLAR_GAS_CONSTANT;
    let shift: f64 = ratio
        * match mixture.cubic() {
            crate::Cubic::Srk => mixture
                .components()
                .iter()
                .zip(&x)
                .map(|(component, fraction)| fraction * component.volume_shift_srk)
                .sum::<f64>(),
            crate::Cubic::Pr => mixture.volume_shift(&x),
            _ => {
                return Err(AzothError::invalid_input(
                    "eos",
                    "the volume shift is defined for PR and SRK only".to_owned(),
                ));
            }
        };
    let molar_volume_m3 = volume_eos - shift;
    if !molar_volume_m3.is_finite() || molar_volume_m3 <= 0.0 {
        return Err(AzothError::property_unavailable(
            "oil".to_owned(),
            "molar volume".to_owned(),
            format!("the corrected molar volume {molar_volume_m3} is not positive"),
        ));
    }
    let density = molar_mass / molar_volume_m3;

    let delta_l = if config.use_eos {
        // `calculateEosSolubilityParameter`: `sqrt(-U_res / V)`, with
        // `U_res = H_res - (Z - 1) R T`, in MPa^0.5.
        let u_res = R_THERMO * temperature * (state.h_dep_rt - (state.z - 1.0));
        let cohesive = -u_res / volume_eos;
        if cohesive < 0.0 || !cohesive.is_finite() {
            return Err(AzothError::property_unavailable(
                "oil".to_owned(),
                "solubility parameter".to_owned(),
                "the residual energy is not negative, so the cohesive energy density is not a state"
                    .to_owned(),
            ));
        }
        cohesive.sqrt() / 1.0e3
    } else {
        config.delta_rho_a * density + config.delta_rho_b
    };

    let oil_fraction = match flash.phase {
        Phase::TwoPhase => 1.0 - flash.vapour_fraction.unwrap_or(0.0),
        _ => 1.0,
    };
    let feed_molar_mass: f64 = mixture
        .components()
        .iter()
        .zip(z)
        .map(|(component, fraction)| fraction * component.molar_mass.unwrap_or(0.0))
        .sum();
    let mass_ratio = if oil_fraction > 0.0 {
        feed_molar_mass / (oil_fraction * molar_mass)
    } else {
        1.0
    };

    Ok(OilState {
        density,
        molar_volume_cm3: molar_volume_m3 * 1.0e6,
        delta_l,
        mass_ratio,
        molar_mass,
        z_factor: state.z,
        h_dep_rt: state.h_dep_rt,
    })
}

/// The Flory-Huggins interaction parameter.
///
/// `V_a (delta_a - delta_L)^2 / (R T)` with `V_a` in cm3/mol and the deltas in MPa^0.5,
/// which is the class's `molarVolume * 1e-6 * deltaDiffPa^2 / (R T)`.
pub(crate) fn chi(
    molar_volume_cm3: f64,
    delta_liquid: f64,
    temperature: f64,
    delta_asphaltene: f64,
) -> f64 {
    let difference = (delta_asphaltene - delta_liquid) * 1.0e3;
    molar_volume_cm3 * 1.0e-6 * difference * difference / (R_GAS * temperature)
}

/// The dissolved asphaltene volume fraction the oil can hold.
///
/// `FloryHugginsAsphalteneModel.solubilityLimit`: the non-trivial root of
/// `ln(phi) + (1 - r)(1 - phi) + chi (1 - phi)^2 = 0`, found from the analytic
/// stationary points of the left side and a bisection in `u = ln(phi)`.
pub(crate) fn solubility_limit(chi: f64, ratio: f64) -> f64 {
    if !chi.is_finite() || chi <= 0.0 || !ratio.is_finite() || ratio <= 0.0 {
        return 1.0;
    }
    let a = 2.0 * chi;
    let b = ratio - 1.0 - 2.0 * chi;
    let discriminant = b * b - 4.0 * a;
    if discriminant.is_nan() || discriminant < 0.0 {
        return 1.0;
    }
    let root = discriminant.sqrt();
    let q = -0.5 * (b + root.copysign(b));
    if q == 0.0 {
        return 1.0;
    }
    let mut best_phi = f64::NAN;
    let mut best_g = f64::NEG_INFINITY;
    for phi in [q / a, 1.0 / q] {
        if phi > 0.0 && phi < 1.0 {
            let one_minus = 1.0 - phi;
            let value = phi.ln() + (1.0 - ratio) * one_minus + chi * one_minus * one_minus;
            if value > best_g {
                best_g = value;
                best_phi = phi;
            }
        }
    }
    if best_g.is_nan() || best_g <= 0.0 {
        return 1.0;
    }
    let mut low = -1.0e3;
    let mut high = best_phi.ln();
    for _ in 0..200 {
        if high - low <= 1.0e-13 * low.abs().max(1.0) {
            break;
        }
        let mid = 0.5 * (low + high);
        if solubility_residual(mid, chi, ratio) > 0.0 {
            high = mid;
        } else {
            low = mid;
        }
    }
    (0.5 * (low + high)).exp()
}

/// The bisection residual in `u = ln(phi)`, the class's `gSolubility`.
fn solubility_residual(u: f64, chi: f64, ratio: f64) -> f64 {
    let one_minus = -u.exp_m1();
    u + (1.0 - ratio) * one_minus + chi * one_minus * one_minus
}

/// `PedersenAsphalteneCharacterization.gammaSplit`: equal-mole slices of a gamma
/// molecular-weight distribution, with the mean-MW quadrature error removed.
pub(crate) fn gamma_split(
    mean_mw: f64,
    min_mw: f64,
    shape: f64,
    slices: usize,
) -> Result<(Vec<f64>, Vec<f64>)> {
    if !mean_mw.is_finite()
        || !min_mw.is_finite()
        || !shape.is_finite()
        || mean_mw <= min_mw
        || min_mw < 0.0
        || shape <= 0.0
        || slices < 1
    {
        return Err(AzothError::invalid_input(
            "number_of_asphaltene_fractions",
            "the gamma split needs meanMW > minMW >= 0, shape > 0 and at least one slice"
                .to_owned(),
        ));
    }
    let beta = (mean_mw - min_mw) / shape;
    let upper = beta * (shape + 40.0 * shape.sqrt() + 40.0);
    let h = upper / GAMMA_GRID as f64;
    let mut cumulative = vec![0.0; GAMMA_GRID + 1];
    let mut cumulative_mass = vec![0.0; GAMMA_GRID + 1];
    for k in 1..=GAMMA_GRID {
        let x = (k as f64 - 0.5) * h;
        let density = ((shape - 1.0) * x.ln() - x / beta).exp();
        cumulative[k] = cumulative[k - 1] + density * h;
        cumulative_mass[k] = cumulative_mass[k - 1] + density * h * (min_mw + x);
    }
    let total = cumulative[GAMMA_GRID];
    let mut mw = vec![0.0; slices];
    let mut fraction = vec![0.0; slices];
    let mut start = 0;
    for i in 0..slices {
        let target = total * (i + 1) as f64 / slices as f64;
        let mut end = if i == slices - 1 { GAMMA_GRID } else { start };
        while end < GAMMA_GRID && cumulative[end] < target {
            end += 1;
        }
        let moles = cumulative[end] - cumulative[start];
        let mass = cumulative_mass[end] - cumulative_mass[start];
        fraction[i] = moles / total;
        mw[i] = if moles > 0.0 { mass / moles } else { min_mw };
        start = end;
    }
    let mut mean = 0.0;
    for i in 0..slices {
        mean += fraction[i] * mw[i];
    }
    for value in mw.iter_mut() {
        *value = min_mw + (*value - min_mw) * (mean_mw - min_mw) / (mean - min_mw);
    }
    Ok((mw, fraction))
}

/// The precipitated asphaltene mass fraction for an oil state.
pub(crate) fn precipitated_mass_fraction(
    state: &OilState,
    temperature: f64,
    config: &Config,
) -> Result<f64> {
    let delta_asphaltene = config.delta_asphaltene_at(temperature);
    let total = config.asphaltene_mass_fraction
        * if config.live_oil_basis {
            state.mass_ratio
        } else {
            1.0
        };
    let total = total.min(1.0);

    let (mws, mass_shares) = if config.fractions <= 1 {
        (vec![config.asphaltene_molar_mass], vec![1.0])
    } else {
        let (mw, mole) = gamma_split(
            config.asphaltene_molar_mass,
            0.5 * config.asphaltene_molar_mass,
            config.shape,
            config.fractions,
        )?;
        let share = mole
            .iter()
            .zip(&mw)
            .map(|(fraction, mass)| fraction * mass / config.asphaltene_molar_mass)
            .collect();
        (mw, share)
    };

    let mut precipitated = 0.0;
    for (index, mass) in mws.iter().enumerate() {
        let molar_volume = if config.fractions <= 1 {
            config.asphalt_molar_volume_cm3
        } else {
            mass / config.asphaltene_density * 1000.0
        };
        let phi = solubility_limit(
            chi(molar_volume, state.delta_l, temperature, delta_asphaltene),
            molar_volume / state.molar_volume_cm3,
        );
        let max_mass = phi * config.asphaltene_density
            / (phi * config.asphaltene_density + (1.0 - phi) * state.density);
        let present = total * mass_shares[index];
        if present > max_mass {
            precipitated += present - max_mass;
        }
    }
    Ok(precipitated)
}

/// The precipitated mass fraction at `(T, P)`, or the flash's refusal.
pub(crate) fn precipitated_at(
    mixture: &Mixture,
    temperature: f64,
    pressure: f64,
    z: &[f64],
    config: &Config,
) -> Result<f64> {
    let state = oil_state(mixture, temperature, pressure, z, config)?;
    precipitated_mass_fraction(&state, temperature, config)
}

/// The upper and lower onset pressures (Pa), as `calculateOnsetPressure` and
/// `calculateLowerOnsetPressure` scan them.
pub(crate) struct Onsets {
    /// The upper onset, where precipitation first exceeds the threshold.
    pub upper: Option<f64>,
    /// The lower onset, where the precipitate re-dissolves.
    pub lower: Option<f64>,
}

/// The class's pressure scan. A flash the model cannot answer is treated as unstable and
/// the scan continues, which is what its `NaN` branch does.
#[allow(clippy::too_many_arguments)]
pub(crate) fn onset_pressures(
    mixture: &Mixture,
    temperature: f64,
    start_pressure: f64,
    min_pressure: f64,
    z: &[f64],
    config: &Config,
    step_bar: f64,
    threshold: f64,
    tolerance_bar: f64,
) -> Onsets {
    let step = step_bar * 1.0e5;
    let min = min_pressure;
    let mut previous_pressure = start_pressure;
    let mut previous_was_stable = false;
    let mut upper = None;
    let mut pressure = start_pressure;
    while pressure >= min {
        let precipitated = precipitated_at(mixture, temperature, pressure, z, config)
            .ok()
            .filter(|value| value.is_finite());
        match precipitated {
            Some(value) if value > threshold => {
                if !previous_was_stable {
                    upper = Some(pressure);
                    break;
                }
                upper = bisect_upper(
                    mixture,
                    temperature,
                    previous_pressure,
                    pressure,
                    z,
                    config,
                    threshold,
                    tolerance_bar,
                );
                break;
            }
            None => previous_was_stable = false,
            Some(_) => {
                previous_pressure = pressure;
                previous_was_stable = true;
            }
        }
        if pressure == min {
            break;
        }
        pressure = (pressure - step).max(min);
    }

    let lower = upper.and_then(|upper| {
        let mut unstable = Some(upper);
        let mut pressure = (upper - step).max(min);
        while pressure >= min {
            let precipitated = precipitated_at(mixture, temperature, pressure, z, config)
                .ok()
                .filter(|value| value.is_finite());
            match precipitated {
                Some(value) if value > threshold => unstable = Some(pressure),
                None => unstable = None,
                Some(_) => {
                    if let Some(previous) = unstable {
                        return bisect_lower(
                            mixture,
                            temperature,
                            pressure,
                            previous,
                            z,
                            config,
                            threshold,
                            tolerance_bar,
                        );
                    }
                }
            }
            if pressure == min {
                break;
            }
            pressure = (pressure - step).max(min);
        }
        None
    });

    Onsets { upper, lower }
}

#[allow(clippy::too_many_arguments)]
fn bisect_upper(
    mixture: &Mixture,
    temperature: f64,
    stable_pressure: f64,
    unstable_pressure: f64,
    z: &[f64],
    config: &Config,
    threshold: f64,
    tolerance_bar: f64,
) -> Option<f64> {
    let tolerance = tolerance_bar * 1.0e5;
    let mut high = stable_pressure;
    let mut low = unstable_pressure;
    for _ in 0..ONSET_BISECTIONS {
        if high - low <= tolerance {
            break;
        }
        let middle = 0.5 * (high + low);
        let precipitated = precipitated_at(mixture, temperature, middle, z, config).ok()?;
        if precipitated > threshold {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(0.5 * (high + low))
}

#[allow(clippy::too_many_arguments)]
fn bisect_lower(
    mixture: &Mixture,
    temperature: f64,
    stable_pressure: f64,
    unstable_pressure: f64,
    z: &[f64],
    config: &Config,
    threshold: f64,
    tolerance_bar: f64,
) -> Option<f64> {
    let tolerance = tolerance_bar * 1.0e5;
    let mut low = stable_pressure;
    let mut high = unstable_pressure;
    for _ in 0..ONSET_BISECTIONS {
        if high - low <= tolerance {
            break;
        }
        let middle = 0.5 * (high + low);
        let precipitated = precipitated_at(mixture, temperature, middle, z, config).ok()?;
        if precipitated > threshold {
            high = middle;
        } else {
            low = middle;
        }
    }
    Some(0.5 * (high + low))
}
