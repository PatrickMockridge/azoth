//! The safeguarded high-density root finder of NeqSim's `ReferenceEosLiquidDensitySolver`.
//!
//! A reference equation of state has one dilute and one dense root below its critical
//! temperature, and Newton from an ideal-gas guess reaches the dilute one. This scans
//! downward from a density ceiling, brackets the first positive-slope pressure crossing,
//! and refines it with a Chebyshev proxy and a Newton correction where a slope is
//! available, or with bisection where it is not. It returns `NaN` when no such root is
//! bracketed. The density is in mol/L and the pressure in kPa.

/// The lowest density the scan considers, mol/L.
const MIN_DENSITY: f64 = 0.02;
/// The density ceiling the scan starts from, mol/L.
const MAX_DENSITY: f64 = 60.0;
/// The scan's downward step factor.
const SEARCH_FACTOR: f64 = 0.9;
/// The scan's iteration cap.
const MAX_SEARCH_ITERATIONS: usize = 80;
/// The bisection's iteration cap.
const MAX_BISECTION_ITERATIONS: usize = 60;
/// The Chebyshev–Lobatto inner node offset, `sqrt(0.5)`.
const CHEBYSHEV_NODE_OFFSET: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Find the highest mechanically stable density root at `target`, scanning from the
/// ceiling downward, without a pressure slope.
#[must_use]
#[allow(dead_code)] // the ported overload; the model answers through `solve_with_slope`
pub fn solve<F: Fn(f64) -> f64>(target: f64, pressure: F) -> f64 {
    solve_core(
        target,
        pressure,
        None::<fn() -> f64>,
        MIN_DENSITY,
        MAX_DENSITY,
    )
}

/// Find the highest mechanically stable density root at `target`, using the supplied
/// slope at the density most recently passed to `pressure`.
#[must_use]
pub fn solve_with_slope<F: Fn(f64) -> f64, S: Fn() -> f64>(
    target: f64,
    pressure: F,
    slope: S,
) -> f64 {
    solve_core(target, pressure, Some(slope), MIN_DENSITY, MAX_DENSITY)
}

/// Locate a mechanically stable high-density root within explicit bounds.
#[must_use]
#[allow(dead_code)] // the ported bounds overload, pinned by this module's tests
pub fn solve_in<F: Fn(f64) -> f64, S: Fn() -> f64>(
    target: f64,
    pressure: F,
    slope: Option<S>,
    minimum: f64,
    maximum: f64,
) -> f64 {
    solve_core(target, pressure, slope, minimum, maximum)
}

fn solve_core<F: Fn(f64) -> f64, S: Fn() -> f64>(
    target: f64,
    pressure: F,
    slope: Option<S>,
    minimum: f64,
    maximum: f64,
) -> f64 {
    let mut upper = maximum;
    let mut upper_residual = residual(target, upper, &pressure);
    let mut upper_slope = slope.as_ref().map_or(f64::NAN, |s| s());
    for _ in 0..MAX_SEARCH_ITERATIONS {
        let mut lower = upper * SEARCH_FACTOR;
        if lower < minimum {
            if minimum <= MIN_DENSITY || upper <= minimum {
                break;
            }
            lower = minimum;
        }
        let lower_residual = residual(target, lower, &pressure);
        let lower_slope = slope.as_ref().map_or(f64::NAN, |s| s());
        if is_bracket(lower_residual, upper_residual) {
            if let Some(slope) = slope.as_ref() {
                let density = chebyshev_root(
                    target,
                    &pressure,
                    slope,
                    lower,
                    upper,
                    lower_residual,
                    upper_residual,
                );
                if density.is_finite() {
                    return density;
                }
            }
            return bisect(target, lower, upper, &pressure);
        }
        // A negative-to-positive slope interval can hide two crossings even if both
        // endpoint pressures are above target.
        if lower_residual > 0.0 && upper_residual > 0.0 && lower_slope < 0.0 && upper_slope > 0.0 {
            if let Some(slope) = slope.as_ref() {
                let recovered = recover_hidden_root(
                    target,
                    &pressure,
                    slope,
                    lower,
                    upper,
                    lower_slope,
                    upper_slope,
                );
                if recovered.is_finite() {
                    return recovered;
                }
            }
        }
        upper = lower;
        upper_residual = lower_residual;
        upper_slope = lower_slope;
    }
    f64::NAN
}

