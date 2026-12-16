//! `eos.ph_solid_flash` - the PH flash through NeqSim's `PHsolidFlash`.
//!
//! Spec: `specs/models/eos/ph_solid_flash.toml`. The class changes only the system
//! temperature so a solid-check `TPflash` at that temperature matches a specified
//! enthalpy: a two-step start (`T +/- 0.1 K`), then a secant on the last two temperatures
//! with `dt = f/df` capped at `2 K` and a `0.8` relaxation, stopping on `|dt| <= 1e-8`
//! or at 200 passes.

use azoth_core::units::{MolarEnergy, Pressure, ThermodynamicTemperature, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::PhSolidFlashResult;
use crate::tp_solid_flash::{self, cubic_of};

const MAX_ITERATIONS: u32 = 200;
const STEP_TOLERANCE: f64 = 1.0e-8;
const INITIAL_STEP: f64 = 10.0;
const MAX_STEP: f64 = 2.0;

/// The temperature at which a solid-check flash matches a specified molar enthalpy.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is not a composition, `solid` is not one of the
///   feed's components, or `eos` is not `pr`/`srk`.
/// * [`AzothError::OutOfRange`] from the declared pressure or temperature range or from a
///   trial state the solid flash refuses.
/// * [`AzothError::SolverNotConverged`] if the secant's derivative is zero or non-finite,
///   or from the inner flash's own fraction solve.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn ph_solid_flash(
    components: &[String],
    z: &[f64],
    P: Pressure,
    H: MolarEnergy,
    initial_temperature: ThermodynamicTemperature,
    solid: &str,
    eos: &str,
) -> Result<PhSolidFlashResult> {
    let spec = &model_gen::PH_SOLID_FLASH_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(P.value),
            "H" => Some(H.value),
            "initial_temperature" => Some(initial_temperature.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let n = components.len();
    if z.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!("a feed for {n} components has {} entries", z.len()),
        ));
    }
    if let Some(bad) = z.iter().position(|&value| value < 0.0) {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "z[{bad}] is {} but a mole fraction cannot be negative",
                z[bad]
            ),
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the mole fractions sum to {sum}, not to one. Renormalising them here would \
                 make a composition error invisible in every number downstream, so it is \
                 refused instead"
            ),
        ));
    }

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, ideal_gas) = crate::databank::mixture_of(&names, cubic_of(eos)?, None)?;
    let index = mixture.index_of(solid).ok_or_else(|| {
        AzothError::invalid_input(
            "solid",
            format!("`{solid}` is not one of the feed's components"),
        )
    })?;

    let hspec = H.value;
    let mut temperature = initial_temperature.value;
    let mut f_func = 0.0;
    let mut f_func_old;
    let mut t_old = 0.0;
    let mut t_oldold;
    let mut dt = INITIAL_STEP;
    let mut iterations = 0_u32;

    loop {
        iterations += 1;
        f_func_old = f_func;
        t_oldold = t_old;
        t_old = temperature;
        let (_, enthalpy) = tp_solid_flash::tp_solid_flash_with_enthalpy_on(
            &mixture,
            &ideal_gas,
            index,
            solid,
            kelvins(temperature),
            P,
            z,
        )?;
        f_func = hspec - enthalpy;
        let df_func_dt = (f_func - f_func_old) / (t_old - t_oldold);
        if iterations < 2 {
            if f_func > 0.0 {
                temperature += 0.1;
            } else if f_func < 0.0 {
                temperature -= 0.1;
            }
        } else {
            if !df_func_dt.is_finite() || df_func_dt == 0.0 {
                return Err(AzothError::SolverNotConverged {
                    iterations,
                    residual: f_func,
                    tolerance: STEP_TOLERANCE,
                });
            }
            dt = f_func / df_func_dt;
            if dt.abs() > MAX_STEP {
                dt = dt.signum() * MAX_STEP;
            }
            temperature -= 0.8 * dt;
        }
        if !(dt.abs() > STEP_TOLERANCE && iterations < MAX_ITERATIONS) {
            break;
        }
    }

    let converged = dt.abs() <= STEP_TOLERANCE;
    let (mut result, _) = tp_solid_flash::tp_solid_flash_with_enthalpy_on(
        &mixture,
        &ideal_gas,
        index,
        solid,
        kelvins(temperature),
        P,
        z,
    )?;
    warnings.append(&mut result.warnings);

    Ok(PhSolidFlashResult {
        temperature: kelvins(temperature),
        iterations,
        phase_count: result.phase_count,
        phase_fractions: result.phase_fractions,
        x: result.x,
        solid_fraction: result.solid_fraction,
        solid_fugacity_coefficient: result.solid_fugacity_coefficient,
        converged,
        warnings,
    })
}
