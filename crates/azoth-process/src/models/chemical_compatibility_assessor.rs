//! `process.chemical_compatibility_assessor` - pairwise and environment
//! compatibility of a set of production chemicals.
//!
//! Spec: `specs/models/process/chemical_compatibility_assessor.toml`. Ports
//! `ChemicalInteractionRule` and `ChemicalCompatibilityAssessor.evaluate` over the
//! bundled `chemical_compatibility_rules.csv` from the pinned NeqSim jar.

use azoth_core::units::{MassDensity, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, Warning, apply_checks};
use serde::Serialize;

use crate::chemistry::{
    InteractionRule, Operand, environment_matches, is_environment_rule, rule_matches, rules,
    unary_matches,
};
use crate::executor::json::warnings as wire_warnings;
use crate::model_gen;

/// One production chemical a caller states, with the fields the assessor reads.
#[derive(Debug, Clone, PartialEq)]
pub struct CompatibilityChemical {
    /// The chemical's name, used in the matrix, stability map and issues.
    pub name: String,
    /// The functional type, the spec's spelling.
    pub chemical_type: String,
    /// The active ingredient family.
    pub active_ingredient: String,
    /// Lower temperature stability limit.
    pub min_temperature: ThermodynamicTemperature,
    /// Upper temperature stability limit.
    pub max_temperature: ThermodynamicTemperature,
}

/// The overall verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityVerdict {
    /// No interactions above informational.
    Compatible,
    /// A medium or low severity interaction.
    Caution,
    /// A high severity interaction.
    Incompatible,
}

/// An issue or rule severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilitySeverity {
    /// Incompatible.
    High,
    /// Caution.
    Medium,
    /// Possible interaction.
    Low,
    /// Informational.
    Info,
}

impl CompatibilityVerdict {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compatible => "compatible",
            Self::Caution => "caution",
            Self::Incompatible => "incompatible",
        }
    }
}

impl CompatibilitySeverity {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Info => "info",
        }
    }

    fn from_name(name: &str) -> Self {
        match name {
            "HIGH" => Self::High,
            "MEDIUM" => Self::Medium,
            "LOW" => Self::Low,
            _ => Self::Info,
        }
    }

    fn matrix_label(self) -> MatrixLabel {
        match self {
            Self::High => MatrixLabel::High,
            Self::Medium => MatrixLabel::Medium,
            Self::Low => MatrixLabel::Low,
            Self::Info => MatrixLabel::Info,
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::High => 0,
            Self::Medium => 1,
            Self::Low => 2,
            Self::Info => 3,
        }
    }
}

/// A pairwise matrix cell's label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatrixLabel {
    /// The diagonal cell.
    #[serde(rename = "self")]
    Diagonal,
    /// An unremarkable pair.
    #[serde(rename = "ok")]
    Unremarkable,
    /// Worst severity seen for the pair.
    High,
    /// Worst severity seen for the pair.
    Medium,
    /// Worst severity seen for the pair.
    Low,
    /// Worst severity seen for the pair.
    Info,
}

impl MatrixLabel {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Diagonal => "self",
            Self::Unremarkable => "ok",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Info => "info",
        }
    }
}

fn label_rank(label: MatrixLabel) -> u8 {
    match label {
        MatrixLabel::High => 0,
        MatrixLabel::Medium => 1,
        MatrixLabel::Low => 2,
        MatrixLabel::Info => 3,
        MatrixLabel::Diagonal | MatrixLabel::Unremarkable => 4,
    }
}

fn is_worse(candidate: MatrixLabel, existing: MatrixLabel) -> bool {
    label_rank(candidate) < label_rank(existing)
}

/// One issue in the class's report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompatibilityIssueRow {
    /// The category label.
    pub category: String,
    /// The rule's severity.
    pub severity: CompatibilitySeverity,
    /// The primary chemical's name.
    pub chemical1: String,
    /// The secondary chemical's name, empty for an environment issue.
    pub chemical2: String,
    /// The mechanism text.
    pub mechanism: String,
    /// The mitigation text.
    pub mitigation: String,
}

