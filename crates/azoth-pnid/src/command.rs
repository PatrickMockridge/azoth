//! The edit vocabulary.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/server.py` and `openpnid/model.py` at OpenPnID
//! commit `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! A command is a structure edit and nothing more. The editor applies it to
//! the document and answers with the whole envelope; commands never say
//! whether the document is good. Undo and redo are session methods, not
//! commands, because a checkpoint is not a document.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::symbol::Side;

/// One edit, tagged by `command` on the wire.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Place {
        dexpi_class: String,
        x: f64,
        y: f64,
        #[serde(default)]
        tag: Option<String>,
        #[serde(default)]
        rotation: Option<f64>,
        #[serde(default)]
        mirrored: Option<bool>,
    },
    Move {
        item: String,
        x: f64,
        y: f64,
    },
    MoveMany {
        ids: Vec<String>,
        dx: f64,
        dy: f64,
    },
    Rotate {
        item: String,
        #[serde(default)]
        by: Option<f64>,
    },
    Mirror {
        item: String,
    },
    Delete {
        id: String,
    },
    DeleteMany {
        ids: Vec<String>,
    },
    Duplicate {
        ids: Vec<String>,
        #[serde(default)]
        dx: Option<f64>,
        #[serde(default)]
        dy: Option<f64>,
    },
    UpdateItem {
        item: String,
        #[serde(default)]
        tag: Option<String>,
        #[serde(default)]
        attrs: Option<BTreeMap<String, String>>,
    },
    UpdatePipe {
        pipe: String,
        #[serde(default)]
        set: BTreeMap<String, String>,
    },
    Connect {
        from_item: String,
        from_port: String,
        to_item: String,
        to_port: String,
        #[serde(default)]
        line_number: Option<String>,
        #[serde(default)]
        fluid_code: Option<String>,
        #[serde(default)]
        dn: Option<String>,
        #[serde(default)]
        piping_class: Option<String>,
        #[serde(default)]
        insulation: Option<String>,
        #[serde(default)]
        slope: Option<String>,
    },
    InsertOnPipe {
        pipe: String,
        x: f64,
        y: f64,
        #[serde(default)]
        dexpi_class: Option<String>,
        #[serde(default)]
        item: Option<String>,
        #[serde(default)]
        tag: Option<String>,
    },
    Branch {
        pipe: String,
        x: f64,
        y: f64,
        #[serde(default)]
        tag: Option<String>,
    },
    SetRoute {
        pipe: String,
        #[serde(default)]
        points: Option<Vec<[f64; 2]>>,
    },
    Reverse {
        id: String,
    },
    AlignFlow,
    Batch {
        changes: Vec<BatchChange>,
    },
    AddNozzle {
        item: String,
        name: String,
        side: Side,
        dx: f64,
        dy: f64,
        #[serde(default)]
        nozzle_class: Option<String>,
    },
    RemoveNozzle {
        item: String,
        name: String,
    },
    UpdateNozzle {
        item: String,
        name: String,
        #[serde(default)]
        sub_tag: Option<String>,
        #[serde(default)]
        nozzle_class: Option<String>,
    },
    SetTitleBlock {
        fields: BTreeMap<String, String>,
    },
    PullIn,
}

/// One row of a table edit, the shape `model.py::apply_batch` reads.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchChange {
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub set: BTreeMap<String, String>,
}
