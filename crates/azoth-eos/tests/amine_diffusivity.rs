//! Spec-driven tests for the `eos.amine_diffusivity` model.

use azoth_core::units::kelvins;
use azoth_eos::amine_diffusivity;
use azoth_eos::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.amine_diffusivity";

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let x = case.vector("x").expect("x");
        let mdea = common::input(case, "mdea_index") as usize;
        let mdea_ion = common::input(case, "mdea_ion_index") as usize;
        let co2 = common::input(case, "co2_index") as usize;
        let result = amine_diffusivity(
            kelvins(common::input(case, "T")),
            common::input(case, "density"),
            common::input(case, "molar_mass"),
            x,
            common::input(case, "viscosity"),
            mdea,
            mdea_ion,
            co2,
        )
        .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id));

        for (field, value) in [
            ("d_co2", result.d_co2.value),
            ("d_mdea", result.d_mdea.value),
        ] {
            common::assert_close(
                value,
                common::expected(case, field),
                case.tolerance,
                &format!("{}::{} ({field})", spec.id, case.id),
            );
        }
        for (row, values) in result.d_binary.iter().enumerate() {
            let expected = if row == mdea {
                result.d_mdea.value
            } else {
                result.d_co2.value
            };
            for value in values {
                common::assert_close(
                    *value,
                    expected,
                    case.tolerance,
                    &format!("{}::{} (d_binary)", spec.id, case.id),
                );
            }
        }
        common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
    }
}
