//! Spec-driven tests for the `eos.bns_lbc_viscosity` model.

use azoth_core::units::{cubic_meters_per_mole, kelvins, pascals};
use azoth_eos::bns_lbc_viscosity;
use azoth_eos::lbc_viscosity::ViscosityPhase;
use azoth_eos::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.bns_lbc_viscosity";

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let phase: ViscosityPhase = case
            .string("phase_type")
            .expect("phase_type")
            .parse()
            .expect("the case's phase kind");
        let result = bns_lbc_viscosity(
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            case.vector("x").expect("x"),
            case.vector("tc").expect("tc"),
            case.vector("pc").expect("pc"),
            case.vector("molar_mass").expect("molar_mass"),
            case.vector("critical_volume").expect("critical_volume"),
            cubic_meters_per_mole(common::input(case, "molar_volume")),
            cubic_meters_per_mole(common::input(case, "molar_volume_translation")),
            phase,
        )
        .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id));

        common::assert_close(
            result.mu.value,
            common::expected(case, "mu"),
            case.tolerance,
            &format!("{}::{} (mu)", spec.id, case.id),
        );
        common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
    }
}
