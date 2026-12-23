//! First case study of the closure contract: reactive electrolyte TP and stability.

use azoth_closure::{RefusalCode, SolverOptions};
use azoth_reactions::electrolyte_contract::{
    ElectrolyteModel, FurstElectrolyteModel, IdealElectrolyteModel, PhaseKind, ReactiveTpProblem,
    reactive_stability, verify_reported_state,
};

#[test]
fn an_ideal_electrolyte_single_phase_reproduces_its_feed() {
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
    .expect("a valid ideal problem");
    let state = problem
        .solve(&[1.0], &SolverOptions::default())
        .expect("the ideal feed is already at equilibrium");
    assert_eq!(state.certificate.diagnostics.dof, 0);
    assert!(state.element_residual_max < 1.0e-8);
    assert!(state.charge_residual.expect("a charge row") < 1.0e-8);
    assert_eq!(state.phases.len(), 1);
    for (actual, expected) in state.phases[0].moles.iter().zip(&feed) {
        assert!((actual - expected).abs() < 1.0e-7);
    }
    verify_reported_state(&problem, &state).expect("fresh evaluation matches the carried state");
}

#[test]
fn an_ideal_water_reaction_is_certified() {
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
    .expect("a valid ideal reactive problem");
    let state = problem
        .solve(&[1.0], &SolverOptions::default())
        .expect("the water reaction reaches equilibrium");
    assert_eq!(state.certificate.diagnostics.dof, 0);
    assert!(state.element_residual_max < 1.0e-7);
    assert!(state.charge_residual.expect("a charge row") < 1.0e-7);
    verify_reported_state(&problem, &state).expect("fresh evaluation matches");
}

fn furst_components() -> Vec<String> {
    vec![
        "methane".to_string(),
        "CO2".to_string(),
        "water".to_string(),
        "Na+".to_string(),
        "Cl-".to_string(),
    ]
}

#[test]
fn furst_two_phase_electrolyte_is_certified_and_stable() {
    let components = furst_components();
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
    .expect("the Fürst problem builds");
    let gas = vec![6.9, 0.48, 0.05, 0.0, 0.0];
    let aqueous = vec![0.1, 0.02, 2.25, 0.1, 0.1];
    let initial = problem
        .initial_state_from_amounts(&[gas, aqueous])
        .expect("a phase-specific guess");
    let state = problem
        .solve_from_state(&initial, &SolverOptions::default())
        .expect("the Fürst two-phase state certifies");
    assert_eq!(state.certificate.diagnostics.dof, 0);
    assert!(state.element_residual_max < 1.0e-6);
    assert!(state.charge_residual.expect("a charge row") < 1.0e-6);
    assert_eq!(state.phases.len(), 2);
    let total_fraction: f64 = state.phases.iter().map(|row| row.phase_fraction).sum();
    assert!((total_fraction - 1.0).abs() < 1.0e-9);
    for ion in [3, 4] {
        assert_eq!(state.phases[0].composition[ion], 0.0);
    }
    verify_reported_state(&problem, &state).expect("fresh evaluation matches the carried state");

    for (index, phase) in [PhaseKind::Gas, PhaseKind::Aqueous].into_iter().enumerate() {
        let seeds = vec![state.phases[index].composition.clone()];
        let report = reactive_stability(
            &problem,
            &state,
            phase,
            Some(&seeds),
            &SolverOptions::default(),
        )
        .expect("the present phase has a stationary trial");
        assert!(
            !report.unstable,
            "the present {} phase is stable",
            phase.label()
        );
        assert!(report.minimum_tpd.expect("a trial") > -1.0e-8);
    }
}

