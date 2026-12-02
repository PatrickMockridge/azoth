//! The shared arithmetic of the saturation-variant flashes.
//!
//! `BubblePointPressureFlashDer`, `BubblePointTemperatureNoDer` and
//! `DewPointTemperatureFlashDer` each run a K-value loop inside an outer state update.
//! The loops differ in their stopping rules and clamps, which are the classes' own and
//! live in their kernels; what is here is the phase-state evaluation, the K-values, the
//! composition normalisation and the Wilson seed, written once.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::mixture::{Mixture, PhaseDerivatives, PhaseState, RootSide};
use crate::phase_boundary::{Incipient, wilson_psat};

/// One phase pair's K-values and the two cubic roots they were read from.
pub(crate) struct Evaluation {
    /// `K_i = exp(ln phi_liq,i - ln phi_vap,i)`.
    pub k: Vec<f64>,
    /// The liquid phase's state.
    pub liquid: PhaseState,
    /// The vapour phase's state.
    pub vapour: PhaseState,
}

/// One phase pair's fugacity derivatives, split by phase.
pub(crate) struct PairDerivatives {
    /// The liquid phase's `ln phi` and derivatives.
    pub liquid: PhaseDerivatives,
    /// The vapour phase's `ln phi` and derivatives.
    pub vapour: PhaseDerivatives,
}

/// Evaluate both phases at a state and return their K-values.
///
/// `held` is the composition held fixed (the liquid for a bubble point, the vapour for
/// a dew point); `other` is the incipient composition. Both must sum to one.
pub(crate) fn evaluate(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    held: &[f64],
    other: &[f64],
    incipient: Incipient,
) -> Result<Evaluation> {
    let reduced = mixture.reduced_parameters(t, p)?;
    let (liquid_composition, vapour_composition) = match incipient {
        Incipient::Vapour => (held, other),
        Incipient::Liquid => (other, held),
    };
    let liquid = mixture.phase_state(&reduced, liquid_composition, RootSide::Liquid)?;
    let vapour = mixture.phase_state(&reduced, vapour_composition, RootSide::Vapour)?;
    let k = liquid
        .ln_phi
        .iter()
        .zip(&vapour.ln_phi)
        .map(|(&l, &v)| (l - v).exp())
        .collect();
    Ok(Evaluation { k, liquid, vapour })
}

/// The two phases' `ln phi` derivatives at a state.
///
/// The liquid and vapour compositions are the ones [`evaluate`] would use; the roots
/// are recomputed here because the derivative call takes a root.
pub(crate) fn pair_derivatives(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    held: &[f64],
    other: &[f64],
    incipient: Incipient,
) -> Result<PairDerivatives> {
    let reduced = mixture.reduced_parameters(t, p)?;
    let (liquid_composition, vapour_composition) = match incipient {
        Incipient::Vapour => (held, other),
        Incipient::Liquid => (other, held),
    };
    let liquid_state = mixture.phase_state(&reduced, liquid_composition, RootSide::Liquid)?;
    let vapour_state = mixture.phase_state(&reduced, vapour_composition, RootSide::Vapour)?;
    Ok(PairDerivatives {
        liquid: mixture.phase_derivatives(&reduced, liquid_composition, liquid_state.z)?,
        vapour: mixture.phase_derivatives(&reduced, vapour_composition, vapour_state.z)?,
    })
}

/// Normalise a composition in place, returning false where it has no positive sum.
pub(crate) fn normalise(x: &mut [f64]) -> bool {
    let sum: f64 = x.iter().sum();
    if !sum.is_finite() || sum <= 0.0 {
        return false;
    }
    for value in x.iter_mut() {
        *value /= sum;
    }
    true
}

/// Wilson's K-value estimate, `psat_i(T) / P`.
///
/// The classes start from the system's own fugacity coefficients; a model has no
/// system, so the same Wilson correlation the base saturation models seed from is
/// used, and the spec says so.
pub(crate) fn wilson_k(mixture: &Mixture, t: ThermodynamicTemperature, p: Pressure) -> Vec<f64> {
    wilson_psat(mixture, t)
        .iter()
        .map(|psat| psat / p.value)
        .collect()
}