/// One flattened interaction-matrix cell.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompatibilityMatrixRow {
    /// The row chemical's name.
    pub chemical: String,
    /// The column chemical's name.
    pub other: String,
    /// The cell's worst label.
    pub label: MatrixLabel,
}

/// One thermal-stability flag.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompatibilityStabilityRow {
    /// The chemical's name.
    pub chemical: String,
    /// Whether the operating temperature is inside the range.
    pub stable: bool,
}

/// One constant standard reference.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompatibilityStandardRow {
    /// The standard code.
    pub code: String,
    /// The issuing organisation.
    pub organisation: String,
    /// The scope.
    pub topic: String,
}

/// Result of `process.chemical_compatibility_assessor`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChemicalCompatibilityAssessorResult {
    /// The overall verdict.
    pub verdict: CompatibilityVerdict,
    /// The worst severity observed.
    pub highest_severity: CompatibilitySeverity,
    /// Issues in insertion order.
    pub issues: Vec<CompatibilityIssueRow>,
    /// The pairwise matrix, flattened in outer-key then inner-key order.
    pub interaction_matrix: Vec<CompatibilityMatrixRow>,
    /// Stability flags in map order.
    pub thermal_stability: Vec<CompatibilityStabilityRow>,
    /// The class's two constant standard references.
    pub standards_applied: Vec<CompatibilityStandardRow>,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

struct PreparedChemical {
    name: String,
    chemical_type: &'static str,
    active_ingredient: String,
    min_temperature_c: f64,
    max_temperature_c: f64,
}

fn enum_type_name(value: &str) -> Result<&'static str> {
    Ok(match value {
        "scale_inhibitor" => "SCALE_INHIBITOR",
        "corrosion_inhibitor" => "CORROSION_INHIBITOR",
        "hydrate_inhibitor_thermodynamic" => "HYDRATE_INHIBITOR_THERMODYNAMIC",
        "hydrate_inhibitor_ldhi" => "HYDRATE_INHIBITOR_LDHI",
        "demulsifier" => "DEMULSIFIER",
        "wax_inhibitor" => "WAX_INHIBITOR",
        "asphaltene_inhibitor" => "ASPHALTENE_INHIBITOR",
        "biocide" => "BIOCIDE",
        "oxygen_scavenger" => "OXYGEN_SCAVENGER",
        "h2s_scavenger" => "H2S_SCAVENGER",
        "antifoam" => "ANTIFOAM",
        "drag_reducer" => "DRAG_REDUCER",
        "ph_adjuster" => "PH_ADJUSTER",
        "acid" => "ACID",
        "chelant" => "CHELANT",
        "other" => "OTHER",
        _ => {
            return Err(AzothError::invalid_input(
                "chemicals",
                format!("Unknown chemical type: {value}"),
            ));
        }
    })
}

fn java_double(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let text = format!("{value:?}");
    if let Some((mantissa, exponent)) = text.split_once('e') {
        let mantissa = if mantissa.contains('.') {
            mantissa.to_string()
        } else {
            format!("{mantissa}.0")
        };
        return format!("{mantissa}E{}", exponent.trim_start_matches('+'));
    }
    text
}

fn operand(chemical: &PreparedChemical) -> Operand<'_> {
    Operand {
        chemical_type: chemical.chemical_type,
        active_ingredient: &chemical.active_ingredient,
    }
}

fn insert_stability(rows: &mut Vec<(String, bool)>, key: &str, value: bool) {
    if let Some(entry) = rows.iter_mut().find(|(name, _)| name == key) {
        entry.1 = value;
    } else {
        rows.push((key.to_string(), value));
    }
}

