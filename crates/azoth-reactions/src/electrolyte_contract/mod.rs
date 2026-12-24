//! The reactive-electrolyte reference contract.
//!
//! This is the first case study of `docs/src/calculus/closure.md`. It is an explicit azoth
//! extension, not a port of NeqSim's current solver. The existing `reactive_tp_flash` port is
//! unchanged; this module declares the state and equations independently and certifies them
//! through `azoth-closure`.

pub mod model;
pub mod provenance;
pub mod stability;
pub mod tp;

pub use model::{
    ElectrolyteModel, ElectrolytePhaseState, FurstElectrolyteModel, IdealElectrolyteModel,
    PhaseKind,
};
pub use provenance::{ELECTROLYTE_CONTRACT_PROVENANCE, electrolyte_contract_provenance};
pub use stability::{
    StabilityReport, StabilityTrial, TPD_UNSTABLE_THRESHOLD, reactive_stability, trial_from_seed,
};
pub use tp::{
    ContractFailure, ReactivePhaseRow, ReactiveTpProblem, ReactiveTpState, query_phase_state,
    verify_reported_state,
};
