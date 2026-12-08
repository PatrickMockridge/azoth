//! The damped temperature inversion shared by the GERG-2008 and Leachman PH/PS flashes.
//!
//! The four NeqSim wrappers share one procedure: the phase surface's molar enthalpy or
//! entropy at a trial temperature is compared with a target, and the temperature is
//! stepped by a damped Newton with a ten-kelvin clamp. The PH wrapper works in `1/T` with
//! a relative residual; the PS wrapper works in `T` with an absolute one. The loop below
//! is the class's, including the lagged error and the first-step damping overwrite.

use azoth_core::{AzothError, ModelAlgorithm, Result};

/// The single-phase surface at a trial temperature, in NeqSim's molar units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// Molar enthalpy, J/mol.
    pub h: f64,
    /// Molar entropy, J/(mol.K).
    pub s: f64,
    /// Molar isobaric heat capacity, J/(mol.K).
    pub cp: f64,
    /// Compressibility factor.
    pub z: f64,
}

/// The inversion's answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solution {
    /// The temperature that satisfies the target.
    pub temperature: f64,
    /// The wrapper's iteration counter.
    pub iterations: u32,
    /// The closure at the returned temperature: relative for enthalpy, absolute for entropy.
    pub residual: f64,
    /// The surface at the returned temperature.
    pub surface: Surface,
}

/// Invert the enthalpy for temperature, by `PHflashGERG2008`/`PHflashLeachman.solveQ`.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `target` is zero: the relative residual divides by it.
/// * [`AzothError::SolverNotConverged`] if the 200-pass cap is reached without the two
///   lagged residuals falling to the tolerance.
/// * Whatever `surface` returns at a trial temperature; the class has no catch.
pub fn solve_enthalpy<F>(
    mut surface: F,
    target: f64,
    algorithm: &ModelAlgorithm,
) -> Result<Solution>
where
    F: FnMut(f64) -> Result<Surface>,
{
    if target == 0.0 {
        return Err(AzothError::invalid_input(
            "H",
            "the relative residual divides by |H|; zero has no scale",
        ));
    }
    let tolerance = algorithm.tolerance;
    let max_iterations = algorithm.max_iterations;
    let start = algorithm
        .initial_temperature
        .unwrap_or(crate::DEFAULT_START_TEMPERATURE);

    let mut temperature = start;
    let mut reciprocal = 1.0 / start;
    let mut iterations: u32 = 1;
    let mut error = 1.0_f64;
    let mut error_old = 1.0e10_f64;
    let mut factor = 0.8_f64;
    let mut correct = true;

    loop {
        if error.abs() > error_old.abs() && factor > 0.1 && correct {
            factor *= 0.5;
        } else if error.abs() < error_old.abs() && correct {
            factor = f64::from(iterations) / (f64::from(iterations) + 1.0);
        }
        iterations += 1;
        let old = reciprocal;
        let state = surface(temperature)?;
        let q = (state.h - target) / target.abs();
        let derivative = -temperature * temperature * state.cp / target.abs();
        let mut new = old - factor * q / derivative;
        if (temperature - 1.0 / new).abs() > 10.0 {
            new = 1.0 / (temperature - (temperature - 1.0 / new).signum() * 10.0);
            correct = false;
        } else if new < 0.0 {
            new = (1.0 / (temperature + 10.0)).abs();
            correct = false;
        } else if new.is_nan() {
            new = old + 0.1;
            correct = false;
        } else {
            correct = true;
        }
        reciprocal = new;
        temperature = 1.0 / new;
        error_old = error;
        error = q;
        if !((error.abs() + error_old.abs() > tolerance || iterations < 3)
            && iterations < max_iterations)
        {
            break;
        }
    }

    if error.abs() + error_old.abs() > tolerance {
        return Err(AzothError::SolverNotConverged {
            iterations,
            residual: error.abs(),
            tolerance,
        });
    }
    let final_state = surface(temperature)?;
    Ok(Solution {
        temperature,
        iterations,
        residual: (final_state.h - target) / target.abs(),
        surface: final_state,
    })
}