fn insert_cell(cells: &mut Vec<(String, MatrixLabel)>, key: &str, value: MatrixLabel) {
    if let Some(entry) = cells.iter_mut().find(|(name, _)| name == key) {
        entry.1 = value;
    } else {
        cells.push((key.to_string(), value));
    }
}

fn insert_row(
    matrix: &mut Vec<(String, Vec<(String, MatrixLabel)>)>,
    key: &str,
    value: Vec<(String, MatrixLabel)>,
) {
    if let Some(entry) = matrix.iter_mut().find(|(name, _)| name == key) {
        entry.1 = value;
    } else {
        matrix.push((key.to_string(), value));
    }
}

fn set_matrix_cell(
    matrix: &mut [(String, Vec<(String, MatrixLabel)>)],
    row_key: &str,
    column_key: &str,
    label: MatrixLabel,
) {
    let Some((_, cells)) = matrix.iter_mut().find(|(name, _)| name == row_key) else {
        return;
    };
    let existing = cells
        .iter()
        .find(|(name, _)| name == column_key)
        .map(|(_, value)| *value);
    let replace = match existing {
        None => true,
        Some(current) => current == MatrixLabel::Unremarkable || is_worse(label, current),
    };
    if replace {
        insert_cell(cells, column_key, label);
    }
}

fn update_matrix(
    matrix: &mut [(String, Vec<(String, MatrixLabel)>)],
    a: &str,
    b: &str,
    label: MatrixLabel,
) {
    set_matrix_cell(matrix, a, b, label);
    set_matrix_cell(matrix, b, a, label);
}

#[allow(clippy::too_many_arguments)]
fn add_issue(
    issues: &mut Vec<CompatibilityIssueRow>,
    highest: &mut CompatibilitySeverity,
    chemical1: &str,
    chemical2: &str,
    category: String,
    mechanism: &str,
    mitigation: &str,
    severity: CompatibilitySeverity,
) {
    issues.push(CompatibilityIssueRow {
        category,
        severity,
        chemical1: chemical1.to_string(),
        chemical2: chemical2.to_string(),
        mechanism: mechanism.to_string(),
        mitigation: mitigation.to_string(),
    });
    if severity.rank() < highest.rank() {
        *highest = severity;
    }
}

fn rule_severity(rule: &InteractionRule) -> CompatibilitySeverity {
    CompatibilitySeverity::from_name(&rule.severity)
}

