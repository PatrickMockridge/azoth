//! The editing session: apply, undo, redo, and the whole envelope.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/server.py` (`_checkpoint`, `undo`, `redo`,
//! `UNDO_DEPTH`, the `/api/*` wrappers) and `openpnid/model.py` at OpenPnID
//! commit `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! **A command never rules on the document.** A command that names something
//! absent is a no-op and the checker's own issue is the answer; what is
//! refused is a command that cannot take effect (a duplicate tag, a nozzle on
//! a valve, a nozzle that still has a pipe). Undo is a snapshot, exactly like
//! OpenPnID's `_checkpoint`: a document this size clones cheaply and a
//! snapshot cannot invert a command incorrectly.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::command::{BatchChange, Command};
use crate::error::PnidError;
use crate::model::{Item, PnidDocument, Port};
use crate::projection::{self, DrawingView};
use crate::sheet;
use crate::symbol::{Side, SymbolKind};
use crate::tags;

/// Everything lands on the symbols' 2.5 mm grid (`server.py::GRID`).
pub const GRID: f64 = 2.5;
/// How many snapshots the session keeps (`server.py::UNDO_DEPTH`).
pub const UNDO_DEPTH: usize = 40;

/// One connectivity finding. The detail is English; the kind and the ids are
/// the comparison.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub kind: String,
    pub item: Option<String>,
    pub port: Option<String>,
    pub detail: String,
}

/// What the session can undo and redo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct History {
    pub undo: usize,
    pub redo: usize,
}

/// Small counts a top bar reads without walking the document.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Counts {
    pub items: usize,
    pub pipes: usize,
    pub open_ports: usize,
}

/// What a delete took with it (`model.py::_remove`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Removed {
    pub items: Vec<String>,
    pub pipes: Vec<String>,
    pub relations: Vec<String>,
    pub actuations: Vec<String>,
    pub bubbles: Vec<String>,
    pub notes: Vec<String>,
    pub signals: Vec<String>,
    pub trips: Vec<String>,
}

/// What one command did, for the UI's toast and the capture comparison.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Outcome {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed: Option<Removed>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub duplicated: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub turned: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal: Option<String>,
}

/// The answer to every call: the document, the drawing, the issues and the
/// history, all from one reading.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Envelope {
    pub ok: bool,
    pub document: String,
    pub drawing: DrawingView,
    pub issues: Vec<Issue>,
    pub history: History,
    pub counts: Counts,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
}

/// One live P&ID, with its snapshot stack.
#[derive(Debug, Clone)]
pub struct Editor {
    document: PnidDocument,
    undo: Vec<PnidDocument>,
    redo: Vec<PnidDocument>,
}

