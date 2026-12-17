//! The production-chemical interaction rules, compiled from NeqSim's
//! `chemical_compatibility_rules.csv`.
//!
//! `ChemicalInteractionRule` loads the rows and matches two production-chemical
//! operands or one chemical against an environment tag; the assessor consumes the
//! same rows. The compiled table is embedded here.

use std::sync::LazyLock;

/// Where the compiled interaction rules live.
pub const CHEMICAL_COMPATIBILITY_PATH: &str = "data/chemistry/chemical_compatibility_rules.csv";

const CHEMICAL_COMPATIBILITY_CSV: &str =
    include_str!("../../../data/chemistry/chemical_compatibility_rules.csv");

/// One interaction rule, in file order.
#[derive(Debug, Clone, PartialEq)]
pub struct InteractionRule {
    pub chemical1_type: String,
    pub chemical1_ingredient: String,
    pub chemical2_type: String,
    pub chemical2_ingredient: String,
    pub condition: String,
    pub severity: String,
    pub mechanism: String,
    pub mitigation: String,
}

/// A chemical operand as the matcher reads it: the canonical enum name and the
/// active ingredient family.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Operand<'a> {
    pub chemical_type: &'a str,
    pub active_ingredient: &'a str,
}

static RULES: LazyLock<Vec<InteractionRule>> = LazyLock::new(parse_rules);

fn parse_rules() -> Vec<InteractionRule> {
    let mut reader = csv::Reader::from_reader(CHEMICAL_COMPATIBILITY_CSV.as_bytes());
    reader
        .records()
        .flatten()
        .map(|record| InteractionRule {
            chemical1_type: field(&record, 0),
            chemical1_ingredient: field(&record, 1),
            chemical2_type: field(&record, 2),
            chemical2_ingredient: field(&record, 3),
            condition: field(&record, 4),
            severity: field(&record, 5),
            mechanism: field(&record, 6),
            mitigation: field(&record, 7),
        })
        .collect()
}

fn field(record: &csv::StringRecord, index: usize) -> String {
    record.get(index).unwrap_or("").trim().to_string()
}

/// The compiled rules, in file order.
#[must_use]
pub fn rules() -> &'static [InteractionRule] {
    &RULES
}

/// The embedded rules table, for the extension's `data_files()`.
#[must_use]
pub fn embedded_csv() -> &'static str {
    CHEMICAL_COMPATIBILITY_CSV
}

/// The embedded rules table's path.
#[must_use]
pub fn embedded_path() -> &'static str {
    CHEMICAL_COMPATIBILITY_PATH
}

/// `isEnvironmentRule`: the second operand starts with `water_` or `material_`,
/// case-sensitively.
pub(crate) fn is_environment_rule(rule: &InteractionRule) -> bool {
    rule.chemical2_type.starts_with("water_") || rule.chemical2_type.starts_with("material_")
}

/// `matchOperand`: type and ingredient with `*` wildcards and the
/// `THERMODYNAMIC_HHI` alias, compared case-insensitively.
pub(crate) fn operand_matches(
    type_spec: &str,
    ingredient_spec: &str,
    chemical: Operand<'_>,
) -> bool {
    if type_spec != "*" {
        let spec = if type_spec == "THERMODYNAMIC_HHI" {
            "HYDRATE_INHIBITOR_THERMODYNAMIC"
        } else {
            type_spec
        };
        if chemical.chemical_type.to_lowercase() != spec.to_lowercase() {
            return false;
        }
    }
    if ingredient_spec != "*"
        && !ingredient_spec.is_empty()
        && chemical.active_ingredient.to_lowercase() != ingredient_spec.to_lowercase()
    {
        return false;
    }
    true
}

/// `matches(a, b)`: forward or reverse operand match.
pub(crate) fn rule_matches(rule: &InteractionRule, a: Operand<'_>, b: Operand<'_>) -> bool {
    let forward = operand_matches(&rule.chemical1_type, &rule.chemical1_ingredient, a)
        && operand_matches(&rule.chemical2_type, &rule.chemical2_ingredient, b);
    let reverse = operand_matches(&rule.chemical1_type, &rule.chemical1_ingredient, b)
        && operand_matches(&rule.chemical2_type, &rule.chemical2_ingredient, a);
    forward || reverse
}

/// `matches(a, null)`: only operand 1 is tested.
pub(crate) fn unary_matches(rule: &InteractionRule, a: Operand<'_>) -> bool {
    operand_matches(&rule.chemical1_type, &rule.chemical1_ingredient, a)
}

/// `checkThreshold`. `None` is the class's empty-body throw
/// (`StringIndexOutOfBoundsException`); an unparseable number is `Some(false)`.
pub(crate) fn check_threshold(spec: &str, key: &str, value: f64) -> Option<bool> {
    if !spec.starts_with(key) {
        return Some(false);
    }
    let body = &spec[key.len()..];
    let op = body.chars().next().unwrap_or('>');
    let rest = if op == '>' || op == '<' {
        if body.is_empty() {
            return None;
        }
        &body[op.len_utf8()..]
    } else {
        body
    };
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let Ok(threshold) = digits.parse::<f64>() else {
        return Some(false);
    };
    Some(if op == '<' {
        value < threshold
    } else {
        value > threshold
    })
}

fn material_threshold_matches(spec: &str, temperature_c: f64) -> bool {
    if spec.is_empty() || spec == "*" {
        return true;
    }
    if spec.starts_with('T') {
        return check_threshold(spec, "T", temperature_c).unwrap_or(false);
    }
    false
}

