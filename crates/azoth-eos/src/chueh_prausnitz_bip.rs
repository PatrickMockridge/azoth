//! `eos.chueh_prausnitz_bip` - the Chueh-Prausnitz binary interaction parameter.
//!
//! ```text
//! kij = 1 - (2*sqrt(Vc1**(1/3)*Vc2**(1/3))/(Vc1**(1/3) + Vc2**(1/3)))**n
//! ```
//!
//! Spec: `specs/calcs/eos/chueh_prausnitz_bip.toml`, which records the source's `0.0`
//! sentinel and why a non-positive critical volume is refused here.

use azoth_core::units::MolarVolume;
use azoth_core::{Result, apply_checks};

use crate::results::ChuehPrausnitzBipResult;
use crate::spec_gen;

/// The Chueh-Prausnitz binary interaction parameter for a pair of components.
///
/// `vc1` and `vc2` are the pair's critical volumes. `exponent` is the correlation's `n`;
/// `None` is the source's two-argument form, `3.0`.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] if either critical volume is not positive.
///
/// # Example
/// ```
/// use azoth_core::units::cubic_meters_per_mole;
/// use azoth_eos::chueh_prausnitz_bip;
///
/// let r = chueh_prausnitz_bip(
///     cubic_meters_per_mole(9.9e-5),
///     cubic_meters_per_mole(4.32e-4),
///     None,
/// )?;
/// assert!((r.kij - 0.08565597151441284).abs() < 1e-12);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn chueh_prausnitz_bip(
    vc1: MolarVolume,
    vc2: MolarVolume,
    exponent: Option<f64>,
) -> Result<ChuehPrausnitzBipResult> {
    let spec = &spec_gen::CHUEH_PRAUSNITZ_BIP_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "Vc1" => Some(vc1.value),
            "Vc2" => Some(vc2.value),
            "exponent" => exponent,
            _ => None,
        },
        &mut warnings,
    )?;

    let exponent = exponent.unwrap_or(3.0);
    let r1 = vc1.value.powf(1.0 / 3.0);
    let r2 = vc2.value.powf(1.0 / 3.0);
    let ratio = 2.0 * (r1 * r2).sqrt() / (r1 + r2);
    let kij = 1.0 - ratio.powf(exponent);

    apply_checks(
        spec.derived_checks(),
        |name| (name == "kij").then_some(kij),
        &mut warnings,
    )?;

    Ok(ChuehPrausnitzBipResult { kij, warnings })
}
