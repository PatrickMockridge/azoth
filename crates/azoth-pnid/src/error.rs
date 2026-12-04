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
    #[error("reading the document: {0}")]
    TomlRead(#[from] toml::de::Error),
    #[error("writing the document: {0}")]
    TomlWrite(#[from] toml::ser::Error),
}
