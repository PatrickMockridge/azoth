//! What this port does not carry, as a lookup rather than a sentence.
//!
//! The reactions namespace's mirror of `azoth-process::unported`: a spec's `[[unported]]`
//! rows are generated into [`crate::unported_gen::UNPORTED`], a call site names its row by
//! key, and `tools/check_unported.py` holds the two languages to the declaration instead of
//! reading two sets of prose.

use azoth_core::AzothError;

use crate::unported_gen::UNPORTED;

/// One value a model declares as not carried.
#[derive(Debug, Clone, Copy)]
pub struct Unported {
    /// How a call site names the row: `parameter=value`, or `parameter@other=member`.
    pub key: &'static str,
    /// The model the row belongs to.
    #[allow(dead_code)]
    pub model: &'static str,
    /// The NeqSim class or member that would close the gap.
    pub class: &'static str,
    /// The capture that measures the refusal, or empty where none does.
    pub capture: &'static str,
}

/// The row for a key, or `None` where the declaration does not carry one.
#[must_use]
pub fn row(key: &str) -> Option<&'static Unported> {
    UNPORTED.iter().find(|row| row.key == key)
}

/// The input a key names - the part before the `=` or the `@`.
fn parameter_of(key: &str) -> &str {
    key.split(['=', '@']).next().unwrap_or(key)
}

/// Refuse a value the declaration marks as not carried.
#[must_use]
pub fn refuse(key: &str) -> AzothError {
    let parameter = parameter_of(key);
    let Some(row) = row(key) else {
        return AzothError::invalid_input(
            parameter,
            format!(
                "`{key}` is refused, and no `[[unported]]` row declares it. A refusal is a \
                 claim about the declaration, so it belongs in the `[[unported]]` array of the \
                 spec that carries this input, and `tools/check_unported.py` is what holds the \
                 two together."
            ),
        );
    };
    let close = format!("`{}` is the class that would close it", row.class);
    let measured = if row.capture.is_empty() {
        String::new()
    } else {
        format!(" `{}` measures what it does.", row.capture)
    };
    AzothError::invalid_input(
        parameter,
        format!("`{key}` is not ported: {close}.{measured}"),
    )
}
