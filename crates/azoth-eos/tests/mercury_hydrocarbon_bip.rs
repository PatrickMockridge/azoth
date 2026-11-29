//! Spec-driven tests for `eos.mercury_hydrocarbon_bip`.

use azoth_core::units::{kelvins, kilograms_per_mole};
use azoth_eos::mercury_hydrocarbon_bip::{CubicSet, HydrocarbonType, mercury_hydrocarbon_bip};
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.mercury_hydrocarbon_bip";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::MercuryHydrocarbonBipResult {
    let hydrocarbon_type: HydrocarbonType = common::input_str(case, "hydrocarbon_type")
        .parse()
        .expect("the case names a hydrocarbon type");
    let cubic: CubicSet = common::input_str(case, "cubic")
        .parse()
        .expect("the case names a cubic set");
    mercury_hydrocarbon_bip(
        kelvins(common::input(case, "normal_boiling_point")),
        kilograms_per_mole(common::input(case, "molar_mass")),
        hydrocarbon_type,
        cubic,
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
                    result.kij,
                    common::expected(case, "kij"),
                    case.tolerance,
                    &format!("{}::{} (kij)", spec.id, case.id),
                );
                // `eligible` has no slot in `TestCase` (see `SELF_ASSERTED_EXPECTATIONS`
                // in `tools/gen_registry.py`); the source's gate is `MW > 30.07 g/mol` and
                // `Tb > 0`, so the field is checked against those inputs here.
                let mw_g_per_mol = common::input(case, "molar_mass") * 1000.0;
                let tb = common::input(case, "normal_boiling_point");
                assert_eq!(
                    result.eligible,
                    mw_g_per_mol > 30.07 && tb > 0.0,
                    "{}::{} (eligible)",
                    spec.id,
                    case.id
                );
                common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "normal_boiling_point" => Some(common::input(case, "normal_boiling_point")),
                        "molar_mass" => Some(common::input(case, "molar_mass")),
                        "kij" => Some(result.kij),
                        _ => None,
                    },
                    &format!("{}::{}", spec.id, case.id),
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
        executed >= 7,
        "expected several active cases, ran {executed}"
    );
}
