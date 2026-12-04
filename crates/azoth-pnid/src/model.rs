//! The editable P&ID document.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/model.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! Coordinates are millimetres, Y up, sheet origin bottom-left. Every item
//! carries its DEXPI class and every pipe is a piping-network segment, which
//! is what makes the document DEXPI-semantic rather than a canvas. The native
//! save is TOML (`schema_version = 1`); the wire and the DEXPI writer read the
//! same document.
//!
//! The model holds no session state: undo, command validation and the tag
//! refusal live in [`crate::editor`]. `place` is OpenPnID's own method; a
//! duplicate tag is the server's refusal, and it stays there.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::symbol::{self, Side, SymbolKind};

/// The native document schema this crate writes.
pub const SCHEMA_VERSION: u32 = 1;

/// One sheet, its items, pipes and line records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PnidDocument {
    pub schema_version: u32,
    /// The drawing number; the title block's `drawing_no` is kept in step by
    /// `set_title_block`.
    pub id: String,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub title_block: TitleBlock,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub pipes: Vec<Pipe>,
    /// Line records by line number (the DEXPI `PipingNetworkSystem`).
    #[serde(default)]
    pub lines: BTreeMap<String, LineSpec>,
    #[serde(default)]
    pub relations: Vec<Relation>,
    #[serde(default)]
    pub actuations: Vec<Actuation>,
    #[serde(default)]
    pub doc_attrs: BTreeMap<String, String>,
    #[serde(default)]
    pub meta_attrs: BTreeMap<String, String>,
    /// The per-prefix counters `_next` uses. Never saved; rebuilt from the
    /// ids on load, because a sequence that came back round would hand a
    /// retired identity to a new object.
    #[serde(skip)]
    seq: BTreeMap<String, u64>,
}

/// ISO 7200 title-block fields, with OpenPnID's Chinese default title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TitleBlock {
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub project_no: String,
    #[serde(default)]
    pub plant: String,
    #[serde(default = "default_title")]
    pub title: String,
    #[serde(default)]
    pub drawing_no: String,
    #[serde(default = "default_revision")]
    pub revision: String,
    #[serde(default = "default_scale")]
    pub scale: String,
    #[serde(default)]
    pub date: String,
    #[serde(default = "default_sheet")]
    pub sheet: String,
    #[serde(default)]
    pub designer: String,
    #[serde(default)]
    pub checker: String,
    #[serde(default)]
    pub reviewer: String,
    #[serde(default)]
    pub approver: String,
    #[serde(default)]
    pub revisions: Vec<BTreeMap<String, String>>,
}

fn default_title() -> String {
    "管道及仪表流程图".to_string()
}

fn default_revision() -> String {
    "0".to_string()
}

fn default_scale() -> String {
    "NTS".to_string()
}

fn default_sheet() -> String {
    "1/1".to_string()
}

impl Default for TitleBlock {
    fn default() -> Self {
        Self {
            owner: String::new(),
            project: String::new(),
            project_no: String::new(),
            plant: String::new(),
            title: default_title(),
            drawing_no: String::new(),
            revision: default_revision(),
            scale: default_scale(),
            date: String::new(),
            sheet: default_sheet(),
            designer: String::new(),
            checker: String::new(),
            reviewer: String::new(),
            approver: String::new(),
            revisions: Vec::new(),
        }
    }
}

/// One placed symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub dexpi_class: String,
    pub kind: SymbolKind,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub ports: Vec<Port>,
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default)]
    pub mirrored: bool,
    #[serde(default)]
    pub off_page: Option<OffPageRef>,
    #[serde(default)]
    pub persistent_id: Option<String>,
    #[serde(default)]
    pub persistent_context: Option<String>,
    #[serde(default)]
    pub chambers: BTreeMap<String, String>,
}

impl Item {
    /// Where a nozzle actually is once the symbol is rotated and mirrored.
    #[must_use]
    pub fn xy(&self, port: &Port) -> (f64, f64) {
        let (dx, dy) = symbol::place_point(port.dx, port.dy, self.rotation, self.mirrored);
        (self.x + dx, self.y + dy)
    }

    /// Which way a nozzle faces on the sheet, in degrees.
    #[must_use]
    pub fn port_angle(&self, port: &Port) -> f64 {
        let side = if self.mirrored {
            port.side.mirrored()
        } else {
            port.side
        };
        (side.angle() + self.rotation).rem_euclid(360.0)
    }

