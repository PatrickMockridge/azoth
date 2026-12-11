//! `pvt.asphaltene_onset_fitting` - the asphaltene onset parameters fitted by LM.
//!
//! NeqSim's `AsphalteneOnsetFitting`: a `SampleSet` of measured onset points, the
//! `AsphalteneOnsetFunction` as the model, and the generic `LevenbergMarquardt`. Spec:
//! `specs/models/pvt/asphaltene_onset_fitting.toml`. Oracle:
//! `validation/neqsim/captures/asphaltene_remainder_probe.tsv`.
//!
//! **The LM is [`crate::regression::levenberg_marquardt`]'s**, the same loop NeqSim's
//! `PVTRegression` and this class both use: five-iteration floor, `1e-6` chi-square and
//! gradient tolerances, damping from ten. The optimizer works in the class's own units -
//! bara for the pressures and `g/mol` for a molar mass - so its iteration path is the
//! class's, and the SI conversion happens at the boundary.

use azoth_core::units::{MolarMass, Pressure};
use azoth_core::{AzothError, Result, Warning};
use azoth_eos::asphaltene_onset_function::asphaltene_onset_function;

use crate::regression::{ConvergenceReason, levenberg_marquardt};

/// The class's `pressureStdDev` default, bara.
const DEFAULT_STD_DEV_BAR: f64 = 5.0;

/// The class's optimizer cap, `LevenbergMarquardt.maxNumberOfIterations`.
const MAXIMUM_ITERATIONS: usize = 50;

/// NeqSim's pressure unit.
const BARA: f64 = 1.0e5;

/// One measured onset point, in SI.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneOnsetPoint {
    /// The temperature, K.
    pub temperature: f64,
    /// The measured onset pressure, Pa.
    pub pressure: f64,
    /// The measurement's standard deviation, Pa; absent is the class's 5 bara.
    pub std_dev: Option<f64>,
}

/// One fitted-versus-measured prediction row.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneFitPredictionRow {
    /// The temperature, K.
    pub temperature: f64,
    /// The measured onset pressure, Pa.
    pub measured: f64,
    /// The fitted model's onset pressure, Pa.
    pub calculated: f64,
    /// The relative error, per cent.
    pub relative_error: f64,
}

/// Result of `pvt.asphaltene_onset_fitting`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneOnsetFittingResult {
    /// Whether the optimizer ran; the class's `isSolved`, true even at its cap.
    pub solved: bool,
    /// Whether it stopped on a tolerance rather than the cap or a singular matrix.
    pub converged: bool,
    /// Why it stopped, the optimizer's own name.
    pub convergence_reason: String,
    /// The fitted asphaltene-methane interaction parameter, when that was the mode.
    pub fitted_methane_kij: Option<f64>,
    /// The fitted asphaltene molar mass, kg/mol, when that was the mode.
    pub fitted_asphaltene_molar_mass: Option<f64>,
    /// The optimizer's steps, absent when it never ran.
    pub iterations: Option<f64>,
    /// The final weighted chi-square, in bara^2, the optimizer's own unit; absent when it
    /// never ran.
    pub chi_square: Option<f64>,
    /// The fitted model at each measured point.
    pub predictions: Vec<AsphalteneFitPredictionRow>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// Fit one parameter to measured onset pressures.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is the wrong length or does not sum to one, if the
