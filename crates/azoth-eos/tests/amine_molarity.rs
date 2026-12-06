//! Spec-driven tests for `eos.amine_molarity`.

use azoth_core::AzothError;
use azoth_core::units::kilograms_per_mole;
use azoth_eos::amine_molarity;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.amine_molarity";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::AmineMolarityResult {
    amine_molarity(
        common::input(case, "amine_mass_fraction"),
        kilograms_per_mole(common::input(case, "amine_molar_mass")),
    )
    .unwrap_or_else(|e| panic!("test `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = common::spec(spec_gen::specs(), CALC_ID);
    common::assert_skips_are_explained(spec);

    let mut executed = 0;
    for case in spec.all_tests() {
        if !case.is_active() {
            continue;
        }
        match case.kind {
            "worked_example" | "reference" => {
                let result = call(case);
                let context = &format!("{}::{}", spec.id, case.id);
                common::assert_close(
                    result.molarity.value,
                    common::expected(case, "molarity"),
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "amine_mass_fraction" => Some(common::input(case, "amine_mass_fraction")),
                        "amine_molar_mass" => Some(common::input(case, "amine_molar_mass")),
                        _ => None,
                    },
                    context,
                );
            }
            "property" => match case.property {
                Some("unit_round_trip") => {}
                other => panic!("{}::{}: unhandled property {other:?}", spec.id, case.id),
            },
            other => panic!("{}::{}: unknown test kind {other:?}", spec.id, case.id),
        }
        executed += 1;
    }
    assert!(
        executed >= 2,
        "expected several active cases, ran {executed}"
    );
}

#[test]
fn a_non_positive_molar_mass_is_refused() {
    let error = amine_molarity(0.5, kilograms_per_mole(0.0))
        .expect_err("the class divides by the molar mass");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn a_non_finite_fraction_is_refused() {
    let error = amine_molarity(f64::NAN, kilograms_per_mole(0.11916))
        .expect_err("a NaN mass fraction is not a state");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}