    #[must_use]
    pub fn port(&self, name: &str) -> Option<&Port> {
        self.ports.iter().find(|port| port.name == name)
    }
}

/// One nozzle on an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub name: String,
    pub side: Side,
    pub dx: f64,
    pub dy: f64,
    pub nozzle_id: String,
    #[serde(default)]
    pub chamber_id: Option<String>,
    #[serde(default)]
    pub sub_tag: Option<String>,
    #[serde(default)]
    pub nozzle_class: Option<String>,
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
    #[serde(default)]
    pub node_attrs: BTreeMap<String, String>,
}

/// Where a line goes when it leaves the sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OffPageRef {
    #[serde(default)]
    pub number: Option<String>,
    #[serde(default)]
    pub ref_drawing: Option<String>,
    #[serde(default)]
    pub ref_connector: Option<String>,
    #[serde(default)]
    pub ref_item: Option<String>,
    #[serde(default)]
    pub linked_persistent: Option<String>,
}

/// One connection: a DEXPI `PipingNetworkSegment`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pipe {
    pub id: String,
    pub from_item: String,
    pub from_port: String,
    pub to_item: String,
    pub to_port: String,
    #[serde(default)]
    pub line_number: Option<String>,
    #[serde(default)]
    pub fluid_code: Option<String>,
    #[serde(default)]
    pub dn: Option<String>,
    #[serde(default)]
    pub piping_class: Option<String>,
    #[serde(default)]
    pub insulation: Option<String>,
    #[serde(default)]
    pub slope: Option<String>,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub design_p: Option<String>,
    #[serde(default)]
    pub design_t: Option<String>,
    #[serde(default)]
    pub route_points: Option<Vec<[f64; 2]>>,
    #[serde(default)]
    pub route_anchor: Option<[[f64; 2]; 2]>,
    #[serde(default)]
    pub line: Option<String>,
    #[serde(default)]
    pub inferred_end: Option<String>,
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
}

/// The DEXPI `PipingNetworkSystem` above a pipe: the line, not the segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineSpec {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
}

/// How two objects relate: composite (nested) or reference (an association).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relation {
    pub kind: String,
    pub role: String,
    pub owner: String,
    pub target: String,
}

/// An actuator attached to a valve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actuation {
    pub actuator: String,
    pub valve: String,
}

