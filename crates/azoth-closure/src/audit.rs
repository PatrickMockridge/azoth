//! The degree-of-freedom audit and the certificate it issues.

use std::fmt;

use crate::declaration::{ClosureDeclaration, Domain, Equation, Variable};
use crate::linalg::{left_nullspace, nullspace, rank_from, svd_right};
use crate::provenance::{ExtensionProvenance, closure_provenance};

/// How a solver says it stopped. Only [`Termination::Converged`] can be certified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Termination {
    /// The solver met its own convergence test.
    Converged,
    /// The solver used its iteration allowance.
    IterationLimit,
    /// The solver could not find an acceptable step.
    LineSearchFailed,
    /// The solver stopped at a bound or other active limit.
    BoundActive,
    /// Any other reported stop reason.
    Other,
}

impl Termination {
    /// A stable spelling for reports and the Python mirror.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Converged => "converged",
            Self::IterationLimit => "iteration_limit",
            Self::LineSearchFailed => "line_search_failed",
            Self::BoundActive => "bound_active",
            Self::Other => "other",
        }
    }
}

/// A residual in the unit the equation declares, which the audit checks against that unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Residual {
    /// The residual value, in [`Residual::unit`].
    pub value: f64,
    /// The unit the residual was actually produced in.
    pub unit: String,
}

/// The evaluated state of one declared inequality, with `g(x) <= 0` as the convention.
#[derive(Debug, Clone, PartialEq)]
pub struct InequalityState {
    /// `g(x)` in the inequality's declared unit.
    pub value: f64,
    /// `dg/dx`, one entry per variable, in the inequality's unit per variable's unit.
    pub gradient: Vec<f64>,
    /// The KKT multiplier; zero when the inequality is inactive.
    pub multiplier: f64,
    /// Whether the inequality is active at this state.
    pub active: bool,
}

/// One evaluation of the declared calculation at a reported state.
///
/// The evaluation is the fresh evaluation the certificate is for. The audit does not call a
/// model: it checks the values the model produced against the declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluation {
    /// The state, one value per variable in that variable's declared unit.
    pub x: Vec<f64>,
    /// The equality residuals, one per equation and in order.
    pub residuals: Vec<Residual>,
    /// `dF_i/dx_j`, one row per equation and one column per variable.
    pub jacobian: Vec<Vec<f64>>,
    /// One state per declared inequality, in order.
    pub inequalities: Vec<InequalityState>,
    /// The solver's reported stop reason.
    pub termination: Termination,
    /// The branch the evaluation belongs to, where there is one.
    pub branch: Option<String>,
}

/// The tolerances the audit applies after scaling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuditOptions {
    /// Largest permitted scaled residual and complementarity violation.
    pub residual_tolerance: f64,
    /// A singular value at or below this fraction of the largest is numerically zero.
    pub rank_relative_tolerance: f64,
}

impl Default for AuditOptions {
    fn default() -> Self {
        Self {
            residual_tolerance: 1.0e-9,
            rank_relative_tolerance: 1.0e-10,
        }
    }
}

/// The numerical record every audit produces, whether it certifies or refuses.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureDiagnostics {
    /// Rank of the scaled equality Jacobian.
    pub rank_equations: usize,
    /// Rank contributed by the active inequality gradients.
    pub rank_active: usize,
    /// Free directions `n - rank` after active constraints.
    pub dof: usize,
    /// Singular values of the scaled equality-plus-active matrix, descending.
    pub singular_values: Vec<f64>,
    /// Two-norm condition estimate where the combined system is square and nonsingular.
    pub condition_number: Option<f64>,
    /// Basis of the free directions in scaled variable space.
    pub right_nullspace: Vec<Vec<f64>>,
    /// Linear combinations of equality rows that cancel.
    pub left_nullspace: Vec<Vec<f64>>,
    /// Scaled residuals, one per equation.
    pub scaled_residuals: Vec<f64>,
    /// Largest absolute scaled residual.
    pub scaled_residual_max: f64,
    /// The equation carrying that residual.
    pub worst_equation: Option<String>,
}

