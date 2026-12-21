//! The drawing set: several native sheets checked and exchanged together.
//!
//! A set is a TOML manifest naming each sheet document, its drawing number
//! and its role (a process sheet or the legend). The set checks read the
//! documents together, because off-page connector pairing, tag uniqueness and
//! sheet numbering only show up across sheets. The combined DEXPI package is
//! one Plant model with one combined Diagram that lays the sheets side by side.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::PnidError;
use crate::model::PnidDocument;
use crate::symbol::SymbolKind;

/// The set manifest schema this crate writes.
pub const SET_SCHEMA_VERSION: u32 = 1;

fn default_kind() -> String {
    "process".to_string()
}

/// The set manifest TOML (`set.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawingSet {
    pub schema_version: u32,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub title: String,
    /// The design model's line numbers, when the set came from a design.
    #[serde(default)]
    pub lines: Vec<String>,
    #[serde(default, rename = "sheet")]
    pub sheets: Vec<SetSheet>,
}

/// One sheet's row in the manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSheet {
    pub number: String,
    #[serde(default)]
    pub title: String,
    pub file: String,
    #[serde(default = "default_kind")]
    pub kind: String,
}

/// One loaded sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct SetMember {
    pub entry: SetSheet,
    pub document: PnidDocument,
}

/// A manifest with every sheet document loaded.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedSet {
    pub set: DrawingSet,
    pub members: Vec<SetMember>,
}

impl DrawingSet {
    /// Read the manifest TOML.
    ///
    /// # Errors
    /// A malformed document or an unsupported schema version.
    pub fn parse(text: &str) -> Result<Self, PnidError> {
        let set: Self = toml::from_str(text)?;
        if set.schema_version != SET_SCHEMA_VERSION {
            return Err(PnidError::SchemaVersion {
                found: set.schema_version,
                expected: SET_SCHEMA_VERSION,
            });
        }
        Ok(set)
    }

    /// Write the manifest TOML.
    ///
    /// # Errors
    /// A document that cannot be serialised.
    pub fn to_toml(&self) -> Result<String, PnidError> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Read a manifest file and every sheet it names, relative to its folder.
    ///
    /// # Errors
    /// A manifest that does not read or validate, or a sheet file that does not.
    pub fn open(path: &Path) -> Result<LoadedSet, PnidError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| PnidError::SetFile(format!("{}: {error}", path.display())))?;
        let set = Self::parse(&text)?;
        let base = path.parent().unwrap_or_else(|| Path::new("."));
        let mut members = Vec::with_capacity(set.sheets.len());
        for entry in &set.sheets {
            let sheet_path = base.join(&entry.file);
            let sheet_text = std::fs::read_to_string(&sheet_path).map_err(|error| {
                PnidError::SetFile(format!("{}: {error}", sheet_path.display()))
            })?;
            let document = PnidDocument::open(&sheet_text)?;
            members.push(SetMember {
                entry: entry.clone(),
                document,
            });
        }
        Ok(LoadedSet { set, members })
    }
}

/// One set finding. Codes are `SET-01` .. `SET-06`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetIssue {
    pub code: String,
    pub severity: String,
    #[serde(rename = "where")]
    pub at: String,
    pub message: String,
}

fn issue(code: &str, at: impl Into<String>, message: impl Into<String>) -> SetIssue {
    SetIssue {
        code: code.to_string(),
        severity: "error".to_string(),
        at: at.into(),
        message: message.into(),
    }
}

#[derive(Debug, Clone)]
struct ConnectorFact {
    sheet: String,
    kind: &'static str,
    direction: &'static str,
    number: String,
    ref_drawing: Option<String>,
    ref_connector: Option<String>,
    partner_zone: Option<String>,
    line_number: Option<String>,
    x: f64,
    y: f64,
}

fn connector_items(document: &PnidDocument) -> impl Iterator<Item = &crate::model::Item> {
    document.items.iter().filter(|item| {
        (item.kind == SymbolKind::OffPage || item.dexpi_class.contains("OffPageConnector"))
            && item.off_page.is_some()
    })
}

type SheetFacts = (
    Vec<ConnectorFact>,
    BTreeSet<String>,
    BTreeSet<String>,
    BTreeSet<String>,
);

