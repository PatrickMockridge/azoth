//! Spec-driven tests for `eos.hydride_equilibrium_fugacity`.

use azoth_core::units::{joules_per_mole, joules_per_mole_kelvin, kelvins};
use azoth_eos::hydride_equilibrium_fugacity;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.hydride_equilibrium_fugacity";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::HydrideEquilibriumFugacityResult {
    hydride_equilibrium_fugacity(
        kelvins(common::input(case, "T")),
        joules_per_mole(common::input(case, "desorption_enthalpy")),
        joules_per_mole_kelvin(common::input(case, "desorption_entropy")),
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
                    result.fugacity.value,
                    common::expected(case, "fugacity") * 1.0e5,
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "desorption_enthalpy" => Some(common::input(case, "desorption_enthalpy")),
                        "desorption_entropy" => Some(common::input(case, "desorption_entropy")),
                        "ln_fugacity" => Some((result.fugacity.value / 1.0e5).ln()),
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
