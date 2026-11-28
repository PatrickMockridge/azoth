//! Spec-driven tests for `eos.soreide_whitson_2026_aqueous_kij`, plus the full upstream
//! matrix and the finite-difference derivative check the upstream test carries.

use azoth_core::units::kelvins;
use azoth_eos::soreide_whitson_2026_aqueous_kij::{Gas, soreide_whitson_2026_aqueous_kij};
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.soreide_whitson_2026_aqueous_kij";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SoreideWhitson2026AqueousKijResult {
    let gas: Gas = common::input_str(case, "gas")
        .parse()
        .expect("the case names a gas");
    soreide_whitson_2026_aqueous_kij(
        gas,
        kelvins(common::input(case, "T")),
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
                common::assert_close(
                    result.kij,
                    common::expected(case, "kij"),
                    case.tolerance,
                    &format!("{}::{} (kij)", spec.id, case.id),
                );
                common::assert_close(
                    result.dkij_dt,
                    common::expected(case, "dkij_dt"),
                    case.tolerance,
                    &format!("{}::{} (dkij_dt)", spec.id, case.id),
                );
                common::assert_close(
                    result.d2kij_dt2,
                    common::expected(case, "d2kij_dt2"),
                    case.tolerance,
                    &format!("{}::{} (d2kij_dt2)", spec.id, case.id),
                );
                common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "salinity" => Some(common::input(case, "salinity")),
                        "kij" => Some(result.kij),
                        "dkij_dt" => Some(result.dkij_dt),
                        "d2kij_dt2" => Some(result.d2kij_dt2),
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
        executed >= 9,
        "expected several active cases, ran {executed}"
    );
}

/// The upstream test's own 4x8 matrix, at the pin.
///
/// `SoreideWhitson2026ParameterSetTest.reproducesAuthorsCoupledRefitReferenceValues`
/// asserts these at `2e-15`; the capture prints the same numbers within `5e-16`. The
/// spec's cases pin eight of the rows' first condition; this pins all thirty-two, which
/// is what the upstream test calls the authors' coupled refit reference values.
#[test]
fn the_upstream_four_by_eight_matrix() {
    const CONDITIONS: [(f64, f64); 4] =
        [(353.15, 0.0), (423.15, 0.0), (353.15, 2.0), (473.15, 4.0)];
    const GASES: [Gas; 8] = [
        Gas::Co2,
        Gas::H2s,
        Gas::Methane,
        Gas::Nitrogen,
        Gas::Hydrogen,
        Gas::Ethane,
        Gas::Propane,
        Gas::NButane,
    ];
    const EXPECTED: [[f64; 8]; 4] = [
        [
            -0.051_521_596_308_249_15,
            0.017_471_369_354_653_155,
            -0.145_358_273_837_796_54,
            -0.457_370_912_038_235,
            -0.671_400_949_825_315_2,
            -0.061_696_555_426_724_864,
            -0.104_124_544_128_740_1,
            -0.142_559_716_794_213_42,
        ],
        [
            0.011_030_118_305_995_984,
            0.058_887_196_074_568_24,
            0.008_299_541_224_991_313,
            -0.226_701_836_763_726_35,
            -0.344_985_924_395_914_47,
            0.051_006_997_387_999_915,
            -0.005_485_157_983_523_06,
            -0.045_964_774_759_741_645,
        ],
        [
            -0.024_795_025_825_220_092,
            0.028_191_730_413_884_494,
            -0.093_667_251_651_279_32,
            -0.370_465_503_346_602_33,
            -0.580_921_526_609_524_7,
            -0.024_077_896_649_860_79,
            -0.073_853_858_712_913_2,
            -0.116_923_226_850_698_57,
        ],
        [
            0.135_271_300_280_860_48,
            0.145_295_229_519_184_58,
            0.308_181_102_948_733_35,
            0.309_901_367_657_975_6,
            0.215_912_388_918_973_9,
            0.258_352_475_638_696_34,
            0.165_752_165_063_549_7,
            0.109_034_873_888_605_06,
        ],
    ];

    for (condition, row) in CONDITIONS.iter().zip(EXPECTED.iter()) {
        for (gas, expected) in GASES.iter().zip(row.iter()) {
            let result = soreide_whitson_2026_aqueous_kij(*gas, kelvins(condition.0), condition.1)
                .expect("the condition is in the correlation's surface");
            assert!(
                (result.kij - expected).abs() < 2.0e-15,
                "{gas:?} at {} K, {} mol/kg: {} vs {expected}",
                condition.0,
                condition.1,
                result.kij
            );
        }
    }
}

/// The analytic derivatives against centered finite differences, the upstream test's
/// check and its steps.
#[test]
fn the_analytic_derivatives_match_finite_differences() {
    const GASES: [Gas; 8] = [
        Gas::Co2,
        Gas::H2s,
        Gas::Methane,
        Gas::Nitrogen,
        Gas::Hydrogen,
        Gas::Ethane,
        Gas::Propane,
        Gas::NButane,
    ];
    let temperature = 335.0;
    let salinity = 1.75;
    let first_step = 1.0e-3;
    let second_step = 2.0e-2;

    for gas in GASES {
        let middle = soreide_whitson_2026_aqueous_kij(gas, kelvins(temperature), salinity)
            .expect("in surface");
        let below_first =
            soreide_whitson_2026_aqueous_kij(gas, kelvins(temperature - first_step), salinity)
                .expect("in surface");
        let above_first =
            soreide_whitson_2026_aqueous_kij(gas, kelvins(temperature + first_step), salinity)
                .expect("in surface");
        let finite_first = (above_first.kij - below_first.kij) / (2.0 * first_step);
        assert!(
            (middle.dkij_dt - finite_first).abs() < 2.0e-10,
            "{gas:?}: analytic {} vs differenced {finite_first}",
            middle.dkij_dt
        );

        let below_second =
            soreide_whitson_2026_aqueous_kij(gas, kelvins(temperature - second_step), salinity)
                .expect("in surface");
        let above_second =
            soreide_whitson_2026_aqueous_kij(gas, kelvins(temperature + second_step), salinity)
                .expect("in surface");
        let finite_second =
            (above_second.kij - 2.0 * middle.kij + below_second.kij) / (second_step * second_step);
        assert!(
            (middle.d2kij_dt2 - finite_second).abs() < 2.0e-8,
            "{gas:?}: analytic {} vs differenced {finite_second}",
            middle.d2kij_dt2
        );
    }
}
