//! The OpenPnID P&ID authoring model, ported to Rust.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//!
//! OpenPnID is a P&ID editor whose native model is DEXPI 2.0.1: every item
//! carries a DEXPI class, every pipe is a piping-network segment, and the
//! sheet exports a Plant model rather than a drawing that is converted later.
//! This crate is the authoring model and the symbol library; the exchange
//! crate `azoth-dexpi` remains the reader, writer and viewer.
//!
//! The port is pinned at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`. The vendored symbol bytes are
//! under `data/openpnid/symbols/`; `tools/gen_pnid_symbols.py` compiles them
//! into [`symbols_gen`] and writes the per-file provenance in
//! `databank/openpnid/manifest.toml`.
//!
//! There is deliberately no Python mirror: this is an editor, not a
//! calculation. The second implementation is OpenPnID itself at the pin, read
//! as the oracle in `validation/openpnid/`.

pub mod command;
pub mod dexpi;
pub mod dxf;
pub mod editor;
pub mod error;
pub mod flow;
pub mod issues;
pub mod layout;
pub mod marks;
pub mod model;
pub mod projection;
pub mod proteus_import;
pub mod routing;
pub mod sheet;
pub mod symbol;
mod symbols_gen;
pub mod tags;
pub mod wording;

pub use command::Command;
pub use editor::{Editor, Envelope, Issue};
pub use error::PnidError;
pub use model::{Item, LineSpec, PnidDocument, Port, TitleBlock};
pub use projection::DrawingView;
pub use symbol::{
    Bounds, Fill, PortSpec, Section, Side, SymbolGroup, SymbolKind, SymbolPrimitive, SymbolSpec,
    arc_extremes, catalogue, get, group, place_point, placeable, rotate_point, section,
};
pub use symbols_gen::{GROUPS, SECTIONS, SYMBOLS};