fn facts(member: &SetMember) -> SheetFacts {
    let document = &member.document;
    let mut connectors = Vec::new();
    for item in connector_items(document) {
        let kind = if item.dexpi_class.contains("PipeOffPageConnector") {
            "line"
        } else {
            "signal"
        };
        let direction = if item.dexpi_class.starts_with("FlowIn") {
            "from"
        } else {
            "to"
        };
        let off = item.off_page.as_ref();
        let number = off
            .and_then(|reference| reference.number.clone())
            .or_else(|| item.tag.clone())
            .unwrap_or_default();
        let line_number = item.attrs.get("LineNumber").cloned().or_else(|| {
            document
                .pipes
                .iter()
                .find(|pipe| pipe.from_item == item.id || pipe.to_item == item.id)
                .and_then(|pipe| pipe.line_number.clone())
        });
        connectors.push(ConnectorFact {
            sheet: member.entry.number.clone(),
            kind,
            direction,
            number,
            ref_drawing: off.and_then(|reference| reference.ref_drawing.clone()),
            ref_connector: off.and_then(|reference| reference.ref_connector.clone()),
            partner_zone: item.attrs.get("PartnerZone").cloned(),
            line_number,
            x: item.x,
            y: item.y,
        });
    }
    let equipment = document
        .items
        .iter()
        .filter(|item| item.kind == SymbolKind::Equipment)
        .filter_map(|item| item.tag.clone())
        .collect();
    let instruments = document
        .bubbles
        .iter()
        .filter(|bubble| !bubble.interlock())
        .map(|bubble| bubble.tag.clone())
        .collect();
    let mut lines = BTreeSet::new();
    for pipe in &document.pipes {
        if let Some(line) = &pipe.line_number {
            if !line.is_empty() {
                lines.insert(line.clone());
            }
        }
    }
    lines.extend(document.lines.keys().cloned());
    (connectors, equipment, instruments, lines)
}

