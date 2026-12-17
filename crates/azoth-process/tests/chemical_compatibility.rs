//! The production-chemical compatibility assessor against
//! `validation/neqsim/captures/chemical_compatibility_probe.tsv`.

use azoth_core::units::{kelvins, kilograms_per_cubic_meter};
use azoth_process::chemistry::{embedded_csv, rules};
use azoth_process::models::chemical_compatibility_assessor::{
    CompatibilityChemical, CompatibilitySeverity, CompatibilityVerdict, MatrixLabel,
    chemical_compatibility_assessor,
};

fn chem(
    name: &str,
    chemical_type: &str,
    ingredient: &str,
    min_c: f64,
    max_c: f64,
) -> CompatibilityChemical {
    CompatibilityChemical {
        name: name.to_string(),
        chemical_type: chemical_type.to_string(),
        active_ingredient: ingredient.to_string(),
        min_temperature: kelvins(min_c + 273.15),
        max_temperature: kelvins(max_c + 273.15),
    }
}

#[test]
fn the_table_is_embedded_and_in_file_order() {
    let rows = rules();
    assert_eq!(rows.len(), 50);
    assert_eq!(rows[0].chemical1_type, "CORROSION_INHIBITOR");
    assert_eq!(rows[0].chemical1_ingredient, "imidazoline");
    assert_eq!(rows[0].condition, "co_injection");
    assert_eq!(rows[0].severity, "HIGH");
    assert_eq!(rows[49].chemical1_type, "OXYGEN_SCAVENGER");
    assert_eq!(rows[49].condition, "operating");
    assert_eq!(rows[49].severity, "MEDIUM");
    assert_eq!(
        embedded_csv(),
        include_str!("../../../data/chemistry/chemical_compatibility_rules.csv")
    );
}