impl PnidDocument {
    /// A blank A3 sheet.
    #[must_use]
    pub fn blank() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            id: "PID-001".to_string(),
            width: 420.0,
            height: 297.0,
            title_block: TitleBlock {
                drawing_no: "PID-001".to_string(),
                ..TitleBlock::default()
            },
            items: Vec::new(),
            pipes: Vec::new(),
            lines: BTreeMap::new(),
            relations: Vec::new(),
            actuations: Vec::new(),
            doc_attrs: BTreeMap::new(),
            meta_attrs: BTreeMap::new(),
            seq: BTreeMap::new(),
        }
    }

    /// Read a native TOML document, rebuilding the id counters.
    ///
    /// # Errors
    /// A document this schema cannot read, or a schema version this crate
    /// does not write.
    pub fn open(text: &str) -> Result<Self, crate::error::PnidError> {
        let mut document: Self = toml::from_str(text)?;
        if document.schema_version != SCHEMA_VERSION {
            return Err(crate::error::PnidError::SchemaVersion {
                found: document.schema_version,
                expected: SCHEMA_VERSION,
            });
        }
        document.rebuild_seq();
        Ok(document)
    }

    /// Write the native TOML.
    ///
    /// # Errors
    /// A document that cannot be serialised, which the schema prevents.
    pub fn to_toml(&self) -> Result<String, crate::error::PnidError> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// The next id in one prefix's sequence, exactly like `Drawing._next`.
    pub fn next_id(&mut self, prefix: &str) -> String {
        let counter = self.seq.entry(prefix.to_string()).or_insert(0);
        *counter += 1;
        format!("{prefix}-{counter}")
    }

    /// One item by id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Put one symbol on the sheet.
    ///
    /// Ports are minted the way `model.py::Drawing.place` mints them: an
    /// equipment's nozzles are `Nozzle-n`, a fitting's are `<item>-<port>`.
    /// The tag is stored in `Ident`; a duplicate is the editor's refusal.
    ///
    /// # Errors
    /// A class this symbol library does not carry.
    pub fn place(
        &mut self,
        dexpi_class: &str,
        x: f64,
        y: f64,
        tag: Option<&str>,
        rotation: f64,
    ) -> Result<&mut Item, crate::error::PnidError> {
        let spec =
            symbol::get(dexpi_class).ok_or_else(|| crate::error::PnidError::UnknownSymbol {
                key: dexpi_class.to_string(),
            })?;
        let id = self.next_id(dexpi_class);
        let mut ports = Vec::with_capacity(spec.ports.len());
        for port in spec.ports {
            let nozzle_id = if spec.kind == SymbolKind::Equipment {
                self.next_id("Nozzle")
            } else {
                format!("{id}-{}", port.name)
            };
            ports.push(Port {
                name: port.name.to_string(),
                side: port.side,
                dx: port.dx,
                dy: port.dy,
                nozzle_id,
                chamber_id: None,
                sub_tag: None,
                nozzle_class: port.nozzle_class.map(str::to_string),
                attrs: BTreeMap::new(),
                node_attrs: BTreeMap::new(),
            });
        }
        let mut attrs: BTreeMap<String, String> = spec
            .datasheet
            .iter()
            .map(|key| ((*key).to_string(), String::new()))
            .collect();
        if let Some(tag) = tag {
            attrs.insert("Ident".to_string(), tag.to_string());
        }
        self.items.push(Item {
            id,
            dexpi_class: spec.dexpi_class.unwrap_or(spec.key).to_string(),
            kind: spec.kind,
            x,
            y,
            tag: tag.map(str::to_string),
            ports,
            attrs,
            rotation,
            mirrored: false,
            off_page: None,
            persistent_id: None,
            persistent_context: None,
            chambers: BTreeMap::new(),
        });
        Ok(self.items.last_mut().expect("just pushed"))
    }

    /// Rebuild the id counters from the ids on the sheet.
    ///
    /// `model.py::_rebuild_seq` does the same: `Item.id`, each nozzle id and
    /// each pipe id contributes the number after its last hyphen, so a sheet
    /// reloaded continues at `P-102` rather than colliding with `P-101`.
    pub fn rebuild_seq(&mut self) {
        self.seq.clear();
        let mut note = |id: &str| {
            if let Some((prefix, number)) = id.rsplit_once('-') {
                if let Ok(number) = number.parse::<u64>() {
                    let counter = self.seq.entry(prefix.to_string()).or_insert(0);
                    *counter = (*counter).max(number);
                }
            }
        };
        for item in &self.items {
            note(&item.id);
            for port in &item.ports {
                note(&port.nozzle_id);
            }
        }
        for pipe in &self.pipes {
            note(&pipe.id);
        }
    }

    /// Set the title block, keeping the drawing number in step.
    ///
    /// # Errors
    /// A field the title block does not have, or an empty drawing number.
    pub fn set_title_block(
        &mut self,
        fields: &BTreeMap<String, String>,
    ) -> Result<(), crate::error::PnidError> {
        for (key, value) in fields {
            let value = value.trim();
            match key.as_str() {
                "owner" => self.title_block.owner = value.to_string(),
                "project" => self.title_block.project = value.to_string(),
                "project_no" => self.title_block.project_no = value.to_string(),
                "plant" => self.title_block.plant = value.to_string(),
                "title" => self.title_block.title = value.to_string(),
                "drawing_no" => {
                    if value.is_empty() {
                        return Err(crate::error::PnidError::EmptyDrawingNumber);
                    }
                    self.id = value.to_string();
                    self.title_block.drawing_no = value.to_string();
                }
                "revision" => self.title_block.revision = value.to_string(),
                "scale" => self.title_block.scale = value.to_string(),
                "date" => self.title_block.date = value.to_string(),
                "sheet" => self.title_block.sheet = value.to_string(),
                "designer" => self.title_block.designer = value.to_string(),
                "checker" => self.title_block.checker = value.to_string(),
                "reviewer" => self.title_block.reviewer = value.to_string(),
                "approver" => self.title_block.approver = value.to_string(),
                other => {
                    return Err(crate::error::PnidError::UnknownTitleField {
                        field: other.to_string(),
                    });
                }
            }
        }
        Ok(())
    }
}
