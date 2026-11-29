//! `eos.mercury_hydrocarbon_bip` - the mercury-hydrocarbon interaction parameter.
//!
//! ```text
//! kij = A*Tb + B*MW + C,  with (A, B, C) from the hydrocarbon type and the cubic set
//! ```
//!
//! Spec: `specs/calcs/eos/mercury_hydrocarbon_bip.toml`, which records the eligibility
//! gate and why an ineligible pair is a returned `0.0` rather than a refusal.

use std::str::FromStr;

use azoth_core::units::{MolarMass, ThermodynamicTemperature};
use azoth_core::{Result, apply_checks};

use crate::results::MercuryHydrocarbonBipResult;
use crate::spec_gen;

/// The hydrocarbon category the mercury correlation's coefficients are indexed by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HydrocarbonType {
    /// Paraffinic.
    Paraffinic,
    /// Naphthenic.
    Naphthenic,
    /// Aromatic.
    Aromatic,
}

impl FromStr for HydrocarbonType {
    type Err = String;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        match value {
            "paraffinic" => Ok(Self::Paraffinic),
            "naphthenic" => Ok(Self::Naphthenic),
            "aromatic" => Ok(Self::Aromatic),
            other => Err(format!(
                "unknown hydrocarbon type `{other}`; expected `paraffinic`, `naphthenic` or \
                 `aromatic`"
            )),
        }
    }
}

/// The coefficient set the mercury correlation is given: SRK-Twu or PR-Mathias-Copeman.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CubicSet {
    /// SRK with Twu's alpha.
    SrkTwu,
    /// Peng-Robinson with Mathias-Copeman's alpha.
    PrMc,
}

impl FromStr for CubicSet {
    type Err = String;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        match value {
            "srk_twu" => Ok(Self::SrkTwu),
            "pr_mc" => Ok(Self::PrMc),
            other => Err(format!(
                "unknown cubic set `{other}`; expected `srk_twu` or `pr_mc`"
            )),
        }
    }
}

/// The source's six `(A, B, C)` rows, `BIPEstimator.java:60-99`.
fn coefficients(hydrocarbon_type: HydrocarbonType, cubic: CubicSet) -> (f64, f64, f64) {
    match (hydrocarbon_type, cubic) {
        (HydrocarbonType::Paraffinic, CubicSet::SrkTwu) => (-0.00041, -0.00025, 0.17611),
        (HydrocarbonType::Naphthenic, CubicSet::SrkTwu) => (0.00140, -0.00452, -0.06382),
        (HydrocarbonType::Aromatic, CubicSet::SrkTwu) => (0.00313, -0.00693, -0.48925),
        (HydrocarbonType::Paraffinic, CubicSet::PrMc) => (-0.00041, -0.00038, 0.17513),
        (HydrocarbonType::Naphthenic, CubicSet::PrMc) => (0.00117, -0.00432, -0.00973),
        (HydrocarbonType::Aromatic, CubicSet::PrMc) => (0.00296, -0.00666, -0.46288),
    }
}

/// The mercury-hydrocarbon interaction parameter from the Tb/MW correlation.
///
/// `normal_boiling_point` and `molar_mass` are the hydrocarbon's. `eligible` reports the
/// source's gate: an ineligible pair answers `kij = 0.0`, as the source does.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] if the molar mass is not positive or the
///   normal boiling point is negative. A zero boiling point is the source's ineligibility
///   boundary and is returnable.
///
/// # Example
/// ```
/// use azoth_core::units::{kilograms_per_mole, kelvins};
/// use azoth_eos::mercury_hydrocarbon_bip::{
///     CubicSet, HydrocarbonType, mercury_hydrocarbon_bip,
/// };
///
/// let r = mercury_hydrocarbon_bip(
///     kelvins(444.67),
///     kilograms_per_mole(0.14),
///     HydrocarbonType::Paraffinic,
///     CubicSet::SrkTwu,
/// )?;
/// assert!(r.eligible);
/// assert!((r.kij - (-0.04120470000000001)).abs() < 1e-12);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn mercury_hydrocarbon_bip(
    normal_boiling_point: ThermodynamicTemperature,
    molar_mass: MolarMass,
    hydrocarbon_type: HydrocarbonType,
    cubic: CubicSet,
) -> Result<MercuryHydrocarbonBipResult> {
    let spec = &spec_gen::MERCURY_HYDROCARBON_BIP_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "normal_boiling_point" => Some(normal_boiling_point.value),
            "molar_mass" => Some(molar_mass.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let tb = normal_boiling_point.value;
    let mw = molar_mass.value * 1000.0;
    let eligible = mw > 30.07 && tb > 0.0;
    let (a, b, c) = coefficients(hydrocarbon_type, cubic);
    let kij = if eligible { a * tb + b * mw + c } else { 0.0 };

    apply_checks(
        spec.derived_checks(),
        |name| (name == "kij").then_some(kij),
        &mut warnings,
    )?;

    Ok(MercuryHydrocarbonBipResult {
        kij,
        eligible,
        warnings,
    })
}