/// The compatibility assessment of a set of production chemicals.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a chemical type outside the spec's enum.
#[allow(clippy::too_many_arguments)]
pub fn chemical_compatibility_assessor(
    chemicals: &[CompatibilityChemical],
    temperature: ThermodynamicTemperature,
    calcium: MassDensity,
    iron: MassDensity,
    bicarbonate: MassDensity,
    material: &str,
) -> Result<ChemicalCompatibilityAssessorResult> {
    let spec = &model_gen::CHEMICAL_COMPATIBILITY_ASSESSOR_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "temperature" => Some(temperature.value),
            "calcium" => Some(calcium.value),
            "iron" => Some(iron.value),
            "bicarbonate" => Some(bicarbonate.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let mut prepared = Vec::with_capacity(chemicals.len());
    for chemical in chemicals {
        prepared.push(PreparedChemical {
            name: chemical.name.clone(),
            chemical_type: enum_type_name(&chemical.chemical_type)?,
            active_ingredient: chemical.active_ingredient.clone(),
            min_temperature_c: chemical.min_temperature.value - 273.15,
            max_temperature_c: chemical.max_temperature.value - 273.15,
        });
    }

    let temperature_c = temperature.value - 273.15;
    let calcium_mgl = calcium.value * 1000.0;
    let iron_mgl = iron.value * 1000.0;
    let bicarbonate_mgl = bicarbonate.value * 1000.0;

    let mut issues = Vec::new();
    let mut highest = CompatibilitySeverity::Info;
    let mut matrix: Vec<(String, Vec<(String, MatrixLabel)>)> = Vec::new();
    let mut stability: Vec<(String, bool)> = Vec::new();

    for (i, a) in prepared.iter().enumerate() {
        let mut cells = Vec::new();
        for (j, b) in prepared.iter().enumerate() {
            insert_cell(
                &mut cells,
                &b.name,
                if i == j {
                    MatrixLabel::Diagonal
                } else {
                    MatrixLabel::Unremarkable
                },
            );
        }
        insert_row(&mut matrix, &a.name, cells);
        let stable = temperature_c >= a.min_temperature_c && temperature_c <= a.max_temperature_c;
        insert_stability(&mut stability, &a.name, stable);
        if !stable {
            add_issue(
                &mut issues,
                &mut highest,
                &a.name,
                "",
                "Thermal stability exceeded".to_string(),
                &format!(
                    "Chemical {} has stability range [{}, {}] C; operating temperature is {} C",
                    a.name,
                    java_double(a.min_temperature_c),
                    java_double(a.max_temperature_c),
                    java_double(temperature_c)
                ),
                "Switch to a chemistry rated for the operating temperature",
                CompatibilitySeverity::High,
            );
        }
    }

    for (i, a) in prepared.iter().enumerate() {
        for b in prepared.iter().skip(i + 1) {
            for rule in rules() {
                if is_environment_rule(rule) {
                    continue;
                }
                if rule_matches(rule, operand(a), operand(b)) {
                    let severity = rule_severity(rule);
                    add_issue(
                        &mut issues,
                        &mut highest,
                        &a.name,
                        &b.name,
                        format!("Chemical-chemical interaction ({})", rule.condition),
                        &rule.mechanism,
                        &rule.mitigation,
                        severity,
                    );
                    update_matrix(&mut matrix, &a.name, &b.name, severity.matrix_label());
                }
            }
        }
    }

    for a in &prepared {
        for rule in rules() {
            if !is_environment_rule(rule) {
                continue;
            }
            if !unary_matches(rule, operand(a)) {
                continue;
            }
            if environment_matches(
                rule,
                temperature_c,
                calcium_mgl,
                iron_mgl,
                bicarbonate_mgl,
                material,
            ) {
                let severity = rule_severity(rule);
                add_issue(
                    &mut issues,
                    &mut highest,
                    &a.name,
                    "",
                    format!("Chemical-environment interaction ({})", rule.condition),
                    &rule.mechanism,
                    &rule.mitigation,
                    severity,
                );
            }
        }
    }

    let verdict = match highest {
        CompatibilitySeverity::High => CompatibilityVerdict::Incompatible,
        CompatibilitySeverity::Medium | CompatibilitySeverity::Low => CompatibilityVerdict::Caution,
        CompatibilitySeverity::Info => CompatibilityVerdict::Compatible,
    };

    let interaction_matrix = matrix
        .iter()
        .flat_map(|(chemical, cells)| {
            cells
                .iter()
                .map(move |(other, label)| CompatibilityMatrixRow {
                    chemical: chemical.clone(),
                    other: other.clone(),
                    label: *label,
                })
        })
        .collect();
    let thermal_stability = stability
        .into_iter()
        .map(|(chemical, stable)| CompatibilityStabilityRow { chemical, stable })
        .collect();
    let standards_applied = vec![
        CompatibilityStandardRow {
            code: "NACE MR0175 / ISO 15156".to_string(),
            organisation: "AMPP/NACE / ISO".to_string(),
            topic: "Materials for use in H2S-containing environments in oil and gas production"
                .to_string(),
        },
        CompatibilityStandardRow {
            code: "NORSOK M-001".to_string(),
            organisation: "Standards Norway".to_string(),
            topic: "Materials selection".to_string(),
        },
    ];

    Ok(ChemicalCompatibilityAssessorResult {
        verdict,
        highest_severity: highest,
        issues,
        interaction_matrix,
        thermal_stability,
        standards_applied,
        warnings,
    })
}
