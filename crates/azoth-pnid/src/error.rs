//! What the P&ID model refuses.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//!
//! A refusal names the field, the id or the version; the editor turns it into
//! a command result, and the wasm boundary turns it into one JS exception.

use thiserror::Error;

/// A document, a command or an export the model will not perform.
#[derive(Debug, Error)]
pub enum PnidError {
    #[error("the document schema is {found}; this crate writes {expected}")]
    SchemaVersion { found: u32, expected: u32 },
    #[error("the symbol library has no `{key}`")]
    UnknownSymbol { key: String },
    #[error("the title block has no field `{field}`")]
    UnknownTitleField { field: String },
    #[error("the drawing number cannot be empty")]
    EmptyDrawingNumber,
    #[error("tag `{tag}` is already on the sheet")]
    DuplicateTag { tag: String },
    #[error("the sheet has no `{id}`")]
    NoSuchItem { id: String },
    #[error("the sheet has no pipe `{id}`")]
    NoSuchPipe { id: String },
    #[error("`{id}` is not a piece of equipment, so it has no nozzles")]
    NotEquipment { id: String },
    #[error("`{item}` has no nozzle `{port}`")]
    NoSuchPort { item: String, port: String },
    #[error("`{item}` already has a nozzle `{port}`")]
    PortExists { item: String, port: String },
    #[error("`{item}.{port}` is piped; disconnect it before removing the nozzle")]
    PipedPort { item: String, port: String },
    #[error("the batch row names an unknown kind `{kind}`")]
    UnknownBatchKind { kind: String },
    #[error("`{id}` cannot be rotated")]
    NotRotatable { id: String },
    #[error("cannot connect `{item}.{port}` to itself")]
    SelfConnection { item: String, port: String },
    #[error("those two nozzles are already joined")]
    DuplicatePipe,
    #[error("`{class}` cannot be inserted into a line")]
    NotInsertable { class: String },
    #[error("`{id}` has no direction that can be turned")]
    NotReversible { id: String },
    #[error("the sheet has no balloon `{id}`")]
    NoSuchBubble { id: String },
    #[error("the sheet has no note `{id}`")]
    NoSuchNote { id: String },
    #[error("the sheet has no electrical action `{id}`")]
    NoSuchTrip { id: String },
    #[error("a balloon already has the tag `{id}`")]
    DuplicateBubble { id: String },
    #[error("an instrument needs a tag")]
    InstrumentTagRequired,
    #[error("an electrical action has to say what it stops")]
    TripTextRequired,
    #[error("a note cannot be empty")]
    NoteTextRequired,
    #[error("note text height must be between 1.5 and 20 mm")]
    NoteSizeOutOfRange,
    #[error("a signal starts at an instrument, interlock or incoming connector")]
    SignalSourceUnsupported,
    #[error("a signal ends at an instrument, interlock, action, valve or outgoing connector")]
    SignalTargetUnsupported,
    #[error("those two already have a signal line")]
    DuplicateSignal,
    #[error("`{id}` is not an operated valve, or already has an actuator")]
    NotOperableValve { id: String },
    #[error("`{id}` is not an off-page connector")]
    NotAnOffPageConnector { id: String },
    #[error("reading the Proteus file: {0}")]
    ProteusImport(String),
    #[error("reading the command: {0}")]
    Json(#[from] serde_json::Error),
    #[error("writing the DEXPI file: {0}")]
    Dexpi(#[from] azoth_dexpi::writer::WriteError),
    #[error("reading the document: {0}")]
    TomlRead(#[from] toml::de::Error),
    #[error("reading the set: {0}")]
    SetFile(String),
    #[error("writing the document: {0}")]
    TomlWrite(#[from] toml::ser::Error),
}