/// A certified evaluation.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureCertificate {
    /// The declared calculation name.
    pub name: String,
    /// The branch the certificate is for.
    pub branch: Option<String>,
    /// The solver's stop reason, which must be [`Termination::Converged`].
    pub termination: Termination,
    /// The free dimension the declaration claimed.
    pub declared_dof: usize,
    /// Indices of active inequalities.
    pub active_inequalities: Vec<usize>,
    /// Equality rows declared redundant.
    pub declared_redundant: Vec<usize>,
    /// Distance to the nearest declared domain bound, where a variable has bounds.
    pub domain_margins: Vec<Option<f64>>,
    /// The numerical record behind the certificate.
    pub diagnostics: ClosureDiagnostics,
    /// The explicit-extension provenance record carried by the certificate.
    pub provenance: ExtensionProvenance,
}

/// The reason a declaration or evaluation was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusalCode {
    /// The declaration itself is malformed.
    InvalidDeclaration,
    /// The evaluation does not have the declared shape.
    ShapeMismatch,
    /// A state, residual, Jacobian or scale entry is not finite.
    NonFinite,
    /// A residual was produced in a different unit from the declared equation unit.
    UnitMismatch,
    /// The solver did not report convergence.
    NotConverged,
    /// A scaled residual exceeds the tolerance.
    ResidualTooLarge,
    /// The free dimension differs from the declared one.
    DegreeOfFreedomMismatch,
    /// The equality Jacobian has a non-empty left null space that was not declared.
    RedundantEquations,
    /// A declared inequality's state is malformed.
    Inequality,
    /// An active or inactive inequality fails complementarity or sign.
    Complementarity,
    /// A variable lies outside its declared domain.
    DomainViolation,
}

impl RefusalCode {
    /// A stable spelling for reports and the Python mirror.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidDeclaration => "invalid_declaration",
            Self::ShapeMismatch => "shape_mismatch",
            Self::NonFinite => "non_finite",
            Self::UnitMismatch => "unit_mismatch",
            Self::NotConverged => "not_converged",
            Self::ResidualTooLarge => "residual_too_large",
            Self::DegreeOfFreedomMismatch => "degree_of_freedom_mismatch",
            Self::RedundantEquations => "redundant_equations",
            Self::Inequality => "inequality",
            Self::Complementarity => "complementarity",
            Self::DomainViolation => "domain_violation",
        }
    }
}

/// Why the audit did not issue a certificate, with any diagnostics it reached first.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureRefusal {
    /// The machine-readable reason.
    pub code: RefusalCode,
    /// The explanation a person reads.
    pub message: String,
    /// The numerical record, where the audit reached it before refusing.
    pub diagnostics: Option<Box<ClosureDiagnostics>>,
}

impl fmt::Display for ClosureRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for ClosureRefusal {}

fn refuse(code: RefusalCode, message: String) -> ClosureRefusal {
    ClosureRefusal {
        code,
        message,
        diagnostics: None,
    }
}

fn refuse_with(
    code: RefusalCode,
    message: String,
    diagnostics: ClosureDiagnostics,
) -> ClosureRefusal {
    ClosureRefusal {
        code,
        message,
        diagnostics: Some(Box::new(diagnostics)),
    }
}

fn finite(value: f64) -> bool {
    value.is_finite()
}

