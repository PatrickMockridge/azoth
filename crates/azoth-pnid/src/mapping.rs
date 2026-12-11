//! The palette-to-symbol table the first-cut drawing reads.
//!
//! `specs/pnid/unit_ops.toml` is the hand-written statement; `tools/gen_pnid_mapping.py`
//! compiles it into [`crate::mapping_gen`] and holds it to `specs/unit_ops/`. A unit op with
//! no row cannot be placed, so a new palette entry cannot leave a drawing silently
//! incomplete.

pub use crate::mapping_gen::{UNIT_SYMBOLS, UnitSymbol};

/// The row for one palette id.
#[must_use]
pub fn for_azoth(id: &str) -> Option<&'static UnitSymbol> {
    UNIT_SYMBOLS.iter().find(|row| row.azoth_id == id)
}

/// The symbol key for one palette id, when the row has one.
#[must_use]
pub fn symbol_of(id: &str) -> Option<&'static str> {
    for_azoth(id).map(|row| row.symbol)
}
