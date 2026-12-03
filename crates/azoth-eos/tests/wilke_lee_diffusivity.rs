//! Spec-driven tests for `eos.wilke_lee_diffusivity`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::spec_gen;
use azoth_eos::wilke_lee_diffusivity;
use azoth_test_support as common;

const CALC_ID: &str = "eos.wilke_lee_diffusivity";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::WilkeLeeDiffusivityResult {
    wilke_lee_diffusivity(
        common::input(case, "lj_energy"),
        common::input(case, "lj_diameter"),
        common::input(case, "pair_molar_mass"),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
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
                common::assert_close(
                    result.d.value,
                    common::expected(case, "d"),
                    case.tolerance,
                    &format!("{}::{} (d)", spec.id, case.id),
                );
                common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
            }
            "property" => match case.property {
                Some("unit_round_trip") => {}
                other => panic!("{}::{}: unhandled property {other:?}", spec.id, case.id),
            },
            other => panic!("{}::{}: unknown test kind {other:?}", spec.id, case.id),
        }
        executed += 1;
    }
    assert!(executed >= 1, "expected an active case, ran {executed}");
}
