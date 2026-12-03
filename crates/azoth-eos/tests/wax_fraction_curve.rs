//! Spec-driven tests for the `eos.wax_fraction_curve` model.
//!
//! Every expected value is a row of `validation/neqsim/captures/wax_row_probe.tsv`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::mixture::Mixture;
use azoth_eos::{Cubic, databank, model_gen, wax_fraction_curve};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.wax_fraction_curve";

fn mixture_from_case(case: &azoth_core::spec::TestCase) -> Mixture {
    let names = case.list("components").expect("components");
    databank::mixture_of(names, Cubic::Srk, None)
        .expect("the case's components resolve")
        .0
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let mixture = mixture_from_case(case);
        let result = wax_fraction_curve(
            &mixture,
            pascals(common::input(case, "P")),
            kelvins(common::input(case, "temperature_start")),
            kelvins(common::input(case, "temperature_end")),
            kelvins(common::input(case, "temperature_step")),
            case.flag("monotonicity").unwrap_or(true),
            case.vector("z").expect("z"),
            case.string("wax_model").unwrap_or("pedersen"),
        )
        .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id));
        let context = format!("{}::{}", spec.id, case.id);
        let expected = common::expected_record(case, "points");
        assert_eq!(
            result.points.len(),
            expected.len(),
            "{context}: the point count"
        );
        for (index, (point, record)) in result.points.iter().zip(expected).enumerate() {
            let at = format!("{context}::points[{index}]");
            common::assert_close(
                point.temperature.value,
                common::record_number(record, "temperature")
                    .expect("every point is at a temperature"),
                case.tolerance,
                &format!("{at}::temperature"),
            );
            for (label, got) in [
                ("raw_wax_fraction", point.raw_wax_fraction),
                ("wax_fraction", point.wax_fraction),
            ] {
                match (got, common::record_number(record, label)) {
                    (Some(got), Some(want)) => {
                        common::assert_close(got, want, case.tolerance, &format!("{at}::{label}"))
                    }
                    (None, None) => {}
                    (got, want) => panic!("{at}::{label}: {got:?} against {want:?}"),
                }
            }
            assert!(point.failure.is_none(), "{at}: no point fails in this case");
        }
        let expected_wat = common::expected(case, "wax_appearance_temperature");
        let got_wat = result
            .wax_appearance_temperature
            .expect("the grid brackets the onset")
            .value;
        common::assert_close(
            got_wat,
            expected_wat,
            case.tolerance,
            &format!("{context}::wax_appearance_temperature"),
        );
        assert_eq!(
            f64::from(result.successful_points),
            common::expected(case, "successful_points"),
            "{context}: the successful count"
        );
        assert_eq!(
            f64::from(result.failed_points),
            common::expected(case, "failed_points"),
            "{context}: the failed count"
        );
        assert_eq!(
            f64::from(result.monotonicity_corrections),
            common::expected(case, "monotonicity_corrections"),
            "{context}: the correction count"
        );
        common::assert_consistent(&result, &context);
    }
}