pub(crate) fn validate_declaration(declaration: &ClosureDeclaration) -> Result<(), ClosureRefusal> {
    if declaration.variables.is_empty() {
        return Err(refuse(
            RefusalCode::InvalidDeclaration,
            "a closure-critical calculation declares no variables".to_string(),
        ));
    }
    if declaration.equations.is_empty() {
        return Err(refuse(
            RefusalCode::InvalidDeclaration,
            "a closure-critical calculation declares no equations".to_string(),
        ));
    }
    for variable in &declaration.variables {
        if variable.name.is_empty() || variable.unit.is_empty() {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                "every variable needs a name and a unit".to_string(),
            ));
        }
        if !finite(variable.scale) || variable.scale <= 0.0 {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                format!(
                    "variable `{}` has scale {}, which is not a positive finite number",
                    variable.name, variable.scale
                ),
            ));
        }
        if let Some(domain) = &variable.domain {
            validate_domain(variable, domain)?;
        }
    }
    for parameter in &declaration.parameters {
        if parameter.name.is_empty() || parameter.unit.is_empty() {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                "every parameter needs a name and a unit".to_string(),
            ));
        }
        if !finite(parameter.scale) || parameter.scale <= 0.0 {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                format!(
                    "parameter `{}` has scale {}, which is not a positive finite number",
                    parameter.name, parameter.scale
                ),
            ));
        }
    }
    for equation in &declaration.equations {
        if equation.name.is_empty() || equation.unit.is_empty() {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                "every equation needs a name and a unit".to_string(),
            ));
        }
        if !finite(equation.scale) || equation.scale <= 0.0 {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                format!(
                    "equation `{}` has scale {}, which is not a positive finite number",
                    equation.name, equation.scale
                ),
            ));
        }
    }
    for inequality in &declaration.inequalities {
        if inequality.name.is_empty() || inequality.unit.is_empty() {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                "every inequality needs a name and a unit".to_string(),
            ));
        }
        if !finite(inequality.scale) || inequality.scale <= 0.0 {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                format!(
                    "inequality `{}` has scale {}, which is not a positive finite number",
                    inequality.name, inequality.scale
                ),
            ));
        }
    }
    for index in &declaration.declared_redundant {
        if *index >= declaration.equations.len() {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                format!(
                    "declared redundant equation index {index} is outside {} equations",
                    declaration.equations.len()
                ),
            ));
        }
    }
    let mut sorted = declaration.declared_redundant.clone();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() != declaration.declared_redundant.len() {
        return Err(refuse(
            RefusalCode::InvalidDeclaration,
            "a redundant equation index is declared twice".to_string(),
        ));
    }
    Ok(())
}

fn validate_domain(variable: &Variable, domain: &Domain) -> Result<(), ClosureRefusal> {
    for bound in [domain.lower, domain.upper].into_iter().flatten() {
        if !finite(bound) {
            return Err(refuse(
                RefusalCode::InvalidDeclaration,
                format!("variable `{}` has a non-finite domain bound", variable.name),
            ));
        }
    }
    if let (Some(lower), Some(upper)) = (domain.lower, domain.upper)
        && lower > upper
    {
        return Err(refuse(
            RefusalCode::InvalidDeclaration,
            format!(
                "variable `{}` has a lower bound {lower} above its upper bound {upper}",
                variable.name
            ),
        ));
    }
    if domain.lower.is_none() && domain.upper.is_none() {
        return Err(refuse(
            RefusalCode::InvalidDeclaration,
            format!("variable `{}` has an empty domain", variable.name),
        ));
    }
    Ok(())
}

