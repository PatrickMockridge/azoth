//! `eos.katz_firoozabadi_bip` - the Katz-Firoozabadi methane-C7+ interaction parameter.
//!
//! ```text
//! kij = 0.0289 + 0.0429*sqrt(MW - 86),  MW > 86 g/mol;  else Chueh-Prausnitz at n = 3.0
//! ```
//!
//! Spec: `specs/calcs/eos/katz_firoozabadi_bip.toml`, which records the fixed fallback
//! exponent and the 86 g/mol boundary.

use azoth_core::units::{MolarMass, MolarVolume};
use azoth_core::{Result, apply_checks};

use crate::results::KatzFiroozabadiBipResult;
use crate::spec_gen;

/// The Katz-Firoozabadi methane-heavy interaction parameter.
///
/// `molar_mass` is the heavy component's; `vc_methane` and `vc_heavy` are used only by
/// the fallback, which is the source's two-argument Chueh-Prausnitz at `n = 3.0`.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] if the molar mass or either critical volume
///   is not positive.
///
/// # Example
/// ```
/// use azoth_core::units::{cubic_meters_per_mole, kilograms_per_mole};
/// use azoth_eos::katz_firoozabadi_bip;
///
/// let r = katz_firoozabadi_bip(
///     kilograms_per_mole(0.14),
///     cubic_meters_per_mole(9.9e-5),
///     cubic_meters_per_mole(5.1092534967992185e-4),
/// )?;
/// assert!((r.kij - 0.344149329896195).abs() < 1e-12);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn katz_firoozabadi_bip(
    molar_mass: MolarMass,
    vc_methane: MolarVolume,
    vc_heavy: MolarVolume,
) -> Result<KatzFiroozabadiBipResult> {
    let spec = &spec_gen::KATZ_FIROOZABADI_BIP_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "molar_mass" => Some(molar_mass.value),
            "Vc_methane" => Some(vc_methane.value),
            "Vc_heavy" => Some(vc_heavy.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let mw = molar_mass.value * 1000.0;
    let kij = if mw <= 86.0 {
        // The source's fallback is `estimateChuehPrausnitz(comp1, comp2)`, whose
        // exponent is the class's `DEFAULT_CHUEH_PRAUSNITZ_EXPONENT` and not a caller's.
        let r1 = vc_methane.value.powf(1.0 / 3.0);
        let r2 = vc_heavy.value.powf(1.0 / 3.0);
        let ratio = 2.0 * (r1 * r2).sqrt() / (r1 + r2);
        1.0 - ratio.powi(3)
    } else {
        0.0289 + 0.0429 * (mw - 86.0).sqrt()
    };

    apply_checks(
        spec.derived_checks(),
        |name| (name == "kij").then_some(kij),
        &mut warnings,
    )?;

    Ok(KatzFiroozabadiBipResult { kij, warnings })
}