/// Check for a pressure minimum between two above-target endpoints, using a quadratic
/// Chebyshev proxy for the pressure slope to seed a bracketed search. Any recovered
/// density is checked against the exact equation.
fn recover_hidden_root<F: Fn(f64) -> f64, S: Fn() -> f64>(
    target: f64,
    pressure: &F,
    slope: &S,
    lower: f64,
    upper: f64,
    lower_slope: f64,
    upper_slope: f64,
) -> f64 {
    let center = 0.5 * (lower + upper);
    let half_width = 0.5 * (upper - lower);
    let at_center = residual(target, center, pressure);
    let center_slope = slope();
    let linear = 0.5 * (upper_slope - lower_slope);
    let quadratic = 0.5 * (upper_slope + lower_slope) - center_slope;
    let discriminant = linear * linear - 4.0 * quadratic * center_slope;
    let proxy_zero = -2.0 * center_slope / (linear + discriminant.sqrt());
    let use_proxy = proxy_zero.abs() < 1.0;
    let mut trial = if use_proxy {
        center + half_width * proxy_zero
    } else {
        center
    };
    let mut at_trial = if use_proxy {
        residual(target, trial, pressure)
    } else {
        at_center
    };
    let mut slope_at_trial = if use_proxy { slope() } else { center_slope };

    let mut lo = lower;
    let mut hi = upper;
    for _ in 0..32 {
        if !at_trial.is_finite() || !slope_at_trial.is_finite() {
            return f64::NAN;
        }
        if at_trial <= 0.0 {
            let density = bisect(target, trial, upper, pressure);
            if density.is_finite() {
                let closure = residual(target, density, pressure);
                if closure.abs() <= pressure_tolerance(target) && slope() > 0.0 {
                    return density;
                }
            }
            return f64::NAN;
        }
        if slope_at_trial < 0.0 {
            lo = trial;
        } else {
            hi = trial;
        }
        trial = 0.5 * (lo + hi);
        if !(lo < trial && trial < hi) {
            break;
        }
        at_trial = residual(target, trial, pressure);
        slope_at_trial = slope();
    }
    f64::NAN
}

/// Interpolate the residual on a bracket using five Chebyshev–Lobatto nodes. Require a
/// monotone proxy, use it to seed a safeguarded Newton solve, and accept only a
/// positive-slope root of the original equation.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN proxy must be rejected, not ordered
fn chebyshev_root<F: Fn(f64) -> f64, S: Fn() -> f64>(
    target: f64,
    pressure: &F,
    slope: &S,
    mut lower: f64,
    mut upper: f64,
    left: f64,
    right: f64,
) -> f64 {
    let middle = 0.5 * (lower + upper);
    let half_width = 0.5 * (upper - lower);
    let node_offset = CHEBYSHEV_NODE_OFFSET;
    let inner_left = residual(target, middle - half_width * node_offset, pressure);
    let at_middle = residual(target, middle, pressure);
    let inner_right = residual(target, middle + half_width * node_offset, pressure);

    // Degree-four cosine transform with half weights at the endpoints.
    let even_endpoints = 0.5 * (left + right);
    let odd_endpoints = 0.5 * (right - left);
    let inner_sum = inner_left + inner_right;
    let inner_difference = inner_right - inner_left;
    let c0 = 0.25 * (even_endpoints + inner_sum + at_middle);
    let c1 = 0.5 * (odd_endpoints + node_offset * inner_difference);
    let c2 = 0.5 * (even_endpoints - at_middle);
    let c3 = 0.5 * (odd_endpoints - node_offset * inner_difference);
    let c4 = 0.25 * (even_endpoints - inner_sum + at_middle);
    // On [-1, 1], |T'_k| is bounded by k squared. This ensures one root of the proxy.
    if !(c1 > 4.0 * c2.abs() + 9.0 * c3.abs() + 16.0 * c4.abs()) {
        return f64::NAN;
    }

    let mut lo = -1.0;
    let mut hi = 1.0;
    for _ in 0..24 {
        let x = 0.5 * (lo + hi);
        let x2 = x * x;
        let proxy = c0
            + x * (c1 + c3 * (4.0 * x2 - 3.0))
            + c2 * (2.0 * x2 - 1.0)
            + c4 * (8.0 * x2 * (x2 - 1.0) + 1.0);
        if proxy <= 0.0 {
            lo = x;
        } else {
            hi = x;
        }
    }

    let mut density = middle + half_width * 0.5 * (lo + hi);
    for _ in 0..5 {
        let value = residual(target, density, pressure);
        let slope_at_density = slope();
        if !value.is_finite() || !slope_at_density.is_finite() || slope_at_density <= 0.0 {
            return f64::NAN;
        }
        if value.abs() <= pressure_tolerance(target) {
            return density;
        }
        if value < 0.0 {
            lower = density;
        } else {
            upper = density;
        }
        density -= value / slope_at_density;
        if !(density > lower && density < upper) {
            return f64::NAN;
        }
    }
    f64::NAN
}