fn validate_shape(
    declaration: &ClosureDeclaration,
    evaluation: &Evaluation,
) -> Result<(), ClosureRefusal> {
    let variables = declaration.variables.len();
    let equations = declaration.equations.len();
    if evaluation.x.len() != variables {
        return Err(refuse(
            RefusalCode::ShapeMismatch,
            format!(
                "evaluation has {} state values for {variables} variables",
                evaluation.x.len()
            ),
        ));
    }
    if evaluation.residuals.len() != equations {
        return Err(refuse(
            RefusalCode::ShapeMismatch,
            format!(
                "evaluation has {} residuals for {equations} equations",
                evaluation.residuals.len()
            ),
        ));
    }
    if evaluation.jacobian.len() != equations {
        return Err(refuse(
            RefusalCode::ShapeMismatch,
            format!(
                "evaluation has {} Jacobian rows for {equations} equations",
                evaluation.jacobian.len()
            ),
        ));
    }
    for (row, values) in evaluation.jacobian.iter().enumerate() {
        if values.len() != variables {
            return Err(refuse(
                RefusalCode::ShapeMismatch,
                format!(
                    "Jacobian row {row} has {} entries for {variables} variables",
                    values.len()
                ),
            ));
        }
    }
    if evaluation.inequalities.len() != declaration.inequalities.len() {
        return Err(refuse(
            RefusalCode::ShapeMismatch,
            format!(
                "evaluation has {} inequality states for {} declared inequalities",
                evaluation.inequalities.len(),
                declaration.inequalities.len()
            ),
        ));
    }
    for (index, state) in evaluation.inequalities.iter().enumerate() {
        if state.gradient.len() != variables {
            return Err(refuse(
                RefusalCode::ShapeMismatch,
                format!(
                    "inequality {index} has {} gradient entries for {variables} variables",
                    state.gradient.len()
                ),
            ));
        }
    }
    Ok(())
}

fn validate_finite(
    declaration: &ClosureDeclaration,
    evaluation: &Evaluation,
) -> Result<(), ClosureRefusal> {
    if let Some((index, value)) = evaluation
        .x
        .iter()
        .enumerate()
        .find(|(_, value)| !finite(**value))
    {
        return Err(refuse(
            RefusalCode::NonFinite,
            format!(
                "state value {} for `{}` is not finite",
                value, declaration.variables[index].name
            ),
        ));
    }
    if let Some((index, residual)) = evaluation
        .residuals
        .iter()
        .enumerate()
        .find(|(_, residual)| !finite(residual.value))
    {
        return Err(refuse(
            RefusalCode::NonFinite,
            format!(
                "residual {} for `{}` is not finite",
                residual.value, declaration.equations[index].name
            ),
        ));
    }
    for (row, values) in evaluation.jacobian.iter().enumerate() {
        if let Some(column) = values.iter().position(|value| !finite(*value)) {
            return Err(refuse(
                RefusalCode::NonFinite,
                format!(
                    "Jacobian entry [{row}][{column}] for `{}` is not finite",
                    declaration.equations[row].name
                ),
            ));
        }
    }
    for (index, state) in evaluation.inequalities.iter().enumerate() {
        if !finite(state.value) || !finite(state.multiplier) {
            return Err(refuse(
                RefusalCode::NonFinite,
                format!(
                    "inequality `{}` has a non-finite value or multiplier",
                    declaration.inequalities[index].name
                ),
            ));
        }
        if let Some(column) = state.gradient.iter().position(|value| !finite(*value)) {
            return Err(refuse(
                RefusalCode::NonFinite,
                format!(
                    "inequality `{}` gradient entry {column} is not finite",
                    declaration.inequalities[index].name
                ),
            ));
        }
    }
    Ok(())
}

fn validate_units(
    declaration: &ClosureDeclaration,
    evaluation: &Evaluation,
) -> Result<(), ClosureRefusal> {
    for (equation, residual) in declaration.equations.iter().zip(&evaluation.residuals) {
        if residual.unit != equation.unit {
            return Err(refuse(
                RefusalCode::UnitMismatch,
                format!(
                    "equation `{}` declares unit `{}` but its residual was produced in `{}`",
                    equation.name, equation.unit, residual.unit
                ),
            ));
        }
    }
    Ok(())
}

