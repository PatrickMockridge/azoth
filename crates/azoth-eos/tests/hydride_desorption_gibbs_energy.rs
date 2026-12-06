//! Spec-driven tests for `eos.hydride_desorption_gibbs_energy`.

use azoth_core::units::{bars, joules_per_mole, joules_per_mole_kelvin, kelvins};
use azoth_eos::hydride_desorption_gibbs_energy;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.hydride_desorption_gibbs_energy";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::HydrideDesorptionGibbsEnergyResult {
    hydride_desorption_gibbs_energy(
        kelvins(common::input(case, "T")),
        bars(common::input(case, "hydrogen_fugacity")),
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
                    result.gibbs_energy.value,
                    common::expected(case, "gibbs_energy"),
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "hydrogen_fugacity" => Some(common::input(case, "hydrogen_fugacity")),
                        "desorption_enthalpy" => Some(common::input(case, "desorption_enthalpy")),
                        "desorption_entropy" => Some(common::input(case, "desorption_entropy")),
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
