//! Spec-driven tests for the `characterization.refinery_binary_blend_envelope` model.

use azoth_characterization::{
    RefineryBinaryBlendEnvelopeResult, model_gen, refinery_binary_blend_envelope,
};
use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, square_meters_per_second};
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.refinery_binary_blend_envelope";

fn vector(case: &TestCase, name: &str) -> Vec<f64> {
    case.vector(name).expect(name).to_vec()
}

fn call(case: &TestCase) -> RefineryBinaryBlendEnvelopeResult {
    let viscosity: Vec<_> = case
        .vector("kinematic_viscosity")
        .expect("kinematic_viscosity")
        .iter()
        .map(|value| square_meters_per_second(*value))
        .collect();
    refinery_binary_blend_envelope(
        &vector(case, "specific_gravity"),
        &vector(case, "sulfur_mass_fraction"),
        &vector(case, "nitrogen_mass_fraction"),
        &viscosity,
        kelvins(common::input(case, "temperature")),
        common::input(case, "minimum_api_gravity"),
        common::input(case, "maximum_api_gravity"),
        common::input(case, "maximum_sulfur_mass_fraction"),
        common::input(case, "maximum_nitrogen_mass_fraction"),
        square_meters_per_second(common::input(case, "minimum_kinematic_viscosity")),
        square_meters_per_second(common::input(case, "maximum_kinematic_viscosity")),
    )
    .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = call(case);
        let context = &format!("{}::{}", spec.id, case.id);
        for (name, got) in [
            (
                "minimum_first_source_mass_fraction",
                result.minimum_first_source_mass_fraction,
            ),
            (
                "maximum_first_source_mass_fraction",
                result.maximum_first_source_mass_fraction,
            ),
            ("temperature", result.temperature.value),
        ] {
            common::assert_close(
                got,
                case.expected_value(name).expect(name),
                case.tolerance,
                &format!("{context}::{name}"),
            );
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn a_zero_slope_leaves_the_interval_unchanged() {
    // Two identical sources make every slope zero, so each constraint checks its constant
    // against the bounds and leaves [0,1] alone. The 1e-14 collapse is roundoff protection no
    // capture reaches; the source rule is the class's own.
    let result = refinery_binary_blend_envelope(
        &[0.85, 0.85],
        &[0.005, 0.005],
        &[0.0005, 0.0005],
        &[
            square_meters_per_second(3.0e-6),
            square_meters_per_second(3.0e-6),
        ],
        kelvins(313.15),
        30.0,
        40.0,
        0.02,
        0.0015,
        square_meters_per_second(2.5e-6),
        square_meters_per_second(1.2e-5),
    )
    .expect("the common value is inside every bound");
    assert_eq!(result.minimum_first_source_mass_fraction, 0.0);
    assert_eq!(result.maximum_first_source_mass_fraction, 1.0);
}
