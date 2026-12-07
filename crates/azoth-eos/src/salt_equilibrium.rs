//! The composition-level per-salt equilibrium shared by the brine models.
//!
//! `eos.scale_saturation_ratio` is the scalar form: one salt, the caller's mole fractions
//! and activity coefficients. A brine model holds the whole composition, so it takes its
//! coefficients from `eos.pitzer_phase` and this module locates the ions, the water and the
//! hydrogen. NeqSim reads `getActivityCoefficient` off the phase it is pointed at, which is
//! the same choice: the coefficients are the phase model's, not a caller's guess.
//!
//! **The hydromagnesite row is the one four-term product.** NeqSim's
//! `ScaleSaltEquilibrium.computeHydromagnesiteSR` states `Mg`, `CO3`, water and `OH-`
//! terms rather than the general two-ion form; the scalar calc cannot express it, so it is
//! carried here and the shipped Pitzer dataset cannot reach it (no `Mg++|OH-` pair).

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};

use crate::databank::{self, SaltRecord};
use crate::pitzer_phase::pitzer_phase;
use crate::scale_saturation_ratio::{LN_SR_CLAMP, MIN_MOLALITY, scale_saturation_ratio};

/// The salt whose ion activity product the class states with four terms.
const HYDROMAGNESITE: &str = "hydromagnesite (3MgCO3-Mg(OH)2-3H2O)";

/// Whether the brine carries the species a `compsalt` row needs.
///
/// Both ions and water, and `H3O+` for `FeS` alone: that is the class's `applicable`.
pub(crate) fn applicable(components: &[&str], record: &SaltRecord) -> bool {
    let has = |name: &str| {
        components
            .iter()
            .any(|candidate| candidate.trim().eq_ignore_ascii_case(name.trim()))
    };
    has(&record.cation)
        && has(&record.anion)
        && has("water")
        && (!record.name.eq_ignore_ascii_case("FeS") || has("H3O+"))
}

/// One row's saturation ratio and solubility product at a composition.
///
/// The coefficients are `eos.pitzer_phase`'s over the same names and state, and the ratio
/// is `eos.scale_saturation_ratio`'s; the hydromagnesite row takes the four-term product the
/// class states for it.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the brine does not name the row's ions or its water.
/// * As [`crate::scale_saturation_ratio`] and [`crate::pitzer_phase`].
#[allow(non_snake_case)]
pub(crate) fn salt_state(
    components: &[&str],
    z: &[f64],
    record: &SaltRecord,
    T: ThermodynamicTemperature,
    P: Pressure,
) -> Result<(f64, f64)> {
    let n = components.len();
    if z.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a brine of {n} components needs {n} mole fractions and got {}",
                z.len()
            ),
        ));
    }
    let index = |name: &str| -> Result<usize> {
        components
            .iter()
            .position(|candidate| candidate.trim().eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| {
                AzothError::invalid_input(
                    "components",
                    format!(
                        "`{}` is built from `{name}`, and this brine does not carry it",
                        record.name
                    ),
                )
            })
    };
    let (first, second, water) = (
        index(&record.cation)?,
        index(&record.anion)?,
        index("water")?,
    );
    let molar_mass_water = databank::entry("water", None)?.molar_mass.ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "water carries no molar mass, and a molality is per kilogram of it".to_string(),
        )
    })?;
    let hydrogen = components
        .iter()
        .position(|candidate| candidate.trim().eq_ignore_ascii_case("h3o+"))
        .map(|position| z[position] / (z[water] * molar_mass_water));

    let pitzer = pitzer_phase(components, T.value, P.value, z)?;
    let general = scale_saturation_ratio(
        &record.name,
        z[first],
        z[second],
        z[water],
        pitzer.gamma[first],
        pitzer.gamma[second],
        z[water] * pitzer.gamma[water],
        hydrogen,
        T,
        P,
    )?;

    if record.name == HYDROMAGNESITE {
        let oh = components
            .iter()
            .position(|candidate| candidate.trim().eq_ignore_ascii_case("oh-"));
        let ratio = hydromagnesite_ratio(
            z,
            record,
            &pitzer.gamma,
            water,
            first,
            second,
            oh,
            molar_mass_water,
            general.solubility_product,
        );
        Ok((ratio, general.solubility_product))
    } else {
        Ok((general.saturation_ratio, general.solubility_product))
    }
}

