//! `eos.cricondenbar_refinement` and `eos.cricondentherm_refinement`.
//!
//! Specs: `specs/models/eos/{cricondenbar_refinement,cricondentherm_refinement}.toml`
//!
//! Both port NeqSim's `EnvelopeExtremum` at the pinned `588eeac` - the bordered
//! continuation corrector that `CricondenBarFlash` and `CricondenThermFlash` call from
//! their `run()`. The seed is the caller's traced extremum (`calcPTphaseEnvelope`'s
//! `cricondenbar`/`cricondentherm` and the phase compositions beside it); this module
//! corrects the equilibrium at a fixed `ln T` (pressure maximum) or `ln P` (temperature
//! maximum), solves the local tangent `J t = e_{n+1}`, and searches the zero of the
//! dependent slope under a negative-curvature check.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};

use crate::mixture::{Mixture, PhaseState, RootSide};
use crate::pt_phase_envelope::{
    JacobianForm, LastRow, compositions, normalised, point_with, solve_linear,
};

/// `EnvelopeExtremum.solve`'s search cap.
const SEARCH_MAX: u32 = 20;
/// `EnvelopeExtremum.slopeAt`'s corrector cap.
const CORRECTOR_MAX: u32 = 20;
/// The forward-difference increment for the curvature check.
const CURVATURE_INCREMENT: f64 = 1.0e-4;
/// A slope below this is stationary.
const STATIONARY: f64 = 1.0e-8;
/// The coordinate step clamp.
const STEP_CLAMP: f64 = 0.08;
/// `slopeAt`'s residual tolerance.
const CORRECTOR_TOLERANCE: f64 = 1.0e-10;
/// The Newton step scaling divisor.
const STEP_SCALE: f64 = 0.5;
/// The two phases must differ by this much.
const SPLIT_TOLERANCE: f64 = 1.0e-7;
/// A feed fraction below this is an absent slot.
const SLOT_Z: f64 = 1.0e-12;
/// A vapour fraction this close to an end is flipped to the other end.
const BETA_EPSILON: f64 = 1.0e-8;

/// The converged refinement, before the caller's units and result type.
pub(crate) struct Refined {
    pub(crate) temperature: f64,
    pub(crate) pressure: f64,
    pub(crate) liquid: Vec<f64>,
    pub(crate) vapour: Vec<f64>,
    pub(crate) k: Vec<f64>,
    pub(crate) beta: f64,
}