#[test]
fn an_empty_assessment_is_compatible_with_two_standards() {
    let result = chemical_compatibility_assessor(
        &[],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("empty chemicals");
    assert_eq!(result.verdict, CompatibilityVerdict::Compatible);
    assert_eq!(result.highest_severity, CompatibilitySeverity::Info);
    assert!(result.issues.is_empty());
    assert!(result.interaction_matrix.is_empty());
    assert!(result.thermal_stability.is_empty());
    assert_eq!(result.standards_applied.len(), 2);
    assert_eq!(result.standards_applied[0].code, "NACE MR0175 / ISO 15156");
    assert_eq!(result.standards_applied[1].code, "NORSOK M-001");
}

#[test]
fn thermal_stability_is_inclusive_and_formats_the_message() {
    let stable = chemical_compatibility_assessor(
        &[chem("SI", "scale_inhibitor", "phosphonate", 60.0, 100.0)],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("inclusive minimum");
    assert!(stable.thermal_stability[0].stable);
    assert!(stable.issues.is_empty());

    let unstable = chemical_compatibility_assessor(
        &[chem(
            "CI",
            "corrosion_inhibitor",
            "imidazoline",
            -20.5,
            59.5,
        )],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("unstable");
    assert_eq!(unstable.verdict, CompatibilityVerdict::Incompatible);
    assert_eq!(unstable.highest_severity, CompatibilitySeverity::High);
    assert!(!unstable.thermal_stability[0].stable);
    assert_eq!(unstable.issues.len(), 1);
    let issue = &unstable.issues[0];
    assert_eq!(issue.category, "Thermal stability exceeded");
    assert_eq!(issue.severity, CompatibilitySeverity::High);
    assert_eq!(issue.chemical1, "CI");
    assert_eq!(issue.chemical2, "");
    assert_eq!(
        issue.mechanism,
        "Chemical CI has stability range [-20.5, 59.5] C; operating temperature is 60.0 C"
    );
    assert_eq!(
        issue.mitigation,
        "Switch to a chemistry rated for the operating temperature"
    );
}

#[test]
fn pairwise_matching_is_symmetric_and_order_preserving() {
    let ci = chem("CI", "corrosion_inhibitor", "imidazoline", 0.0, 150.0);
    let si = chem("SI", "scale_inhibitor", "phosphonate", 0.0, 175.0);
    let forward = chemical_compatibility_assessor(
        &[ci.clone(), si.clone()],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("forward");
    assert_eq!(forward.verdict, CompatibilityVerdict::Incompatible);
    assert_eq!(forward.issues.len(), 1);
    assert_eq!(forward.issues[0].chemical1, "CI");
    assert_eq!(forward.issues[0].chemical2, "SI");
    assert_eq!(
        forward.issues[0].category,
        "Chemical-chemical interaction (co_injection)"
    );
    assert_eq!(forward.interaction_matrix.len(), 4);
    assert_eq!(forward.interaction_matrix[1].label, MatrixLabel::High);
    assert_eq!(forward.interaction_matrix[2].label, MatrixLabel::High);

    let reverse = chemical_compatibility_assessor(
        &[si, ci],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("reverse");
    assert_eq!(reverse.issues[0].chemical1, "SI");
    assert_eq!(reverse.issues[0].chemical2, "CI");
    assert_eq!(reverse.interaction_matrix[1].label, MatrixLabel::High);
}

#[test]
fn issue_order_matrix_initialisation_and_environment_come_from_the_capture() {
    let result = chemical_compatibility_assessor(
        &[
            chem("A", "corrosion_inhibitor", "imidazoline", 0.0, 50.0),
            chem("B", "scale_inhibitor", "phosphonate", 0.0, 200.0),
            chem("C", "demulsifier", "nonionic", 0.0, 40.0),
        ],
        kelvins(333.15),
        kilograms_per_cubic_meter(2.5),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("order case");
    assert_eq!(result.verdict, CompatibilityVerdict::Incompatible);
    assert_eq!(result.issues.len(), 6);
    assert_eq!(result.issues[0].category, "Thermal stability exceeded");
    assert_eq!(result.issues[0].chemical1, "A");
    assert_eq!(result.issues[1].category, "Thermal stability exceeded");
    assert_eq!(result.issues[1].chemical1, "C");
    assert_eq!(result.issues[2].chemical1, "A");
    assert_eq!(result.issues[2].chemical2, "B");
    assert_eq!(result.issues[2].severity, CompatibilitySeverity::High);
    assert_eq!(result.issues[3].chemical1, "A");
    assert_eq!(result.issues[3].chemical2, "C");
    assert_eq!(result.issues[3].severity, CompatibilitySeverity::Medium);
    assert_eq!(result.issues[4].chemical1, "B");
    assert_eq!(result.issues[4].chemical2, "C");
    assert_eq!(result.issues[4].severity, CompatibilitySeverity::Low);
    assert_eq!(
        result.issues[5].category,
        "Chemical-environment interaction (produced_water)"
    );
    assert_eq!(result.issues[5].chemical1, "B");
    assert_eq!(result.issues[5].chemical2, "");

    assert_eq!(result.interaction_matrix.len(), 9);
    let label = |chemical: &str, other: &str| {
        result
            .interaction_matrix
            .iter()
            .find(|row| row.chemical == chemical && row.other == other)
            .map(|row| row.label)
    };
    assert_eq!(label("A", "A"), Some(MatrixLabel::Diagonal));
    assert_eq!(label("A", "B"), Some(MatrixLabel::High));
    assert_eq!(label("A", "C"), Some(MatrixLabel::Medium));
    assert_eq!(label("B", "A"), Some(MatrixLabel::High));
    assert_eq!(label("B", "C"), Some(MatrixLabel::Low));
    assert_eq!(label("C", "A"), Some(MatrixLabel::Medium));
    assert_eq!(label("C", "B"), Some(MatrixLabel::Low));
    assert_eq!(result.thermal_stability.len(), 3);
    assert!(!result.thermal_stability[0].stable);
    assert!(result.thermal_stability[1].stable);
    assert!(!result.thermal_stability[2].stable);
}

#[test]
fn verdicts_cover_medium_low_info_and_duplicate_names() {
    let medium = chemical_compatibility_assessor(
        &[
            chem("CI", "corrosion_inhibitor", "imidazoline", 0.0, 150.0),
            chem("DEM", "demulsifier", "nonionic", -20.0, 150.0),
        ],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("medium");
    assert_eq!(medium.verdict, CompatibilityVerdict::Caution);
    assert_eq!(medium.highest_severity, CompatibilitySeverity::Medium);

    let low = chemical_compatibility_assessor(
        &[
            chem("H2S", "h2s_scavenger", "MEA-triazine", 0.0, 200.0),
            chem("SI", "scale_inhibitor", "phosphonate", 0.0, 175.0),
        ],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("low");
    assert_eq!(low.verdict, CompatibilityVerdict::Caution);
    assert_eq!(low.highest_severity, CompatibilitySeverity::Low);

    let info = chemical_compatibility_assessor(
        &[chem("HCL", "acid", "HCl", 0.0, 200.0)],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.201),
        "carbon_steel",
    )
    .expect("info");
    assert_eq!(info.verdict, CompatibilityVerdict::Compatible);
    assert_eq!(info.highest_severity, CompatibilitySeverity::Info);
    assert_eq!(info.issues.len(), 1);
    assert_eq!(info.issues[0].severity, CompatibilitySeverity::Info);

    let duplicate = chemical_compatibility_assessor(
        &[
            chem("DUP", "corrosion_inhibitor", "imidazoline", 0.0, 50.0),
            chem("DUP", "scale_inhibitor", "phosphonate", 0.0, 175.0),
        ],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("duplicate names");
    assert_eq!(duplicate.issues.len(), 2);
    assert_eq!(duplicate.interaction_matrix.len(), 1);
    assert_eq!(duplicate.interaction_matrix[0].chemical, "DUP");
    assert_eq!(duplicate.interaction_matrix[0].other, "DUP");
    assert_eq!(duplicate.interaction_matrix[0].label, MatrixLabel::High);
    assert_eq!(duplicate.thermal_stability.len(), 1);
    assert!(duplicate.thermal_stability[0].stable);
}

#[test]
fn thresholds_use_the_unit_boundary_and_unsupported_environment_tags_never_match() {
    let si = chem("SI", "scale_inhibitor", "phosphonate", 0.0, 175.0);
    let equal = chemical_compatibility_assessor(
        std::slice::from_ref(&si),
        kelvins(333.15),
        kilograms_per_cubic_meter(2.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("boundary");
    assert!(equal.issues.is_empty());
    let above = chemical_compatibility_assessor(
        &[si],
        kelvins(333.15),
        kilograms_per_cubic_meter(2.000001),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("above boundary");
    assert_eq!(above.issues.len(), 1);
    assert_eq!(above.issues[0].severity, CompatibilitySeverity::Medium);

    let h2s = chem("H2S", "h2s_scavenger", "MEA-triazine", 0.0, 200.0);
    let warm = chemical_compatibility_assessor(
        std::slice::from_ref(&h2s),
        kelvins(353.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("80 C equal");
    assert!(warm.issues.is_empty());
    let hotter = chemical_compatibility_assessor(
        &[h2s],
        kelvins(353.151),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("above 80 C");
    assert_eq!(hotter.issues.len(), 1);
    assert_eq!(hotter.issues[0].severity, CompatibilitySeverity::High);

    let acid = chem("HCL", "acid", "HCl", 0.0, 200.0);
    let steel = chemical_compatibility_assessor(
        std::slice::from_ref(&acid),
        kelvins(343.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "Carbon Steel",
    )
    .expect("carbon steel");
    assert_eq!(steel.issues.len(), 1);
    assert_eq!(steel.issues[0].severity, CompatibilitySeverity::High);
    let alloy = chemical_compatibility_assessor(
        &[acid],
        kelvins(343.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "316L",
    )
    .expect("316L");
    assert!(alloy.issues.is_empty());

    let wax = chem("EVA", "wax_inhibitor", "EVA", -20.0, 200.0);
    let cold = chemical_compatibility_assessor(
        &[wax],
        kelvins(278.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("unsupported chemical operand type");
    assert!(cold.issues.is_empty());
}

#[test]
fn the_alias_and_case_insensitive_matching_select_the_rule() {
    let result = chemical_compatibility_assessor(
        &[
            chem("KHI", "hydrate_inhibitor_ldhi", "KHI", 0.0, 200.0),
            chem(
                "METH",
                "hydrate_inhibitor_thermodynamic",
                "METHANOL",
                0.0,
                200.0,
            ),
        ],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect("alias");
    assert_eq!(result.issues.len(), 1);
    assert_eq!(result.issues[0].severity, CompatibilitySeverity::Low);
    assert_eq!(
        result.issues[0].category,
        "Chemical-chemical interaction (co_injection)"
    );
}

#[test]
fn an_unknown_chemical_type_is_refused() {
    let bad = chem("X", "not_a_type", "x", 0.0, 100.0);
    let error = chemical_compatibility_assessor(
        &[bad],
        kelvins(333.15),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        kilograms_per_cubic_meter(0.0),
        "carbon_steel",
    )
    .expect_err("unknown type");
    assert!(error.to_string().contains("Unknown chemical type"));
}
