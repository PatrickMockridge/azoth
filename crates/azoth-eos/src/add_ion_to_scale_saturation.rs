//! `eos.add_ion_to_scale_saturation` - the ion a brine needs to reach saturation.
//!
//! NeqSim's `AddIonToScaleSaturation.adjustIonDose`: a signed dose of one ion, bracketed on
//! the starting side of saturation and bisected to `|SR - 1| <= 1e-6`, with the closest
//! finite trial kept when the bracket straddles one. Then the class's `compsalt` walk
//! reports every applicable salt at the dosed state.
//!
//! **The brine is the aqueous phase.** The class clones the system and re-flashes after
//! every trial; this takes that phase's own composition, as `eos.salt_precipitation` does.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, apply_checks};

use crate::databank;
use crate::model_gen;
use crate::results::{AddIonToScaleSaturationResult, ScaleSaltRow};
use crate::salt_equilibrium;

/// The class's stopping rule on `|SR - 1|`.
const SATURATION_TOLERANCE: f64 = 1.0e-6;

/// The class's cap on the dose trials.
const MAX_DOSE_TRIALS: usize = 36;

/// The class's seed when the dosed ion's own inventory is the smaller start.
const INITIAL_DOSE_FLOOR: f64 = 1.0e-6;

/// The class's bracket expansion while the ratio stays on the adding side.
const DOSE_EXPANSION: f64 = 4.0;

/// The ion one brine needs to reach a mineral's saturation, and every salt's ratio after.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the salt is not in the table, the target's ions are
///   not in the brine, the dose ion is not a component, or a table row has no finite ratio.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn add_ion_to_scale_saturation(
    components: &[&str],
    z: &[f64],
    salt: &str,
    ion: &str,
    T: ThermodynamicTemperature,
    P: Pressure,
) -> Result<AddIonToScaleSaturationResult> {
    let spec = &model_gen::ADD_ION_TO_SCALE_SATURATION_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let n = components.len();
    if z.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a brine of {n} components needs {n} mole fractions and got {}",
                z.len()
            ),
        ));
    }

    let record = databank::salt(salt).ok_or_else(|| {
        AzothError::invalid_input(
            "salt",
            format!("`{salt}` is not a row of `compsalt`, so it has no solubility product"),
        )
    })?;
    if !salt_equilibrium::applicable(components, record) {
        return Err(AzothError::invalid_input(
            "salt",
            format!(
                "`{}` is built from species this brine does not carry",
                record.name
            ),
        ));
    }
    let ion_index = components
        .iter()
        .position(|candidate| candidate.trim().eq_ignore_ascii_case(ion.trim()))
        .ok_or_else(|| {
            AzothError::invalid_input(
                "ion",
                format!("`{ion}` is not one of the brine's components"),
            )
        })?;

    let (initial, _) = salt_equilibrium::salt_state(components, z, record, T, P)?;

    // The class's guard: a state already at saturation, or one whose ratio is not a
    // number or is negative, takes no dose. **Zero is not excluded**: it walks the same
    // bracket with an infinite starting error, and the first finite on-side trial wins.
    let mut best_dose = 0.0;
    let mut iterations = 0usize;
    if initial.is_finite() && initial >= 0.0 && (initial - 1.0).abs() > SATURATION_TOLERANCE {
        let water = components
            .iter()
            .position(|candidate| candidate.trim().eq_ignore_ascii_case("water"))
            .ok_or_else(|| {
                AzothError::invalid_input(
                    "components",
                    "the brine carries no water, and the dose's seed is per kilogram of it",
                )
            })?;
        let molar_mass_water = databank::entry("water", None)?.molar_mass.ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                "water carries no molar mass, and the dose's seed is per kilogram of it",
            )
        })?;
        let available = z[ion_index];
        let water_kg = z[water] * molar_mass_water;
        let adding = initial < 1.0;
        let mut low = 0.0;
        let mut high = f64::NAN;
        let mut amount = if adding {
            available.max(INITIAL_DOSE_FLOOR * water_kg)
        } else {
            available
        };
        let mut best_error = initial.ln().abs();

        while iterations < MAX_DOSE_TRIALS && amount > 0.0 {
            iterations += 1;
            let dose = if adding { amount } else { -amount };
            let ratio = trial_ratio(components, z, ion_index, dose, record, T, P)?;
            if ratio.is_finite()
                && ratio > 0.0
                && (if adding { ratio <= 1.0 } else { ratio >= 1.0 })
                && ratio.ln().abs() < best_error
            {
                best_dose = dose;
                best_error = ratio.ln().abs();
            }
            if (ratio - 1.0).abs() <= SATURATION_TOLERANCE {
                best_dose = dose;
                break;
            }
            if !ratio.is_finite() || ratio < 0.0 || (if adding { ratio > 1.0 } else { ratio < 1.0 })
            {
                high = amount;
            } else {
                low = amount;
            }
            if high.is_finite() {
                let next = low + 0.5 * (high - low);
                if next <= low || next >= high {
                    break;
                }
                amount = next;
            } else if adding {
                amount *= DOSE_EXPANSION;
            } else {
                break;
            }
        }
    }

    let dosed_z = if best_dose != 0.0 {
        apply_dose(z, ion_index, best_dose)
    } else {
        z.to_vec()
    };
    let achieved = if best_dose != 0.0 {
        salt_equilibrium::salt_state(components, &dosed_z, record, T, P)?.0
    } else {
        initial
    };
    let converged = achieved.is_finite() && (achieved - 1.0).abs() <= SATURATION_TOLERANCE;

    let mut salts = Vec::new();
    for row in databank::salts() {
        if !salt_equilibrium::applicable(components, row) {
            continue;
        }
        let (ratio, solubility_product) =
            salt_equilibrium::salt_state(components, &dosed_z, row, T, P)?;
        if !ratio.is_finite() {
            return Err(AzothError::invalid_input(
                "salts",
                format!(
                    "the `{}` row has no finite ratio at the dosed composition",
                    row.name
                ),
            ));
        }
        salts.push(ScaleSaltRow {
            ions: format!("{} {}", row.cation_name, row.anion_name),
            saturation_ratio: ratio,
            solubility_product,
        });
    }

    Ok(AddIonToScaleSaturationResult {
        dosed_z,
        dose: best_dose,
        initial_saturation_ratio: initial,
        achieved_saturation_ratio: achieved,
        converged,
        iterations: iterations as u32,
        salts,
        warnings,
    })
}

/// The target's ratio with one signed dose applied and the composition renormalised.
#[allow(clippy::too_many_arguments, non_snake_case)]
fn trial_ratio(
    components: &[&str],
    z: &[f64],
    ion: usize,
    dose: f64,
    record: &databank::SaltRecord,
    T: ThermodynamicTemperature,
    P: Pressure,
) -> Result<f64> {
    let trial = apply_dose(z, ion, dose);
    Ok(salt_equilibrium::salt_state(components, &trial, record, T, P)?.0)
}

/// One signed dose applied to the brine's moles, renormalised to mole fractions.
fn apply_dose(z: &[f64], ion: usize, dose: f64) -> Vec<f64> {
    let mut moles = z.to_vec();
    moles[ion] += dose;
    let total: f64 = moles.iter().sum();
    moles.iter().map(|value| value / total).collect()
}