/// The shared `EnvelopeExtremum.refine`.
#[allow(clippy::too_many_arguments)] // the class's own seed parameters
pub(crate) fn refine(
    mixture: &Mixture,
    t_seed: ThermodynamicTemperature,
    p_seed: Pressure,
    z: &[f64],
    x_seed: &[f64],
    y_seed: &[f64],
    beta_seed: f64,
    max_pressure: bool,
) -> Result<Refined> {
    let n = mixture.len();
    crate::phase_boundary::check_composition(z, n, "z")?;
    if x_seed.len() != n || y_seed.len() != n {
        return Err(AzothError::invalid_input(
            "x",
            format!(
                "the seed carries {n} components, so x and y need {n} entries each; \
                 got {a} and {b}",
                a = x_seed.len(),
                b = y_seed.len()
            ),
        ));
    }
    // `check_composition` tests `sum - 1`, and a NaN total is false in that comparison, so a
    // non-finite seed slips past it and fails later on a field that is not the caller's.
    if z.iter().any(|&value| !value.is_finite()) {
        return Err(AzothError::invalid_input(
            "z",
            "the feed is not a composition",
        ));
    }
    if !t_seed.value.is_finite() || t_seed.value <= 0.0 {
        return Err(AzothError::invalid_input(
            "T",
            format!("the seed temperature {} K is not a state", t_seed.value),
        ));
    }
    if !p_seed.value.is_finite() || p_seed.value <= 0.0 {
        return Err(AzothError::invalid_input(
            "P",
            format!("the seed pressure {} Pa is not a state", p_seed.value),
        ));
    }
    if !beta_seed.is_finite() || !(0.0..=1.0).contains(&beta_seed) {
        return Err(AzothError::invalid_input(
            "beta",
            format!("the vapour fraction {beta_seed} is outside [0, 1]"),
        ));
    }

    // `EnvelopeExtremum.refine`'s slot filter: a trace may compact a zero-z component,
    // or leave a full-length array with the component zeroed on both phases.
    let mut filtered = false;
    for i in 0..n {
        if z[i] >= SLOT_Z && x_seed[i] == 0.0 && y_seed[i] == 0.0 {
            filtered = true;
            break;
        }
    }
    let mut slots = vec![usize::MAX; n];
    let mut seed_components = 0usize;
    for i in 0..n {
        if filtered && z[i] < SLOT_Z {
            slots[i] = usize::MAX;
        } else {
            slots[i] = seed_components;
            seed_components += 1;
        }
    }
    if seed_components < 2 {
        return Err(AzothError::invalid_input(
            "x",
            "the seed needs at least two components with a phase composition",
        ));
    }

    let mut k = vec![1.0; n];
    let mut split = 0.0;
    let mut x_distance = 0.0;
    let mut y_distance = 0.0;
    for i in 0..n {
        let slot = slots[i];
        if slot != usize::MAX && z[i] > 0.0 {
            let xi = x_seed[slot];
            let yi = y_seed[slot];
            if !(xi > 0.0 && yi > 0.0 && xi.is_finite() && yi.is_finite()) {
                return Err(AzothError::invalid_input(
                    "x",
                    format!(
                        "component {i} has a non-positive or non-finite seed composition \
                         ({xi}, {yi})"
                    ),
                ));
            }
            k[i] = yi / xi;
            split += (xi - yi).abs();
            x_distance += (xi - z[i]).abs();
            y_distance += (yi - z[i]).abs();
        }
    }
    if split <= SPLIT_TOLERANCE {
        return Err(AzothError::invalid_input(
            "x",
            format!("the two seed phases are not distinct (split {split:e})"),
        ));
    }

    // The class flips a seed at an end of the vapour-fraction range to the other end.
    let mut beta = beta_seed;
    if beta.min(1.0 - beta) < BETA_EPSILON {
        beta = if y_distance < x_distance {
            beta.max(1.0 - beta)
        } else {
            beta.min(1.0 - beta)
        };
    }

    // `seedFugacityError`: choose the GAS/OIL assignment that leaves the smaller residual.
    let gas_first_error = seed_fugacity_error(mixture, t_seed, p_seed, z, &k, beta, true)?;
    let liquid_first_error = seed_fugacity_error(mixture, t_seed, p_seed, z, &k, beta, false)?;
    let gas_first = if gas_first_error == liquid_first_error {
        let (first, second) = seed_states(mixture, t_seed, p_seed, z, &k, beta, true)?;
        first.z >= second.z
    } else {
        gas_first_error < liquid_first_error
    };

    // Canonicalise to phase 0 = vapour, phase 1 = liquid. The class's alternative
    // assignment is the same equations with K inverted and the fractions exchanged.
    let (k, beta) = if gas_first {
        (k, beta)
    } else {
        let k_inv = k.iter().map(|value| 1.0 / value).collect::<Vec<f64>>();
        (k_inv, 1.0 - beta)
    };

    let mut u = Vec::with_capacity(n + 2);
    for value in &k {
        u.push(value.ln());
    }
    u.push(t_seed.value.ln());
    u.push(p_seed.value.ln());

    let mut corrector = Corrector {
        mixture,
        z,
        beta,
        u,
        independent: if max_pressure { n } else { n + 1 },
        dependent: if max_pressure { n + 1 } else { n },
        tangent: None,
    };
    corrector.solve()?;

    let k_final: Vec<f64> = corrector.u[..n].iter().map(|value| value.exp()).collect();
    let t_final = corrector.u[n].exp();
    let p_final = corrector.u[n + 1].exp();
    let (x_raw, y_raw) = compositions(z, &k_final, beta);
    let liquid = normalised(&x_raw);
    let vapour = normalised(&y_raw);

    // The class writes the phase arrays back in the tracer's own slots.
    let mut liquid_out = vec![0.0; n];
    let mut vapour_out = vec![0.0; n];
    for i in 0..n {
        let slot = slots[i];
        if slot != usize::MAX {
            liquid_out[slot] = liquid[i];
            vapour_out[slot] = vapour[i];
        }
    }

    Ok(Refined {
        temperature: t_final,
        pressure: p_final,
        liquid: liquid_out,
        vapour: vapour_out,
        k: k_final,
        beta: corrector.beta,
    })
}

