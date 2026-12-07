//! Spec-driven tests for the `eos.add_ion_to_scale_saturation` model.

use azoth_core::AzothError;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::{add_ion_to_scale_saturation, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.add_ion_to_scale_saturation";

fn halite() -> (Vec<&'static str>, [f64; 5]) {
    (
        vec!["water", "Na+", "Cl-", "CO3--", "HCO3-"],
        [
            0.802_568_218_298_555,
            0.096_308_186_195_826_6,
            0.096_308_186_195_826_6,
            0.003_210_272_873_194_22,
            0.001_605_136_436_597_11,
        ],
    )
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = add_ion_to_scale_saturation(
            case.list("components").expect("components"),
            case.vector("z").expect("z"),
            common::input_str(case, "salt"),
            common::input_str(case, "ion"),
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("dose", result.dose),
            ("initial_saturation_ratio", result.initial_saturation_ratio),
            (
                "achieved_saturation_ratio",
                result.achieved_saturation_ratio,
            ),
        ] {
            common::assert_close(
                actual,
                common::expected(case, field),
                case.tolerance,
                &format!("{context} ({field})"),
            );
        }
        if let Some(expected) = case.expected_vector("dosed_z") {
            assert_eq!(
                result.dosed_z.len(),
                expected.len(),
                "{context}: the composition length"
            );
            for (index, (actual, declared)) in result.dosed_z.iter().zip(expected).enumerate() {
                common::assert_close(
                    *actual,
                    *declared,
                    case.tolerance,
                    &format!("{context} (dosed_z[{index}])"),
                );
            }
        }
        if let Some(expected) = case.expected_record("salts") {
            assert_eq!(
                result.salts.len(),
                expected.len(),
                "{context}: the salt count"
            );
            for (index, (row, declared)) in result.salts.iter().zip(expected).enumerate() {
                assert_eq!(
                    row.ions,
                    common::record_name(declared, "ions").expect("every row names its ions"),
                    "{context}: the ion pair of row {index}"
                );
                common::assert_close(
                    row.saturation_ratio,
                    common::record_number(declared, "saturation_ratio")
                        .expect("every row states its ratio"),
                    case.tolerance,
                    &format!("{context} (salts[{index}].saturation_ratio)"),
                );
                common::assert_close(
                    row.solubility_product,
                    common::record_number(declared, "solubility_product")
                        .expect("every row states its Ksp"),
                    case.tolerance,
                    &format!("{context} (salts[{index}].solubility_product)"),
                );
            }
        }
        assert!(
            result.converged,
            "{context}: the achieved ratio is {}",
            result.achieved_saturation_ratio
        );
        assert!(
            (1..=36).contains(&result.iterations),
            "{context}: {} trials",
            result.iterations
        );
        assert!(
            (result.dosed_z.iter().sum::<f64>() - 1.0).abs() < 1.0e-9,
            "{context}: the dosed composition is a mole-fraction vector"
        );
        common::assert_consistent(&result, context);
    }
}

/// **The dose is signed and the table is the target first.** The halite brine is over its
/// product by a quarter, so the class removes the ion; the dilute brine is under it, so the
/// class adds. Both land on the same row, and it is the first.
#[test]
fn the_dose_has_its_direction_and_the_target_is_the_first_row() {
    let (names, z) = halite();
    let over =
        add_ion_to_scale_saturation(&names, &z, "NaCl", "Na+", kelvins(298.15), pascals(1.0e6))
            .expect("the halite case computes");
    assert!(over.dose < 0.0, "a supersaturated brine loses the ion");
    assert_eq!(over.salts[0].ions, "Na+ Cl-");
    common::assert_close(over.salts[0].saturation_ratio, 1.0, 1.0e-6, "at the answer");
    assert!(over.achieved_saturation_ratio <= 1.0 + 1.0e-6);

    let dilute = [
        0.904_159_132_007_233_3,
        0.045_207_956_600_361_66,
        0.045_207_956_600_361_66,
        0.003_616_636_528_028_933,
        0.001_808_318_264_014_466_5,
    ];
    let under = add_ion_to_scale_saturation(
        &names,
        &dilute,
        "NaCl",
        "Na+",
        kelvins(298.15),
        pascals(1.0e6),
    )
    .expect("the dilute case computes");
    assert!(under.dose > 0.0, "an undersaturated brine gains the ion");
    assert!(under.achieved_saturation_ratio > 1.0 - 1.0e-6);
}

/// **The salt, the ion and the target's species are all checked.** The class silently
/// builds the table for an unknown salt and does nothing for an absent ion; the port refuses
/// both, as `eos.salt_precipitation` refuses a mineral the brine cannot form.
#[test]
fn the_refusals() {
    let (names, z) = halite();
    let t = kelvins(298.15);
    let p = pascals(1.0e6);

    let error =
        add_ion_to_scale_saturation(&names, &z, "unobtainium", "Na+", t, p).expect_err("not a row");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );

    let error = add_ion_to_scale_saturation(&names, &z, "BaSO4", "Na+", t, p)
        .expect_err("no barium, no barite");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );

    let error = add_ion_to_scale_saturation(&names, &z, "NaCl", "Br-", t, p)
        .expect_err("the ion is not a component");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );

    let error = add_ion_to_scale_saturation(&names, &z, "NaCl", "Na+", kelvins(0.0), p)
        .expect_err("zero kelvin");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
    let error = add_ion_to_scale_saturation(&names, &z, "NaCl", "Na+", t, pascals(0.0))
        .expect_err("zero pressure");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

/// **A MEG-bearing brine is refused by the phase model.** The class swaps most of the MEG
/// for water; the Pitzer dataset has no neutral parameters for the topology, so the state
/// the swap exists to reach cannot be computed here.
#[test]
fn a_meg_brine_is_refused() {
    let names = ["water", "Na+", "Cl-", "MEG"];
    let z = [0.9, 0.05, 0.05, 0.001];
    let error =
        add_ion_to_scale_saturation(&names, &z, "NaCl", "Na+", kelvins(298.15), pascals(1.0e6))
            .expect_err("the Pitzer phase refuses the neutral's parameters");
    assert!(
        matches!(
            error,
            AzothError::InvalidInput { .. } | AzothError::PropertyUnavailable { .. }
        ),
        "{error:?}"
    );
}

/// A composition whose length does not match its names is refused before anything else.
#[test]
fn a_short_composition_is_refused() {
    let (names, _) = halite();
    let error = add_ion_to_scale_saturation(
        &names,
        &[0.5, 0.5],
        "NaCl",
        "Na+",
        kelvins(298.15),
        pascals(1.0e6),
    )
    .expect_err("two fractions for five components");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}
