//! Spec-driven tests for the `eos.amine_physical_properties` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{cubic_meters_per_mole, kelvins, pascals};
use azoth_eos::AminePhysicalPropertiesResult;
use azoth_eos::amine_physical_properties;
use azoth_eos::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.amine_physical_properties";

fn names(case: &TestCase) -> Vec<String> {
    common::list_input(case, "components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

fn compute(case: &TestCase) -> AminePhysicalPropertiesResult {
    let volume_correction: Vec<_> = case
        .vector("volume_correction")
        .expect("volume_correction")
        .iter()
        .map(|value| cubic_meters_per_mole(*value))
        .collect();
    amine_physical_properties(
        &names(case),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        case.vector("z").expect("z"),
        cubic_meters_per_mole(common::input(case, "molar_volume")),
        &volume_correction,
        case.flag("use_volume_correction")
            .expect("use_volume_correction"),
    )
    .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = compute(case);
        let context = format!("{}::{}", spec.id, case.id);
        let tolerance = case.tolerance;
        for name in [
            "mu",
            "k",
            "density",
            "kinematic_viscosity",
            "d_co2",
            "d_mdea",
        ] {
            let actual = match name {
                "mu" => result.mu.value,
                "k" => result.k.value,
                "density" => result.density.value,
                "kinematic_viscosity" => result.kinematic_viscosity.value,
                "d_co2" => result.d_co2.value,
                "d_mdea" => result.d_mdea.value,
                other => panic!("unknown output `{other}`"),
            };
            common::assert_close(
                actual,
                common::expected(case, name),
                tolerance,
                &format!("{context} ({name})"),
            );
        }
        let expected_effective = case.expected_vector("d_effective").expect("d_effective");
        assert_eq!(
            result.d_effective.len(),
            expected_effective.len(),
            "{context} (d_effective length)"
        );
        for (index, (&actual, &expected)) in result
            .d_effective
            .iter()
            .zip(expected_effective)
            .enumerate()
        {
            common::assert_close(
                actual,
                expected,
                tolerance,
                &format!("{context} (d_effective[{index}])"),
            );
        }
        common::assert_consistent(&result, &context);
    }
}

#[test]
fn the_matrix_is_the_class_row_rule() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    for case_id in ["mdea_loaded_313k_10bar", "amdea_pz_313k_10bar"] {
        let case = spec
            .cases
            .iter()
            .find(|candidate| candidate.id == case_id)
            .expect("case present");
        let result = compute(case);
        let components = names(case);
        let count = components.len();
        let mdea_index = components
            .iter()
            .position(|name| name.eq_ignore_ascii_case("MDEA"))
            .expect("MDEA present");
        assert_eq!(result.d_binary.len(), count);
        for (row_index, row) in result.d_binary.iter().enumerate() {
            assert_eq!(row.len(), count);
            let expected = if row_index == mdea_index {
                result.d_mdea.value
            } else {
                result.d_co2.value
            };
            for (column_index, &value) in row.iter().enumerate() {
                common::assert_close(
                    value,
                    expected,
                    1.0e-12,
                    &format!("{case_id} d_binary[{row_index}][{column_index}]"),
                );
            }
        }
        // The row rule is the effective vector too.
        for (index, &value) in result.d_effective.iter().enumerate() {
            let expected = if index == mdea_index {
                result.d_mdea.value
            } else {
                result.d_co2.value
            };
            common::assert_close(value, expected, 1.0e-12, &format!("{case_id} eff[{index}]"));
        }
    }
}

#[test]
fn a_missing_mdea_or_mdea_ion_leaves_the_diffusivity_zero() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    for case_id in [
        "mdea_unloaded_313k_10bar",
        "mea_loaded_313k_10bar",
        "dea_loaded_313k_10bar",
    ] {
        let case = spec
            .cases
            .iter()
            .find(|candidate| candidate.id == case_id)
            .expect("case present");
        let result = compute(case);
        assert_eq!(result.d_co2.value, 0.0, "{case_id}");
        assert_eq!(result.d_mdea.value, 0.0, "{case_id}");
        for row in &result.d_binary {
            assert!(row.iter().all(|value| *value == 0.0), "{case_id}");
        }
        assert!(
            result.d_effective.iter().all(|value| *value == 0.0),
            "{case_id}"
        );
    }
}

