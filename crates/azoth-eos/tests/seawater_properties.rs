//! Spec-driven tests for `eos.seawater_properties`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::seawater_properties;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.seawater_properties";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SeawaterPropertiesResult {
    seawater_properties(
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        common::input(case, "salinity"),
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
                for field in ["saline_gibbs", "gibbs", "enthalpy", "heat_capacity"] {
                    let actual = match field {
                        "saline_gibbs" => result.saline_gibbs.value,
                        "gibbs" => result.gibbs.value,
                        "enthalpy" => result.enthalpy.value,
                        "heat_capacity" => result.heat_capacity.value,
                        _ => unreachable!(),
                    };
                    common::assert_close(
                        actual,
                        common::expected(case, field),
                        case.tolerance,
                        &format!("{}::{} ({field})", spec.id, case.id),
                    );
                }
                // The flag has no slot in `TestCase` (see `SELF_ASSERTED_EXPECTATIONS`
                // in `tools/gen_registry.py`); the class's predicate is restated here.
                let t = common::input(case, "T");
                let s = common::input(case, "salinity") * 1000.0;
                let expected_flag = (273.15..=353.0).contains(&t)
                    && s >= 0.0
                    && (s == 0.0 || (t <= 313.0 && s <= 42.0));
                assert_eq!(
                    result.within_pressure_reference_range, expected_flag,
                    "{}::{} (within_pressure_reference_range)",
                    spec.id, case.id
                );
                common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "P" => Some(common::input(case, "P")),
                        "salinity" => Some(common::input(case, "salinity")),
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
        executed >= 4,
        "expected several active cases, ran {executed}"
    );
}