#[test]
fn an_aqueous_state_unstable_to_gas_is_reported_by_the_trial() {
    let components = furst_components();
    let feed = vec![7.0, 0.5, 2.3, 0.1, 0.1];
    let model = FurstElectrolyteModel;
    let problem = ReactiveTpProblem::build(
        &model,
        &components,
        &feed,
        303.15,
        14.0e5,
        &[PhaseKind::Aqueous],
    )
    .expect("the single-aqueous problem builds");
    let state = problem
        .solve(&[1.0], &SolverOptions::default())
        .expect("the single-aqueous state certifies");
    let report = reactive_stability(
        &problem,
        &state,
        PhaseKind::Gas,
        None,
        &SolverOptions::default(),
    )
    .expect("a gas trial is found");
    assert!(report.unstable);
    let minimum = report.minimum_tpd.expect("a trial");
    assert!(minimum < 0.0);
    let best = &report.trials[0];
    assert_eq!(best.composition[3], 0.0);
    assert_eq!(best.composition[4], 0.0);
    assert_eq!(best.certificate.diagnostics.dof, 0);
}

#[test]
fn the_full_trace_brine_is_refused_at_its_near_singular_charge_mode() {
    let components = vec![
        "methane".to_string(),
        "CO2".to_string(),
        "water".to_string(),
        "Na+".to_string(),
        "Cl-".to_string(),
        "OH-".to_string(),
        "H3O+".to_string(),
        "HCO3-".to_string(),
        "CO3--".to_string(),
    ];
    let feed = vec![7.0, 0.5, 2.3, 0.1, 0.1, 1.0e-10, 1.0e-10, 1.0e-10, 1.0e-10];
    let model = FurstElectrolyteModel;
    let problem = ReactiveTpProblem::build(
        &model,
        &components,
        &feed,
        303.15,
        14.0e5,
        &[PhaseKind::Gas, PhaseKind::Aqueous],
    )
    .expect("the brine problem builds");
    let gas = vec![6.99, 0.49, 0.005, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let aqueous = vec![
        0.01, 0.01, 2.295, 0.1, 0.1, 1.0e-10, 1.0e-10, 1.0e-10, 1.0e-10,
    ];
    let initial = problem
        .initial_state_from_amounts(&[gas, aqueous])
        .expect("a phase-specific guess");
    let failure = problem
        .solve_from_state(&initial, &SolverOptions::default())
        .expect_err("the trace charge mode is not certified");
    let solve = failure.solve.expect("the solve reached the audit");
    let refusal = solve.refusal.expect("the audit refused it");
    assert_eq!(refusal.code, RefusalCode::DegreeOfFreedomMismatch);
    let diagnostics = refusal.diagnostics.expect("rank diagnostics");
    assert_eq!(diagnostics.dof, 1);
    assert!(diagnostics.scaled_residual_max < 1.0e-8);
    assert!(diagnostics.singular_values.last().copied().unwrap_or(1.0) < 1.0e-11);
}

#[test]
fn the_furst_phase_state_is_complete_and_consistent() {
    let components = furst_components();
    let model = FurstElectrolyteModel;
    let composition = vec![0.01, 0.01, 0.93, 0.025, 0.025];
    let state = model
        .phase_state(
            PhaseKind::Aqueous,
            &components,
            303.15,
            14.0e5,
            &composition,
        )
        .expect("an aqueous state");
    assert_eq!(state.ln_phi.len(), components.len());
    assert!(state.z_factor > 0.0);
    let volume = state.z_factor * azoth_eos::MOLAR_GAS_CONSTANT * 303.15 / 14.0e5;
    assert!((state.molar_volume - volume).abs() < 1.0e-15);
    assert!(state.h_departure_rt.is_finite());
    assert!(state.s_departure_r.is_finite());
    assert!(state.cp_departure_r.is_none());
    let gas_composition = vec![0.8, 0.06, 0.14, 0.0, 0.0];
    let gas = model
        .phase_state(
            PhaseKind::Gas,
            &components,
            303.15,
            14.0e5,
            &gas_composition,
        )
        .expect("a gas state");
    assert_eq!(gas.ln_phi.len(), components.len());
    assert!(gas.z_factor > 0.0);
    assert!(gas.h_departure_rt.is_finite());
    assert_eq!(gas.cp_departure_r, None);
}
