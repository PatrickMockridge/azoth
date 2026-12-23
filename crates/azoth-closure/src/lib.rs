//! Closure declarations, degree-of-freedom audit and certificates.
//!
//! This crate is the general layer for an implicit calculation whose answer is defined by
//! coupled equations: a flash, a network, an inverse problem or an optimiser. It does not
//! solve anything. It holds the declaration a calculation must make, and audits an
//! evaluated state against it so that a degree of freedom supplied by a hidden clamp, a
//! duplicate equation or a solver stopping early cannot pass as a closed solution.
//!
//! It is an explicit azoth extension, not a NeqSim port. The normative statement is
//! `docs/src/calculus/closure.md`.
//!
//! * [`declaration`] - variables, equations, inequalities and the declared free dimension;
//! * [`audit`] - the evaluation, the degree-of-freedom audit and [`ClosureCertificate`].
//!
//! The Python mirror is `azoth.closure`.

pub mod audit;
pub mod continuation;
pub mod declaration;
mod linalg;
pub mod provenance;
pub mod solver;

pub use audit::{
    AuditOptions, ClosureCertificate, ClosureDiagnostics, ClosureRefusal, Evaluation,
    InequalityState, RefusalCode, Residual, Termination, certify,
};
pub use continuation::{
    ContinuationFailure, ContinuationFailureKind, ContinuationOptions, continue_parameter,
    sensitivity,
};
pub use declaration::{
    ClosureDeclaration, Domain, Equation, Inequality, InequalityKind, Parameter, Variable,
};
pub use provenance::{CLOSURE_PROVENANCE, ExtensionProvenance, closure_provenance};
pub use solver::{
    ClosureSystem, SolveError, SolveErrorKind, SolvedState, SolverOptions, SystemEvaluation, solve,
};
