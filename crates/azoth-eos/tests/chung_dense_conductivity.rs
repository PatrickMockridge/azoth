//! Spec-driven tests for the `eos.chung_dense_conductivity` model.

use azoth_core::units::kelvins;
use azoth_eos::chung_dense_conductivity;
use azoth_eos::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.chung_dense_conductivity";

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = chung_dense_conductivity(
            kelvins(common::input(case, "T")),
            common::input(case, "density"),
            case.vector("x").expect("x"),
            case.vector("tc").expect("tc"),
            case.vector("critical_volume").expect("critical_volume"),
            case.vector("molar_mass").expect("molar_mass"),
            case.vector("omega").expect("omega"),
            case.vector("ideal_gas_cv").expect("ideal_gas_cv"),
            case.vector("dipole").expect("dipole"),
            case.vector("association").expect("association"),
        )
        .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id));

        common::assert_close(
            result.k.value,
            common::expected(case, "k"),
            case.tolerance,
            &format!("{}::{} (k)", spec.id, case.id),
        );
        common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
    }
}