#[test]
fn the_density_is_the_corrected_molar_volume() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    let case = spec
        .cases
        .iter()
        .find(|candidate| candidate.id == "mdea_light_loading_313k_10bar")
        .expect("case present");
    let result = compute(case);
    let masses = [0.119_163_2_f64, 0.120_172_0, 0.044_01, 0.018_015];
    let z = case.vector("z").expect("z");
    let molar_volume = common::input(case, "molar_volume");
    let correction: f64 = z
        .iter()
        .zip(case.vector("volume_correction").expect("correction"))
        .map(|(x, c)| x * c)
        .sum();
    let mixture_mass: f64 = z.iter().zip(masses).map(|(x, m)| x * m).sum();
    let density = mixture_mass / (molar_volume - correction);
    common::assert_close(result.density.value, density, 1.0e-12, "density");
    let phase_density = mixture_mass / molar_volume;
    common::assert_close(
        result.kinematic_viscosity.value,
        result.mu.value / phase_density,
        1.0e-12,
        "kinematic viscosity",
    );

    // With the flag off the density calculator is M / V, the phase's own density.
    let without = amine_physical_properties(
        &names(case),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        z,
        cubic_meters_per_mole(molar_volume),
        &case
            .vector("volume_correction")
            .expect("correction")
            .iter()
            .map(|value| cubic_meters_per_mole(*value))
            .collect::<Vec<_>>(),
        false,
    )
    .expect("state computes");
    common::assert_close(
        without.density.value,
        phase_density,
        1.0e-12,
        "uncorrected density",
    );
}

#[test]
fn refuses_unknown_names_bad_compositions_and_a_slate_without_co2() {
    let state = |components: &[&str], z: &[f64]| {
        amine_physical_properties(
            &components
                .iter()
                .map(|name| (*name).to_string())
                .collect::<Vec<_>>(),
            kelvins(313.15),
            pascals(1.0e6),
            z,
            cubic_meters_per_mole(4.0e-5),
            &[cubic_meters_per_mole(0.0); 3],
            true,
        )
    };
    // A slate without CO2 throws in the class's matrix build; this refuses it.
    assert!(state(&["MDEA", "MDEA+", "water"], &[0.15, 0.05, 0.8]).is_err());
    // A cell outside the databank.
    assert!(state(&["not-a-substance", "CO2", "water"], &[0.1, 0.1, 0.8]).is_err());
    // Not a composition.
    assert!(state(&["MDEA", "CO2", "water"], &[0.15, 0.05, 0.7]).is_err());
    assert!(state(&["MDEA", "CO2", "water"], &[-0.15, 0.35, 0.8]).is_err());
}

#[test]
fn refuses_out_of_range_inputs_and_a_non_positive_density_denominator() {
    let good = || (["MDEA", "CO2", "water"].map(str::to_string)).to_vec();
    let corrections = [cubic_meters_per_mole(0.0); 3];
    let z = [0.15, 0.05, 0.8];
    assert!(
        amine_physical_properties(
            &good(),
            kelvins(0.0),
            pascals(1.0e6),
            &z,
            cubic_meters_per_mole(4.0e-5),
            &corrections,
            true,
        )
        .is_err()
    );
    assert!(
        amine_physical_properties(
            &good(),
            kelvins(313.15),
            pascals(-1.0),
            &z,
            cubic_meters_per_mole(4.0e-5),
            &corrections,
            true,
        )
        .is_err()
    );
    assert!(
        amine_physical_properties(
            &good(),
            kelvins(313.15),
            pascals(1.0e6),
            &z,
            cubic_meters_per_mole(0.0),
            &corrections,
            true,
        )
        .is_err()
    );
    let huge = [cubic_meters_per_mole(1.0); 3];
    assert!(
        amine_physical_properties(
            &good(),
            kelvins(313.15),
            pascals(1.0e6),
            &z,
            cubic_meters_per_mole(4.0e-5),
            &huge,
            true,
        )
        .is_err()
    );
}