/// The phase states for one root assignment, at the seed compositions derived from `K`.
fn seed_states(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    k: &[f64],
    beta: f64,
    gas_first: bool,
) -> Result<(PhaseState, PhaseState)> {
    let (x_raw, y_raw) = compositions(z, k, beta);
    let x = normalised(&x_raw);
    let y = normalised(&y_raw);
    let reduced = mixture.reduced_parameters(t, p)?;
    if gas_first {
        Ok((
            mixture.phase_state(&reduced, &y, RootSide::Vapour)?,
            mixture.phase_state(&reduced, &x, RootSide::Liquid)?,
        ))
    } else {
        Ok((
            mixture.phase_state(&reduced, &y, RootSide::Liquid)?,
            mixture.phase_state(&reduced, &x, RootSide::Vapour)?,
        ))
    }
}

/// `EnvelopeExtremum.seedFugacityError`: the squared log-fugacity residual of one order.
fn seed_fugacity_error(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    k: &[f64],
    beta: f64,
    gas_first: bool,
) -> Result<f64> {
    let (first, second) = seed_states(mixture, t, p, z, k, beta, gas_first)?;
    let mut error = 0.0;
    for i in 0..z.len() {
        if z[i] > 0.0 {
            let residual = k[i].ln() + first.ln_phi[i] - second.ln_phi[i];
            error += residual * residual;
        }
    }
    Ok(error)
}

/// `EnvelopeExtremum`'s bordered corrector and slope search.
struct Corrector<'a> {
    mixture: &'a Mixture,
    z: &'a [f64],
    beta: f64,
    u: Vec<f64>,
    independent: usize,
    dependent: usize,
    tangent: Option<Vec<f64>>,
}