/// `environmentMatches`: the five supported tags; every other tag is false.
pub(crate) fn environment_matches(
    rule: &InteractionRule,
    temperature_c: f64,
    calcium_mgl: f64,
    iron_mgl: f64,
    bicarbonate_mgl: f64,
    material: &str,
) -> bool {
    if !is_environment_rule(rule) {
        return false;
    }
    let spec = rule.chemical2_ingredient.trim();
    match rule.chemical2_type.as_str() {
        "water_high_temperature" => check_threshold(spec, "T", temperature_c).unwrap_or(false),
        "water_high_calcium" => check_threshold(spec, "Ca", calcium_mgl).unwrap_or(false),
        "water_high_iron" => check_threshold(spec, "Fe", iron_mgl).unwrap_or(false),
        "water_high_carbonate" => check_threshold(spec, "HCO3", bicarbonate_mgl).unwrap_or(false),
        "material_carbon_steel" => {
            if material.is_empty() || !material.to_lowercase().contains("carbon") {
                return false;
            }
            material_threshold_matches(spec, temperature_c)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Operand, check_threshold, environment_matches, operand_matches, rule_matches, rules,
        unary_matches,
    };

    #[test]
    fn the_table_has_all_fifty_rules_in_order() {
        let rows = rules();
        assert_eq!(rows.len(), 50);
        assert_eq!(rows[0].chemical1_type, "CORROSION_INHIBITOR");
        assert_eq!(rows[0].chemical1_ingredient, "imidazoline");
        assert_eq!(rows[0].chemical2_type, "SCALE_INHIBITOR");
        assert_eq!(rows[0].chemical2_ingredient, "phosphonate");
        assert_eq!(rows[0].condition, "co_injection");
        assert_eq!(rows[0].severity, "HIGH");
        assert_eq!(rows[49].condition, "operating");
        assert_eq!(rows[49].severity, "MEDIUM");
        assert_eq!(rows[49].chemical1_type, "OXYGEN_SCAVENGER");
    }

    #[test]
    fn operand_matching_handles_alias_wildcards_and_case() {
        let ci = Operand {
            chemical_type: "CORROSION_INHIBITOR",
            active_ingredient: "imidazoline",
        };
        assert!(operand_matches("corrosion_inhibitor", "IMIDAZOLINE", ci));
        assert!(operand_matches("*", "*", ci));
        assert!(operand_matches("CORROSION_INHIBITOR", "", ci));
        assert!(!operand_matches("CORROSION_INHIBITOR", "quaternary", ci));
        let hhi = Operand {
            chemical_type: "HYDRATE_INHIBITOR_THERMODYNAMIC",
            active_ingredient: "MEG",
        };
        assert!(operand_matches("THERMODYNAMIC_HHI", "MEG", hhi));
        assert!(operand_matches(
            "HYDRATE_INHIBITOR_THERMODYNAMIC",
            "MEG",
            hhi
        ));
    }

    #[test]
    fn a_custom_threshold_parses_the_default_operator_and_empty_body() {
        assert_eq!(check_threshold("Ca2000", "Ca", 2000.0), Some(false));
        assert_eq!(check_threshold("Ca2000", "Ca", 2000.001), Some(true));
        assert_eq!(check_threshold("Ca>2000.5mgL", "Ca", 2000.5), Some(false));
        assert_eq!(check_threshold("Ca>2000.5mgL", "Ca", 2000.5001), Some(true));
        assert_eq!(check_threshold("Ca<-5", "Ca", -6.0), Some(true));
        assert_eq!(check_threshold("Ca<-5", "Ca", -5.0), Some(false));
        assert_eq!(check_threshold("Ca>abc", "Ca", 99999.0), Some(false));
        assert_eq!(check_threshold("Ca", "Ca", 99999.0), None);
        assert_eq!(check_threshold("T>80C", "Ca", 99999.0), Some(false));
    }

    #[test]
    fn matching_and_environment_tags_follow_the_class() {
        let rows = rules();
        let rule = &rows[0];
        let ci = Operand {
            chemical_type: "CORROSION_INHIBITOR",
            active_ingredient: "imidazoline",
        };
        let si = Operand {
            chemical_type: "SCALE_INHIBITOR",
            active_ingredient: "phosphonate",
        };
        assert!(rule_matches(rule, ci, si));
        assert!(rule_matches(rule, si, ci));
        assert!(!rule_matches(rule, ci, ci));
        assert!(!unary_matches(rule, si));
        let env = &rows[5];
        assert!(unary_matches(env, si));
        assert!(environment_matches(
            env,
            60.0,
            2000.001,
            0.0,
            0.0,
            "carbon_steel"
        ));
        assert!(!environment_matches(
            env,
            60.0,
            2000.0,
            0.0,
            0.0,
            "carbon_steel"
        ));
        assert!(environment_matches(env, 60.0, 2000.001, 0.0, 0.0, "316L"));
        let acid_material = &rows[17];
        assert!(environment_matches(
            acid_material,
            70.0,
            0.0,
            0.0,
            0.0,
            "Carbon Steel"
        ));
        assert!(!environment_matches(
            acid_material,
            70.0,
            0.0,
            0.0,
            0.0,
            "316L"
        ));
        assert!(!environment_matches(
            &rows[30],
            100.0,
            10000.0,
            1000.0,
            1000.0,
            "carbon_steel"
        ));
    }
}
