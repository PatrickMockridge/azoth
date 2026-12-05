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

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::symbol::{self, Side, SymbolKind};

/// The native document schema this crate writes.
pub const SCHEMA_VERSION: u32 = 1;
/// How far from a leg's bends an inserted component keeps.
pub const INSERT_CLEARANCE: f64 = 2.5;
/// A leg too short to hold the component counts as this much farther away.
pub const SHORT_LEG_PENALTY: f64 = 10.0;

type RoutingPoint = crate::routing::Point;
type LaidRoute = (
    BTreeSet<(String, String)>,
    Vec<(RoutingPoint, RoutingPoint)>,
);
type NozzleEnds = BTreeMap<String, Vec<(isize, Option<(i32, i32)>)>>;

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
    pub bubbles: Vec<Bubble>,
    #[serde(default)]
    pub signals: Vec<Signal>,
    #[serde(default)]
    pub trips: Vec<Trip>,
    #[serde(default)]
    pub notes: Vec<Note>,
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

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// An actuator attached to a valve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actuation {
    pub actuator: String,
    pub valve: String,
}

/// ISA 5.1 balloon location: field or control room (`model.py::FIELD`,
/// `CENTRAL`).
pub const FIELD: &str = "Field";
/// A panel-mounted instrument.
pub const CENTRAL: &str = "CentralLocation";
/// The interlock kind (`model.py::INTERLOCK`).
pub const INTERLOCK: &str = "interlock";

fn default_location() -> String {
    FIELD.to_string()
}

fn default_kind() -> String {
    "instrument".to_string()
}

fn default_note_size() -> f64 {
    3.0
}

/// One ISA 5.1 balloon (`model.py::Bubble`). Not a process node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bubble {
    pub id: String,
    pub tag: String,
    pub first: String,
    pub succ: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub attached_to: Option<String>,
    #[serde(default)]
    pub signal_to: Option<String>,
    #[serde(rename = "loop", default)]
    pub loop_id: Option<String>,
    #[serde(default)]
    pub modifier: Option<String>,
    #[serde(default)]
    pub attached_port: Option<String>,
    #[serde(default)]
    pub tap: Option<[f64; 2]>,
    #[serde(default = "default_location")]
    pub location: String,
    #[serde(default)]
    pub sensor_tag: Option<String>,
    #[serde(default)]
    pub actuator_tag: Option<String>,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub voting: Option<String>,
    #[serde(default)]
    pub sil: Option<String>,
    #[serde(default)]
    pub persistent_id: Option<String>,
    #[serde(default)]
    pub persistent_context: Option<String>,
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
}

impl Bubble {
    #[must_use]
    pub fn interlock(&self) -> bool {
        self.kind == INTERLOCK
    }

    #[must_use]
    pub fn panel(&self) -> bool {
        self.location == CENTRAL
    }

    /// All the letters, as printed in the balloon.
    #[must_use]
    pub fn letters(&self) -> String {
        format!(
            "{}{}{}",
            self.first,
            self.modifier.as_deref().unwrap_or(""),
            self.succ
        )
    }

    /// The symbol the balloon draws (`Bubble.symbol`).
    #[must_use]
    pub fn symbol(&self) -> &'static str {
        if self.interlock() {
            "instrumentation_interlock_shape"
        } else if self.panel() {
            "instrumentation_bubble_shape_central"
        } else {
            "instrumentation_bubble_shape_field"
        }
    }
}

/// A signal line between instrument functions (`model.py::Signal`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub id: String,
    pub source: String,
    pub target: String,
    #[serde(default)]
    pub persistent_id: Option<String>,
    #[serde(default)]
    pub persistent_context: Option<String>,
}

/// What an interlock does electrically (`model.py::Trip`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trip {
    pub id: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub persistent_id: Option<String>,
    #[serde(default)]
    pub persistent_context: Option<String>,
}

/// Words on the sheet that are not any object's attribute (`model.py::Note`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub id: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub number: Option<String>,
    #[serde(default = "default_note_size")]
    pub size: f64,
    #[serde(default)]
    pub about: Vec<String>,
    #[serde(default)]
    pub persistent_id: Option<String>,
    #[serde(default)]
    pub persistent_context: Option<String>,
}

impl Note {
    /// Baseline to baseline, in text heights (`Note.LINE_SPACING`).
    pub const LINE_SPACING: f64 = 1.5;

    /// What is printed, line by line; a numbered note starts `注1：`.
    #[must_use]
    pub fn lines(&self, lang: crate::wording::Lang) -> Vec<String> {
        let mut rows: Vec<String> = self.text.split('\n').map(str::to_string).collect();
        if rows.is_empty() {
            rows.push(String::new());
        }
        if let Some(number) = &self.number {
            if let Some(first) = rows.first_mut() {
                *first = format!("{}{first}", crate::wording::note_prefix(number, lang));
            }
        }
        rows
    }
}

/// The fields `update_bubble` may change (`model.py::update_bubble`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BubbleUpdate {
    #[serde(default)]
    pub attached_to: Option<String>,
    #[serde(default)]
    pub signal_to: Option<String>,
    #[serde(default)]
    pub attached_port: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub voting: Option<String>,
    #[serde(default)]
    pub sil: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub first: Option<String>,
    #[serde(default)]
    pub succ: Option<String>,
    #[serde(rename = "loop", default)]
    pub loop_id: Option<String>,
    #[serde(default)]
    pub sensor_tag: Option<String>,
    #[serde(default)]
    pub actuator_tag: Option<String>,
    #[serde(default)]
    pub modifier: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
}

/// The fields `update_note` may change (`model.py::update_note`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteUpdate {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub number: Option<String>,
    #[serde(default)]
    pub size: Option<f64>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub about: Option<Vec<String>>,
}

/// What a new pipe carries, from `server.py::connect`.
#[derive(Debug, Clone, Default)]
pub struct ConnectOptions {
    pub line_number: Option<String>,
    pub fluid_code: Option<String>,
    pub dn: Option<String>,
    pub piping_class: Option<String>,
    pub insulation: Option<String>,
    pub slope: Option<String>,
    /// Order the ends outlet-to-inlet, whichever was clicked first.
    pub follow_flow: bool,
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
            bubbles: Vec::new(),
            signals: Vec::new(),
            trips: Vec::new(),
            notes: Vec::new(),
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

