//! `eos.naphthenate_model_fitting` - NeqSim's weighted least-squares regression of
//! the naphthenate scenario parameters.
//!
//! Spec: `specs/models/eos/naphthenate_model_fitting.toml`. The scenario arithmetic is
//! `crate::naphthenate`'s; this module is the class's own Levenberg-Marquardt loop,
//! its finite-difference Jacobian and its covariance standard errors.

use azoth_core::{AzothError, Result};

use crate::naphthenate::{ObservationType, Parameter, PhSource, Scenario, observation_value};
use crate::results::{NaphthenateFitParameterRow, NaphthenateModelFittingResult};

/// One scenario's inputs, in SI, as a fitting row.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenateScenarioRow {
    /// The oil volume, m3.
    pub oil_volume: f64,
    /// The water volume, m3.
    pub water_volume: f64,
    /// The oil density, kg/m3.
    pub oil_density: f64,
    /// The total acid number, kg KOH/kg oil.
    pub total_acid_number: f64,
    /// The monoprotic acids' mean molar mass, kg/mol.
    pub acid_molar_mass: f64,
    /// The ARN tetraacid concentration, kg/kg oil.
    pub arn_concentration: f64,
    /// The ARN tetraacid's molar mass, kg/mol.
    pub arn_molar_mass: f64,
    /// The calcium concentration, kg/m3.
    pub calcium_concentration: f64,
    /// The sodium concentration, kg/m3.
    pub sodium_concentration: f64,
    /// The bicarbonate alkalinity, kg/m3.
    pub bicarbonate_concentration: f64,
    /// The ionic strength, mol/m3; absent estimates it.
    pub ionic_strength: Option<f64>,
    /// The temperature, K.
    pub temperature: f64,
    /// The pH source: `given` or `co2`.
    pub ph_source: String,
    /// The water pH on the given arm.
    pub water_ph: f64,
    /// The CO2 partial pressure, Pa, on the CO2 arm.
    pub co2_partial_pressure: Option<f64>,
    /// The acid dissociation constant's negative logarithm.
    pub pka: f64,
    /// The oil/water partition coefficient's logarithm; absent uses the correlation.
    pub log_partition_coefficient: Option<f64>,
    /// The calcium soap's solubility product's negative logarithm.
    pub pksp_calcium_soap: f64,
    /// The ARN formation constant's negative logarithm.
    pub pk_arn: f64,
    /// The calcium soap dissolution enthalpy, J/mol.
    pub calcium_soap_dissolution_enthalpy: f64,
    /// The ARN formation enthalpy, J/mol.
    pub arn_formation_enthalpy: f64,
    /// Whether the parameters were regressed to data.
    pub calibrated: bool,
}

impl NaphthenateScenarioRow {
    /// The class's scenario, in its own units.
    fn to_scenario(&self) -> Result<Scenario> {
        Ok(Scenario {
            oil_volume: self.oil_volume,
            water_volume: self.water_volume,
            oil_density: self.oil_density,
            total_acid_number: self.total_acid_number * 1000.0,
            acid_molar_mass: self.acid_molar_mass * 1000.0,
            arn_concentration: self.arn_concentration * 1.0e6,
            arn_molar_mass: self.arn_molar_mass * 1000.0,
            calcium: self.calcium_concentration * 1000.0,
            sodium: self.sodium_concentration * 1000.0,
            bicarbonate: self.bicarbonate_concentration * 1000.0,
            user_ionic_strength: self.ionic_strength.map(|value| value / 1000.0),
            temperature: self.temperature,
            ph_source: PhSource::parse(&self.ph_source)?,
            water_ph: self.water_ph,
            co2_partial_pressure: self.co2_partial_pressure.map_or(1.0, |value| value / 1.0e5),
            pka: self.pka,
            log_partition_coefficient: self.log_partition_coefficient,
            pksp_calcium_soap: self.pksp_calcium_soap,
            pk_arn: self.pk_arn,
            calcium_soap_dissolution_enthalpy: self.calcium_soap_dissolution_enthalpy,
            arn_formation_enthalpy: self.arn_formation_enthalpy,
            calibrated: self.calibrated,
        })
    }
}

/// One precipitated-calcium-soap observation, kg/m3 oil.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenateMassObservation {
    /// The scenario's row index.
    pub scenario: f64,
    /// The measured value.
    pub measured: f64,
    /// Its standard deviation, positive.
    pub standard_deviation: f64,
}

/// One aqueous-organic-acid observation, kg/m3 water.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenateAcidObservation {
    /// The scenario's row index.
    pub scenario: f64,
    /// The measured value.
    pub measured: f64,
    /// Its standard deviation, positive.
    pub standard_deviation: f64,
}