/// The class's four-term product for hydromagnesite.
///
/// `ln IAP = stoc1 ln(g1 m1) + stoc2 ln(g2 m2) + 3 ln(g3 m3) + 2 ln(g4 m4)`, where `m3` is
/// water's molality and `m4` the hydrogen ion's. The 3 and 2 are the class's own; the two
/// stoichiometries are the row's.
#[allow(clippy::too_many_arguments)]
fn hydromagnesite_ratio(
    z: &[f64],
    record: &SaltRecord,
    gamma: &[f64],
    water: usize,
    first: usize,
    second: usize,
    oh: Option<usize>,
    molar_mass_water: f64,
    ksp: f64,
) -> f64 {
    let solvent = z[water] * molar_mass_water;
    let Some(oh) = oh else {
        return 0.0;
    };
    if !solvent.is_finite() || solvent <= 0.0 || !ksp.is_finite() || ksp <= 0.0 {
        return 0.0;
    }
    let m1 = z[first] / solvent;
    let m2 = z[second] / solvent;
    let m3 = z[water] / solvent;
    let m4 = z[oh] / solvent;
    if m1 < MIN_MOLALITY || m2 < MIN_MOLALITY || m3 < MIN_MOLALITY || m4 < MIN_MOLALITY {
        return 0.0;
    }
    let positive = |value: f64| value.is_finite() && value > 0.0;
    let (g1, g2, g3, g4) = (gamma[first], gamma[second], gamma[water], gamma[oh]);
    if !positive(g1) || !positive(g2) || !positive(g3) || !positive(g4) {
        return 0.0;
    }
    let ln_iap = record.cation_stoichiometry * (g1 * m1).ln()
        + record.anion_stoichiometry * (g2 * m2).ln()
        + 3.0 * (g3 * m3).ln()
        + 2.0 * (g4 * m4).ln();
    let ln_sr = ln_iap - ksp.ln();
    if ln_sr < -LN_SR_CLAMP {
        0.0
    } else if ln_sr > LN_SR_CLAMP {
        LN_SR_CLAMP.exp()
    } else {
        ln_sr.exp()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hydromagnesite_record() -> SaltRecord {
        SaltRecord {
            name: HYDROMAGNESITE.to_string(),
            cation: "mg++".to_string(),
            anion: "co3--".to_string(),
            cation_name: "Mg++".to_string(),
            anion_name: "CO3--".to_string(),
            cation_stoichiometry: 4.0,
            anion_stoichiometry: 3.0,
            ksp: [0.0; 5],
            volume_delta: -160.0,
            water_stoichiometry: 0.0,
        }
    }

    /// The four terms, and their absence: no `OH-` is the class's zero.
    ///
    /// A synthetic composition and coefficients, because the shipped Pitzer dataset does
    /// not cover the hydromagnesite topology. The value is the class's arithmetic with the
    /// water and hydroxide terms, not the general two-ion product.
    #[test]
    fn the_hydromagnesite_product_carries_the_water_and_hydroxide_terms() {
        let record = hydromagnesite_record();
        let z = [0.97, 0.01, 0.01, 0.01];
        let gamma = [1.05, 0.8, 0.7, 0.9];
        let ratio = hydromagnesite_ratio(&z, &record, &gamma, 0, 1, 2, Some(3), 0.018_015, 1.0e-10);
        let expected = 1_483_030_825_706.619;
        assert!(
            (ratio - expected).abs() / expected < 1.0e-12,
            "ratio {ratio} != {expected}"
        );

        let without = hydromagnesite_ratio(&z, &record, &gamma, 0, 1, 2, None, 0.018_015, 1.0e-10);
        assert_eq!(without, 0.0, "no hydroxide is the class's zero");
    }
}