    /// Turn one item about its own point.
    ///
    /// # Errors
    /// A missing item, or an annotation, which has no orientation.
    pub fn rotate_item(&mut self, id: &str, by: f64) -> Result<&mut Item, crate::error::PnidError> {
        let item = self
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or_else(|| crate::error::PnidError::NoSuchItem { id: id.to_string() })?;
        if item.kind == SymbolKind::Annotation {
            return Err(crate::error::PnidError::NotRotatable { id: id.to_string() });
        }
        item.rotation = (item.rotation + by).rem_euclid(360.0);
        Ok(item)
    }

    /// Join two nozzles with one piping-network segment.
    ///
    /// `follow_flow` orders the ends outlet-to-inlet, whichever was clicked
    /// first; an import or a copy that already knows the order leaves it off.
    ///
    /// # Errors
    /// A missing item or port, a self-connection, or a pair already joined.
    pub fn connect(
        &mut self,
        from_item: &str,
        from_port: &str,
        to_item: &str,
        to_port: &str,
        options: &ConnectOptions,
    ) -> Result<&mut Pipe, crate::error::PnidError> {
        let a = self
            .get(from_item)
            .ok_or_else(|| crate::error::PnidError::NoSuchItem {
                id: from_item.to_string(),
            })?;
        let b = self
            .get(to_item)
            .ok_or_else(|| crate::error::PnidError::NoSuchItem {
                id: to_item.to_string(),
            })?;
        if a.port(from_port).is_none() {
            return Err(crate::error::PnidError::NoSuchPort {
                item: from_item.to_string(),
                port: from_port.to_string(),
            });
        }
        if b.port(to_port).is_none() {
            return Err(crate::error::PnidError::NoSuchPort {
                item: to_item.to_string(),
                port: to_port.to_string(),
            });
        }
        if from_item == to_item && from_port == to_port {
            return Err(crate::error::PnidError::SelfConnection {
                item: from_item.to_string(),
                port: from_port.to_string(),
            });
        }
        for pipe in &self.pipes {
            let ends = [
                (pipe.from_item.as_str(), pipe.from_port.as_str()),
                (pipe.to_item.as_str(), pipe.to_port.as_str()),
            ];
            if ends.contains(&(from_item, from_port)) && ends.contains(&(to_item, to_port)) {
                return Err(crate::error::PnidError::DuplicatePipe);
            }
        }
        let a_role = crate::flow::port_role(a, from_port);
        let b_role = crate::flow::port_role(b, to_port);
        let lean = i32::from(a_role == Some("out")) + i32::from(b_role == Some("in"))
            - i32::from(a_role == Some("in"))
            - i32::from(b_role == Some("out"));
        let (from_item, from_port, to_item, to_port) = if options.follow_flow && lean < 0 {
            (to_item, to_port, from_item, from_port)
        } else {
            (from_item, from_port, to_item, to_port)
        };
        let id = self.next_id("PipingNetworkSystem");
        self.pipes.push(Pipe {
            id,
            from_item: from_item.to_string(),
            from_port: from_port.to_string(),
            to_item: to_item.to_string(),
            to_port: to_port.to_string(),
            line_number: options.line_number.clone(),
            fluid_code: options.fluid_code.clone(),
            dn: options.dn.clone(),
            piping_class: options.piping_class.clone(),
            insulation: options.insulation.clone(),
            slope: options.slope.clone(),
            material: None,
            design_p: None,
            design_t: None,
            route_points: None,
            route_anchor: None,
            line: None,
            inferred_end: None,
            attrs: BTreeMap::new(),
        });
        let toward_to = {
            let item = self.get(to_item).expect("just checked");
            let port = item.port(to_port).expect("just checked");
            item.xy(port)
        };
        let toward_from = {
            let item = self.get(from_item).expect("just checked");
            let port = item.port(from_port).expect("just checked");
            item.xy(port)
        };
        self.face(from_item, toward_to)?;
        self.face(to_item, toward_from)?;
        Ok(self.pipes.last_mut().expect("just pushed"))
    }

    /// The two nozzle positions of a pipe.
    #[must_use]
    pub fn endpoints(&self, pipe: &Pipe) -> ((f64, f64), (f64, f64)) {
        let from = self.get(&pipe.from_item).expect("a pipe names a live item");
        let to = self.get(&pipe.to_item).expect("a pipe names a live item");
        (
            from.xy(from.port(&pipe.from_port).expect("a live port")),
            to.xy(to.port(&pipe.to_port).expect("a live port")),
        )
    }