impl Editor {
    #[must_use]
    pub fn blank() -> Self {
        Self {
            document: PnidDocument::blank(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Open a native TOML document.
    ///
    /// # Errors
    /// A document this schema cannot read.
    pub fn open(text: &str) -> Result<Self, PnidError> {
        Ok(Self {
            document: PnidDocument::open(text)?,
            undo: Vec::new(),
            redo: Vec::new(),
        })
    }

    #[must_use]
    pub fn document(&self) -> &PnidDocument {
        &self.document
    }

    /// Apply one command from its JSON.
    ///
    /// # Errors
    /// A command that is not one, or a refusal from the document.
    pub fn apply_json(&mut self, json: &str) -> Result<Envelope, PnidError> {
        let command: Command = serde_json::from_str(json)?;
        self.apply(&command)
    }

    /// Apply one command and answer with the envelope it left.
    ///
    /// # Errors
    /// A command that cannot take effect. The document is unchanged then.
    pub fn apply(&mut self, command: &Command) -> Result<Envelope, PnidError> {
        let snapshot = self.document.clone();
        match self.apply_inner(command) {
            Ok(outcome) => {
                if self.document != snapshot {
                    self.undo.push(snapshot);
                    if self.undo.len() > UNDO_DEPTH {
                        self.undo.remove(0);
                    }
                    self.redo.clear();
                }
                self.envelope(Some(outcome))
            }
            Err(error) => {
                self.document = snapshot;
                Err(error)
            }
        }
    }

    /// Undo one checkpoint.
    ///
    /// # Errors
    /// A document that cannot be written; the snapshot itself cannot fail.
    pub fn undo(&mut self) -> Result<Envelope, PnidError> {
        let Some(previous) = self.undo.pop() else {
            return self.envelope(None);
        };
        self.redo
            .push(std::mem::replace(&mut self.document, previous));
        self.envelope(None)
    }

    /// Redo one checkpoint.
    ///
    /// # Errors
    /// A document that cannot be written; the snapshot itself cannot fail.
    pub fn redo(&mut self) -> Result<Envelope, PnidError> {
        let Some(next) = self.redo.pop() else {
            return self.envelope(None);
        };
        self.undo.push(std::mem::replace(&mut self.document, next));
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.envelope(None)
    }

    /// The envelope as it stands.
    ///
    /// # Errors
    /// A document that cannot be written.
    pub fn envelope(&self, outcome: Option<Outcome>) -> Result<Envelope, PnidError> {
        let issues = self.issues();
        Ok(Envelope {
            ok: true,
            document: self.document.to_toml()?,
            drawing: projection::project(&self.document),
            counts: Counts {
                items: self.document.items.len(),
                pipes: self.document.pipes.len(),
                open_ports: issues
                    .iter()
                    .filter(|issue| issue.kind == "open_port")
                    .count(),
            },
            issues,
            history: History {
                undo: self.undo.len(),
                redo: self.redo.len(),
            },
            outcome,
        })
    }

    /// The connectivity findings the first tranche carries.
    #[must_use]
    pub fn issues(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        for item in &self.document.items {
            if item.x < 0.0
                || item.x > self.document.width
                || item.y < 0.0
                || item.y > self.document.height
            {
                issues.push(Issue {
                    kind: "off_sheet".to_string(),
                    item: Some(item.id.clone()),
                    port: None,
                    detail: format!(
                        "{} is off the paper",
                        item.tag.as_deref().unwrap_or(item.id.as_str())
                    ),
                });
            }
            for port in &item.ports {
                let connected = self.document.pipes.iter().any(|pipe| {
                    (pipe.from_item == item.id && pipe.from_port == port.name)
                        || (pipe.to_item == item.id && pipe.to_port == port.name)
                });
                if !connected {
                    issues.push(Issue {
                        kind: "open_port".to_string(),
                        item: Some(item.id.clone()),
                        port: Some(port.name.clone()),
                        detail: format!(
                            "{}.{} is not connected",
                            item.tag.as_deref().unwrap_or(item.id.as_str()),
                            port.name
                        ),
                    });
                }
            }
        }
        issues
    }

    fn apply_inner(&mut self, command: &Command) -> Result<Outcome, PnidError> {
        match command {
            Command::Place {
                dexpi_class,
                x,
                y,
                tag,
                rotation,
                mirrored,
                actuated,
            } => {
                let tag = tag.as_deref().unwrap_or("").trim().to_string();
                if !tag.is_empty() && tags::taken(&self.document, &tag, None).is_some() {
                    return Err(PnidError::DuplicateTag { tag });
                }
                let actuated = actuated.unwrap_or(false);
                let tag = if tag.is_empty() {
                    tags::next_tag(&self.document, dexpi_class, actuated)
                } else {
                    Some(tag)
                };
                let (x, y) = (snap(*x), snap(*y));
                let item = self.document.place(
                    dexpi_class,
                    x,
                    y,
                    tag.as_deref(),
                    rotation.unwrap_or(0.0),
                )?;
                item.mirrored = mirrored.unwrap_or(false);
                let id = item.id.clone();
                let kind = item.kind;
                let (px, py) = (item.x, item.y);
                if kind == SymbolKind::Actuator {
                    if let Some(valve) = self.document.nearest_free_valve(px, py, 20.0) {
                        self.document.make_control_valve(&valve, Some(&id))?;
                    }
                }
                if actuated && self.document.can_actuate(&id) {
                    self.document.make_control_valve(&id, None)?;
                }
                Ok(Outcome {
                    placed: Some(id),
                    tag,
                    ..Outcome::default()
                })
            }
            Command::Move { item, x, y } => {
                let (x, y) = on_sheet(&self.document, snap(*x), snap(*y));
                let mut moved = Vec::new();
                let shift = self
                    .document
                    .items
                    .iter_mut()
                    .find(|i| i.id == *item)
                    .map(|found| {
                        let shift = (x - found.x, y - found.y);
                        found.x = x;
                        found.y = y;
                        moved.push(found.id.clone());
                        (found.id.clone(), shift)
                    });
                if let Some((id, (dx, dy))) = shift {
                    let actuations = self.document.actuations.clone();
                    for actuation in actuations {
                        if actuation.valve == id {
                            if let Some(actuator) = self
                                .document
                                .items
                                .iter_mut()
                                .find(|i| i.id == actuation.actuator)
                            {
                                actuator.x += dx;
                                actuator.y += dy;
                            }
                        }
                    }
                }
                Ok(Outcome {
                    moved,
                    ..Outcome::default()
                })
            }
            Command::MoveMany { ids, dx, dy } => {
                let (dx, dy) = keep_on_sheet(&self.document, ids, *dx, *dy);
                let mut moved = Vec::new();
                for id in ids {
                    if let Some(item) = self.document.items.iter_mut().find(|i| i.id == *id) {
                        item.x += dx;
                        item.y += dy;
                        moved.push(item.id.clone());
                    }
                }
                let chosen: BTreeSet<&str> = moved.iter().map(String::as_str).collect();
                let actuations = self.document.actuations.clone();
                for actuation in actuations {
                    if chosen.contains(actuation.valve.as_str()) {
                        if let Some(actuator) = self
                            .document
                            .items
                            .iter_mut()
                            .find(|i| i.id == actuation.actuator)
                        {
                            actuator.x += dx;
                            actuator.y += dy;
                        }
                    }
                }
                Ok(Outcome {
                    moved,
                    ..Outcome::default()
                })
            }
            Command::Rotate { item, by } => {
                let by = by.unwrap_or(90.0);
                let turned = {
                    let found = self
                        .document
                        .items
                        .iter_mut()
                        .find(|i| i.id == *item)
                        .ok_or_else(|| PnidError::NoSuchItem { id: item.clone() })?;
                    if found.kind == SymbolKind::Annotation {
                        return Err(PnidError::NotRotatable { id: item.clone() });
                    }
                    found.rotation = (found.rotation + by).rem_euclid(360.0);
                    (found.id.clone(), found.x, found.y)
                };
                let (id, centre_x, centre_y) = turned;
                let actuations = self.document.actuations.clone();
                for actuation in actuations {
                    if actuation.valve == id {
                        if let Some(actuator) = self
                            .document
                            .items
                            .iter_mut()
                            .find(|i| i.id == actuation.actuator)
                        {
                            let (ox, oy) = crate::symbol::rotate_point(
                                actuator.x - centre_x,
                                actuator.y - centre_y,
                                by,
                            );
                            actuator.x = (centre_x + ox * 1000.0).round() / 1000.0;
                            actuator.y = (centre_y + oy * 1000.0).round() / 1000.0;
                            actuator.rotation = (actuator.rotation + by).rem_euclid(360.0);
                        }
                    }
                }
                Ok(Outcome {
                    turned: vec![id],
                    ..Outcome::default()
                })
            }
            Command::Mirror { item } => {
                let found = self
                    .document
                    .items
                    .iter_mut()
                    .find(|i| i.id == *item)
                    .ok_or_else(|| PnidError::NoSuchItem { id: item.clone() })?;
                found.mirrored = !found.mirrored;
                Ok(Outcome {
                    mirrored: Some(found.mirrored),
                    ..Outcome::default()
                })
            }
            Command::Delete { id } => {
                let removed = self.remove_item(id);
                Ok(Outcome {
                    removed: Some(removed),
                    ..Outcome::default()
                })
            }
            Command::DeleteMany { ids } => {
                let mut removed = Removed::default();
                for id in ids {
                    merge_removed(&mut removed, self.remove_item(id));
                }
                Ok(Outcome {
                    removed: Some(removed),
                    ..Outcome::default()
                })
            }
            Command::Duplicate { ids, dx, dy } => {
                let placed = self.duplicate(ids, dx.unwrap_or(20.0), dy.unwrap_or(-20.0))?;
                Ok(Outcome {
                    duplicated: placed,
                    ..Outcome::default()
                })
            }
            Command::UpdateItem { item, tag, attrs } => {
                self.update_item(item, tag.as_deref(), attrs.as_ref())?;
                Ok(Outcome::default())
            }
            Command::UpdatePipe { pipe, set } => {
                self.update_pipe(pipe, set)?;
                Ok(Outcome::default())
            }
            Command::Connect {
                from_item,
                from_port,
                to_item,
                to_port,
                line_number,
                fluid_code,
                dn,
                piping_class,
                insulation,
                slope,
            } => {
                let options = crate::model::ConnectOptions {
                    line_number: line_number.clone(),
                    fluid_code: fluid_code.clone(),
                    dn: dn.clone(),
                    piping_class: piping_class.clone(),
                    insulation: insulation.clone(),
                    slope: slope.clone(),
                    follow_flow: true,
                };
                self.document
                    .connect(from_item, from_port, to_item, to_port, &options)?;
                Ok(Outcome::default())
            }
            Command::InsertOnPipe {
                pipe,
                x,
                y,
                dexpi_class,
                item,
                tag,
                actuated,
            } => {
                let tag = tag.as_deref().unwrap_or("").trim().to_string();
                if !tag.is_empty() && tags::taken(&self.document, &tag, None).is_some() {
                    return Err(PnidError::DuplicateTag { tag });
                }
                let class = match (dexpi_class, item) {
                    (Some(class), _) => class.clone(),
                    (None, Some(id)) => self
                        .document
                        .get(id)
                        .map(|item| item.dexpi_class.clone())
                        .ok_or_else(|| PnidError::NoSuchItem { id: id.clone() })?,
                    (None, None) => {
                        return Err(PnidError::NotInsertable {
                            class: String::new(),
                        });
                    }
                };
                let actuated = actuated.unwrap_or(false);
                let tag = if tag.is_empty() && item.is_none() {
                    tags::next_tag(&self.document, &class, actuated)
                } else if tag.is_empty() {
                    None
                } else {
                    Some(tag)
                };
                let (placed, _) = self.document.insert_on_pipe(
                    pipe,
                    &class,
                    *x,
                    *y,
                    tag.as_deref(),
                    item.as_deref(),
                )?;
                if actuated && self.document.can_actuate(&placed) {
                    self.document.make_control_valve(&placed, None)?;
                }
                Ok(Outcome {
                    placed: Some(placed),
                    tag,
                    ..Outcome::default()
                })
            }
            Command::Branch { pipe, x, y, tag } => {
                let tag = tag.as_deref().unwrap_or("").trim().to_string();
                if !tag.is_empty() && tags::taken(&self.document, &tag, None).is_some() {
                    return Err(PnidError::DuplicateTag { tag });
                }
                let tag = if tag.is_empty() {
                    tags::next_tag(&self.document, "PipeTee", false)
                } else {
                    Some(tag)
                };
                let (placed, ports) =
                    self.document
                        .branch_from_pipe(pipe, *x, *y, tag.as_deref())?;
                Ok(Outcome {
                    placed: Some(placed),
                    tag,
                    ports,
                    ..Outcome::default()
                })
            }
            Command::SetRoute { pipe, points } => {
                if !self.document.pipes.iter().any(|found| found.id == *pipe) {
                    return Err(PnidError::NoSuchPipe { id: pipe.clone() });
                }
                let route_points = points.as_ref().map(|points| {
                    points
                        .iter()
                        .map(|point| [snap(point[0]), snap(point[1])])
                        .collect::<Vec<_>>()
                });
                let anchor = route_points.as_ref().map(|_| {
                    let found = self
                        .document
                        .pipes
                        .iter()
                        .find(|found| found.id == *pipe)
                        .expect("just checked");
                    let endpoints = self.document.endpoints(found);
                    [
                        [endpoints.0.0, endpoints.0.1],
                        [endpoints.1.0, endpoints.1.1],
                    ]
                });
                let found = self
                    .document
                    .pipes
                    .iter_mut()
                    .find(|found| found.id == *pipe)
                    .expect("just checked");
                found.route_points = route_points;
                found.route_anchor = anchor;
                Ok(Outcome::default())
            }
            Command::Reverse { id } => {
                let turned = self.document.reverse(id)?;
                Ok(Outcome {
                    turned,
                    ..Outcome::default()
                })
            }
            Command::AlignFlow => {
                let turned = self.document.align_to_flow();
                Ok(Outcome {
                    turned,
                    ..Outcome::default()
                })
            }
            Command::Batch { changes } => {
                for change in changes {
                    self.apply_batch(change)?;
                }
                Ok(Outcome::default())
            }
            Command::AddNozzle {
                item,
                name,
                side,
                dx,
                dy,
                nozzle_class,
            } => {
                let port = self.add_nozzle(item, name, *side, *dx, *dy, nozzle_class.as_deref())?;
                Ok(Outcome {
                    ports: vec![port],
                    ..Outcome::default()
                })
            }
            Command::RemoveNozzle { item, name } => {
                self.remove_nozzle(item, name)?;
                Ok(Outcome::default())
            }
            Command::UpdateNozzle {
                item,
                name,
                sub_tag,
                nozzle_class,
            } => {
                let found = self
                    .document
                    .items
                    .iter_mut()
                    .find(|i| i.id == *item)
                    .ok_or_else(|| PnidError::NoSuchItem { id: item.clone() })?;
                let port = found
                    .ports
                    .iter_mut()
                    .find(|p| p.name == *name)
                    .ok_or_else(|| PnidError::NoSuchPort {
                        item: item.clone(),
                        port: name.clone(),
                    })?;
                if sub_tag.is_some() {
                    port.sub_tag = sub_tag.clone();
                }
                if nozzle_class.is_some() {
                    port.nozzle_class = nozzle_class.clone();
                }
                Ok(Outcome::default())
            }
            Command::SetTitleBlock { fields } => {
                self.document.set_title_block(fields)?;
                Ok(Outcome::default())
            }
            Command::PullIn => {
                let moved = self.pull_onto_sheet();
                Ok(Outcome {
                    moved,
                    ..Outcome::default()
                })
            }
            Command::AddBubble {
                tag,
                first,
                succ,
                x,
                y,
                attached_to,
                attached_port,
                modifier,
                signal_to,
                loop_id,
                panel,
                kind,
            } => {
                let location = if panel.unwrap_or(false) {
                    Some(crate::model::CENTRAL)
                } else {
                    None
                };
                let id = self.document.add_bubble(
                    tag,
                    first,
                    succ,
                    *x,
                    *y,
                    attached_to.as_deref(),
                    signal_to.as_deref(),
                    loop_id.as_deref(),
                    location,
                    attached_port.as_deref(),
                    modifier.as_deref(),
                    kind.as_deref(),
                )?;
                Ok(Outcome {
                    placed: Some(id),
                    ..Outcome::default()
                })
            }
            Command::UpdateBubble { bubble, set } => {
                self.document.update_bubble(bubble, set)?;
                Ok(Outcome::default())
            }
            Command::AddSignal { source, target } => {
                let signal = self.document.add_signal(source, target)?;
                Ok(Outcome {
                    signal,
                    ..Outcome::default()
                })
            }
            Command::AddTrip { text, x, y, from } => {
                let id = self.document.add_trip(text, *x, *y)?;
                if let Some(source) = from {
                    self.document.add_signal(source, &id)?;
                }
                Ok(Outcome {
                    placed: Some(id),
                    ..Outcome::default()
                })
            }
            Command::UpdateTrip { trip, text, x, y } => {
                self.document.update_trip(trip, text.as_deref(), *x, *y)?;
                Ok(Outcome::default())
            }
            Command::AddNote {
                text,
                x,
                y,
                number,
                size,
            } => {
                let id =
                    self.document
                        .add_note(text, *x, *y, number.as_deref(), size.unwrap_or(3.0))?;
                Ok(Outcome {
                    placed: Some(id),
                    ..Outcome::default()
                })
            }
            Command::UpdateNote { note, set } => {
                self.document.update_note(note, set)?;
                Ok(Outcome::default())
            }
            Command::Actuate { valve, actuator } => {
                let id = self
                    .document
                    .make_control_valve(valve, actuator.as_deref())?;
                Ok(Outcome {
                    placed: Some(id),
                    ..Outcome::default()
                })
            }
            Command::Wire {
                bubble,
                kind,
                pipe,
                item,
                port,
                x,
                y,
                target,
            } => {
                self.wire(
                    bubble,
                    kind,
                    pipe.as_deref(),
                    item.as_deref(),
                    port.as_deref(),
                    *x,
                    *y,
                    target.as_deref(),
                )?;
                Ok(Outcome::default())
            }
            Command::AddNozzleAt {
                item,
                x,
                y,
                nozzle_class,
            } => {
                let port = self.add_nozzle_at(item, *x, *y, nozzle_class.as_deref())?;
                Ok(Outcome {
                    ports: vec![port],
                    ..Outcome::default()
                })
            }
            Command::SetOffPage {
                item,
                number,
                ref_drawing,
                ref_connector,
                ref_item,
                linked_persistent,
            } => {
                let found = self
                    .document
                    .items
                    .iter_mut()
                    .find(|found| found.id == *item)
                    .ok_or_else(|| PnidError::NoSuchItem { id: item.clone() })?;
                if !found.dexpi_class.contains("OffPageConnector") {
                    return Err(PnidError::NotAnOffPageConnector { id: item.clone() });
                }
                found.off_page = Some(crate::model::OffPageRef {
                    number: number.clone(),
                    ref_drawing: ref_drawing.clone(),
                    ref_connector: ref_connector.clone(),
                    ref_item: ref_item.clone(),
                    linked_persistent: linked_persistent.clone(),
                });
                Ok(Outcome::default())
            }
        }
    }

    fn add_nozzle_at(
        &mut self,
        id: &str,
        x: f64,
        y: f64,
        nozzle_class: Option<&str>,
    ) -> Result<String, PnidError> {
        let item = self
            .document
            .get(id)
            .ok_or_else(|| PnidError::NoSuchItem { id: id.to_string() })?;
        if item.kind != SymbolKind::Equipment {
            return Err(PnidError::NotEquipment { id: id.to_string() });
        }
        let spec = crate::symbol::get(&item.dexpi_class)
            .ok_or_else(|| PnidError::NotEquipment { id: id.to_string() })?;
        let (mut lx, ly) = crate::symbol::rotate_point(x - item.x, y - item.y, -item.rotation);
        if item.mirrored {
            lx = -lx;
        }
        let bbox = spec.bbox();
        let grid = |value: f64, lo: f64, hi: f64| ((value / 2.5).round() * 2.5).clamp(lo, hi);
        let edges = [
            ("west", (lx - bbox.min_x).abs()),
            ("east", (lx - bbox.max_x).abs()),
            ("south", (ly - bbox.min_y).abs()),
            ("north", (ly - bbox.max_y).abs()),
        ];
        let side_name = edges
            .iter()
            .min_by(|left, right| {
                left.1
                    .partial_cmp(&right.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(side, _)| *side)
            .expect("four edges");
        let (side, dx, dy) = match side_name {
            "west" => (Side::West, bbox.min_x, grid(ly, bbox.min_y, bbox.max_y)),
            "east" => (Side::East, bbox.max_x, grid(ly, bbox.min_y, bbox.max_y)),
            "south" => (Side::South, grid(lx, bbox.min_x, bbox.max_x), bbox.min_y),
            _ => (Side::North, grid(lx, bbox.min_x, bbox.max_x), bbox.max_y),
        };
        if item
            .ports
            .iter()
            .any(|port| (port.dx - dx).abs() < 1.0 && (port.dy - dy).abs() < 1.0)
        {
            return Err(PnidError::PortExists {
                item: id.to_string(),
                port: String::new(),
            });
        }
        let names: BTreeSet<String> = item
            .ports
            .iter()
            .flat_map(|port| {
                let mut names = vec![port.name.clone()];
                if let Some(sub_tag) = &port.sub_tag {
                    names.push(sub_tag.clone());
                }
                names
            })
            .collect();
        let mut number = 1;
        while names.contains(&format!("N{number}")) || names.contains(&format!("n{number}")) {
            number += 1;
        }
        let name = format!("n{number}");
        self.add_nozzle(id, &name, side, dx, dy, nozzle_class)?;
        if let Some(found) = self
            .document
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .and_then(|item| item.ports.iter_mut().find(|port| port.name == name))
        {
            found.sub_tag = Some(format!("N{number}"));
        }
        Ok(name)
    }

    fn wire(
        &mut self,
        bubble: &str,
        kind: &str,
        pipe: Option<&str>,
        item: Option<&str>,
        port: Option<&str>,
        x: Option<f64>,
        y: Option<f64>,
        target: Option<&str>,
    ) -> Result<(), PnidError> {
        let found = self
            .document
            .bubble(bubble)
            .ok_or_else(|| PnidError::NoSuchBubble {
                id: bubble.to_string(),
            })?;
        let (interlock, signal_to) = (found.interlock(), found.signal_to.clone());
        match kind {
            "measure" if pipe.is_some() => {
                let pipe_id = pipe.expect("just matched").to_string();
                if !self.document.pipes.iter().any(|pipe| pipe.id == pipe_id) {
                    return Err(PnidError::NoSuchPipe { id: pipe_id });
                }
                self.document.update_bubble(
                    bubble,
                    &crate::model::BubbleUpdate {
                        attached_to: Some(pipe_id.clone()),
                        ..crate::model::BubbleUpdate::default()
                    },
                )?;
                if let Some(x) = x {
                    if let Some(y) = y {
                        let pipe = self
                            .document
                            .pipes
                            .iter()
                            .find(|pipe| pipe.id == pipe_id)
                            .expect("just checked");
                        let tap = self.document.point_on(pipe, x, y);
                        if let Some(index) = self
                            .document
                            .bubbles
                            .iter()
                            .position(|found| found.id == bubble)
                        {
                            self.document.bubbles[index].tap = Some([tap.0, tap.1]);
                        }
                    }
                }
            }
            "measure" => {
                let item_id = item.unwrap_or("").to_string();
                let item = self
                    .document
                    .get(&item_id)
                    .ok_or_else(|| PnidError::NoSuchItem {
                        id: item_id.clone(),
                    })?;
                let port = if item.kind == SymbolKind::Equipment {
                    port.map(str::to_string)
                } else {
                    None
                };
                if let Some(port) = &port {
                    if item.port(port).is_none() {
                        return Err(PnidError::NoSuchPort {
                            item: item_id,
                            port: port.clone(),
                        });
                    }
                }
                self.document.update_bubble(
                    bubble,
                    &crate::model::BubbleUpdate {
                        attached_to: Some(item_id),
                        attached_port: Some(port.unwrap_or_default()),
                        ..crate::model::BubbleUpdate::default()
                    },
                )?;
            }
            "signal" => {
                let item_id = item.unwrap_or("").to_string();
                if self.document.get(&item_id).is_none() {
                    return Err(PnidError::NoSuchItem { id: item_id });
                }
                let valve = self
                    .document
                    .actuations
                    .iter()
                    .find(|actuation| actuation.actuator == item_id)
                    .map_or_else(|| item_id.clone(), |actuation| actuation.valve.clone());
                if self.document.actuator_of(&valve).is_none() && !self.document.can_actuate(&valve)
                {
                    return Err(PnidError::NotOperableValve { id: valve });
                }
                if interlock && signal_to.is_some() && signal_to.as_deref() != Some(&valve) {
                    self.document.add_signal(bubble, &valve)?;
                } else {
                    if self.document.actuator_of(&valve).is_none() {
                        self.document.make_control_valve(&valve, None)?;
                    }
                    self.document.update_bubble(
                        bubble,
                        &crate::model::BubbleUpdate {
                            signal_to: Some(valve),
                            ..crate::model::BubbleUpdate::default()
                        },
                    )?;
                }
            }
            "link" => {
                let other = target.unwrap_or("").to_string();
                let incoming = self.document.items.iter().any(|item| {
                    item.id == other && item.dexpi_class == "FlowInSignalOffPageConnector"
                });
                if incoming {
                    self.document.add_signal(&other, bubble)?;
                } else {
                    self.document.add_signal(bubble, &other)?;
                }
            }
            _ => {
                return Err(PnidError::SignalTargetUnsupported);
            }
        }
        Ok(())
    }

    fn remove_item(&mut self, id: &str) -> Removed {
        let mut removed = Removed::default();
        if let Some(pipe) = self.document.pipes.iter().find(|pipe| pipe.id == id) {
            let pipe_id = pipe.id.clone();
            for bubble in &mut self.document.bubbles {
                if bubble.attached_to.as_deref() == Some(pipe_id.as_str()) {
                    bubble.attached_to = None;
                    bubble.tap = None;
                }
            }
            self.document.pipes.retain(|pipe| pipe.id != pipe_id);
            removed.pipes.push(pipe_id);
            return removed;
        }
        if self.document.bubbles.iter().any(|bubble| bubble.id == id) {
            self.document.bubbles.retain(|bubble| bubble.id != id);
            removed.bubbles.push(id.to_string());
            self.document.signals.retain(|signal| {
                if signal.source == id || signal.target == id {
                    removed.signals.push(signal.id.clone());
                    false
                } else {
                    true
                }
            });
            return removed;
        }
        if self.document.notes.iter().any(|note| note.id == id) {
            self.document.notes.retain(|note| note.id != id);
            removed.notes.push(id.to_string());
            return removed;
        }
        if self.document.signals.iter().any(|signal| signal.id == id) {
            self.document.signals.retain(|signal| signal.id != id);
            removed.signals.push(id.to_string());
            return removed;
        }
        if let Some(owner) = id.strip_prefix("drive:") {
            if let Some(bubble) = self
                .document
                .bubbles
                .iter_mut()
                .find(|bubble| bubble.id == owner)
            {
                bubble.signal_to = None;
                removed.signals.push(id.to_string());
            }
            return removed;
        }
        if self.document.trips.iter().any(|trip| trip.id == id) {
            self.document.trips.retain(|trip| trip.id != id);
            removed.trips.push(id.to_string());
            self.document
                .signals
                .retain(|signal| signal.source != id && signal.target != id);
            return removed;
        }
        if !self.document.items.iter().any(|item| item.id == id) {
            return removed;
        }

        let actuators: Vec<String> = self
            .document
            .actuations
            .iter()
            .filter(|actuation| actuation.valve == id && actuation.actuator != id)
            .map(|actuation| actuation.actuator.clone())
            .collect();
        for actuator in actuators {
            merge_removed(&mut removed, self.remove_item(&actuator));
        }

        let pipes: Vec<String> = self
            .document
            .pipes
            .iter()
            .filter(|pipe| pipe.from_item == id || pipe.to_item == id)
            .map(|pipe| pipe.id.clone())
            .collect();
        for pipe_id in &pipes {
            if let Some(index) = self
                .document
                .bubbles
                .iter()
                .position(|bubble| bubble.attached_to.as_deref() == Some(pipe_id.as_str()))
            {
                self.document.bubbles[index].attached_to = None;
                self.document.bubbles[index].tap = None;
            }
        }
        self.document
            .pipes
            .retain(|pipe| pipe.from_item != id && pipe.to_item != id);
        removed.pipes.extend(pipes);

        for relation in &self.document.relations {
            if relation.owner == id || relation.target == id {
                removed.relations.push(format!(
                    "{}:{}->{}",
                    relation.kind, relation.owner, relation.target
                ));
            }
        }
        self.document
            .relations
            .retain(|relation| relation.owner != id && relation.target != id);
        for actuation in &self.document.actuations {
            if actuation.actuator == id || actuation.valve == id {
                removed
                    .actuations
                    .push(format!("{}->{}", actuation.actuator, actuation.valve));
            }
        }
        self.document
            .actuations
            .retain(|actuation| actuation.actuator != id && actuation.valve != id);
        for bubble in &mut self.document.bubbles {
            if bubble.attached_to.as_deref() == Some(id) {
                bubble.attached_to = None;
                bubble.attached_port = None;
                bubble.tap = None;
            }
            if bubble.signal_to.as_deref() == Some(id) {
                bubble.signal_to = None;
            }
        }
        self.document.signals.retain(|signal| {
            if signal.source == id || signal.target == id {
                removed.signals.push(signal.id.clone());
                false
            } else {
                true
            }
        });
        for note in &mut self.document.notes {
            note.about.retain(|target| target != id);
        }
        self.document.items.retain(|item| item.id != id);
        removed.items.push(id.to_string());
        removed
    }

    fn duplicate(&mut self, ids: &[String], dx: f64, dy: f64) -> Result<Vec<String>, PnidError> {
        let chosen: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
        let originals: Vec<Item> = self
            .document
            .items
            .iter()
            .filter(|item| chosen.contains(item.id.as_str()) && item.kind != SymbolKind::Actuator)
            .cloned()
            .collect();
        if originals.is_empty() {
            return Ok(Vec::new());
        }
        let mut placed = Vec::new();
        let mut renamed = BTreeMap::new();
        for original in originals {
            let tag = spare(original.tag.as_deref(), &self.document).or_else(|| {
                if original.tag.is_some() {
                    tags::next_tag(&self.document, &original.dexpi_class, false)
                } else {
                    None
                }
            });
            let copy = self.document.place(
                &original.dexpi_class,
                original.x + dx,
                original.y + dy,
                tag.as_deref(),
                original.rotation,
            )?;
            copy.mirrored = original.mirrored;
            copy.attrs = original.attrs.clone();
            copy.attrs.remove("Ident");
            if let Some(tag) = &tag {
                copy.attrs.insert("Ident".to_string(), tag.clone());
            }
            renamed.insert(original.id.clone(), copy.id.clone());
            placed.push(copy.id.clone());
        }
        let pipes: Vec<crate::model::Pipe> = self
            .document
            .pipes
            .iter()
            .filter(|pipe| {
                renamed.contains_key(&pipe.from_item) && renamed.contains_key(&pipe.to_item)
            })
            .cloned()
            .collect();
        for pipe in pipes {
            let mut copy = pipe;
            copy.id = self.document.next_id("PipingNetworkSystem");
            copy.from_item = renamed[&copy.from_item].clone();
            copy.to_item = renamed[&copy.to_item].clone();
            copy.route_points = None;
            copy.route_anchor = None;
            self.document.pipes.push(copy);
        }
        Ok(placed)
    }

    fn update_item(
        &mut self,
        id: &str,
        tag: Option<&str>,
        attrs: Option<&BTreeMap<String, String>>,
    ) -> Result<(), PnidError> {
        if let Some(tag) = tag {
            let trimmed = tag.trim();
            if !trimmed.is_empty() && tags::taken(&self.document, trimmed, Some(id)).is_some() {
                return Err(PnidError::DuplicateTag {
                    tag: trimmed.to_string(),
                });
            }
        }
        let mut retag = None;
        let found = self
            .document
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or_else(|| PnidError::NoSuchItem { id: id.to_string() })?;
        if let Some(tag) = tag {
            let tag = tag.trim();
            let old = found.tag.clone();
            let new = if tag.is_empty() {
                None
            } else {
                Some(tag.to_string())
            };
            if new != old {
                found.attrs.remove("TagNote");
                found.tag = new.clone();
                retag = Some((old, new));
            }
            found.attrs.insert("Ident".to_string(), tag.to_string());
        }
        if let Some(attrs) = attrs {
            for (key, value) in attrs {
                found.attrs.insert(key.clone(), value.clone());
            }
        }
        if let Some((old, new)) = retag {
            self.document
                .retag_actuator(id, old.as_deref(), new.as_deref());
        }
        Ok(())
    }

    fn update_pipe(&mut self, id: &str, set: &BTreeMap<String, String>) -> Result<(), PnidError> {
        let found = self
            .document
            .pipes
            .iter_mut()
            .find(|pipe| pipe.id == id)
            .ok_or_else(|| PnidError::NoSuchPipe { id: id.to_string() })?;
        for (key, value) in set {
            let value = if value.trim().is_empty() {
                None
            } else {
                Some(value.clone())
            };
            match key.as_str() {
                "line_number" => found.line_number = value,
                "fluid_code" => found.fluid_code = value,
                "dn" => found.dn = value,
                "piping_class" => found.piping_class = value,
                "insulation" => found.insulation = value,
                "slope" => found.slope = value,
                "material" => found.material = value,
                "design_p" => found.design_p = value,
                "design_t" => found.design_t = value,
                _ => {}
            }
        }
        Ok(())
    }

    fn apply_batch(&mut self, change: &BatchChange) -> Result<(), PnidError> {
        match change.kind.as_str() {
            "item" => {
                let tag = change.set.get("tag").map(String::as_str);
                let attrs: BTreeMap<String, String> = change
                    .set
                    .iter()
                    .filter(|(key, _)| key.as_str() != "tag")
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
                self.update_item(&change.id, tag, Some(&attrs))
            }
            "pipe" => self.update_pipe(&change.id, &change.set),
            "bubble" => {
                let set = &change.set;
                let update = crate::model::BubbleUpdate {
                    attached_to: set.get("attached_to").cloned(),
                    signal_to: set.get("signal_to").cloned(),
                    attached_port: set.get("attached_port").cloned(),
                    kind: set.get("kind").cloned(),
                    voting: set.get("voting").cloned(),
                    sil: set.get("sil").cloned(),
                    tag: set.get("tag").cloned(),
                    first: set.get("first").cloned(),
                    succ: set.get("succ").cloned(),
                    loop_id: set.get("loop").cloned(),
                    sensor_tag: set.get("sensor_tag").cloned(),
                    actuator_tag: set.get("actuator_tag").cloned(),
                    modifier: set.get("modifier").cloned(),
                    location: set.get("location").cloned(),
                    x: set.get("x").and_then(|value| value.parse().ok()),
                    y: set.get("y").and_then(|value| value.parse().ok()),
                };
                self.document.update_bubble(&change.id, &update)
            }
            other => Err(PnidError::UnknownBatchKind {
                kind: other.to_string(),
            }),
        }
    }

    fn add_nozzle(
        &mut self,
        id: &str,
        name: &str,
        side: Side,
        dx: f64,
        dy: f64,
        nozzle_class: Option<&str>,
    ) -> Result<String, PnidError> {
        let item = self
            .document
            .items
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| PnidError::NoSuchItem { id: id.to_string() })?;
        if item.kind != SymbolKind::Equipment {
            return Err(PnidError::NotEquipment { id: id.to_string() });
        }
        if item.ports.iter().any(|port| port.name == name) {
            return Err(PnidError::PortExists {
                item: id.to_string(),
                port: name.to_string(),
            });
        }
        let nozzle_id = self.document.next_id("Nozzle");
        let item = self
            .document
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .expect("just found");
        item.ports.push(Port {
            name: name.to_string(),
            side,
            dx,
            dy,
            nozzle_id,
            chamber_id: None,
            sub_tag: Some(name.to_uppercase()),
            nozzle_class: Some(nozzle_class.unwrap_or("InstrumentNozzle").to_string()),
            attrs: BTreeMap::new(),
            node_attrs: BTreeMap::new(),
        });
        Ok(name.to_string())
    }

    fn remove_nozzle(&mut self, id: &str, name: &str) -> Result<(), PnidError> {
        let item = self
            .document
            .items
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| PnidError::NoSuchItem { id: id.to_string() })?;
        if !item.ports.iter().any(|port| port.name == name) {
            return Err(PnidError::NoSuchPort {
                item: id.to_string(),
                port: name.to_string(),
            });
        }
        let piped = self.document.pipes.iter().any(|pipe| {
            (pipe.from_item == id && pipe.from_port == name)
                || (pipe.to_item == id && pipe.to_port == name)
        });
        if piped {
            return Err(PnidError::PipedPort {
                item: id.to_string(),
                port: name.to_string(),
            });
        }
        let item = self
            .document
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .expect("just found");
        item.ports.retain(|port| port.name != name);
        Ok(())
    }

    fn pull_onto_sheet(&mut self) -> Vec<String> {
        let mut moves = Vec::new();
        for (index, item) in self.document.items.iter().enumerate() {
            if item.x < 0.0
                || item.x > self.document.width
                || item.y < 0.0
                || item.y > self.document.height
            {
                let (x, y) = on_sheet(&self.document, item.x, item.y);
                moves.push((index, x, y, item.id.clone()));
            }
        }
        let mut moved = Vec::new();
        for (index, x, y, id) in moves {
            self.document.items[index].x = x;
            self.document.items[index].y = y;
            moved.push(id);
        }
        moved
    }
}

/// Python's `round` for the grid: ties go to even, which is what the 2.5 mm
/// grid and `server.py::_snap` use.
fn snap(value: f64) -> f64 {
    (value / GRID).round_ties_even() * GRID
}

/// Where a point dropped outside the frame lands (`model.py::on_sheet`).
fn on_sheet(document: &PnidDocument, x: f64, y: f64) -> (f64, f64) {
    let (fx, fy, fw, fh) = sheet::inner_frame(document.width, document.height);
    if fx <= x && x <= fx + fw && fy <= y && y <= fy + fh {
        return (x, y);
    }
    let pad = sheet::ZONE_BAND + 5.0;
    let x = x.clamp(fx + pad, fx + fw - pad);
    let mut y = y.clamp(fy + pad, fy + fh - pad);
    let (tx, ty, _, th) =
        sheet::title_block_box(document.width, document.height, &document.title_block);
    if x > tx - 5.0 && y < ty + th + 5.0 {
        y = ty + th + 10.0;
    }
    (x, y)
}

/// A shift cut short where it would take a chosen item out of the frame.
fn keep_on_sheet(document: &PnidDocument, ids: &[String], mut dx: f64, mut dy: f64) -> (f64, f64) {
    let (fx, fy, fw, fh) = sheet::inner_frame(document.width, document.height);
    let chosen: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    for item in &document.items {
        let inside = chosen.contains(item.id.as_str())
            && fx <= item.x
            && item.x <= fx + fw
            && fy <= item.y
            && item.y <= fy + fh;
        if !inside {
            continue;
        }
        dx = dx.clamp(fx - item.x, fx + fw - item.x);
        dy = dy.clamp(fy - item.y, fy + fh - item.y);
    }
    (dx, dy)
}

/// `model.py::_spare`: a tag ending in a letter after its number names a
/// spare set, and a copy takes the next free letter.
fn spare(tag: Option<&str>, document: &PnidDocument) -> Option<String> {
    let tag = tag?;
    let (base, last) = tag.split_at(tag.char_indices().next_back()?.0);
    if !last.chars().next()?.is_ascii_uppercase() || !base.chars().next_back()?.is_ascii_digit() {
        return None;
    }
    let taken: BTreeSet<&str> = document
        .items
        .iter()
        .filter_map(|i| i.tag.as_deref())
        .collect();
    ('A'..='Z')
        .filter(|letter| *letter > last.chars().next().unwrap())
        .map(|letter| format!("{base}{letter}"))
        .find(|candidate| !taken.contains(candidate.as_str()))
}

fn merge_removed(into: &mut Removed, other: Removed) {
    into.items.extend(other.items);
    into.pipes.extend(other.pipes);
    into.relations.extend(other.relations);
    into.actuations.extend(other.actuations);
    into.bubbles.extend(other.bubbles);
    into.notes.extend(other.notes);
    into.signals.extend(other.signals);
    into.trips.extend(other.trips);
}
