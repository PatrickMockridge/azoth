//! Spec-driven tests for `eos.corresponding_states_diffusivity`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::corresponding_states_diffusivity;
use azoth_eos::lbc_viscosity::ViscosityPhase;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.corresponding_states_diffusivity";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::CorrespondingStatesDiffusivityResult {
    let phase: ViscosityPhase = case
        .string("phase_type")
        .expect("phase_type")
        .parse()
        .expect("the case's phase kind");
    corresponding_states_diffusivity(
        common::input(case, "eta"),
        common::input(case, "normal_liquid_density_i"),
        common::input(case, "molar_mass_i"),
        common::input(case, "normal_liquid_density_j"),
        common::input(case, "molar_mass_j"),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        phase,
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
