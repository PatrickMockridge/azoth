//! The saturation temperature of a pure component on the feed's own cubic.
//!
//! `eos.pure_saturation` is a Peng-Robinson scalar calculation: it uses
//! `pr_kappa`/`pr_alpha_ab`/`pr_z_factor`/`pr_departure` and ignores the mixture's
//! cubic. `eos.bubble_temperature`/`eos.dew_temperature` refuse a one-component
//! mixture. The pure-component flash models need neither restriction: at a fixed
//! pressure the saturation temperature is the temperature at which the liquid and
//! vapour roots of *the feed's own cubic* have equal fugacity, and that is what this
//! helper solves by scanning the reduced-temperature bracket for a sign change and
//! bisecting it.
//!
//! The residual is `ln phi_liquid - ln phi_vapour` at the pure composition. It is
//! negative below the saturation temperature (the liquid root is the stable one) and
//! positive above it. A temperature at which the cubic has one root is not a state
//! with a saturation temperature to compare, so it is skipped, exactly as
//! `eos.pure_saturation` skips a reduced pressure whose root structure is not three.

use azoth_core::spec::ModelAlgorithm;
use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins};
use azoth_core::{AzothError, Result};

use crate::mixture::{Mixture, PhaseState, RootSide};

/// The two cubic roots of a pure component at a state: the saturated liquid and vapour.
///
/// Both are the feed's own composition, so they differ in the root alone. Used by the
/// pure-component flash models, which take the root's enthalpy, entropy or internal energy
/// beside each other.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the mixture is not one component.
/// * Propagates `Mixture::reduced_parameters` and `Mixture::phase_state`.
pub(crate) fn saturated_root_states(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
) -> Result<(PhaseState, PhaseState)> {
    if mixture.len() != 1 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "a pure component's saturation line needs one component and this mixture \
                 has {}",
                mixture.len()
            ),
        ));
    }
    let reduced = mixture.reduced_parameters(t, p)?;
    let x = [1.0];
    let liquid = mixture.phase_state(&reduced, &x, RootSide::Liquid)?;
    let vapour = mixture.phase_state(&reduced, &x, RootSide::Vapour)?;
    Ok((liquid, vapour))
}

/// The temperature at which a pure component's two cubic roots have equal fugacity, at
/// a fixed pressure.
///
/// `mixture` must hold exactly one component. `algorithm` is the calling model's own,
/// so its bracket, tolerance and cap are the spec's and not a second set here.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the mixture is not one component, or the algorithm
///   declares no bracket.
/// * [`AzothError::OutOfRange`] if `P` is not positive or is at or above the component's
///   critical pressure.
/// * [`AzothError::SolverNotConverged`] if no bracket is found or the bisection reaches
///   its cap.
pub(crate) fn pure_saturation_temperature(
    mixture: &Mixture,
    p: Pressure,
    algorithm: &ModelAlgorithm,
) -> Result<f64> {
    if mixture.len() != 1 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "a pure component's saturation line needs one component and this mixture \
                 has {}",
                mixture.len()
            ),
        ));
    }
    let component = &mixture.components()[0];
    if p.value.is_nan() || p.value <= 0.0 {
        return Err(AzothError::out_of_range(
            "P",
            p.value,
            "a saturation temperature is asked at a positive pressure",
        ));
    }
    if p.value >= component.pc.value {
        return Err(AzothError::out_of_range(
            "P",
            p.value,
            format!(
                "the critical pressure is {:.6e} Pa, so {:.6e} Pa is above the saturation \
                 line at every temperature and a pure component there has no two-phase \
                 state to find - NeqSim's own guard is the same comparison",
                component.pc.value, p.value
            ),
        ));
    }
    let Some(bracket) = algorithm.bracket else {
        return Err(AzothError::InvalidInput {
            field: "algorithm.bracket".to_string(),
            reason: format!(
                "scheme `{}` scans a bracket but the spec declares none",
                algorithm.scheme
            ),
        });
    };

    let x = [1.0];
    let residual = |t: f64| -> Option<f64> {
        let reduced = mixture.reduced_parameters(kelvins(t), p).ok()?;
        let liquid = mixture.phase_state(&reduced, &x, RootSide::Liquid).ok()?;
        let vapour = mixture.phase_state(&reduced, &x, RootSide::Vapour).ok()?;
        // One root serves both sides; there is no fugacity difference to solve.
        if (liquid.z - vapour.z).abs() <= 1.0e-12 * liquid.z.abs().max(1.0) {
            return None;
        }
        Some(liquid.ln_phi[0] - vapour.ln_phi[0])
    };

    let lower = bracket.lower * component.tc.value;
    let upper = bracket.upper * component.tc.value;
    let steps = bracket.steps.max(2);
    let mut previous = residual(lower).map(|value| (lower, value));
    let mut found = None;
    for step in 1..=steps {
        let t = lower + (upper - lower) * f64::from(step) / f64::from(steps);
        let current = residual(t).map(|value| (t, value));
        if let (Some((t0, r0)), Some((t1, r1))) = (previous, current) {
            if r0 <= 0.0 && r1 >= 0.0 {
                found = Some((t0, t1));
                break;
            }
        }
        previous = current;
    }
    let Some((mut lo, mut hi)) = found else {
        return Err(AzothError::SolverNotConverged {
            iterations: steps,
            residual: f64::NAN,
            tolerance: algorithm.tolerance,
        });
    };
    let mut residual_at_mid = f64::NAN;
    for iteration in 0..algorithm.max_iterations {
        let mid = 0.5 * (lo + hi);
        if (hi - lo) / mid.abs() <= algorithm.tolerance {
            return Ok(mid);
        }
        match residual(mid) {
            Some(value) if value < 0.0 => {
                residual_at_mid = value;
                lo = mid;
            }
            Some(value) => {
                residual_at_mid = value;
                hi = mid;
            }
            // The three-root window has closed; the saturation temperature is below.
            None => hi = mid,
        }
        if iteration + 1 == algorithm.max_iterations {
            break;
        }
    }
    Err(AzothError::SolverNotConverged {
        iterations: algorithm.max_iterations,
        residual: residual_at_mid,
        tolerance: algorithm.tolerance,
    })
}