    /// A one-ended fitting turns to face the pipe just joined to it.
    fn face(&mut self, id: &str, toward: (f64, f64)) -> Result<(), crate::error::PnidError> {
        let Some(item) = self.get(id) else {
            return Ok(());
        };
        let Some(spec) = symbol::get(&item.dexpi_class) else {
            return Ok(());
        };
        if spec.kind != SymbolKind::PipingComponent || spec.ports.len() != 1 {
            return Ok(());
        }
        let (dx, dy) = (toward.0 - item.x, toward.1 - item.y);
        if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
            return Ok(());
        }
        let want = if dx.abs() >= dy.abs() {
            if dx > 0.0 { Side::East } else { Side::West }
        } else if dy > 0.0 {
            Side::North
        } else {
            Side::South
        };
        let mut base = spec.ports[0].side;
        if item.mirrored {
            base = base.mirrored();
        }
        let turned = (want.angle() - base.angle()).rem_euclid(360.0);
        let delta = (turned - item.rotation).rem_euclid(360.0);
        if delta != 0.0 {
            self.rotate_item(id, delta)?;
        }
        Ok(())
    }

    /// Put a fitting into a line, splitting the line around it.
    ///
    /// # Errors
    /// A missing pipe, a class that cannot sit in a line, or an item already
    /// piped.
    pub fn insert_on_pipe(
        &mut self,
        pipe_id: &str,
        dexpi_class: &str,
        x: f64,
        y: f64,
        tag: Option<&str>,
        item_id: Option<&str>,
    ) -> Result<(String, String), crate::error::PnidError> {
        let index = self
            .pipes
            .iter()
            .position(|pipe| pipe.id == pipe_id)
            .ok_or_else(|| crate::error::PnidError::NoSuchPipe {
                id: pipe_id.to_string(),
            })?;
        let pipe = self.pipes[index].clone();
        let class = if let Some(existing) = item_id {
            let item = self
                .get(existing)
                .ok_or_else(|| crate::error::PnidError::NoSuchItem {
                    id: existing.to_string(),
                })?;
            if self
                .pipes
                .iter()
                .any(|pipe| pipe.from_item == existing || pipe.to_item == existing)
            {
                return Err(crate::error::PnidError::NotInsertable {
                    class: item.dexpi_class.clone(),
                });
            }
            item.dexpi_class.clone()
        } else {
            dexpi_class.to_string()
        };
        let spec = symbol::get(&class)
            .ok_or_else(|| crate::error::PnidError::UnknownSymbol { key: class.clone() })?;
        if spec.kind != SymbolKind::PipingComponent || spec.ports.len() < 2 {
            return Err(crate::error::PnidError::NotInsertable { class });
        }
        let route = self.route(&pipe);
        let first = spec.ports[0];
        let second = spec.ports[1];
        let half = (second.dx - first.dx).hypot(second.dy - first.dy) / 2.0 + INSERT_CLEARANCE;
        let mut best: Option<(f64, f64, f64, f64, f64)> = None;
        for pair in route.windows(2) {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx * dx + dy * dy;
            let mut t = if length == 0.0 {
                0.0
            } else {
                (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0)
            };
            let fits = length.sqrt() >= 2.0 * half;
            if fits {
                let room = half / length.sqrt();
                t = t.clamp(room, 1.0 - room);
            }
            let (px, py) = (ax + t * dx, ay + t * dy);
            let score = (px - x).hypot(py - y) + if fits { 0.0 } else { SHORT_LEG_PENALTY };
            if best.is_none_or(|(best_score, ..)| score < best_score) {
                best = Some((score, px, py, dx, dy));
            }
        }
        let (_, px, py, dx, dy) = best.ok_or(crate::error::PnidError::NoSuchPipe {
            id: pipe_id.to_string(),
        })?;
        let (px, py) = (round1(px), round1(py));
        let (item_id, was, mirrored) = if let Some(existing) = item_id {
            let item = self
                .items
                .iter_mut()
                .find(|item| item.id == existing)
                .expect("just checked");
            item.x = px;
            item.y = py;
            (existing.to_string(), item.rotation, item.mirrored)
        } else {
            let item = self.place(&class, px, py, tag, 0.0)?;
            (item.id.clone(), item.rotation, item.mirrored)
        };
        if let Some(item) = self.items.iter_mut().find(|item| item.id == item_id) {
            for (key, value) in [
                ("Size", pipe.dn.as_deref()),
                ("SizeIn", pipe.dn.as_deref()),
                ("PipingClass", pipe.piping_class.as_deref()),
            ] {
                if let (Some(value), Some(field)) = (value, item.attrs.get_mut(key)) {
                    if field.is_empty() {
                        *field = value.to_string();
                    }
                }
            }
        }
        let dot_for = |rotation: f64| {
            let (fx, fy) = symbol::place_point(first.dx, first.dy, rotation, mirrored);
            let (bx, by) = symbol::place_point(second.dx, second.dy, rotation, mirrored);
            (bx - fx) * dx + (by - fy) * dy
        };
        let chosen = if (first.dx, first.dy) == (second.dx, second.dy) {
            if dx.abs() < dy.abs() { 270.0 } else { 0.0 }
        } else {
            let mut chosen = 0.0;
            let mut best_dot = f64::NEG_INFINITY;
            for rotation in [0.0, 90.0, 180.0, 270.0] {
                let dot = dot_for(rotation);
                if dot > best_dot {
                    best_dot = dot;
                    chosen = rotation;
                }
            }
            chosen
        };
        self.rotate_item(&item_id, (chosen - was).rem_euclid(360.0))?;
        let mut rest = pipe.clone();
        rest.id = self.next_id("PipingNetworkSystem");
        rest.from_item = item_id.clone();
        rest.from_port = second.name.to_string();
        rest.route_points = None;
        rest.route_anchor = None;
        rest.inferred_end = None;
        let rest_id = rest.id.clone();
        self.pipes[index].to_item = item_id.clone();
        self.pipes[index].to_port = first.name.to_string();
        self.pipes[index].route_points = None;
        self.pipes[index].route_anchor = None;
        self.pipes[index].inferred_end = None;
        self.pipes.insert(index + 1, rest);
        Ok((item_id, rest_id))
    }

    /// Put a tee into a line and return its unused ports.
    ///
    /// # Errors
    /// A missing pipe.
    pub fn branch_from_pipe(
        &mut self,
        pipe_id: &str,
        x: f64,
        y: f64,
        tag: Option<&str>,
    ) -> Result<(String, Vec<String>), crate::error::PnidError> {
        let (tee, _) = self.insert_on_pipe(pipe_id, "PipeTee", x, y, tag, None)?;
        let item = self
            .get(&tee)
            .ok_or_else(|| crate::error::PnidError::NoSuchItem { id: tee.clone() })?;
        let mut used: BTreeSet<&str> = BTreeSet::new();
        for pipe in &self.pipes {
            if pipe.from_item == tee {
                used.insert(pipe.from_port.as_str());
            }
            if pipe.to_item == tee {
                used.insert(pipe.to_port.as_str());
            }
        }
        let free = item
            .ports
            .iter()
            .filter(|port| !used.contains(port.name.as_str()))
            .map(|port| port.name.clone())
            .collect();
        Ok((tee, free))
    }

    /// Turn a pipe, or a component in a line, to run the other way.
    ///
    /// A check valve found shut against its own flow swaps its inlet and
    /// outlet with the pipes staying where they are, and the pipes either
    /// side turn to match. Returns the pipes that changed direction.
    ///
    /// # Errors
    /// A missing object, or one with no turnable direction.
    pub fn reverse(&mut self, obj_id: &str) -> Result<Vec<String>, crate::error::PnidError> {
        if self.pipes.iter().any(|pipe| pipe.id == obj_id) {
            self.turn_pipe(obj_id);
            return Ok(vec![obj_id.to_string()]);
        }
        let item = self
            .get(obj_id)
            .ok_or_else(|| crate::error::PnidError::NoSuchItem {
                id: obj_id.to_string(),
            })?;
        let sides: BTreeMap<String, Side> = item
            .ports
            .iter()
            .map(|port| {
                (
                    port.name.clone(),
                    if item.mirrored {
                        port.side.mirrored()
                    } else {
                        port.side
                    },
                )
            })
            .collect();
        if item.kind != SymbolKind::PipingComponent
            || sides.len() != 2
            || !sides.contains_key("in")
            || !sides.contains_key("out")
        {
            return Err(crate::error::PnidError::NotReversible {
                id: obj_id.to_string(),
            });
        }
        let pair = BTreeSet::from([sides["in"], sides["out"]]);
        if pair == BTreeSet::from([Side::East, Side::West]) {
            if let Some(item) = self.items.iter_mut().find(|item| item.id == obj_id) {
                item.mirrored = !item.mirrored;
            }
        } else if pair == BTreeSet::from([Side::North, Side::South]) {
            self.rotate_item(obj_id, 180.0)?;
        } else {
            return Err(crate::error::PnidError::NotReversible {
                id: obj_id.to_string(),
            });
        }
        for pipe in &mut self.pipes {
            if pipe.from_item == obj_id {
                pipe.from_port = swap_port(&pipe.from_port);
            }
            if pipe.to_item == obj_id {
                pipe.to_port = swap_port(&pipe.to_port);
            }
        }
        let turned: Vec<String> = self
            .pipes
            .iter()
            .filter(|pipe| {
                (pipe.from_item == obj_id && pipe.from_port == "in")
                    || (pipe.to_item == obj_id && pipe.to_port == "out")
            })
            .map(|pipe| pipe.id.clone())
            .collect();
        for id in &turned {
            self.turn_pipe(id);
        }
        Ok(turned)
    }

    /// Turn every pipe drawn against a flow that can be worked out.
    pub fn align_to_flow(&mut self) -> Vec<String> {
        let turned = crate::flow::against_flow(self, None);
        for id in &turned {
            self.turn_pipe(id);
        }
        turned
    }

    fn turn_pipe(&mut self, id: &str) {
        let Some(pipe) = self.pipes.iter_mut().find(|pipe| pipe.id == id) else {
            return;
        };
        std::mem::swap(&mut pipe.from_item, &mut pipe.to_item);
        std::mem::swap(&mut pipe.from_port, &mut pipe.to_port);
        if let Some(points) = &mut pipe.route_points {
            points.reverse();
        }
        if let Some(anchor) = &mut pipe.route_anchor {
            anchor.swap(0, 1);
        }
        pipe.inferred_end = match pipe.inferred_end.as_deref() {
            Some("source") => Some("target".to_string()),
            Some("target") => Some("source".to_string()),
            other => other.map(str::to_string),
        };
    }

    /// One pipe's orthogonal centre line.
    #[must_use]
    pub fn route(&self, pipe: &Pipe) -> Vec<crate::routing::Point> {
        self.routes().get(&pipe.id).cloned().unwrap_or_default()
    }

    /// Every pipe's centre line, routed in the order the pipes were drawn.
    #[must_use]
    pub fn routes(&self) -> BTreeMap<String, Vec<crate::routing::Point>> {
        let obstacles = self.obstacles();
        let by_owner: BTreeMap<String, crate::routing::Obstacle> = obstacles
            .iter()
            .map(|obstacle| (obstacle.owner.clone(), obstacle.clone()))
            .collect();
        let mut out = BTreeMap::new();
        let mut laid: Vec<LaidRoute> = Vec::new();
        for pipe in &self.pipes {
            let ports: BTreeSet<(String, String)> = [
                (pipe.from_item.clone(), pipe.from_port.clone()),
                (pipe.to_item.clone(), pipe.to_port.clone()),
            ]
            .into();
            let points = if let Some(points) = &pipe.route_points {
                let mut points: Vec<crate::routing::Point> =
                    points.iter().map(|point| (point[0], point[1])).collect();
                let ends = self.endpoints(pipe);
                if let Some(anchor) = &pipe.route_anchor {
                    let anchor = ((anchor[0][0], anchor[0][1]), (anchor[1][0], anchor[1][1]));
                    if anchor != ends {
                        points = crate::routing::reattach(&points, ends.0, ends.1);
                    }
                }
                points
            } else {
                let ends: BTreeSet<String> = [pipe.from_item.clone(), pipe.to_item.clone()].into();
                let mounted: BTreeSet<String> = self
                    .actuations
                    .iter()
                    .filter(|actuation| ends.contains(&actuation.valve))
                    .map(|actuation| actuation.actuator.clone())
                    .collect();
                let here: Vec<crate::routing::Obstacle> = obstacles
                    .iter()
                    .filter(|obstacle| {
                        !ends.contains(&obstacle.owner) && !mounted.contains(&obstacle.owner)
                    })
                    .cloned()
                    .collect();
                let seen: Vec<(crate::routing::Point, crate::routing::Point)> = laid
                    .iter()
                    .filter(|(other, _)| other.is_disjoint(&ports))
                    .flat_map(|(_, segments)| segments.iter().cloned())
                    .collect();
                let (start, end) = self.endpoints(pipe);
                let points = crate::routing::route(start, end, &here, &seen);
                self.off_nozzles(pipe, &points, &by_owner, &here, &seen)
            };
            laid.push((
                ports,
                points.windows(2).map(|pair| (pair[0], pair[1])).collect(),
            ));
            let points = if pipe.route_points.is_some() && pipe.route_anchor.is_none() {
                points
            } else {
                self.tee_ends(pipe, &points)
            };
            out.insert(pipe.id.clone(), points);
        }
        out
    }

    #[must_use]
    pub fn obstacles(&self) -> Vec<crate::routing::Obstacle> {
        let mut out = Vec::new();
        for item in &self.items {
            let Some(spec) = symbol::get(&item.dexpi_class) else {
                continue;
            };
            let bbox = spec.bbox();
            let corners = [
                (bbox.min_x, bbox.min_y),
                (bbox.max_x, bbox.min_y),
                (bbox.min_x, bbox.max_y),
                (bbox.max_x, bbox.max_y),
            ];
            let placed: Vec<(f64, f64)> = corners
                .iter()
                .map(|(x, y)| symbol::place_point(*x, *y, item.rotation, item.mirrored))
                .collect();
            let min_x = placed.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            let min_y = placed.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
            let max_x = placed.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
            let max_y = placed.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
            out.push(crate::routing::Obstacle {
                owner: item.id.clone(),
                x0: item.x + min_x,
                y0: item.y + min_y,
                x1: item.x + max_x,
                y1: item.y + max_y,
            });
        }
        out
    }

    fn nozzle_dir(&self, item_id: &str, port_name: &str) -> Option<(i32, i32)> {
        let item = self.get(item_id)?;
        let port = item.port(port_name)?;
        let angle = (item.port_angle(port).round() as i64).rem_euclid(360);
        match angle {
            0 => Some((1, 0)),
            90 => Some((0, 1)),
            180 => Some((-1, 0)),
            270 => Some((0, -1)),
            _ => None,
        }
    }

    fn off_nozzles(
        &self,
        pipe: &Pipe,
        points: &[crate::routing::Point],
        by_owner: &BTreeMap<String, crate::routing::Obstacle>,
        here: &[crate::routing::Obstacle],
        seen: &[(crate::routing::Point, crate::routing::Point)],
    ) -> Vec<crate::routing::Point> {
        let ends = [
            (0isize, pipe.from_item.as_str(), pipe.from_port.as_str()),
            (-1, pipe.to_item.as_str(), pipe.to_port.as_str()),
        ];
        let mut own: NozzleEnds = BTreeMap::new();
        for (index, item_id, port) in ends {
            let Some(item) = self.get(item_id) else {
                continue;
            };
            if !by_owner.contains_key(item_id) || item.kind != SymbolKind::Equipment {
                continue;
            }
            own.entry(item_id.to_string())
                .or_default()
                .push((index, self.nozzle_dir(item_id, port)));
        }
        if !own
            .iter()
            .any(|(item_id, ends)| crate::routing::through_own(points, &by_owner[item_id], ends))
        {
            return points.to_vec();
        }
        let mut stubs = Vec::new();
        let mut blocking = Vec::new();
        for (index, item_id, port) in ends {
            let point = if index == 0 {
                points[0]
            } else {
                *points.last().expect("a route has an end")
            };
            let box_ = by_owner.get(item_id);
            let direction = if box_.is_none()
                || self
                    .get(item_id)
                    .is_some_and(|item| item.dexpi_class == "PipeTee")
            {
                None
            } else {
                self.nozzle_dir(item_id, port)
            };
            let Some(direction) = direction else {
                stubs.push(point);
                continue;
            };
            let exit = box_
                .expect("a direction needs a box")
                .exit_along(point, direction)
                + crate::routing::NOZZLE_STUB;
            stubs.push((
                point.0 + f64::from(direction.0) * exit,
                point.1 + f64::from(direction.1) * exit,
            ));
            if let Some(box_) = box_ {
                blocking.push(box_.clone());
            }
        }
        let mut all = here.to_vec();
        all.extend(blocking);
        let middle = crate::routing::route(stubs[0], stubs[1], &all, seen);
        let mut out = vec![points[0]];
        out.extend(middle);
        out.push(*points.last().expect("a route has an end"));
        crate::routing::tidy(&out)
    }

    fn tee_ends(
        &self,
        pipe: &Pipe,
        points: &[crate::routing::Point],
    ) -> Vec<crate::routing::Point> {
        let mut out = points.to_vec();
        if let Some(item) = self.get(&pipe.from_item) {
            if item.dexpi_class == "PipeTee" {
                out.insert(0, (item.x, item.y));
            }
        }
        if let Some(item) = self.get(&pipe.to_item) {
            if item.dexpi_class == "PipeTee" {
                out.push((item.x, item.y));
            }
        }
        out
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

    #[must_use]
    pub fn bubble(&self, id: &str) -> Option<&Bubble> {
        self.bubbles.iter().find(|bubble| bubble.id == id)
    }

    #[must_use]
    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }

    fn bubble_index(&self, id: &str) -> Option<usize> {
        self.bubbles.iter().position(|bubble| bubble.id == id)
    }

    /// `model.py::Drawing.add_bubble`.
    ///
    /// # Errors
    /// A missing tag, a duplicated balloon, or a link to something absent.
    #[allow(clippy::too_many_arguments)]
    pub fn add_bubble(
        &mut self,
        tag: &str,
        first: &str,
        succ: &str,
        x: f64,
        y: f64,
        attached_to: Option<&str>,
        signal_to: Option<&str>,
        loop_id: Option<&str>,
        location: Option<&str>,
        attached_port: Option<&str>,
        modifier: Option<&str>,
        kind: Option<&str>,
    ) -> Result<String, crate::error::PnidError> {
        let tag = tag.trim();
        if tag.is_empty() {
            return Err(crate::error::PnidError::InstrumentTagRequired);
        }
        if self.bubbles.iter().any(|bubble| bubble.id == tag) {
            return Err(crate::error::PnidError::DuplicateBubble {
                id: tag.to_string(),
            });
        }
        if let Some(target) = attached_to {
            if !self.items.iter().any(|item| item.id == target)
                && !self.pipes.iter().any(|pipe| pipe.id == target)
            {
                return Err(crate::error::PnidError::NoSuchItem {
                    id: target.to_string(),
                });
            }
        }
        if let Some(port) = attached_port {
            let Some(target) = attached_to else {
                return Err(crate::error::PnidError::NoSuchPort {
                    item: String::new(),
                    port: port.to_string(),
                });
            };
            let Some(item) = self.get(target) else {
                return Err(crate::error::PnidError::NoSuchItem {
                    id: target.to_string(),
                });
            };
            if item.kind != SymbolKind::Equipment || item.port(port).is_none() {
                return Err(crate::error::PnidError::NoSuchPort {
                    item: target.to_string(),
                    port: port.to_string(),
                });
            }
        }
        if let Some(target) = signal_to {
            if !self.items.iter().any(|item| item.id == target) {
                return Err(crate::error::PnidError::NoSuchItem {
                    id: target.to_string(),
                });
            }
        }
        let loop_id = loop_id.map(str::to_string).or_else(|| {
            Some(
                tag.rsplit_once('-')
                    .map_or_else(|| tag.to_string(), |(_, last)| last.to_string()),
            )
        });
        let location = if location
            .is_some_and(|value| value == CENTRAL || value == "central" || value == "true")
        {
            CENTRAL.to_string()
        } else {
            FIELD.to_string()
        };
        self.bubbles.push(Bubble {
            id: tag.to_string(),
            tag: tag.to_string(),
            first: first.to_string(),
            succ: succ.to_string(),
            x,
            y,
            attached_to: attached_to.map(str::to_string),
            signal_to: signal_to.map(str::to_string),
            loop_id,
            modifier: modifier.map(str::to_string),
            attached_port: attached_port.map(str::to_string),
            tap: None,
            location,
            sensor_tag: None,
            actuator_tag: None,
            kind: if kind == Some(INTERLOCK) {
                INTERLOCK.to_string()
            } else {
                "instrument".to_string()
            },
            voting: None,
            sil: None,
            persistent_id: None,
            persistent_context: None,
            attrs: BTreeMap::new(),
        });
        Ok(tag.to_string())
    }

    /// `model.py::Drawing.update_bubble`: an empty string clears a link.
    ///
    /// # Errors
    /// A missing balloon, or a link to something absent.
    pub fn update_bubble(
        &mut self,
        id: &str,
        update: &BubbleUpdate,
    ) -> Result<(), crate::error::PnidError> {
        let index = self
            .bubble_index(id)
            .ok_or_else(|| crate::error::PnidError::NoSuchBubble { id: id.to_string() })?;
        if let Some(target) = &update.attached_to {
            let target = target.trim();
            if !target.is_empty()
                && !self.items.iter().any(|item| item.id == target)
                && !self.pipes.iter().any(|pipe| pipe.id == target)
            {
                return Err(crate::error::PnidError::NoSuchItem {
                    id: target.to_string(),
                });
            }
            if self.bubbles[index].attached_to.as_deref().unwrap_or("") != target {
                self.bubbles[index].attached_port = None;
                self.bubbles[index].tap = None;
            }
            self.bubbles[index].attached_to = if target.is_empty() {
                None
            } else {
                Some(target.to_string())
            };
        }
        if let Some(target) = &update.signal_to {
            let target = target.trim();
            if !target.is_empty() && !self.items.iter().any(|item| item.id == target) {
                return Err(crate::error::PnidError::NoSuchItem {
                    id: target.to_string(),
                });
            }
            self.bubbles[index].signal_to = if target.is_empty() {
                None
            } else {
                Some(target.to_string())
            };
        }
        if let Some(port) = &update.attached_port {
            let port = port.trim();
            if !port.is_empty() {
                let target = self.bubbles[index].attached_to.clone();
                let Some(target) = target else {
                    return Err(crate::error::PnidError::NoSuchPort {
                        item: String::new(),
                        port: port.to_string(),
                    });
                };
                let Some(item) = self.get(&target) else {
                    return Err(crate::error::PnidError::NoSuchItem { id: target });
                };
                if item.kind != SymbolKind::Equipment || item.port(port).is_none() {
                    return Err(crate::error::PnidError::NoSuchPort {
                        item: item.id.clone(),
                        port: port.to_string(),
                    });
                }
            }
            self.bubbles[index].attached_port = if port.is_empty() {
                None
            } else {
                Some(port.to_string())
            };
        }
        if let Some(kind) = &update.kind {
            self.bubbles[index].kind = if kind == INTERLOCK {
                INTERLOCK.to_string()
            } else {
                "instrument".to_string()
            };
        }
        {
            let bubble = &mut self.bubbles[index];
            for (field, value) in [
                (&mut bubble.voting, &update.voting),
                (&mut bubble.sil, &update.sil),
                (&mut bubble.sensor_tag, &update.sensor_tag),
                (&mut bubble.actuator_tag, &update.actuator_tag),
                (&mut bubble.modifier, &update.modifier),
                (&mut bubble.loop_id, &update.loop_id),
            ] {
                if let Some(value) = value {
                    *field = if value.trim().is_empty() {
                        None
                    } else {
                        Some(value.trim().to_string())
                    };
                }
            }
            for (field, value) in [
                (&mut bubble.tag, &update.tag),
                (&mut bubble.first, &update.first),
                (&mut bubble.succ, &update.succ),
            ] {
                if let Some(value) = value {
                    *field = value.trim().to_string();
                }
            }
        }
        if let Some(location) = &update.location {
            self.bubbles[index].location =
                if location == CENTRAL || location == "central" || location == "true" {
                    CENTRAL.to_string()
                } else {
                    FIELD.to_string()
                };
        }
        if let (Some(x), Some(y)) = (update.x, update.y) {
            self.bubbles[index].x = x;
            self.bubbles[index].y = y;
        }
        Ok(())
    }

    /// `model.py::Drawing.add_signal`: a valve's first drive folds into
    /// `signal_to`; a further one is a `Signal`.
    ///
    /// # Errors
    /// A source or target that cannot carry the line, or a duplicate.
    pub fn add_signal(
        &mut self,
        source: &str,
        target: &str,
    ) -> Result<Option<String>, crate::error::PnidError> {
        if source == target {
            return Err(crate::error::PnidError::SignalSourceUnsupported);
        }
        let source_bubble = self.bubbles.iter().any(|bubble| bubble.id == source);
        let source_in = self
            .items
            .iter()
            .any(|item| item.id == source && item.dexpi_class == "FlowInSignalOffPageConnector");
        if !source_bubble && !source_in {
            return Err(crate::error::PnidError::SignalSourceUnsupported);
        }
        let mut target = target.to_string();
        let valve = self
            .actuations
            .iter()
            .find(|actuation| actuation.actuator == target)
            .map_or_else(|| target.clone(), |actuation| actuation.valve.clone());
        let target_bubble = self.bubbles.iter().any(|bubble| bubble.id == target);
        let target_trip = self.trips.iter().any(|trip| trip.id == target);
        let target_out = self
            .items
            .iter()
            .any(|item| item.id == target && item.dexpi_class == "FlowOutSignalOffPageConnector");
        let target_item = self.items.iter().any(|item| item.id == valve);
        if !target_bubble && !target_trip && !target_out && target_item {
            if !(self.actuator_of(&valve).is_some() || self.can_actuate(&valve)) {
                return Err(crate::error::PnidError::NotOperableValve { id: valve });
            }
            if !source_bubble {
                return Err(crate::error::PnidError::SignalSourceUnsupported);
            }
            if self.actuator_of(&valve).is_none() {
                self.make_control_valve(&valve, None)?;
            }
            let index = self
                .bubble_index(source)
                .expect("the source is a balloon, just checked");
            let current = self.bubbles[index].signal_to.clone();
            if (current.is_none() || current.as_deref() == Some(valve.as_str()))
                && !self
                    .signals
                    .iter()
                    .any(|signal| signal.source == source && signal.target == valve)
            {
                self.bubbles[index].signal_to = Some(valve);
                return Ok(None);
            }
            target = valve;
        } else if !target_bubble && !target_trip && !target_out {
            return Err(crate::error::PnidError::SignalTargetUnsupported);
        }
        if self
            .signals
            .iter()
            .any(|signal| signal.source == source && signal.target == target)
        {
            return Err(crate::error::PnidError::DuplicateSignal);
        }
        let id = self.next_id("Signal");
        self.signals.push(Signal {
            id: id.clone(),
            source: source.to_string(),
            target,
            persistent_id: None,
            persistent_context: None,
        });
        Ok(Some(id))
    }

    /// Every signal on the sheet as `(source, target, id)`.
    #[must_use]
    pub fn signal_links(&self) -> Vec<(String, String, String)> {
        let mut out: Vec<(String, String, String)> = self
            .bubbles
            .iter()
            .filter_map(|bubble| {
                bubble.signal_to.as_ref().map(|target| {
                    (
                        bubble.id.clone(),
                        target.clone(),
                        format!("drive:{}", bubble.id),
                    )
                })
            })
            .collect();
        out.extend(self.signals.iter().map(|signal| {
            (
                signal.source.clone(),
                signal.target.clone(),
                signal.id.clone(),
            )
        }));
        out
    }

    /// `model.py::Drawing.add_trip`.
    ///
    /// # Errors
    /// Empty words.
    pub fn add_trip(
        &mut self,
        text: &str,
        x: f64,
        y: f64,
    ) -> Result<String, crate::error::PnidError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(crate::error::PnidError::TripTextRequired);
        }
        let id = self.next_id("Trip");
        self.trips.push(Trip {
            id: id.clone(),
            text: text.to_string(),
            x,
            y,
            persistent_id: None,
            persistent_context: None,
        });
        Ok(id)
    }

    /// `model.py::Drawing.update_trip`.
    ///
    /// # Errors
    /// A missing trip, or empty words.
    pub fn update_trip(
        &mut self,
        id: &str,
        text: Option<&str>,
        x: Option<f64>,
        y: Option<f64>,
    ) -> Result<(), crate::error::PnidError> {
        let trip = self
            .trips
            .iter_mut()
            .find(|trip| trip.id == id)
            .ok_or_else(|| crate::error::PnidError::NoSuchTrip { id: id.to_string() })?;
        if let Some(text) = text {
            let text = text.trim();
            if text.is_empty() {
                return Err(crate::error::PnidError::TripTextRequired);
            }
            trip.text = text.to_string();
        }
        if let Some(x) = x {
            trip.x = x;
        }
        if let Some(y) = y {
            trip.y = y;
        }
        Ok(())
    }

    /// `model.py::Drawing.add_note`.
    ///
    /// # Errors
    /// Empty words or a text height outside 1.5–20 mm.
    pub fn add_note(
        &mut self,
        text: &str,
        x: f64,
        y: f64,
        number: Option<&str>,
        size: f64,
    ) -> Result<String, crate::error::PnidError> {
        let id = self.next_id("Note");
        self.notes.push(Note {
            id: id.clone(),
            text: String::new(),
            x,
            y,
            number: None,
            size: 3.0,
            about: Vec::new(),
            persistent_id: None,
            persistent_context: None,
        });
        self.update_note(
            &id,
            &NoteUpdate {
                text: Some(text.to_string()),
                number: number.map(str::to_string),
                size: Some(size),
                x: Some(x),
                y: Some(y),
                about: None,
            },
        )?;
        Ok(id)
    }

    /// `model.py::Drawing.update_note`.
    ///
    /// # Errors
    /// A missing note, empty words, an invalid height or an unknown target.
    pub fn update_note(
        &mut self,
        id: &str,
        update: &NoteUpdate,
    ) -> Result<(), crate::error::PnidError> {
        let known: BTreeSet<&str> = self
            .items
            .iter()
            .map(|item| item.id.as_str())
            .chain(self.pipes.iter().map(|pipe| pipe.id.as_str()))
            .chain(self.bubbles.iter().map(|bubble| bubble.id.as_str()))
            .collect();
        let note = self
            .notes
            .iter_mut()
            .find(|note| note.id == id)
            .ok_or_else(|| crate::error::PnidError::NoSuchNote { id: id.to_string() })?;
        if let Some(text) = &update.text {
            let text = text.replace("\r\n", "\n");
            let text = text.trim_matches('\n');
            if text.trim().is_empty() {
                return Err(crate::error::PnidError::NoteTextRequired);
            }
            note.text = text.to_string();
        }
        if let Some(number) = &update.number {
            note.number = if number.trim().is_empty() {
                None
            } else {
                Some(number.trim().to_string())
            };
        }
        if let Some(size) = update.size {
            if !(1.5..=20.0).contains(&size) {
                return Err(crate::error::PnidError::NoteSizeOutOfRange);
            }
            note.size = size;
        }
        if let Some(x) = update.x {
            note.x = x;
        }
        if let Some(y) = update.y {
            note.y = y;
        }
        if let Some(about) = &update.about {
            let mut unique = Vec::new();
            for target in about {
                if target.is_empty() || !known.contains(target.as_str()) {
                    continue;
                }
                if !unique.contains(target) {
                    unique.push(target.clone());
                }
            }
            note.about = unique;
        }
        Ok(())
    }

    /// `model.py::Drawing.point_on`: the point of a route nearest to `(x, y)`.
    #[must_use]
    pub fn point_on(&self, pipe: &Pipe, x: f64, y: f64) -> (f64, f64) {
        let route = self.route(pipe);
        let mut best: Option<(f64, f64, f64)> = None;
        for pair in route.windows(2) {
            let (ax, ay) = pair[0];
            let (bx, by) = pair[1];
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx * dx + dy * dy;
            let t = if length == 0.0 {
                0.0
            } else {
                (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0)
            };
            let (px, py) = (ax + t * dx, ay + t * dy);
            let gap = (px - x).hypot(py - y);
            if best.is_none_or(|(old, _, _)| gap < old) {
                best = Some((
                    gap,
                    (px * 100.0).round() / 100.0,
                    (py * 100.0).round() / 100.0,
                ));
            }
        }
        best.map_or((x, y), |(_, px, py)| (px, py))
    }

    #[must_use]
    pub fn actuator_of(&self, valve: &str) -> Option<String> {
        self.actuations
            .iter()
            .find(|actuation| actuation.valve == valve)
            .map(|actuation| actuation.actuator.clone())
    }

    /// An operated valve with no actuator yet (`model.py::can_actuate`).
    #[must_use]
    pub fn can_actuate(&self, valve: &str) -> bool {
        let Some(item) = self.get(valve) else {
            return false;
        };
        symbol::get(&item.dexpi_class).is_some_and(|spec| spec.operated)
            && self.actuator_of(valve).is_none()
    }

    /// `model.py::Drawing.actuate`: a controlled actuator on the valve's stem.
    ///
    /// # Errors
    /// A missing valve, or a symbol this document does not carry.
    pub fn actuate(
        &mut self,
        valve_id: &str,
        tag: Option<&str>,
    ) -> Result<String, crate::error::PnidError> {
        let (x, y, rotation) = {
            let valve = self
                .get(valve_id)
                .ok_or_else(|| crate::error::PnidError::NoSuchItem {
                    id: valve_id.to_string(),
                })?;
            (valve.x, valve.y, valve.rotation)
        };
        let (ox, oy) = symbol::rotate_point(0.0, 13.5, rotation);
        let actuator = self.place(
            "ControlledActuator",
            round3(x + ox),
            round3(y + oy),
            tag,
            rotation,
        )?;
        let id = actuator.id.clone();
        self.actuations.push(Actuation {
            actuator: id.clone(),
            valve: valve_id.to_string(),
        });
        Ok(id)
    }

    /// `model.py::Drawing.make_control_valve`.
    ///
    /// # Errors
    /// A valve that is not operated, already driven, or a busy actuator.
    pub fn make_control_valve(
        &mut self,
        valve_id: &str,
        actuator_id: Option<&str>,
    ) -> Result<String, crate::error::PnidError> {
        if !self.can_actuate(valve_id) {
            return Err(crate::error::PnidError::NotOperableValve {
                id: valve_id.to_string(),
            });
        }
        let valve_tag = self.get(valve_id).and_then(|valve| valve.tag.clone());
        let tag = valve_tag.map(|tag| format!("{tag}-YC"));
        let Some(actuator_id) = actuator_id else {
            return self.actuate(valve_id, tag.as_deref());
        };
        if self
            .actuations
            .iter()
            .any(|actuation| actuation.actuator == actuator_id)
        {
            return Err(crate::error::PnidError::NotOperableValve {
                id: actuator_id.to_string(),
            });
        }
        let (x, y, rotation) = {
            let valve = self
                .get(valve_id)
                .ok_or_else(|| crate::error::PnidError::NoSuchItem {
                    id: valve_id.to_string(),
                })?;
            (valve.x, valve.y, valve.rotation)
        };
        let (ox, oy) = symbol::rotate_point(0.0, 13.5, rotation);
        {
            let actuator = self
                .items
                .iter_mut()
                .find(|item| item.id == actuator_id)
                .ok_or_else(|| crate::error::PnidError::NoSuchItem {
                    id: actuator_id.to_string(),
                })?;
            if actuator.kind != SymbolKind::Actuator {
                return Err(crate::error::PnidError::NotOperableValve {
                    id: actuator_id.to_string(),
                });
            }
            actuator.x = round3(x + ox);
            actuator.y = round3(y + oy);
            actuator.rotation = rotation;
            if actuator.tag.is_none() {
                actuator.tag = tag.clone();
                actuator
                    .attrs
                    .insert("Ident".to_string(), tag.clone().unwrap_or_default());
            }
        }
        self.actuations.push(Actuation {
            actuator: actuator_id.to_string(),
            valve: valve_id.to_string(),
        });
        Ok(actuator_id.to_string())
    }

    /// The nearest operated valve without an actuator (`model.py::nearest_free_valve`).
    #[must_use]
    pub fn nearest_free_valve(&self, x: f64, y: f64, within: f64) -> Option<String> {
        let mut best: Option<(f64, String)> = None;
        for item in &self.items {
            if item.kind != SymbolKind::PipingComponent || !self.can_actuate(&item.id) {
                continue;
            }
            let distance = (item.x - x).hypot(item.y - y);
            if distance > within {
                continue;
            }
            let candidate = (distance, item.id.clone());
            if best.as_ref().is_none_or(|current| {
                candidate.0 < current.0 || (candidate.0 == current.0 && candidate.1 < current.1)
            }) {
                best = Some(candidate);
            }
        }
        best.map(|(_, id)| id)
    }

    /// A renamed control valve's actuator follows (`model.py::_retag_actuator`).
    pub fn retag_actuator(&mut self, valve_id: &str, old: Option<&str>, new: Option<&str>) {
        let Some(actuator_id) = self.actuator_of(valve_id) else {
            return;
        };
        let expected = old.map(|tag| format!("{tag}-YC"));
        if let Some(actuator) = self.items.iter_mut().find(|item| item.id == actuator_id) {
            if actuator.tag.is_some() && actuator.tag != expected {
                return;
            }
            actuator.tag = new.map(|tag| format!("{tag}-YC"));
            actuator.attrs.insert(
                "Ident".to_string(),
                actuator.tag.clone().unwrap_or_default(),
            );
        }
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
        for bubble in &self.bubbles {
            note(&bubble.id);
        }
        for signal in &self.signals {
            note(&signal.id);
        }
        for trip in &self.trips {
            note(&trip.id);
        }
        for note_row in &self.notes {
            note(&note_row.id);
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

/// Python's `round(value, 1)`: ties go to even.
fn round1(value: f64) -> f64 {
    (value * 10.0).round_ties_even() / 10.0
}

fn swap_port(port: &str) -> String {
    match port {
        "in" => "out".to_string(),
        "out" => "in".to_string(),
        other => other.to_string(),
    }
}