/// One precipitated-ARN-fraction observation.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenateFractionObservation {
    /// The scenario's row index.
    pub scenario: f64,
    /// The measured value.
    pub measured: f64,
    /// Its standard deviation, positive.
    pub standard_deviation: f64,
}

/// One water-pH observation.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenatePhObservation {
    /// The scenario's row index.
    pub scenario: f64,
    /// The measured value.
    pub measured: f64,
    /// Its standard deviation, positive.
    pub standard_deviation: f64,
}

/// One onset-pH observation.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenateOnsetObservation {
    /// The scenario's row index.
    pub scenario: f64,
    /// Which onset: `arn` or `calcium_soap`.
    pub onset: String,
    /// The measured onset pH.
    pub measured: f64,
    /// Its standard deviation, positive.
    pub standard_deviation: f64,
}

/// One parameter to fit.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenateParameterRow {
    /// The parameter's name.
    pub parameter: String,
}

struct Observation {
    scenario: usize,
    kind: ObservationType,
    measured: f64,
    standard_deviation: f64,
}

/// The weighted Levenberg-Marquardt regression of the scenario parameters.
///
/// # Errors
/// [`AzothError::InvalidInput`] for no fitted parameter, fewer observations than
/// parameters, a scenario index that is not a row, an unknown parameter or onset, or a
/// non-positive standard deviation.
#[allow(clippy::too_many_arguments)] // the signature is the spec's inputs
pub fn naphthenate_model_fitting(
    scenarios: &[NaphthenateScenarioRow],
    soap_observations: Option<&[NaphthenateMassObservation]>,
    arn_fraction_observations: Option<&[NaphthenateFractionObservation]>,
    acid_observations: Option<&[NaphthenateAcidObservation]>,
    ph_observations: Option<&[NaphthenatePhObservation]>,
    onset_observations: Option<&[NaphthenateOnsetObservation]>,
    parameters: &[NaphthenateParameterRow],
    max_iterations: Option<u32>,
) -> Result<NaphthenateModelFittingResult> {
    let mut fit_parameters: Vec<Parameter> = Vec::new();
    for row in parameters {
        let parameter = Parameter::parse(&row.parameter)?;
        if !fit_parameters.contains(&parameter) {
            fit_parameters.push(parameter);
        }
    }
    if fit_parameters.is_empty() {
        return Err(AzothError::invalid_input(
            "parameters",
            "select at least one parameter to fit",
        ));
    }

    let mut built = Vec::with_capacity(scenarios.len());
    for row in scenarios {
        built.push(row.to_scenario()?);
    }

    let mut observations: Vec<Observation> = Vec::new();
    let mut push = |rows: &[(f64, f64, f64)], kind: ObservationType| -> Result<()> {
        for &(scenario, measured, standard_deviation) in rows {
            observations.push(Observation {
                scenario: scenario_index(scenario, built.len())?,
                kind,
                measured,
                standard_deviation: checked_sigma(standard_deviation)?,
            });
        }
        Ok(())
    };
    // The class's enum order, which is the fixed order every observation list lands in.
    push(
        &mass_rows(soap_observations),
        ObservationType::PrecipitatedCalciumSoap,
    )?;
    push(
        &fraction_rows(arn_fraction_observations),
        ObservationType::PrecipitatedArnFraction,
    )?;
    push(
        &acid_rows(acid_observations),
        ObservationType::AqueousOrganicAcid,
    )?;
    push(&ph_rows(ph_observations), ObservationType::WaterPh)?;
    for row in onset_observations.unwrap_or(&[]) {
        let kind = match row.onset.as_str() {
            "arn" => ObservationType::ArnOnsetPh,
            "calcium_soap" => ObservationType::CalciumSoapOnsetPh,
            other => {
                return Err(AzothError::invalid_input(
                    "onset",
                    format!("`{other}` is not an onset; expected `arn` or `calcium_soap`"),
                ));
            }
        };
        observations.push(Observation {
            scenario: scenario_index(row.scenario, built.len())?,
            kind,
            measured: row.measured,
            standard_deviation: checked_sigma(row.standard_deviation)?,
        });
    }

    if observations.len() < fit_parameters.len() {
        return Err(AzothError::invalid_input(
            "soap_observations",
            "need at least as many observations as fitted parameters",
        ));
    }

    let warnings = Vec::new();
    let iteration_cap = max_iterations.unwrap_or(100) as usize;

    let mut values: Vec<f64> = fit_parameters
        .iter()
        .map(|parameter| parameter.get(&built[observations[0].scenario]))
        .collect();
    let mut residual = residuals(&built, &observations, &fit_parameters, &values);
    let mut cost = sum_of_squares(&residual);
    let mut damping = 1.0e-3;

    for _ in 0..iteration_cap {
        let jacobian = jacobian(&built, &observations, &fit_parameters, &values, &residual);
        let count = values.len();
        let mut normal = vec![vec![0.0; count]; count];
        let mut gradient = vec![0.0; count];
        for row in 0..residual.len() {
            for i in 0..count {
                gradient[i] += jacobian[row][i] * residual[row];
                for j in 0..count {
                    normal[i][j] += jacobian[row][i] * jacobian[row][j];
                }
            }
        }
        let mut improved = false;
        let mut relative_change = 0.0;
        while damping < 1.0e12 {
            let mut damped = normal.clone();
            for j in 0..count {
                damped[j][j] = normal[j][j] * (1.0 + damping) + 1.0e-12;
            }
            if let Some(step) = solve_linear(damped, gradient.clone()) {
                let trial: Vec<f64> = values
                    .iter()
                    .zip(&step)
                    .map(|(value, delta)| value - delta)
                    .collect();
                if trial.iter().all(|value| value.is_finite()) {
                    let trial_residual = residuals(&built, &observations, &fit_parameters, &trial);
                    let trial_cost = sum_of_squares(&trial_residual);
                    if trial_cost < cost {
                        relative_change = (cost - trial_cost) / cost.max(1.0e-300);
                        values = trial;
                        residual = trial_residual;
                        cost = trial_cost;
                        damping = (damping / 10.0).max(1.0e-12);
                        improved = true;
                        break;
                    }
                }
            }
            damping *= 10.0;
        }
        if !improved || relative_change < 1.0e-12 || cost < 1.0e-20 {
            break;
        }
    }

    let mut calculated = Vec::with_capacity(observations.len());
    let mut reproducible = true;
    for observation in &observations {
        let mut trial = built[observation.scenario].clone();
        for (parameter, value) in fit_parameters.iter().zip(&values) {
            parameter.set(&mut trial, *value);
        }
        match observation_value(&trial, observation.kind, false) {
            Some(value) if value.is_finite() => calculated.push(value),
            _ => {
                reproducible = false;
                calculated.push(f64::NAN);
            }
        }
    }
    if !reproducible {
        return Ok(NaphthenateModelFittingResult {
            fitted_parameters: Vec::new(),
            observation_count: observations.len() as u32,
            chi_square: None,
            root_mean_square_weighted_residual: None,
            calculated_values: Vec::new(),
            converged: false,
            warnings,
        });
    }

    let errors = standard_errors(
        &built,
        &observations,
        &fit_parameters,
        &values,
        &residual,
        cost,
    );
    let fitted = fit_parameters
        .iter()
        .zip(&values)
        .zip(&errors)
        .map(|((parameter, value), error)| NaphthenateFitParameterRow {
            parameter: parameter.as_str().to_owned(),
            value: *value,
            standard_error: (*error).filter(|value| value.is_finite()),
        })
        .collect();

    Ok(NaphthenateModelFittingResult {
        fitted_parameters: fitted,
        observation_count: observations.len() as u32,
        chi_square: Some(cost),
        root_mean_square_weighted_residual: Some((cost / observations.len() as f64).sqrt()),
        calculated_values: calculated,
        converged: true,
        warnings,
    })
}

