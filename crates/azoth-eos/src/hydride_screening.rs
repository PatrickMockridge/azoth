//! Constants and guards shared by the five `eos.hydride_*` calculations.
//!
//! One transcription of the solid-hydride screening class's constants, so the five
//! kernels do not restate them.

use azoth_core::{AzothError, Result};

/// Avogadro's number, per mole.
pub(crate) const AVOGADRO: f64 = 6.022_140_76e23;
/// The hydrogen atom's molar mass, kg/mol (the class states 1.00794 g/mol).
pub(crate) const HYDROGEN_ATOM_MOLAR_MASS: f64 = 1.007_94e-3;
/// The molar gas constant, J/(mol*K).
pub(crate) const GAS_CONSTANT: f64 = 8.314_462_618;
/// The class's 1-bar standard fugacity, in bar.
pub(crate) const STANDARD_FUGACITY: f64 = 1.0;

/// Refuse a count that is not a positive integer.
///
/// The class takes an `int`; this takes a dimensionless quantity, so a fractional value
/// has no reading in the source's signature and is refused rather than truncated. The
/// spec's range check has already refused a non-positive value.
pub(crate) fn positive_count(quantity: &str, value: f64) -> Result<f64> {
    if !value.is_finite() || value < 1.0 || value.fract() != 0.0 {
        return Err(AzothError::invalid_input(
            quantity,
            format!("{value} is not a positive integer count"),
        ));
    }
    Ok(value)
}
