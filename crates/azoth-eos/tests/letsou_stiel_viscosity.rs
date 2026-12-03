//! Spec-driven tests for `eos.letsou_stiel_viscosity`.

use azoth_core::units::{kelvins, kilograms_per_mole, pascals};
use azoth_eos::letsou_stiel_viscosity;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.letsou_stiel_viscosity";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::LetsouStielViscosityResult {
    letsou_stiel_viscosity(
        kilograms_per_mole(common::input(case, "molar_mass")),
        kelvins(common::input(case, "tc")),
        pascals(common::input(case, "pc")),
        common::input(case, "omega"),
        kelvins(common::input(case, "T")),
        case.string("phase_type")
            .expect("the case states phase_type"),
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
fn the_class_refuses_a_gas_phase_and_an_out_of_band_temperature() {
    let gas = letsou_stiel_viscosity(
        kilograms_per_mole(0.078114),
        kelvins(562.16),
        pascals(4.898e6),
        0.2108,
        kelvins(500.0),
        "gas",
    );
    assert!(
        matches!(gas, Err(azoth_core::AzothError::InvalidInput { .. })),
        "a gas phase must refuse, got {gas:?}"
    );
    let cold = letsou_stiel_viscosity(
        kilograms_per_mole(0.078114),
        kelvins(562.16),
        pascals(4.898e6),
        0.2108,
        kelvins(300.0),
        "oil",
    );
    assert!(
        matches!(cold, Err(azoth_core::AzothError::InvalidInput { .. })),
        "T/Tc = 0.534 must refuse, got {cold:?}"
    );
}