/// Refine a positive-slope pressure crossing by bisection.
fn bisect<F: Fn(f64) -> f64>(target: f64, mut lower: f64, mut upper: f64, pressure: &F) -> f64 {
    let lower_residual = residual(target, lower, pressure);
    for _ in 0..MAX_BISECTION_ITERATIONS {
        let middle = 0.5 * (lower + upper);
        let middle_residual = residual(target, middle, pressure);
        if !middle_residual.is_finite() {
            return f64::NAN;
        }
        if middle_residual.abs() <= pressure_tolerance(target) {
            return middle;
        }
        if middle_residual <= 0.0 {
            lower = middle;
        } else {
            upper = middle;
        }
    }
    let density = 0.5 * (lower + upper);
    let final_residual = residual(target, density, pressure);
    if lower_residual.is_finite() && final_residual.abs() <= 10.0 * pressure_tolerance(target) {
        density
    } else {
        f64::NAN
    }
}

/// The pressure residual at a trial density.
fn residual<F: Fn(f64) -> f64>(target: f64, density: f64, pressure: &F) -> f64 {
    pressure(density) - target
}

/// Whether endpoints bracket a positive-slope root.
fn is_bracket(lower_residual: f64, upper_residual: f64) -> bool {
    lower_residual.is_finite()
        && upper_residual.is_finite()
        && lower_residual <= 0.0
        && upper_residual > 0.0
}

/// The pressure convergence tolerance in kPa, kept below saturation closure tolerances.
fn pressure_tolerance(target: f64) -> f64 {
    1.0e-9_f64.max(target.abs() * 1.0e-11)
}

#[cfg(test)]
mod tests {
    use super::{solve, solve_in, solve_with_slope};

    /// `P(D) = 1000 D`, so every solve has the same exact root.
    fn linear(d: f64) -> f64 {
        1000.0 * d
    }

    #[test]
    fn the_scan_finds_a_stable_root_without_a_slope() {
        let density = solve(10_000.0, linear);
        assert!((density - 10.0).abs() < 1e-9);
    }

    #[test]
    fn the_chebyshev_refinement_finds_the_same_root() {
        let density = solve_with_slope(10_000.0, linear, || 1000.0);
        assert!((density - 10.0).abs() < 1e-9);
    }

    #[test]
    fn explicit_bounds_are_honoured() {
        let density = solve_in(3_000.0, linear, None::<fn() -> f64>, 1.0, 5.0);
        assert!((density - 3.0).abs() < 1e-9);
    }

    #[test]
    fn an_unbracketed_target_is_nan() {
        assert!(solve(1.0e9, linear).is_nan());
    }
}
