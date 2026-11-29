//! `eos.calcium_sulfate_phase_boundary_qualification` - the COMPSALT gypsum/anhydrite
//! evidence view.
//!
//! ```text
//! ln Ksp = A/T + B + C ln T + D T + E/T^2 - Vdelta (P - 1.01325)/(83.1446 T)
//! transition: bisect ln Ksp_G - ln Ksp_A = 0 over 273.15-373.15 K
//! a_H2O = exp(0.5 (ln Ksp_G - ln Ksp_A)) at 1 bara
//! ```
//!
//! Spec: `specs/models/eos/calcium_sulfate_phase_boundary_qualification.toml`. The
//! decision is the class's fail-closed one: ACCEPTED only if all four evidence
//! envelopes pass.

use azoth_core::units::{Pressure, ThermodynamicTemperature, cubic_meters_per_mole, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::CalciumSulfatePhaseBoundaryQualificationResult;

/// One COMPSALT row: the five Ksp coefficients and `Vdelta` in cm3/mol.
struct Row {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    vdelta: f64,
}

const ANHYDRITE: Row = Row {
    a: -19_966.8,
    b: 454.86,
    c: -69.84,
    d: 0.0,
    e: 0.0,
    vdelta: -52.4,
};

const GYPSUM: Row = Row {
    a: -26_309.9,
    b: 815.978,
    c: -138.361,
    d: 0.167_863,
    e: 18.6143,
    vdelta: -33.0,
};

/// The exact gas constant in cm3 bar/(mol K).
const GAS_CONSTANT_CM3_BAR_PER_MOL_K: f64 = 83.1446;

/// The COMPSALT pressure-correction reference, bara.
const REFERENCE_PRESSURE_BARA: f64 = 1.013_25;

/// The evidence windows.
const PURE_WATER_MINIMUM_C: f64 = 41.0;
const PURE_WATER_MAXIMUM_C: f64 = 43.0;
const NACL_25_MINIMUM: f64 = 0.8551;
const NACL_25_MAXIMUM: f64 = 0.8634;
const NACL_40_MINIMUM: f64 = 0.9370;
const NACL_40_MAXIMUM: f64 = 0.9587;
const REFERENCE_PRESSURE_TOLERANCE_BARA: f64 = 0.02;

/// The crystallographic unit-cell constants.
const ANHYDRITE_CELL_VOLUME_ANGSTROM3: f64 = 305.487;
const GYPSUM_CELL_VOLUME_ANGSTROM3: f64 = 494.536;
const AVOGADRO_ANGSTROM3_TO_CM3_PER_MOL: f64 = 0.602_214_076;
const FORMULA_UNITS_PER_CELL: f64 = 4.0;
const WATER_MOLAR_MASS_G_PER_MOL: f64 = 18.015_28;
const WATER_DENSITY_KG_PER_M3: f64 = 997.047_013;

fn log_pressure_correction(vdelta: f64, temperature: f64, pressure_bara: f64) -> f64 {
    if vdelta.abs() <= 1.0e-10 || pressure_bara <= 1.013 {
        return 0.0;
    }
    let delta = pressure_bara - REFERENCE_PRESSURE_BARA;
    let correction = -vdelta * delta / (GAS_CONSTANT_CM3_BAR_PER_MOL_K * temperature);
    correction.clamp(-50.0, 50.0)
}

fn ln_ksp(row: &Row, temperature: f64, pressure_bara: f64) -> f64 {
    row.a / temperature
        + row.b
        + row.c * temperature.ln()
        + row.d * temperature
        + row.e / (temperature * temperature)
        + log_pressure_correction(row.vdelta, temperature, pressure_bara)
}

fn ln_ksp_difference(temperature: f64, pressure_bara: f64) -> f64 {
    ln_ksp(&GYPSUM, temperature, pressure_bara) - ln_ksp(&ANHYDRITE, temperature, pressure_bara)
}

fn solve_transition(pressure_bara: f64) -> Result<f64> {
    let mut lower = 273.15;
    let mut upper = 373.15;
    let mut lower_residual = ln_ksp_difference(lower, pressure_bara);
    let upper_residual = ln_ksp_difference(upper, pressure_bara);
    if lower_residual == 0.0 {
        return Ok(lower);
    }
    if upper_residual == 0.0 {
        return Ok(upper);
    }
    if lower_residual.signum() == upper_residual.signum() {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: lower_residual,
            tolerance: 1.0e-12,
        });
    }
    for iteration in 0..100 {
        let trial = 0.5 * (lower + upper);
        let residual = ln_ksp_difference(trial, pressure_bara);
        if residual.abs() <= 1.0e-12 {
            return Ok(trial);
        }
        if residual.signum() == lower_residual.signum() {
            lower = trial;
            lower_residual = residual;
        } else {
            upper = trial;
        }
        if iteration == 99 {
            return Ok(0.5 * (lower + upper));
        }
    }
    Ok(0.5 * (lower + upper))
}