/// Check a set as a whole: `SET-01` .. `SET-06`.
///
/// # Errors
/// Nothing; the findings are the return value.
#[must_use]
pub fn issues(loaded: &LoadedSet) -> Vec<SetIssue> {
    let mut out = Vec::new();
    let total = loaded.members.len();
    let process: Vec<&SetMember> = loaded
        .members
        .iter()
        .filter(|member| member.entry.kind != "legend")
        .collect();
    let mut facts_by_sheet: BTreeMap<String, SheetFacts> = BTreeMap::new();
    for member in &process {
        facts_by_sheet.insert(member.entry.number.clone(), facts(member));
    }

    let mut all: Vec<ConnectorFact> = Vec::new();
    for (connectors, _, _, _) in facts_by_sheet.values() {
        all.extend(connectors.iter().cloned());
    }
    let find_partner = |c: &ConnectorFact| -> Option<&ConnectorFact> {
        let ref_drawing = c.ref_drawing.as_deref()?;
        let ref_connector = c.ref_connector.as_deref()?;
        let candidates: Vec<&ConnectorFact> = all
            .iter()
            .filter(|other| {
                other.sheet == ref_drawing
                    && other.kind == c.kind
                    && other.number == ref_connector
                    && other.ref_drawing.as_deref() == Some(c.sheet.as_str())
                    && other.ref_connector.as_deref() == Some(c.number.as_str())
            })
            .collect();
        if candidates.len() == 1 {
            Some(candidates[0])
        } else {
            None
        }
    };

    let mut conn_counts: BTreeMap<(String, &'static str, String, &'static str), usize> =
        BTreeMap::new();
    for c in &all {
        *conn_counts
            .entry((c.sheet.clone(), c.kind, c.number.clone(), c.direction))
            .or_default() += 1;
    }
    for ((sheet, kind, number, direction), count) in &conn_counts {
        if *count > 1 {
            out.push(issue(
                "SET-01",
                format!("{sheet} connector {number}"),
                format!(
                    "{kind} connector number {number} ({}) is drawn {count} times on {sheet}",
                    direction.to_uppercase()
                ),
            ));
        }
    }

    for c in &all {
        let label = format!(
            "{} connector {} ({})",
            c.sheet,
            c.number,
            c.direction.to_uppercase()
        );
        if !matches!(c.direction, "to" | "from") {
            out.push(issue(
                "SET-04",
                label.clone(),
                format!(
                    "connector direction '{}' is neither TO nor FROM",
                    c.direction
                ),
            ));
            continue;
        }
        if c.ref_drawing.as_deref() == Some(c.sheet.as_str()) {
            out.push(issue(
                "SET-04",
                label.clone(),
                "both ends of the pair are on the same sheet",
            ));
        }
        let partner = find_partner(c);
        let Some(partner) = partner else {
            out.push(issue(
                "SET-01",
                label.clone(),
                format!(
                    "has no single partner; it names {} ({})",
                    c.ref_drawing.as_deref().unwrap_or("no sheet"),
                    c.ref_connector.as_deref().unwrap_or("no number")
                ),
            ));
            continue;
        };
        if partner.direction == c.direction {
            out.push(issue(
                "SET-04",
                label.clone(),
                format!("both ends say {}", c.direction.to_uppercase()),
            ));
        }
        let (width, height) = loaded_document(&loaded.members, &partner.sheet)
            .map_or((420.0, 297.0), |document| (document.width, document.height));
        let zone = crate::sheet::zone_of(partner.x, partner.y, width, height);
        if c.partner_zone.as_deref() != Some(zone.as_str()) {
            out.push(issue(
                "SET-02",
                label.clone(),
                format!(
                    "gives the partner's zone as '{}', but it is in {zone}",
                    c.partner_zone.as_deref().unwrap_or("")
                ),
            ));
        }
        if c.kind == "line" && c.line_number != partner.line_number {
            out.push(issue(
                "SET-03",
                label.clone(),
                format!(
                    "line number {} differs from its partner's {}",
                    c.line_number.as_deref().unwrap_or("none"),
                    partner.line_number.as_deref().unwrap_or("none")
                ),
            ));
        }
    }

    let mut tags: BTreeSet<(&'static str, String)> = BTreeSet::new();
    for (_, equipment, instruments, _) in facts_by_sheet.values() {
        for tag in equipment {
            tags.insert(("equipment", tag.clone()));
        }
        for tag in instruments {
            tags.insert(("instrument", tag.clone()));
        }
    }
    for (kind, tag) in tags {
        let on: Vec<String> = process
            .iter()
            .filter(|member| {
                let (_, equipment, instruments, _) = &facts_by_sheet[&member.entry.number];
                if kind == "equipment" {
                    equipment.contains(&tag)
                } else {
                    instruments.contains(&tag)
                }
            })
            .map(|member| member.entry.number.clone())
            .collect();
        if on.len() != 1 {
            out.push(issue(
                "SET-05",
                tag,
                format!(
                    "{kind} is drawn on {} sheets{}",
                    on.len(),
                    if on.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", on.join(", "))
                    }
                ),
            ));
        }
    }

    for line in &loaded.set.lines {
        let drawn = facts_by_sheet
            .values()
            .any(|(_, _, _, lines)| lines.contains(line));
        if !drawn {
            out.push(issue(
                "SET-06",
                format!("line {line}"),
                "is not drawn on any sheet",
            ));
        }
    }
    let mut numbers: BTreeMap<String, usize> = BTreeMap::new();
    for member in &loaded.members {
        *numbers.entry(member.entry.number.clone()).or_default() += 1;
    }
    for (number, count) in numbers {
        if count > 1 {
            out.push(issue("SET-06", number, "drawing number is used twice"));
        }
    }
    for (index, member) in loaded.members.iter().enumerate() {
        let document = &member.document;
        if document.title_block.drawing_no != member.entry.number {
            out.push(issue(
                "SET-06",
                member.entry.number.clone(),
                format!(
                    "title block reads {}",
                    if document.title_block.drawing_no.is_empty() {
                        "no drawing number"
                    } else {
                        document.title_block.drawing_no.as_str()
                    }
                ),
            ));
        }
        let want = format!("{} OF {}", index + 1, total);
        if document.title_block.sheet != want {
            out.push(issue(
                "SET-06",
                member.entry.number.clone(),
                format!(
                    "title block reads sheet {}, expected {want}",
                    document.title_block.sheet
                ),
            ));
        }
    }
    out
}

fn loaded_document<'a>(members: &'a [SetMember], number: &str) -> Option<&'a PnidDocument> {
    members
        .iter()
        .find(|member| member.entry.number == number)
        .map(|member| &member.document)
}

/// The combined Plant/Diagram DEXPI package for a set.
///
/// # Errors
/// A sheet that cannot be compiled into the DEXPI model, or a writer failure.
pub fn export_dexpi(loaded: &LoadedSet) -> Result<crate::dexpi::DexpiExport, PnidError> {
    let documents: Vec<&PnidDocument> = loaded
        .members
        .iter()
        .filter(|member| member.entry.kind != "legend")
        .map(|member| &member.document)
        .collect();
    crate::dexpi::export_set(&documents)
}
