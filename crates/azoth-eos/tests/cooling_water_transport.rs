//! Spec-driven tests for `eos.cooling_water_transport`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::cooling_water_transport;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.cooling_water_transport";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::CoolingWaterTransportResult {
    cooling_water_transport(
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
                for field in [
                    "viscosity",
                    "thermal_conductivity",
                    "reference_water_density",
                ] {
                    let actual = match field {
                        "viscosity" => result.viscosity.value,
                        "thermal_conductivity" => result.thermal_conductivity.value,
                        "reference_water_density" => result.reference_water_density.value,
                        _ => unreachable!(),
                    };
                    common::assert_close(
                        actual,
                        common::expected(case, field),
                        case.tolerance,
                        &format!("{}::{} ({field})", spec.id, case.id),
                    );
                }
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
