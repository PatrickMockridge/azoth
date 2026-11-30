//! `characterization.refinery_linear_blend_optimizer` - the minimum-cost refinery blend.
//!
//! Spec: `specs/models/characterization/refinery_linear_blend_optimizer.toml`. Oracle:
//! `validation/neqsim/captures/refinery_linear_blend_probe.tsv`.
//!
//! NeqSim builds a Commons Math `SimplexSolver` problem. This port enumerates the vertices
//! of the same polytope: every subset of `n` active rows among the seven quality rows and
//! the `n` non-negativity rows, solved as a square linear system, checked against every row.
//! The optimum is the least objective, ties broken by the lowest bitmask in the fixed row
//! order. A degenerate face reports `unique_optimum = false` rather than a selected vertex.

use azoth_core::units::{DiffusionCoefficient, ThermodynamicTemperature, square_meters_per_second};
use azoth_core::{AzothError, Result};

use crate::refinery::{
    api_gravity, blend_specific_gravity, kinematic_viscosity as viscosity_from_number,
    require_mass_fraction, require_non_negative, require_positive, validate_binary_bounds,
    viscosity_blending_number,
};
use crate::results::RefineryLinearBlendOptimizerResult;

/// `normalizeAndValidateFractions`'s tolerance.
const FRACTION_TOLERANCE: f64 = 1.0e-9;

/// `PROPERTY_TOLERANCE`.
const PROPERTY_TOLERANCE: f64 = 1.0e-9;

/// The objective tie width.
const OBJECTIVE_TOLERANCE: f64 = 1.0e-12;

/// The azoth computational bound on the enumeration, `C(n+7, n)`.
const MAXIMUM_SOURCES: usize = 12;

