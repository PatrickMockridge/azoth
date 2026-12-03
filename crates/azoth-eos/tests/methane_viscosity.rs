//! Spec-driven tests for `eos.methane_viscosity`.

use azoth_core::units::{cubic_meters_per_mole, kelvins, kilograms_per_mole, pascals};
use azoth_eos::methane_viscosity;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.methane_viscosity";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::MethaneViscosityResult {
    methane_viscosity(
        case.string("component").expect("the case states component"),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        common::input(case, "density"),
        kelvins(common::input(case, "tc")),
        pascals(common::input(case, "pc")),
        kilograms_per_mole(common::input(case, "molar_mass")),
        cubic_meters_per_mole(common::input(case, "critical_volume")),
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
                    result.mu.value,
                    common::expected(case, "mu"),
                    case.tolerance,
                    &format!("{}::{} (mu)", spec.id, case.id),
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

#[test]
fn the_class_refuses_a_non_methane_component() {
    let refused = methane_viscosity(
        "ethane",
        kelvins(300.0),
        pascals(1.0e6),
        6.539023440399358,
        kelvins(190.56),
        pascals(4.599e6),
        kilograms_per_mole(0.016043),
        cubic_meters_per_mole(9.9e-5),
    );
    assert!(
        matches!(refused, Err(azoth_core::AzothError::InvalidInput { .. })),
        "an ethane component must refuse, got {refused:?}"
    );
}
