//! The declaration of a closure-critical calculation and the state it is audited at.

/// A closed interval constraint on a variable, in the variable's declared unit.
///
/// A bound is declared rather than applied inside a residual. The audit counts an active
/// bound through its gradient and multiplier; a clamp with no declaration is a hidden
/// closure and cannot appear in a certificate.
#[derive(Debug, Clone, PartialEq)]
pub struct Domain {
    /// Lower bound, if the variable has one.
    pub lower: Option<f64>,
    /// Upper bound, if the variable has one.
    pub upper: Option<f64>,
}

/// One free unknown of the calculation.
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    /// The name the certificate and refusals use.
    pub name: String,
    /// The unit in which `scale`, the state value and a domain are expressed.
    pub unit: String,
    /// A positive characteristic magnitude used to make the Jacobian dimensionless.
    pub scale: f64,
    /// The declared domain, where the variable has bounds.
    pub domain: Option<Domain>,
}

/// One parameter of the calculation: a caller input or fixed model datum.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    /// The name the certificate and refusals use.
    pub name: String,
    /// The unit in which the parameter and its scale are expressed.
    pub unit: String,
    /// A positive characteristic magnitude used for scaling and finite differences.
    pub scale: f64,
}

/// One equality residual `F_i(x; p) = 0`.
#[derive(Debug, Clone, PartialEq)]
pub struct Equation {
    /// The name the certificate and refusals use.
    pub name: String,
    /// The unit in which the residual and its scale are expressed.
    pub unit: String,
    /// A positive characteristic magnitude used to make the residual dimensionless.
    pub scale: f64,
}

/// What an inequality represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InequalityKind {
    /// A declared bound or other arithmetic inequality.
    Bound,
    /// A phase-admissibility or stability inequality.
    Stability,
}

/// One declared inequality `g(x; p) <= 0`.
#[derive(Debug, Clone, PartialEq)]
pub struct Inequality {
    /// The name the certificate and refusals use.
    pub name: String,
    /// The unit in which the value and its scale are expressed.
    pub unit: String,
    /// A positive characteristic magnitude used to make the value dimensionless.
    pub scale: f64,
    /// What the inequality represents.
    pub kind: InequalityKind,
}

/// The complete declaration of a closure-critical calculation.
///
/// The declaration is the claim that the calculation is well posed. It is audited against
/// an evaluation rather than trusted: [`crate::audit`] compares the number of free
/// directions, the residual and the unit of every residual with what is declared here.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureDeclaration {
    /// The calculation name the certificate carries.
    pub name: String,
    /// The free unknowns.
    pub variables: Vec<Variable>,
    /// The parameters held fixed for this direction.
    pub parameters: Vec<Parameter>,
    /// The equality residuals.
    pub equations: Vec<Equation>,
    /// The inequalities whose active set contributes constraints.
    pub inequalities: Vec<Inequality>,
    /// The free dimension the calculation declares: zero for a closed state, one (or more)
    /// for an explicit continuation manifold.
    pub declared_dof: usize,
    /// Equality rows declared redundant. A non-empty left null space is accepted only when
    /// its dimension is covered by this declaration, and the degree-of-freedom audit still
    /// has to pass.
    pub declared_redundant: Vec<usize>,
    /// The branch this declaration works on, where the calculation has more than one.
    pub branch: Option<String>,
}