fn mass_rows(rows: Option<&[NaphthenateMassObservation]>) -> Vec<(f64, f64, f64)> {
    rows.unwrap_or(&[])
        .iter()
        .map(|row| (row.scenario, row.measured, row.standard_deviation))
        .collect()
}

fn acid_rows(rows: Option<&[NaphthenateAcidObservation]>) -> Vec<(f64, f64, f64)> {
    rows.unwrap_or(&[])
        .iter()
        .map(|row| (row.scenario, row.measured, row.standard_deviation))
        .collect()
}

fn fraction_rows(rows: Option<&[NaphthenateFractionObservation]>) -> Vec<(f64, f64, f64)> {
    rows.unwrap_or(&[])
        .iter()
        .map(|row| (row.scenario, row.measured, row.standard_deviation))
        .collect()
}

fn ph_rows(rows: Option<&[NaphthenatePhObservation]>) -> Vec<(f64, f64, f64)> {
    rows.unwrap_or(&[])
        .iter()
        .map(|row| (row.scenario, row.measured, row.standard_deviation))
        .collect()
}

fn scenario_index(value: f64, count: usize) -> Result<usize> {
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 {
        return Err(AzothError::invalid_input(
            "scenario",
            format!("{value} is not a whole row index"),
        ));
    }
    let index = value as usize;
    if index >= count {
        return Err(AzothError::invalid_input(
            "scenario",
            format!("row {index} is not of the {count} scenarios"),
        ));
    }
    Ok(index)
}