fn validate_state(
    declaration: &ClosureDeclaration,
    evaluation: &Evaluation,
    options: &AuditOptions,
) -> Result<(), ClosureRefusal> {
    if evaluation.termination != Termination::Converged {
        return Err(refuse(
            RefusalCode::NotConverged,
            format!(
                "the solver stopped with `{}`, which is not a solution certificate",
                evaluation.termination.as_str()
            ),
        ));
    }
    for (variable, value) in declaration.variables.iter().zip(&evaluation.x) {
        if let Some(domain) = &variable.domain {
            if let Some(lower) = domain.lower
                && *value < lower
            {
                return Err(refuse(
                    RefusalCode::DomainViolation,
                    format!(
                        "variable `{}` value {value} is below its declared lower bound {lower}",
                        variable.name
                    ),
                ));
            }
            if let Some(upper) = domain.upper
                && *value > upper
            {
                return Err(refuse(
                    RefusalCode::DomainViolation,
                    format!(
                        "variable `{}` value {value} is above its declared upper bound {upper}",
                        variable.name
                    ),
                ));
            }
        }
    }
    for (inequality, state) in declaration
        .inequalities
        .iter()
        .zip(&evaluation.inequalities)
    {
        let scaled = state.value / inequality.scale;
        if state.active {
            if scaled.abs() > options.residual_tolerance {
                return Err(refuse(
                    RefusalCode::Complementarity,
                    format!(
                        "active inequality `{}` has scaled value {scaled}, not zero",
                        inequality.name
                    ),
                ));
            }
            if state.multiplier <= 0.0 {
                return Err(refuse(
                    RefusalCode::Complementarity,
                    format!(
                        "active inequality `{}` has multiplier {}; strict complementarity needs a positive one",
                        inequality.name, state.multiplier
                    ),
                ));
            }
        } else {
            if scaled > options.residual_tolerance {
                return Err(refuse(
                    RefusalCode::Complementarity,
                    format!(
                        "inactive inequality `{}` is violated with scaled value {scaled}",
                        inequality.name
                    ),
                ));
            }
            if state.multiplier.abs() > options.residual_tolerance {
                return Err(refuse(
                    RefusalCode::Complementarity,
                    format!(
                        "inactive inequality `{}` carries multiplier {}",
                        inequality.name, state.multiplier
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn diagnostics(
    declaration: &ClosureDeclaration,
    evaluation: &Evaluation,
    options: &AuditOptions,
) -> ClosureDiagnostics {
    let variables: Vec<&Variable> = declaration.variables.iter().collect();
    let equations: Vec<&Equation> = declaration.equations.iter().collect();
    let scaled_jacobian: Vec<Vec<f64>> = equations
        .iter()
        .enumerate()
        .map(|(row, equation)| {
            variables
                .iter()
                .enumerate()
                .map(|(column, variable)| {
                    evaluation.jacobian[row][column] * variable.scale / equation.scale
                })
                .collect()
        })
        .collect();
    let equation_svd = svd_right(&scaled_jacobian);
    let rank_equations = rank_from(
        &equation_svd.singular_values,
        options.rank_relative_tolerance,
    );
    let left = left_nullspace(&scaled_jacobian, options.rank_relative_tolerance);

    let mut combined = scaled_jacobian.clone();
    for (index, inequality) in declaration.inequalities.iter().enumerate() {
        let state = &evaluation.inequalities[index];
        if state.active {
            combined.push(
                variables
                    .iter()
                    .enumerate()
                    .map(|(column, variable)| {
                        state.gradient[column] * variable.scale / inequality.scale
                    })
                    .collect(),
            );
        }
    }
    let combined_svd = svd_right(&combined);
    let rank_combined = rank_from(
        &combined_svd.singular_values,
        options.rank_relative_tolerance,
    );
    let rank_active = rank_combined.saturating_sub(rank_equations);
    let dof = variables.len().saturating_sub(rank_combined);
    let right = nullspace(
        &combined_svd.singular_values,
        &combined_svd.right_vectors,
        options.rank_relative_tolerance,
    );
    let condition_number = if rank_combined == variables.len() && !variables.is_empty() {
        let last = combined_svd.singular_values[variables.len() - 1];
        if last > 0.0 {
            Some(combined_svd.singular_values[0] / last)
        } else {
            None
        }
    } else {
        None
    };

    let scaled_residuals: Vec<f64> = equations
        .iter()
        .enumerate()
        .map(|(index, equation)| evaluation.residuals[index].value / equation.scale)
        .collect();
    let (worst_equation, scaled_residual_max) = scaled_residuals
        .iter()
        .enumerate()
        .max_by(|left, right| {
            left.1
                .abs()
                .partial_cmp(&right.1.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map_or((None, 0.0), |(index, value)| {
            (Some(equations[index].name.clone()), value.abs())
        });

    ClosureDiagnostics {
        rank_equations,
        rank_active,
        dof,
        singular_values: combined_svd.singular_values,
        condition_number,
        right_nullspace: right,
        left_nullspace: left,
        scaled_residuals,
        scaled_residual_max,
        worst_equation,
    }
}

fn domain_margins(declaration: &ClosureDeclaration, evaluation: &Evaluation) -> Vec<Option<f64>> {
    declaration
        .variables
        .iter()
        .zip(&evaluation.x)
        .map(|(variable, value)| {
            variable.domain.as_ref().map(|domain| {
                let lower = domain.lower.map_or(f64::INFINITY, |bound| value - bound);
                let upper = domain.upper.map_or(f64::INFINITY, |bound| bound - value);
                lower.min(upper)
            })
        })
        .collect()
}

/// Audit an evaluation of a declared closure-critical calculation.
///
/// A certificate is issued only when the evaluation is converged, every residual has the
/// equation's declared unit and lies below the scaled tolerance, no variable is outside
/// its domain, every inequality satisfies complementarity, the free dimension equals the
/// declared one, and any left null space is covered by a declared redundant equation.
///
/// # Errors
/// A [`ClosureRefusal`] naming the first condition that failed and carrying the numerical
/// diagnostics reached so far.
pub fn certify(
    declaration: &ClosureDeclaration,
    evaluation: &Evaluation,
    options: &AuditOptions,
) -> Result<ClosureCertificate, ClosureRefusal> {
    validate_declaration(declaration)?;
    validate_shape(declaration, evaluation)?;
    validate_finite(declaration, evaluation)?;
    validate_units(declaration, evaluation)?;
    validate_state(declaration, evaluation, options)?;

    let record = diagnostics(declaration, evaluation, options);

    if record.scaled_residual_max > options.residual_tolerance {
        return Err(refuse_with(
            RefusalCode::ResidualTooLarge,
            format!(
                "largest scaled residual is {} at `{}`, above {}",
                record.scaled_residual_max,
                record.worst_equation.as_deref().unwrap_or("unknown"),
                options.residual_tolerance
            ),
            record,
        ));
    }
    if record.dof != declaration.declared_dof {
        return Err(refuse_with(
            RefusalCode::DegreeOfFreedomMismatch,
            format!(
                "the evaluation has {} free direction(s) against a declared {}. Right null space: {:?}",
                record.dof, declaration.declared_dof, record.right_nullspace
            ),
            record,
        ));
    }
    if !record.left_nullspace.is_empty()
        && declaration.declared_redundant.len() < record.left_nullspace.len()
    {
        return Err(refuse_with(
            RefusalCode::RedundantEquations,
            format!(
                "the equality Jacobian has {} cancelling combination(s) not covered by the declared redundant equations: {:?}",
                record.left_nullspace.len(),
                record.left_nullspace
            ),
            record,
        ));
    }

    let active_inequalities = evaluation
        .inequalities
        .iter()
        .enumerate()
        .filter_map(|(index, state)| state.active.then_some(index))
        .collect();

    Ok(ClosureCertificate {
        name: declaration.name.clone(),
        branch: evaluation
            .branch
            .clone()
            .or_else(|| declaration.branch.clone()),
        termination: evaluation.termination,
        declared_dof: declaration.declared_dof,
        active_inequalities,
        declared_redundant: declaration.declared_redundant.clone(),
        domain_margins: domain_margins(declaration, evaluation),
        diagnostics: record,
        provenance: closure_provenance(),
    })
}