///   parameter type and its initial guess disagree, or if a point is not a positive state.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn asphaltene_onset_fitting(
    components: &[String],
    z: &[f64],
    eos: &str,
    parameter_type: &str,
    onset_points: &[AsphalteneOnsetPoint],
    base_methane_kij: Option<f64>,
    initial_methane_kij: Option<f64>,
    initial_asphaltene_molar_mass: Option<MolarMass>,
    start_pressure: Option<Pressure>,
    min_pressure: Option<Pressure>,
    pressure_step: Option<Pressure>,
    pressure_tolerance: Option<Pressure>,
    asphaltene_component: Option<&str>,
) -> Result<AsphalteneOnsetFittingResult> {
    let n = components.len();
    if z.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!("a feed for {n} components has {} entries", z.len()),
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-09 {
        return Err(AzothError::invalid_input(
            "z",
            "the mole fractions do not sum to one".to_owned(),
        ));
    }
    let initial = match parameter_type {
        "binary_interaction" => initial_methane_kij.unwrap_or(0.0),
        "molar_mass" => initial_asphaltene_molar_mass.map_or(0.0, |value| value.value * 1000.0),
        other => {
            return Err(AzothError::invalid_input(
                "parameter_type",
                format!("`{other}` is not `binary_interaction` or `molar_mass`"),
            ));
        }
    };
    for point in onset_points {
        if !point.temperature.is_finite()
            || point.temperature <= 0.0
            || !point.pressure.is_finite()
            || point.pressure <= 0.0
        {
            return Err(AzothError::invalid_input(
                "onset_points",
                "a measured point needs a positive temperature and pressure".to_owned(),
            ));
        }
        if let Some(std_dev) = point.std_dev
            && (!std_dev.is_finite() || std_dev <= 0.0)
        {
            return Err(AzothError::invalid_input(
                "onset_points",
                "a standard deviation is positive".to_owned(),
            ));
        }
    }

    let start = start_pressure;
    let minimum = min_pressure;
    let step = pressure_step;
    let tolerance = pressure_tolerance;

    let model = |parameter: f64, temperature: f64| -> Result<f64> {
        let result = asphaltene_onset_function(
            components,
            z,
            azoth_core::units::kelvins(temperature),
            eos,
            parameter_type,
            base_methane_kij,
            (parameter_type == "binary_interaction").then_some(parameter),
            (parameter_type == "molar_mass")
                .then(|| azoth_core::units::kilograms_per_mole(parameter / 1000.0)),
            start,
            minimum,
            step,
            tolerance,
            asphaltene_component,
        )?;
        // The class compares bara against bara; the optimizer's absolute tolerances are
        // in those units, so the residual is converted here.
        Ok(result.onset_pressure / BARA)
    };

    if onset_points.is_empty() {
        return Ok(AsphalteneOnsetFittingResult {
            solved: false,
            converged: false,
            convergence_reason: String::new(),
            fitted_methane_kij: None,
            fitted_asphaltene_molar_mass: None,
            iterations: None,
            chi_square: None,
            predictions: Vec::new(),
            warnings: Vec::new(),
        });
    }

    let observed: Vec<f64> = onset_points
        .iter()
        .map(|point| point.pressure / BARA)
        .collect();
    let sigma: Vec<f64> = onset_points
        .iter()
        .map(|point| {
            point
                .std_dev
                .map_or(DEFAULT_STD_DEV_BAR, |value| value / BARA)
        })
        .collect();
    let temperatures: Vec<f64> = onset_points.iter().map(|point| point.temperature).collect();

    let fitted = levenberg_marquardt(
        &[(f64::NEG_INFINITY, f64::INFINITY)],
        &[initial],
        MAXIMUM_ITERATIONS,
        &observed,
        &sigma,
        |parameters| {
            temperatures
                .iter()
                .map(|temperature| model(parameters[0], *temperature))
                .collect()
        },
    );
    let fitted = match fitted {
        Ok(result) => result,
        // The class's `solve` catches the optimizer's failure and reports not solved.
        Err(_) => {
            return Ok(AsphalteneOnsetFittingResult {
                solved: false,
                converged: false,
                convergence_reason: String::new(),
                fitted_methane_kij: None,
                fitted_asphaltene_molar_mass: None,
                iterations: None,
                chi_square: None,
                predictions: Vec::new(),
                warnings: Vec::new(),
            });
        }
    };

    let parameter = fitted.parameters[0];
    let mut predictions = Vec::with_capacity(onset_points.len());
    for point in onset_points {
        let calculated = model(parameter, point.temperature)? * BARA;
        let measured = point.pressure;
        predictions.push(AsphalteneFitPredictionRow {
            temperature: point.temperature,
            measured,
            calculated,
            relative_error: 100.0 * (calculated - measured) / measured,
        });
    }

    Ok(AsphalteneOnsetFittingResult {
        solved: true,
        converged: !matches!(
            fitted.reason,
            ConvergenceReason::MaxIterationsReached | ConvergenceReason::SingularMatrix
        ),
        convergence_reason: fitted.reason.name().to_owned(),
        fitted_methane_kij: (parameter_type == "binary_interaction").then_some(parameter),
        fitted_asphaltene_molar_mass: (parameter_type == "molar_mass")
            .then_some(parameter / 1000.0),
        iterations: Some(fitted.iterations as f64),
        chi_square: Some(fitted.chi_square),
        predictions,
        warnings: Vec::new(),
    })
}
