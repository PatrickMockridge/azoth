//! The saturation pressure of a pure component on the feed's own cubic.
//!
//! The mirror of [`crate::pure_saturation_temperature`]: at a fixed temperature the
//! saturation pressure is the pressure at which the liquid and vapour roots of *the
//! feed's own cubic* have equal fugacity. `eos.pure_saturation` is a Peng-Robinson
//! scalar calculation, and the pressure-variant flashes need the feed's cubic instead.
//!
//! The residual is `ln phi_liquid - ln phi_vapour` at the pure composition. It is
//! positive below the saturation pressure and negative above it. A pressure at which
//! the cubic has one root is not a state with a saturation pressure to compare, so it
//! is skipped, exactly as the temperature helper skips a closed three-root window.

use azoth_core::spec::ModelAlgorithm;
use azoth_core::units::{ThermodynamicTemperature, pascals};
use azoth_core::{AzothError, Result};

use crate::mixture::{Mixture, RootSide};

/// The pressure at which a pure component's two cubic roots have equal fugacity, at
/// a fixed temperature.
///
/// `mixture` must hold exactly one component. `algorithm` is the calling model's own,
/// so its bracket, tolerance and cap are the spec's and not a second set here.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the mixture is not one component, or the algorithm
///   declares no bracket.
/// * [`AzothError::OutOfRange`] if `T` is not positive or is at or above the component's
///   critical temperature.
/// * [`AzothError::SolverNotConverged`] if no bracket is found or the bisection reaches
///   its cap.
pub(crate) fn pure_saturation_pressure(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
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
    if t.value.is_nan() || t.value <= 0.0 {
        return Err(AzothError::out_of_range(
            "T",
            t.value,
            "a saturation pressure is asked at a positive temperature",
        ));
    }
    if t.value >= component.tc.value {
        return Err(AzothError::out_of_range(
            "T",
            t.value,
            format!(
                "the critical temperature is {:.6e} K, so {:.6e} K is above the saturation \
                 line at every pressure and a pure component there has no two-phase state \
                 to find - NeqSim's own guard is the same comparison",
                component.tc.value, t.value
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
    let residual = |p: f64| -> Option<f64> {
        let reduced = mixture.reduced_parameters(t, pascals(p)).ok()?;
        let liquid = mixture.phase_state(&reduced, &x, RootSide::Liquid).ok()?;
        let vapour = mixture.phase_state(&reduced, &x, RootSide::Vapour).ok()?;
        // One root serves both sides; there is no fugacity difference to solve.
        if (liquid.z - vapour.z).abs() <= 1.0e-12 * liquid.z.abs().max(1.0) {
            return None;
        }
        Some(liquid.ln_phi[0] - vapour.ln_phi[0])
    };

    let lower = bracket.lower * component.pc.value;
    let upper = bracket.upper * component.pc.value;
    let steps = bracket.steps.max(2);
    let mut previous = residual(lower).map(|value| (lower, value));
    let mut found = None;
    for step in 1..=steps {
        let p = lower + (upper - lower) * f64::from(step) / f64::from(steps);
        let current = residual(p).map(|value| (p, value));
        if let (Some((p0, r0)), Some((p1, r1))) = (previous, current) {
            if r0 >= 0.0 && r1 <= 0.0 {
                found = Some((p0, p1));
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
            Some(value) if value > 0.0 => {
                residual_at_mid = value;
                lo = mid;
            }
            Some(value) => {
                residual_at_mid = value;
                hi = mid;
            }
            // The three-root window has closed; the saturation pressure is below.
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