impl Corrector<'_> {
    fn solve(&mut self) -> Result<()> {
        let mut coordinate = self.u[self.independent];
        let mut previous_coordinate = f64::NAN;
        let mut previous_slope = f64::NAN;
        let mut stationary_solution: Option<Vec<f64>> = None;
        let mut last_slope = f64::NAN;
        for _ in 0..SEARCH_MAX {
            let slope = self.slope_at(coordinate)?;
            last_slope = slope;
            let stationary = slope.abs() < STATIONARY;
            let curvature = (slope - previous_slope) / (coordinate - previous_coordinate);
            if stationary || curvature >= 0.0 || !curvature.is_finite() {
                if stationary {
                    stationary_solution = Some(self.u.clone());
                }
                let forward = self.slope_at(coordinate + CURVATURE_INCREMENT)?;
                let fresh = (forward - slope) / CURVATURE_INCREMENT;
                if fresh >= 0.0 || !fresh.is_finite() {
                    return Err(AzothError::SolverNotConverged {
                        iterations: SEARCH_MAX,
                        residual: slope,
                        tolerance: STATIONARY,
                    });
                }
                if stationary {
                    if let Some(solution) = stationary_solution.take() {
                        self.u = solution;
                    }
                    return Ok(());
                }
                let step = -slope / fresh;
                if !step.is_finite() {
                    return Err(AzothError::SolverNotConverged {
                        iterations: SEARCH_MAX,
                        residual: slope,
                        tolerance: STATIONARY,
                    });
                }
                coordinate += step.clamp(-STEP_CLAMP, STEP_CLAMP);
                continue;
            }
            previous_coordinate = coordinate;
            previous_slope = slope;
            let step = -slope / curvature;
            if !step.is_finite() {
                return Err(AzothError::SolverNotConverged {
                    iterations: SEARCH_MAX,
                    residual: slope,
                    tolerance: STATIONARY,
                });
            }
            coordinate += step.clamp(-STEP_CLAMP, STEP_CLAMP);
        }
        Err(AzothError::SolverNotConverged {
            iterations: SEARCH_MAX,
            residual: last_slope,
            tolerance: STATIONARY,
        })
    }

    /// Correct at one fixed coordinate and return the dependent tangent component.
    fn slope_at(&mut self, coordinate: f64) -> Result<f64> {
        let n = self.z.len();
        if !coordinate.is_finite() {
            return Err(AzothError::SolverNotConverged {
                iterations: 0,
                residual: f64::NAN,
                tolerance: CORRECTOR_TOLERANCE,
            });
        }
        if let Some(tangent) = &self.tangent {
            let delta = coordinate - self.u[self.independent];
            if delta.is_finite() {
                for (value, tangent) in self.u.iter_mut().zip(tangent) {
                    *value += delta * tangent;
                }
            }
        }
        self.u[self.independent] = coordinate;
        let spec = LastRow::Pinned {
            index: self.independent,
            value: coordinate,
        };
        let mut last_residual = f64::NAN;
        for iteration in 0..CORRECTOR_MAX {
            let point = point_with(
                self.mixture,
                &self.u,
                self.beta,
                self.z,
                spec,
                true,
                JacobianForm::UpstreamRaw,
            )?;
            let residual = norm2(&point.f);
            last_residual = residual;
            if residual < CORRECTOR_TOLERANCE {
                let k = self.u[..n]
                    .iter()
                    .map(|value| value.exp())
                    .collect::<Vec<f64>>();
                let (x_raw, y_raw) = compositions(self.z, &k, self.beta);
                let x = normalised(&x_raw);
                let y = normalised(&y_raw);
                let split: f64 = x.iter().zip(&y).map(|(a, b)| (a - b).abs()).sum();
                if split <= SPLIT_TOLERANCE {
                    return Err(AzothError::SolverNotConverged {
                        iterations: iteration + 1,
                        residual,
                        tolerance: CORRECTOR_TOLERANCE,
                    });
                }
                let mut jac = point
                    .jac
                    // claim-ok: every_case_in_the_spec
                    .expect("the Jacobian was asked for");
                let mut rhs = vec![0.0; n + 2];
                rhs[n + 1] = 1.0;
                let tangent =
                    solve_linear(&mut jac, &mut rhs).ok_or(AzothError::SolverNotConverged {
                        iterations: iteration + 1,
                        residual,
                        tolerance: CORRECTOR_TOLERANCE,
                    })?;
                if tangent.iter().any(|value| !value.is_finite()) {
                    return Err(AzothError::SolverNotConverged {
                        iterations: iteration + 1,
                        residual,
                        tolerance: CORRECTOR_TOLERANCE,
                    });
                }
                let slope = tangent[self.dependent];
                self.tangent = Some(tangent);
                return Ok(slope);
            }
            let mut jac = point
                .jac
                // claim-ok: every_case_in_the_spec
                .expect("the Jacobian was asked for");
            let mut b = point.f;
            let step = solve_linear(&mut jac, &mut b).ok_or(AzothError::SolverNotConverged {
                iterations: iteration + 1,
                residual,
                tolerance: CORRECTOR_TOLERANCE,
            })?;
            if step.iter().any(|value| !value.is_finite()) {
                return Err(AzothError::SolverNotConverged {
                    iterations: iteration + 1,
                    residual,
                    tolerance: CORRECTOR_TOLERANCE,
                });
            }
            let scale = (norm2(&step) / STEP_SCALE).max(1.0);
            for (value, step) in self.u.iter_mut().zip(&step) {
                *value -= step / scale;
            }
        }
        Err(AzothError::SolverNotConverged {
            iterations: CORRECTOR_MAX,
            residual: last_residual,
            tolerance: CORRECTOR_TOLERANCE,
        })
    }
}

fn norm2(values: &[f64]) -> f64 {
    values.iter().map(|value| value * value).sum::<f64>().sqrt()
}