fn checked_sigma(value: f64) -> Result<f64> {
    if value <= 0.0 || !value.is_finite() {
        return Err(AzothError::invalid_input(
            "standard_deviation",
            "standard deviation must be positive",
        ));
    }
    Ok(value)
}

fn residuals(
    scenarios: &[Scenario],
    observations: &[Observation],
    fit_parameters: &[Parameter],
    values: &[f64],
) -> Vec<f64> {
    observations
        .iter()
        .map(|observation| {
            let mut trial = scenarios[observation.scenario].clone();
            for (parameter, value) in fit_parameters.iter().zip(values) {
                parameter.set(&mut trial, *value);
            }
            let calculated = observation_value(&trial, observation.kind, true);
            let calculated = match calculated {
                Some(value) if !value.is_nan() => value,
                _ => observation.measured + 100.0 * observation.standard_deviation,
            };
            (calculated - observation.measured) / observation.standard_deviation
        })
        .collect()
}

fn sum_of_squares(values: &[f64]) -> f64 {
    values.iter().map(|value| value * value).sum()
}

fn jacobian(
    scenarios: &[Scenario],
    observations: &[Observation],
    fit_parameters: &[Parameter],
    values: &[f64],
    base: &[f64],
) -> Vec<Vec<f64>> {
    let mut matrix = vec![vec![0.0; values.len()]; base.len()];
    for (column, value) in values.iter().enumerate() {
        let step = 1.0e-4 * value.abs().max(1.0);
        let mut shifted = values.to_vec();
        shifted[column] += step;
        let moved = residuals(scenarios, observations, fit_parameters, &shifted);
        for (row, (moved, base)) in moved.iter().zip(base).enumerate() {
            matrix[row][column] = (moved - base) / step;
        }
    }
    matrix
}

/// The smaller dense solve: Gaussian elimination with partial pivoting.
fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for column in 0..n {
        let mut pivot = column;
        for row in (column + 1)..n {
            if a[row][column].abs() > a[pivot][column].abs() {
                pivot = row;
            }
        }
        if a[pivot][column].abs() < 1.0e-300 {
            return None;
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        for row in (column + 1)..n {
            let factor = a[row][column] / a[column][column];
            let (upper, lower) = a.split_at_mut(row);
            let pivot = &upper[column];
            for (value, reference) in lower[0][column..n].iter_mut().zip(&pivot[column..n]) {
                *value -= factor * reference;
            }
            b[row] -= factor * b[column];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let mut sum = b[row];
        for k in (row + 1)..n {
            sum -= a[row][k] * x[k];
        }
        x[row] = sum / a[row][row];
    }
    if x.iter().all(|value| value.is_finite()) {
        Some(x)
    } else {
        None
    }
}

/// Gauss-Jordan inversion with partial pivoting, `None` where the matrix is singular.
fn inverse(mut a: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut inverse = vec![vec![0.0; n]; n];
    for (row, row_values) in inverse.iter_mut().enumerate() {
        row_values[row] = 1.0;
    }
    for column in 0..n {
        let mut pivot = column;
        for row in (column + 1)..n {
            if a[row][column].abs() > a[pivot][column].abs() {
                pivot = row;
            }
        }
        if a[pivot][column].abs() < 1.0e-300 {
            return None;
        }
        a.swap(column, pivot);
        inverse.swap(column, pivot);
        let divisor = a[column][column];
        for k in 0..n {
            a[column][k] /= divisor;
            inverse[column][k] /= divisor;
        }
        for row in 0..n {
            if row == column {
                continue;
            }
            let factor = a[row][column];
            for k in 0..n {
                a[row][k] -= factor * a[column][k];
                inverse[row][k] -= factor * inverse[column][k];
            }
        }
    }
    Some(inverse)
}

fn standard_errors(
    scenarios: &[Scenario],
    observations: &[Observation],
    fit_parameters: &[Parameter],
    values: &[f64],
    residual: &[f64],
    chi_square: f64,
) -> Vec<Option<f64>> {
    let count = values.len();
    let jacobian = jacobian(scenarios, observations, fit_parameters, values, residual);
    let mut normal = vec![vec![0.0; count]; count];
    for row in &jacobian {
        for i in 0..count {
            for j in 0..count {
                normal[i][j] += row[i] * row[j];
            }
        }
    }
    let Some(covariance) = inverse(normal) else {
        return vec![None; count];
    };
    let freedom = observations.len() as isize - count as isize;
    let scale = if freedom > 0 {
        (chi_square / freedom as f64).max(1.0)
    } else {
        1.0
    };
    (0..count)
        .map(|j| {
            let variance = covariance[j][j] * scale;
            if variance >= 0.0 && variance.is_finite() {
                Some(variance.sqrt())
            } else {
                None
            }
        })
        .collect()
}