/// Invert the entropy for temperature, by `PSFlashGERG2008`/`PSFlashLeachman.solveQ`.
///
/// # Errors
/// * [`AzothError::SolverNotConverged`] if the 200-pass cap is reached without the two
///   lagged residuals falling to the tolerance.
/// * Whatever `surface` returns at a trial temperature; the class has no catch.
pub fn solve_entropy<F>(mut surface: F, target: f64, algorithm: &ModelAlgorithm) -> Result<Solution>
where
    F: FnMut(f64) -> Result<Surface>,
{
    let tolerance = algorithm.tolerance;
    let max_iterations = algorithm.max_iterations;
    let start = algorithm
        .initial_temperature
        .unwrap_or(crate::DEFAULT_START_TEMPERATURE);

    let mut temperature = start;
    let mut iterations: u32 = 1;
    let mut error = 1.0_f64;
    let mut error_old = 1.0e11_f64;
    let mut factor = 0.8_f64;
    let mut correct = true;

    loop {
        if error > error_old && factor > 0.1 && correct {
            factor *= 0.5;
        } else if error < error_old && correct {
            factor = 1.0;
        }
        iterations += 1;
        let old = temperature;
        let state = surface(temperature)?;
        let q = target - state.s;
        let derivative = -state.cp / temperature;
        let mut new = old - factor * q / derivative;
        if (temperature - new).abs() > 10.0 {
            new = temperature - (temperature - new).signum() * 10.0;
            correct = false;
        } else if new < 0.0 {
            new = (temperature - 10.0).abs();
            correct = false;
        } else if new.is_nan() {
            new = old + 1.0;
            correct = false;
        } else {
            correct = true;
        }
        temperature = new;
        error_old = error;
        error = q.abs();
        if !((error + error_old > tolerance || iterations < 3) && iterations < max_iterations) {
            break;
        }
    }

    if error + error_old > tolerance {
        return Err(AzothError::SolverNotConverged {
            iterations,
            residual: error,
            tolerance,
        });
    }
    let final_state = surface(temperature)?;
    Ok(Solution {
        temperature,
        iterations,
        residual: target - final_state.s,
        surface: final_state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn algorithm(tolerance: f64, max_iterations: u32) -> ModelAlgorithm {
        ModelAlgorithm {
            scheme: "test_newton",
            convergence: "relative",
            tolerance,
            max_iterations,
            bracket: None,
            initialisation: None,
            initial_temperature: Some(298.0),
            inner: None,
            fallback: None,
        }
    }

    /// A linear enthalpy `h = 1000 (T - 300)` inverts exactly.
    #[test]
    fn the_enthalpy_inversion_is_exact_on_a_linear_surface() {
        let solution = solve_enthalpy(
            |t| {
                Ok(Surface {
                    h: 1000.0 * (t - 300.0),
                    s: 0.0,
                    cp: 1000.0,
                    z: 1.0,
                })
            },
            -1000.0,
            &algorithm(1.0e-8, 200),
        )
        .expect("a linear surface converges");
        assert!((solution.temperature - 299.0).abs() <= 1.0e-7);
        assert!(solution.iterations >= 3);
    }

    /// A logarithmic entropy `s = 1000 ln(T / 300)` inverts exactly.
    #[test]
    fn the_entropy_inversion_is_exact_on_a_logarithmic_surface() {
        let target = 1000.0 * (350.0_f64 / 300.0).ln();
        let solution = solve_entropy(
            |t| {
                Ok(Surface {
                    h: 0.0,
                    s: 1000.0 * (t / 300.0).ln(),
                    cp: 1000.0,
                    z: 1.0,
                })
            },
            target,
            &algorithm(1.0e-8, 200),
        )
        .expect("a logarithmic surface converges");
        assert!((solution.temperature - 350.0).abs() <= 1.0e-6);
    }

    /// The first step is clamped to ten kelvin even when the Newton step is far larger.
    #[test]
    fn the_first_step_is_clamped_to_ten_kelvin() {
        let seen = std::cell::RefCell::new(Vec::new());
        let solution = solve_enthalpy(
            |t| {
                seen.borrow_mut().push(t);
                Ok(Surface {
                    h: 10.0 * (t - 300.0),
                    s: 0.0,
                    cp: 10.0,
                    z: 1.0,
                })
            },
            1.0e7,
            &algorithm(1.0e-8, 200),
        );
        assert!(
            solution.is_err(),
            "a target outside the reachable range should refuse"
        );
        let temperatures = seen.borrow();
        assert!(
            (temperatures[1] - temperatures[0]).abs() <= 10.0 + 1.0e-12,
            "the first step was {} K",
            (temperatures[1] - temperatures[0]).abs()
        );
    }

    /// A zero enthalpy target has no relative scale and is refused.
    #[test]
    fn a_zero_enthalpy_target_is_refused() {
        let error = solve_enthalpy(
            |t| {
                Ok(Surface {
                    h: t,
                    s: 0.0,
                    cp: 1.0,
                    z: 1.0,
                })
            },
            0.0,
            &algorithm(1.0e-8, 200),
        )
        .expect_err("zero target");
        assert!(
            matches!(error, AzothError::InvalidInput { .. }),
            "{error:?}"
        );
    }
}
