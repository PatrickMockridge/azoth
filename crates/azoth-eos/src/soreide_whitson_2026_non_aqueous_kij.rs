//! `eos.soreide_whitson_2026_non_aqueous_kij` - the published non-aqueous constant.
//!
//! Spec: `specs/calcs/eos/soreide_whitson_2026_non_aqueous_kij.toml`, which records the
//! eight constants and the two unsupported pairs the source refuses.

use std::str::FromStr;

use azoth_core::{Result, apply_checks};

use crate::results::SoreideWhitson2026NonAqueousKijResult;
use crate::spec_gen;

/// One gas of the refit's eight supported water-gas pairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gas {
    /// Carbon dioxide.
    Co2,
    /// Hydrogen sulfide.
    H2s,
    /// Methane.
    Methane,
    /// Nitrogen.
    Nitrogen,
    /// Hydrogen.
    Hydrogen,
    /// Ethane.
    Ethane,
    /// Propane.
    Propane,
    /// n-Butane.
    NButane,
}

impl FromStr for Gas {
    type Err = String;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        match value {
            "co2" => Ok(Self::Co2),
            "h2s" => Ok(Self::H2s),
            "methane" => Ok(Self::Methane),
            "nitrogen" => Ok(Self::Nitrogen),
            "hydrogen" => Ok(Self::Hydrogen),
            "ethane" => Ok(Self::Ethane),
            "propane" => Ok(Self::Propane),
            "n_butane" => Ok(Self::NButane),
            other => Err(format!(
                "unknown gas `{other}`; expected `co2`, `h2s`, `methane`, `nitrogen`, \
                 `hydrogen`, `ethane`, `propane` or `n_butane`"
            )),
        }
    }
}

impl Gas {
    /// The published non-aqueous constant, `SoreideWhitson2026ParameterSet.java:31-39`.
    fn constant(self) -> f64 {
        match self {
            Self::Co2 => 0.1896,
            Self::H2s => 0.1610,
            Self::Methane => 0.4850,
            Self::Nitrogen => 0.4778,
            Self::Hydrogen => 0.4680,
            Self::Ethane => 0.4920,
            Self::Propane => 0.5525,
            Self::NButane => 0.5091,
        }
    }
}

/// The published non-aqueous gas-water interaction parameter.
///
/// Every supported gas answers a constant; the water half of the pair is implicit.
///
/// # Errors
/// None: the enum is the supported set, so the source's unsupported-pair throw is
/// unreachable. The signature returns a `Result` because every calc does.
///
/// # Example
/// ```
/// use azoth_eos::soreide_whitson_2026_non_aqueous_kij::{
///     Gas, soreide_whitson_2026_non_aqueous_kij,
/// };
///
/// let r = soreide_whitson_2026_non_aqueous_kij(Gas::Co2)?;
/// assert_eq!(r.kij, 0.1896);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn soreide_whitson_2026_non_aqueous_kij(
    gas: Gas,
) -> Result<SoreideWhitson2026NonAqueousKijResult> {
    let spec = &spec_gen::SOREIDE_WHITSON_2026_NON_AQUEOUS_KIJ_SPEC;
    let mut warnings = Vec::new();

    apply_checks(spec.input_checks(), |_| None, &mut warnings)?;

    let kij = gas.constant();

    apply_checks(
        spec.derived_checks(),
        |name| (name == "kij").then_some(kij),
        &mut warnings,
    )?;

    Ok(SoreideWhitson2026NonAqueousKijResult { kij, warnings })
}