fn required_water_activity(temperature: f64) -> f64 {
    (0.5 * ln_ksp_difference(temperature, 1.0)).exp()
}

fn within(value: f64, minimum: f64, maximum: f64) -> bool {
    value.is_finite() && value >= minimum && value <= maximum
}

/// The calcium-sulfate phase-boundary qualification.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] for a non-positive or non-finite input.
/// * [`azoth_core::AzothError::SolverNotConverged`] if the 0-100 C residuals share a sign.
///
/// # Example
/// ```
/// use azoth_core::units::{kelvins, pascals};
/// use azoth_eos::calcium_sulfate_phase_boundary_qualification;
///
/// let r = calcium_sulfate_phase_boundary_qualification(
///     kelvins(298.15),
///     pascals(101_325.0),
/// )?;
/// assert!((r.predicted_pure_water_transition.value - 333.5951895721468).abs() < 1e-9);
/// assert_eq!(r.decision, "REJECTED");
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn calcium_sulfate_phase_boundary_qualification(
    t: ThermodynamicTemperature,
    p: Pressure,
) -> Result<CalciumSulfatePhaseBoundaryQualificationResult> {
    let spec = &model_gen::CALCIUM_SULFATE_PHASE_BOUNDARY_QUALIFICATION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let pressure_bara = p.value / 1.0e5;
    let pure_water = solve_transition(1.0)?;
    let at_pressure = if pressure_bara <= 1.013 || pressure_bara == REFERENCE_PRESSURE_BARA {
        pure_water
    } else {
        solve_transition(pressure_bara)?
    };
    let activity_25 = required_water_activity(298.15);
    let activity_40 = required_water_activity(313.15);

    let anhydrite_volume = ANHYDRITE_CELL_VOLUME_ANGSTROM3 * AVOGADRO_ANGSTROM3_TO_CM3_PER_MOL
        / FORMULA_UNITS_PER_CELL;
    let gypsum_volume =
        GYPSUM_CELL_VOLUME_ANGSTROM3 * AVOGADRO_ANGSTROM3_TO_CM3_PER_MOL / FORMULA_UNITS_PER_CELL;
    let water_volume = WATER_MOLAR_MASS_G_PER_MOL / (WATER_DENSITY_KG_PER_M3 / 1000.0);
    let crystallographic = anhydrite_volume + 2.0 * water_volume - gypsum_volume;
    let compsalt = GYPSUM.vdelta - ANHYDRITE.vdelta;
    let difference = compsalt - crystallographic;

    let pure_water_pass = within(
        pure_water - 273.15,
        PURE_WATER_MINIMUM_C,
        PURE_WATER_MAXIMUM_C,
    );
    let nacl_25_pass = within(activity_25, NACL_25_MINIMUM, NACL_25_MAXIMUM);
    let nacl_40_pass = within(activity_40, NACL_40_MINIMUM, NACL_40_MAXIMUM);
    let reference_pass = (pressure_bara - 1.0).abs() <= REFERENCE_PRESSURE_TOLERANCE_BARA;
    let decision = if pure_water_pass && nacl_25_pass && nacl_40_pass && reference_pass {
        "ACCEPTED"
    } else {
        "REJECTED"
    };

    let to_si = 1.0e-6;
    Ok(CalciumSulfatePhaseBoundaryQualificationResult {
        predicted_pure_water_transition: kelvins(pure_water),
        predicted_transition_at_pressure: kelvins(at_pressure),
        required_water_activity_25: activity_25,
        required_water_activity_40: activity_40,
        anhydrite_lumped_volume: cubic_meters_per_mole(ANHYDRITE.vdelta * to_si),
        gypsum_lumped_volume: cubic_meters_per_mole(GYPSUM.vdelta * to_si),
        anhydrite_log_ksp_pressure_correction: log_pressure_correction(
            ANHYDRITE.vdelta,
            t.value,
            pressure_bara,
        ),
        gypsum_log_ksp_pressure_correction: log_pressure_correction(
            GYPSUM.vdelta,
            t.value,
            pressure_bara,
        ),
        crystallographic_transition_volume: cubic_meters_per_mole(crystallographic * to_si),
        compsalt_transition_volume: cubic_meters_per_mole(compsalt * to_si),
        transition_volume_difference: cubic_meters_per_mole(difference * to_si),
        transition_volume_ratio: compsalt / crystallographic,
        decision: decision.to_string(),
        warnings,
    })
}
