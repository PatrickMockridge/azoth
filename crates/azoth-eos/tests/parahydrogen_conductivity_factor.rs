//! Spec-driven tests for `eos.parahydrogen_conductivity_factor`.

use azoth_core::units::kelvins;
use azoth_eos::parahydrogen_conductivity_factor;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.parahydrogen_conductivity_factor";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::ParahydrogenConductivityFactorResult {
    parahydrogen_conductivity_factor(
        kelvins(common::input(case, "T")),
        case.input("para_fraction"),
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
                    result.factor,
                    common::expected(case, "factor"),
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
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
fn the_absent_fraction_is_the_equilibrium_one() {
    let absent = parahydrogen_conductivity_factor(kelvins(77.0), None)
        .expect("77 K is inside the temperature range");
    let equilibrium = parahydrogen_conductivity_factor(kelvins(77.0), Some(0.5061981741040963))
        .expect("the equilibrium fraction is inside [0, 1]");
    assert!(
        (absent.factor - equilibrium.factor).abs() < 1e-15,
        "the one-argument answer is the two-argument one at the equilibrium fraction: \
         {} against {}",
        absent.factor,
        equilibrium.factor
    );
}
