//! Spec-driven tests for the `eos.high_pressure_diffusivity` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::high_pressure_diffusivity;
use azoth_eos::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.high_pressure_diffusivity";

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let x = case.vector("x").expect("x");
        let count = x.len();
        let flat = case.matrix("base_binary").expect("base_binary");
        let base: Vec<Vec<f64>> = flat.chunks(count).map(|row| row.to_vec()).collect();
        let result = high_pressure_diffusivity(
            &base,
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            common::input(case, "density"),
            x,
            case.vector("tc").expect("tc"),
            case.vector("critical_volume").expect("critical_volume"),
            case.vector("molar_mass").expect("molar_mass"),
        )
        .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id));

        common::assert_close(
            result.pressure_correction_factor,
            common::expected(case, "pressure_correction_factor"),
            case.tolerance,
            &format!("{}::{} (factor)", spec.id, case.id),
        );
        for (row, base_row) in result.d_binary.iter().zip(&base) {
            for (value, base_value) in row.iter().zip(base_row) {
                common::assert_close(
                    *value,
                    base_value * result.pressure_correction_factor,
                    case.tolerance,
                    &format!("{}::{} (d_binary)", spec.id, case.id),
                );
            }
        }
        common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
    }
}
