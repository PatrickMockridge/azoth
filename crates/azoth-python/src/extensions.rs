//! Probe hooks for the explicit-extension agreement tests.
//!
//! These functions exist so `python/tests/test_extensions_agreement.py` can run the
//! Rust closure and reactive-electrolyte implementations on the same fixtures as the
//! Python mirrors. They are introspection hooks, not registered calculation ids, and
//! return JSON records carrying the extension provenance.

use azoth_closure::{
    ClosureDeclaration, ClosureSystem, Equation, ExtensionProvenance, Residual, SolverOptions,
    SystemEvaluation, Variable, solve,
};
use azoth_reactions::electrolyte_contract::{
    ElectrolyteModel, FurstElectrolyteModel, IdealElectrolyteModel, PhaseKind, ReactiveTpProblem,
    reactive_stability,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use serde_json::{Value, json};

struct Nonlinear;

impl ClosureSystem for Nonlinear {
    fn evaluate(
        &mut self,
        x: &[f64],
        _parameters: &[f64],
        _active: &[bool],
    ) -> Result<SystemEvaluation, String> {
        Ok(SystemEvaluation {
            residuals: vec![
                Residual {
                    value: x[0] * x[0] + x[1] * x[1] - 1.0,
                    unit: "1".to_string(),
                },
                Residual {
                    value: x[0] - x[1],
                    unit: "1".to_string(),
                },
            ],
            jacobian: Some(vec![vec![2.0 * x[0], 2.0 * x[1]], vec![1.0, -1.0]]),
            inequalities: Vec::new(),
        })
    }
}

fn provenance_json(provenance: &ExtensionProvenance) -> Value {
    json!({
        "kind": provenance.kind,
        "port_status": provenance.port_status,
        "extension_record": provenance.extension_record,
    })
}

/// Run the deterministic closure solver fixture and return its certified state as JSON.
#[pyfunction]
#[pyo3(name = "closure_probe")]
pub fn closure_probe() -> PyResult<String> {
    let declaration = ClosureDeclaration {
        name: "solver-fixture".to_string(),
        variables: vec![
            Variable {
                name: "x0".to_string(),
                unit: "1".to_string(),
                scale: 1.0,
                domain: None,
            },
            Variable {
                name: "x1".to_string(),
                unit: "1".to_string(),
                scale: 1.0,
                domain: None,
            },
        ],
        parameters: Vec::new(),
        equations: vec![
            Equation {
                name: "F0".to_string(),
                unit: "1".to_string(),
                scale: 1.0,
            },
            Equation {
                name: "F1".to_string(),
                unit: "1".to_string(),
                scale: 1.0,
            },
        ],
        inequalities: Vec::new(),
        declared_dof: 0,
        declared_redundant: Vec::new(),
        branch: None,
    };
    let mut system = Nonlinear;
    let solved = solve(
        &declaration,
        &mut system,
        &[0.8, 0.9],
        &[],
        &SolverOptions::default(),
    )
    .map_err(|error| PyValueError::new_err(error.message))?;
    let record = json!({
        "x": solved.x,
        "iterations": solved.iterations,
        "dof": solved.certificate.diagnostics.dof,
        "rank_equations": solved.certificate.diagnostics.rank_equations,
        "scaled_residual_max": solved.certificate.diagnostics.scaled_residual_max,
        "condition_number": solved.certificate.diagnostics.condition_number,
        "provenance": provenance_json(&solved.certificate.provenance),
    });
    serde_json::to_string(&record).map_err(|error| PyValueError::new_err(error.to_string()))
}

fn state_record(state: &azoth_reactions::electrolyte_contract::ReactiveTpState) -> Value {
    let phases: Vec<Value> = state
        .phases
        .iter()
        .map(|row| {
            json!({
                "label": row.label,
                "phase_fraction": row.phase_fraction,
                "moles": row.moles,
                "composition": row.composition,
                "z_factor": row.state.z_factor,
                "ln_phi": row.state.ln_phi,
                "molar_volume": row.state.molar_volume,
                "h_departure_rt": row.state.h_departure_rt,
                "s_departure_r": row.state.s_departure_r,
            })
        })
        .collect();
    json!({
        "model_name": state.model_name,
        "phases": phases,
        "element_residual_max": state.element_residual_max,
        "charge_residual": state.charge_residual,
        "gibbs_energy_rt": state.gibbs_energy_rt,
        "iterations": state.iterations,
        "dof": state.certificate.diagnostics.dof,
        "scaled_residual_max": state.certificate.diagnostics.scaled_residual_max,
        "provenance": provenance_json(&state.provenance),
    })
}

/// Run one reactive-electrolyte fixture on the Rust implementation and return JSON.
#[pyfunction]
#[pyo3(name = "electrolyte_probe")]
pub fn electrolyte_probe(case: &str) -> PyResult<String> {
    let options = SolverOptions::default();
    let record = match case {
        "ideal_single_phase" => {
            let components = vec!["water".to_string(), "Na+".to_string(), "Cl-".to_string()];
            let feed = vec![10.0, 0.1, 0.1];
            let model = IdealElectrolyteModel;
            let problem = ReactiveTpProblem::build(
                &model,
                &components,
                &feed,
                300.0,
                1.0e5,
                &[PhaseKind::Aqueous],
            )
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
            let state = problem
                .solve(&[1.0], &options)
                .map_err(|error| PyValueError::new_err(error.message))?;
            state_record(&state)
        }
        "ideal_water_reaction" => {
            let components = vec!["water".to_string(), "H+".to_string(), "OH-".to_string()];
            let feed = vec![10.0, 1.0e-7, 1.0e-7];
            let model = IdealElectrolyteModel;
            let problem = ReactiveTpProblem::build(
                &model,
                &components,
                &feed,
                300.0,
                1.0e5,
                &[PhaseKind::Aqueous],
            )
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
            let state = problem
                .solve(&[1.0], &options)
                .map_err(|error| PyValueError::new_err(error.message))?;
            state_record(&state)
        }
        "furst_phase_state" => {
            let components = vec![
                "methane".to_string(),
                "CO2".to_string(),
                "water".to_string(),
                "Na+".to_string(),
                "Cl-".to_string(),
            ];
            let model = FurstElectrolyteModel;
            let state = model
                .phase_state(
                    PhaseKind::Aqueous,
                    &components,
                    303.15,
                    14.0e5,
                    &[0.01, 0.01, 0.93, 0.025, 0.025],
                )
                .map_err(|error| PyValueError::new_err(error.to_string()))?;
            json!({
                "ln_phi": state.ln_phi,
                "z_factor": state.z_factor,
                "molar_volume": state.molar_volume,
                "h_departure_rt": state.h_departure_rt,
                "s_departure_r": state.s_departure_r,
            })
        }
        "furst_two_phase" => {
            let components = vec![
                "methane".to_string(),
                "CO2".to_string(),
                "water".to_string(),
                "Na+".to_string(),
                "Cl-".to_string(),
            ];
            let feed = vec![7.0, 0.5, 2.3, 0.1, 0.1];
            let model = FurstElectrolyteModel;
            let problem = ReactiveTpProblem::build(
                &model,
                &components,
                &feed,
                303.15,
                14.0e5,
                &[PhaseKind::Gas, PhaseKind::Aqueous],
            )
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
            let gas = vec![6.9, 0.48, 0.05, 0.0, 0.0];
            let aqueous = vec![0.1, 0.02, 2.25, 0.1, 0.1];
            let initial = problem
                .initial_state_from_amounts(&[gas, aqueous])
                .map_err(|error| PyValueError::new_err(error.to_string()))?;
            let state = problem
                .solve_from_state(&initial, &options)
                .map_err(|error| PyValueError::new_err(error.message))?;
            let mut stability = Vec::new();
            for (index, phase) in [PhaseKind::Gas, PhaseKind::Aqueous].into_iter().enumerate() {
                let seeds = vec![state.phases[index].composition.clone()];
                let report = reactive_stability(&problem, &state, phase, Some(&seeds), &options)
                    .map_err(|error| PyValueError::new_err(error.message))?;
                stability.push(json!({
                    "phase": phase.label(),
                    "unstable": report.unstable,
                    "minimum_tpd": report.minimum_tpd,
                }));
            }
            let mut record = state_record(&state);
            record["stability"] = json!(stability);
            record
        }
        other => {
            return Err(PyValueError::new_err(format!(
                "unknown electrolyte probe case `{other}`"
            )));
        }
    };
    serde_json::to_string(&record).map_err(|error| PyValueError::new_err(error.to_string()))
}