/// One source of the minimum-cost blend.
#[derive(Debug, Clone, PartialEq)]
pub struct RefineryOptimizerSource {
    /// The source's unit cost in one common currency per mass unit.
    pub cost_per_mass: f64,
    /// Its whole-assay specific gravity.
    pub specific_gravity: f64,
    /// Its bulk sulfur mass fraction.
    pub sulfur_mass_fraction: f64,
    /// Its bulk nitrogen mass fraction.
    pub nitrogen_mass_fraction: f64,
    /// Its kinematic viscosity at the common temperature.
    pub kinematic_viscosity: DiffusionCoefficient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relation {
    Eq,
    Geq,
    Leq,
}

struct Row {
    coefficients: Vec<f64>,
    rhs: f64,
    relation: Relation,
}

impl Row {
    fn satisfies(&self, point: &[f64]) -> bool {
        let total: f64 = self
            .coefficients
            .iter()
            .zip(point)
            .map(|(coefficient, weight)| coefficient * weight)
            .sum();
        let tolerance = PROPERTY_TOLERANCE * self.rhs.abs().max(1.0);
        match self.relation {
            Relation::Eq => (total - self.rhs).abs() <= tolerance,
            Relation::Geq => total >= self.rhs - tolerance,
            Relation::Leq => total <= self.rhs + tolerance,
        }
    }
}

/// Gaussian elimination with partial pivoting; `None` when singular.
fn solve(matrix: &[Vec<f64>], rhs: &[f64]) -> Option<Vec<f64>> {
    let n = rhs.len();
    let mut a = vec![vec![0.0; n + 1]; n];
    for row in 0..n {
        a[row][..n].copy_from_slice(&matrix[row]);
        a[row][n] = rhs[row];
    }
    for column in 0..n {
        let mut pivot = column;
        for row in (column + 1)..n {
            if a[row][column].abs() > a[pivot][column].abs() {
                pivot = row;
            }
        }
        if a[pivot][column].abs() < 1.0e-14 {
            return None;
        }
        a.swap(column, pivot);
        for row in (column + 1)..n {
            let factor = a[row][column] / a[column][column];
            // The pivot row and the row being eliminated are disjoint, so one split borrow
            // is enough and no index arithmetic is needed.
            let (before, after) = a.split_at_mut(row);
            let pivot_row = &before[column][column..=n];
            for (target, source) in after[0][column..=n].iter_mut().zip(pivot_row) {
                *target -= factor * source;
            }
        }
    }
    let mut answer = vec![0.0; n];
    for row in (0..n).rev() {
        let mut sum = a[row][n];
        for k in (row + 1)..n {
            sum -= a[row][k] * answer[k];
        }
        answer[row] = sum / a[row][row];
    }
    Some(answer)
}

/// The point on an active subset, normalised, or `None` when it is not a feasible vertex.
fn vertex(rows: &[Row], active: &[usize]) -> Option<Vec<f64>> {
    let matrix: Vec<Vec<f64>> = active
        .iter()
        .map(|&index| rows[index].coefficients.clone())
        .collect();
    let rhs: Vec<f64> = active.iter().map(|&index| rows[index].rhs).collect();
    let mut point = solve(&matrix, &rhs)?;
    let mut sum = 0.0;
    for weight in &mut point {
        if !weight.is_finite() || *weight < -1.0e-12 {
            return None;
        }
        *weight = weight.max(0.0);
        sum += *weight;
    }
    if !sum.is_finite() || (sum - 1.0).abs() > FRACTION_TOLERANCE {
        return None;
    }
    for weight in &mut point {
        *weight /= sum;
    }
    if rows.iter().any(|row| !row.satisfies(&point)) {
        return None;
    }
    Some(point)
}

fn objective(costs: &[f64], point: &[f64]) -> f64 {
    costs.iter().zip(point).map(|(cost, w)| cost * w).sum()
}

fn same_point(one: &[f64], other: &[f64]) -> bool {
    one.iter()
        .zip(other)
        .all(|(a, b)| (a - b).abs() <= PROPERTY_TOLERANCE)
}

/// The minimum-cost refinery blend under quality constraints.
///
/// # Errors
/// `InvalidInput` if a source array or bound is invalid, the source count is under two or
/// over twelve, the sources state no feasible blend, or the reconstructed recipe misses a
/// quality constraint.
#[allow(clippy::too_many_arguments)]
pub fn refinery_linear_blend_optimizer(
    sources: &[RefineryOptimizerSource],
    temperature: ThermodynamicTemperature,
    minimum_api_gravity: f64,
    maximum_api_gravity: f64,
    maximum_sulfur_mass_fraction: f64,
    maximum_nitrogen_mass_fraction: f64,
    minimum_kinematic_viscosity: DiffusionCoefficient,
    maximum_kinematic_viscosity: DiffusionCoefficient,
) -> Result<RefineryLinearBlendOptimizerResult> {
    if sources.len() < 2 {
        return Err(AzothError::invalid_input(
            "sources",
            "at least two complete refinery blend sources are required",
        ));
    }
    if sources.len() > MAXIMUM_SOURCES {
        return Err(AzothError::invalid_input(
            "sources",
            format!(
                "at most {MAXIMUM_SOURCES} sources, an enumeration bound; {} were supplied",
                sources.len()
            ),
        ));
    }
    let n = sources.len();
    let costs: Vec<f64> = sources.iter().map(|source| source.cost_per_mass).collect();
    let gravities: Vec<f64> = sources
        .iter()
        .map(|source| source.specific_gravity)
        .collect();
    let sulfur: Vec<f64> = sources
        .iter()
        .map(|source| source.sulfur_mass_fraction)
        .collect();
    let nitrogen: Vec<f64> = sources
        .iter()
        .map(|source| source.nitrogen_mass_fraction)
        .collect();
    let viscosities: Vec<DiffusionCoefficient> = sources
        .iter()
        .map(|source| source.kinematic_viscosity)
        .collect();

    for (index, cost) in costs.iter().enumerate() {
        require_non_negative(*cost, format!("sources[{index}].cost_per_mass"))?;
    }
    for (index, gravity) in gravities.iter().enumerate() {
        require_positive(*gravity, format!("sources[{index}].specific_gravity"))?;
    }
    for (index, value) in sulfur.iter().enumerate() {
        require_mass_fraction(*value, format!("sources[{index}].sulfur_mass_fraction"))?;
    }
    for (index, value) in nitrogen.iter().enumerate() {
        require_mass_fraction(*value, format!("sources[{index}].nitrogen_mass_fraction"))?;
    }
    for (index, viscosity) in viscosities.iter().enumerate() {
        viscosity_blending_number(*viscosity).map_err(|error| match error {
            AzothError::InvalidInput { reason, .. } => {
                AzothError::invalid_input(format!("sources[{index}].kinematic_viscosity"), reason)
            }
            other => other,
        })?;
    }
    validate_binary_bounds(
        temperature,
        minimum_api_gravity,
        maximum_api_gravity,
        maximum_sulfur_mass_fraction,
        maximum_nitrogen_mass_fraction,
        minimum_kinematic_viscosity,
        maximum_kinematic_viscosity,
    )?;

    let api: Vec<f64> = gravities
        .iter()
        .map(|gravity| api_gravity(*gravity))
        .collect();
    let numbers: Vec<f64> = viscosities
        .iter()
        .map(|viscosity| viscosity_blending_number(*viscosity))
        .collect::<Result<Vec<_>>>()?;
    let minimum_number = viscosity_blending_number(minimum_kinematic_viscosity)?;
    let maximum_number = viscosity_blending_number(maximum_kinematic_viscosity)?;

    let ones = vec![1.0; n];
    let mut rows = Vec::with_capacity(7 + n);
    rows.push(Row {
        coefficients: ones,
        rhs: 1.0,
        relation: Relation::Eq,
    });
    rows.push(Row {
        coefficients: api.clone(),
        rhs: minimum_api_gravity,
        relation: Relation::Geq,
    });
    rows.push(Row {
        coefficients: api,
        rhs: maximum_api_gravity,
        relation: Relation::Leq,
    });
    rows.push(Row {
        coefficients: sulfur.clone(),
        rhs: maximum_sulfur_mass_fraction,
        relation: Relation::Leq,
    });
    rows.push(Row {
        coefficients: nitrogen.clone(),
        rhs: maximum_nitrogen_mass_fraction,
        relation: Relation::Leq,
    });
    rows.push(Row {
        coefficients: numbers.clone(),
        rhs: minimum_number,
        relation: Relation::Geq,
    });
    rows.push(Row {
        coefficients: numbers.clone(),
        rhs: maximum_number,
        relation: Relation::Leq,
    });
    for index in 0..n {
        let mut unit = vec![0.0; n];
        unit[index] = 1.0;
        rows.push(Row {
            coefficients: unit,
            rhs: 0.0,
            relation: Relation::Geq,
        });
    }

    let combinations = 1usize << rows.len();
    let mut active = vec![0usize; n];
    let mut best = f64::INFINITY;
    let mut best_point: Option<Vec<f64>> = None;
    for mask in 0..combinations {
        if mask.count_ones() as usize != n {
            continue;
        }
        let mut index = 0;
        for bit in 0..rows.len() {
            if mask & (1 << bit) != 0 {
                active[index] = bit;
                index += 1;
            }
        }
        let Some(point) = vertex(&rows, &active) else {
            continue;
        };
        let value = objective(&costs, &point);
        if value < best - OBJECTIVE_TOLERANCE {
            best = value;
            best_point = Some(point);
        }
    }
    let Some(fractions) = best_point else {
        return Err(AzothError::invalid_input(
            "bounds",
            "no feasible refinery blend satisfies the quality constraints",
        ));
    };

    // The distinct vertices on the optimal face. An active subset can name one vertex more
    // than once, so points within tolerance are one.
    let mut optimal: Vec<Vec<f64>> = Vec::new();
    for mask in 0..combinations {
        if mask.count_ones() as usize != n {
            continue;
        }
        let mut index = 0;
        for bit in 0..rows.len() {
            if mask & (1 << bit) != 0 {
                active[index] = bit;
                index += 1;
            }
        }
        let Some(point) = vertex(&rows, &active) else {
            continue;
        };
        let value = objective(&costs, &point);
        if (value - best).abs() > OBJECTIVE_TOLERANCE * best.abs().max(1.0) {
            continue;
        }
        if !optimal.iter().any(|other| same_point(other, &point)) {
            optimal.push(point);
        }
    }
    let unique_optimum = optimal.len() == 1;

    let specific_gravity = blend_specific_gravity(&fractions, &gravities)?;
    let api_result = api_gravity(specific_gravity);
    let sulfur_result: f64 = fractions.iter().zip(&sulfur).map(|(w, s)| w * s).sum();
    let nitrogen_result: f64 = fractions.iter().zip(&nitrogen).map(|(w, n)| w * n).sum();
    require_mass_fraction(sulfur_result, "sulfur_mass_fraction")?;
    require_mass_fraction(nitrogen_result, "nitrogen_mass_fraction")?;
    let minimum_source_number = numbers.iter().cloned().fold(f64::INFINITY, f64::min);
    let maximum_source_number = numbers.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let blend_number = fractions
        .iter()
        .zip(&numbers)
        .map(|(w, number)| w * number)
        .sum::<f64>()
        .clamp(minimum_source_number, maximum_source_number);
    let viscosity = viscosity_from_number(blend_number)?;

    // `validateReconstructedProperties`, at its two tolerances.
    require_within(
        api_result,
        minimum_api_gravity,
        maximum_api_gravity,
        "API gravity",
    )?;
    require_upper(
        sulfur_result,
        maximum_sulfur_mass_fraction,
        "sulfur mass fraction",
    )?;
    require_upper(
        nitrogen_result,
        maximum_nitrogen_mass_fraction,
        "nitrogen mass fraction",
    )?;
    require_within(
        viscosity.value,
        minimum_kinematic_viscosity.value,
        maximum_kinematic_viscosity.value,
        "kinematic viscosity",
    )?;

    let unit_cost: f64 = fractions.iter().zip(&costs).map(|(w, c)| w * c).sum();
    require_non_negative(unit_cost, "unit_cost_per_mass")?;

    let api_lower = margin_lower(api_result, minimum_api_gravity);
    let api_upper = margin_upper(api_result, maximum_api_gravity);
    let sulfur_margin = margin_upper(sulfur_result, maximum_sulfur_mass_fraction);
    let nitrogen_margin = margin_upper(nitrogen_result, maximum_nitrogen_mass_fraction);
    let viscosity_lower = margin_lower(viscosity.value, minimum_kinematic_viscosity.value);
    let viscosity_upper = margin_upper(viscosity.value, maximum_kinematic_viscosity.value);

    Ok(RefineryLinearBlendOptimizerResult {
        source_mass_fraction: fractions,
        specific_gravity,
        api_gravity: api_result,
        sulfur_mass_fraction: sulfur_result,
        nitrogen_mass_fraction: nitrogen_result,
        kinematic_viscosity: viscosity,
        unit_cost_per_mass: unit_cost,
        unique_optimum,
        temperature,
        api_lower_margin: api_lower,
        api_upper_margin: api_upper,
        sulfur_margin,
        nitrogen_margin,
        viscosity_lower_margin: square_meters_per_second(viscosity_lower),
        viscosity_upper_margin: square_meters_per_second(viscosity_upper),
        is_minimum_api_binding: binding(api_lower, api_result, minimum_api_gravity),
        is_maximum_api_binding: binding(api_upper, api_result, maximum_api_gravity),
        is_sulfur_binding: binding(sulfur_margin, sulfur_result, maximum_sulfur_mass_fraction),
        is_nitrogen_binding: binding(
            nitrogen_margin,
            nitrogen_result,
            maximum_nitrogen_mass_fraction,
        ),
        is_minimum_viscosity_binding: binding(
            viscosity_lower,
            viscosity.value,
            minimum_kinematic_viscosity.value,
        ),
        is_maximum_viscosity_binding: binding(
            viscosity_upper,
            viscosity.value,
            maximum_kinematic_viscosity.value,
        ),
        warnings: Vec::new(),
    })
}

fn tolerance(value: f64, bound: f64) -> f64 {
    PROPERTY_TOLERANCE * value.abs().max(bound.abs()).max(1.0)
}

fn margin_lower(value: f64, lower: f64) -> f64 {
    let margin = value - lower;
    if !margin.is_finite() || margin < -tolerance(value, lower) {
        return 0.0;
    }
    margin.max(0.0)
}

fn margin_upper(value: f64, upper: f64) -> f64 {
    let margin = upper - value;
    if !margin.is_finite() || margin < -tolerance(value, upper) {
        return 0.0;
    }
    margin.max(0.0)
}

fn binding(margin: f64, value: f64, bound: f64) -> bool {
    margin <= tolerance(value, bound)
}

fn require_within(value: f64, minimum: f64, maximum: f64, name: &str) -> Result<()> {
    let tolerance = PROPERTY_TOLERANCE * minimum.abs().max(maximum.abs()).max(1.0);
    if !value.is_finite() || value < minimum - tolerance || value > maximum + tolerance {
        return Err(AzothError::invalid_input(
            "bounds",
            format!("the optimized {name} violates its constraint"),
        ));
    }
    Ok(())
}

fn require_upper(value: f64, maximum: f64, name: &str) -> Result<()> {
    let tolerance = PROPERTY_TOLERANCE * maximum.abs().max(1.0);
    if !value.is_finite() || value < -tolerance || value > maximum + tolerance {
        return Err(AzothError::invalid_input(
            "bounds",
            format!("the optimized {name} violates its constraint"),
        ));
    }
    Ok(())
}
