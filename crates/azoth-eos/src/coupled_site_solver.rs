//! Coupled molar-volume and association-site-fraction solvers.
//!
//! The four Statoil CPA variants solve the normalized density `zeta = B/(n V)` and the
//! site fractions together. Their flows differ in site basis (all sites or grouped site
//! types), Jacobian strategy (Newton or Broyden updates) and recovery/restart rules; the
//! primitives that build the residual, Jacobian and steps are shared here.

use azoth_core::Result;

use crate::Cubic;
use crate::association::{Association, Rdf, SiteTypes};
use crate::mixture::{Mixture, ReducedParameters, RootSide};

const MAX_ITERATIONS: usize = 100;
const CONVERGENCE_TOL: f64 = 1.0e-12;
const MAX_REL_STEP: f64 = 0.5;
const MAX_REL_STEP_REDUCED: f64 = 0.9;
const MIN_NEWTON_STEPS: usize = 2;
const BROYDEN_SWITCH_TOL: f64 = 1.0e-4;
const STALL_RATIO: f64 = 0.3;
const PIVOT_GUARD: f64 = 1.0e-30;

/// Which coupled solver a phase model runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoupledVariant {
    /// `PhaseSrkCPAfullyImplicit`: Newton over all sites with adaptive damping and recovery.
    FullyImplicit,
    /// `PhaseSrkCPABroydenImplicit`: Newton then Broyden updates over all sites.
    BroydenImplicit,
    /// `PhaseSrkCPAfullyImplicitReduced`: Newton over site types.
    FullyImplicitReduced,
    /// `PhaseSrkCPAreduced`: Newton then Broyden updates over site types.
    Reduced,
}

impl CoupledVariant {
    fn is_reduced(self) -> bool {
        matches!(self, Self::FullyImplicitReduced | Self::Reduced)
    }
}

/// The coupled solve's outcome and diagnostics.
///
/// `z_factor` is `Some` only when the coupled loop converged; when it is `None` the
/// model takes the parent nested path.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CoupledOutcome {
    pub(crate) z_factor: Option<f64>,
    pub(crate) ran: bool,
    pub(crate) iterations: usize,
    pub(crate) jacobian_evals: usize,
    pub(crate) broyden_updates: usize,
    pub(crate) num_types: usize,
    pub(crate) full_sites: usize,
}

impl CoupledOutcome {
    fn parent(full_sites: usize) -> Self {
        Self {
            z_factor: None,
            ran: false,
            iterations: 0,
            jacobian_evals: 0,
            broyden_updates: 0,
            num_types: 0,
            full_sites,
        }
    }
}

struct Basis {
    full: usize,
    sites: usize,
    multiplicity: Vec<f64>,
    component: Vec<usize>,
    rep: Vec<usize>,
    site_to_type: Vec<usize>,
}

impl Basis {
    fn full(association: &Association) -> Self {
        let ns = association.site_count();
        Self {
            full: ns,
            sites: ns,
            multiplicity: vec![1.0; ns],
            component: (0..ns).map(|i| association.component_of_site(i)).collect(),
            rep: (0..ns).collect(),
            site_to_type: (0..ns).collect(),
        }
    }

    fn reduced(association: &Association, delta_nog: &[f64]) -> Self {
        let ns = association.site_count();
        let types: SiteTypes = association.site_types(delta_nog, ns);
        Self {
            full: ns,
            sites: types.rep_site.len(),
            multiplicity: types.multiplicity.into_iter().map(|m| m as f64).collect(),
            component: types.component,
            rep: types.rep_site,
            site_to_type: types.site_to_type,
        }
    }

    fn weights(&self, x: &[f64]) -> Vec<f64> {
        (0..self.sites)
            .map(|a| self.multiplicity[a] * x[self.component[a]])
            .collect()
    }

    fn expand(&self, x_type: &[f64]) -> Vec<f64> {
        (0..self.full)
            .map(|i| x_type[self.site_to_type[i]])
            .collect()
    }

    fn delta_matrix(&self, delta_nog: &[f64], g: f64) -> Vec<f64> {
        let p = self.sites;
        let ns = self.full;
        let mut delta = vec![0.0; p * p];
        for a in 0..p {
            for b in 0..p {
                delta[a * p + b] = delta_nog[self.rep[a] * ns + self.rep[b]] * g;
            }
        }
        delta
    }
}

struct Context<'a> {
    association: Association,
    x: &'a [f64],
    covolumes: Vec<f64>,
    basis: Basis,
    delta_nog: Vec<f64>,
    a_mix: f64,
    b_mix: f64,
    b_vol: f64,
    t: f64,
    tc_pseudo: f64,
    cubic: Cubic,
}

struct Evaluated {
    v: f64,
    z: f64,
    g: f64,
    gcpav: f64,
    gdv1: f64,
    delta: Vec<f64>,
    red_sum: Vec<f64>,
    residual_x: Vec<f64>,
    residual_h: f64,
    max_residual: f64,
    sum_fvv: f64,
    f_cubic: f64,
}

impl Context<'_> {
    fn rdf(&self, v: f64) -> Rdf {
        Rdf::with_form(&self.covolumes, self.x, v, self.association.rdf_form())
    }

    fn evaluate(&self, zeta: f64, x_type: &[f64], rdf: &Rdf) -> Evaluated {
        let p = self.basis.sites;
        let v = self.b_vol / zeta;
        let z = self.b_mix / zeta;
        let g = rdf.g;
        let gcpav = rdf.d_ln_g_dv;
        let gdv1 = gcpav - 1.0 / v;
        let delta = self.basis.delta_matrix(&self.delta_nog, g);
        let weights = self.basis.weights(self.x);

        let mut red_sum = vec![0.0; p];
        for a in 0..p {
            let mut sum = 0.0;
            for b in 0..p {
                sum += weights[b] * delta[a * p + b] * x_type[b];
            }
            red_sum[a] = sum;
        }
        let mut residual_x = vec![0.0; p];
        let mut max_residual: f64 = 0.0;
        for a in 0..p {
            residual_x[a] = x_type[a] - 1.0 / (1.0 + red_sum[a] / v);
            max_residual = max_residual.max(residual_x[a].abs());
        }
        let mut c_sum = 0.0;
        for a in 0..p {
            c_sum += weights[a] * x_type[a] * red_sum[a];
        }
        let sum_fv = (c_sum / v) * gdv1;
        let sum_fvv = (c_sum / v) * (gdv1 * gdv1 + rdf.d2_ln_g_dv2 + 1.0 / (v * v));
        let b = self.b_mix;
        let q = (z + self.cubic.delta1() * b) * (z + self.cubic.delta2() * b);
        let f_cubic = z - z / (z - b) + self.a_mix * z / q;
        let residual_h = -zeta * f_cubic + 0.5 * self.b_vol * sum_fv;
        max_residual = max_residual.max(residual_h.abs());
        Evaluated {
            v,
            z,
            g,
            gcpav,
            gdv1,
            delta,
            red_sum,
            residual_x,
            residual_h,
            max_residual,
            sum_fvv,
            f_cubic,
        }
    }

    fn jacobian(&self, eval: &Evaluated, x_type: &[f64], zeta: f64) -> Vec<f64> {
        let p = self.basis.sites;
        let dim = p + 1;
        let weights = self.basis.weights(self.x);
        let mut jac = vec![0.0; dim * dim];
        let dv_dzeta = -self.b_vol / (zeta * zeta);
        for a in 0..p {
            let xa2 = x_type[a] * x_type[a];
            for b in 0..p {
                let diagonal = if a == b { 1.0 } else { 0.0 };
                jac[a * dim + b] = diagonal + xa2 * weights[b] * eval.delta[a * p + b] / eval.v;
            }
            let mut sum_deriv = 0.0;
            for b in 0..p {
                let dlt = eval.delta[a * p + b];
                let d_delta_dv = dlt * eval.gcpav;
                sum_deriv +=
                    weights[b] * x_type[b] * (d_delta_dv * eval.v - dlt) / (eval.v * eval.v);
            }
            jac[a * dim + p] = xa2 * sum_deriv * dv_dzeta;
            jac[p * dim + a] = self.b_vol * weights[a] / eval.v * eval.gdv1 * eval.red_sum[a];
        }
        let z = eval.z;
        let b = self.b_mix;
        let q = (z + self.cubic.delta1() * b) * (z + self.cubic.delta2() * b);
        let q_prime = 2.0 * z + self.cubic.delta_sum() * b;
        let f_prime = 1.0 + b / ((z - b) * (z - b)) + self.a_mix * (q - z * q_prime) / (q * q);
        let d_fcpa_dv_dv = -0.5 * eval.sum_fvv;
        jac[p * dim + p] =
            -eval.f_cubic + z * f_prime + (self.b_vol * self.b_vol / (zeta * zeta)) * d_fcpa_dv_dv;
        jac
    }

    fn initial_zeta(&self) -> f64 {
        let zeta = 2.0 / (2.0 + self.t / self.tc_pseudo);
        zeta.clamp(1.0e-8, 1.0 - 1.0e-8)
    }

    fn restart_zeta(&self) -> f64 {
        self.b_mix.clamp(1.0e-8, 1.0 - 1.0e-8)
    }

    fn warm_up(&self, zeta: f64, g: f64, x_type: &mut [f64], sweeps: usize) {
        let p = self.basis.sites;
        let v = self.b_vol / zeta;
        let mut x_full = self.basis.expand(x_type);
        let _ = solve_x2(
            &self.association,
            &self.delta_nog,
            g,
            &mut x_full,
            self.x,
            v,
            sweeps,
        );
        for a in 0..p {
            x_type[a] = x_full[self.basis.rep[a]];
        }
    }
}

fn solve_x2(
    association: &Association,
    delta_nog: &[f64],
    g: f64,
    x_full: &mut [f64],
    x_comp: &[f64],
    v: f64,
    max_iter: usize,
) -> bool {
    let ns = association.site_count();
    let site_moles: Vec<f64> = (0..ns)
        .map(|j| x_comp[association.component_of_site(j)])
        .collect();
    let delta: Vec<f64> = delta_nog.iter().map(|value| value * g).collect();
    let mut iterations = 0;
    let mut err;
    loop {
        iterations += 1;
        err = 0.0;
        for i in 0..ns {
            let old = x_full[i];
            let mut sum = 0.0;
            for j in 0..ns {
                sum += site_moles[j] * delta[i * ns + j] * x_full[j];
            }
            let new = 1.0 / (1.0 + sum / v);
            x_full[i] = new;
            err += ((old - new) / new).abs();
        }
        if !(err > CONVERGENCE_TOL && iterations < max_iter) {
            break;
        }
    }
    err < CONVERGENCE_TOL
}

fn solve_linear(matrix: &mut [f64], rhs: &mut [f64], n: usize) -> bool {
    for col in 0..n {
        let mut pivot_row = col;
        let mut pivot_abs = matrix[col * n + col].abs();
        for row in (col + 1)..n {
            let value = matrix[row * n + col].abs();
            if value > pivot_abs {
                pivot_abs = value;
                pivot_row = row;
            }
        }
        if pivot_abs < PIVOT_GUARD {
            return false;
        }
        if pivot_row != col {
            for k in 0..n {
                matrix.swap(col * n + k, pivot_row * n + k);
            }
            rhs.swap(col, pivot_row);
        }
        let pivot = matrix[col * n + col];
        for row in (col + 1)..n {
            let factor = matrix[row * n + col] / pivot;
            for k in (col + 1)..n {
                matrix[row * n + k] -= factor * matrix[col * n + k];
            }
            rhs[row] -= factor * rhs[col];
        }
    }
    for row in (0..n).rev() {
        let mut sum = rhs[row];
        for k in (row + 1)..n {
            sum -= matrix[row * n + k] * rhs[k];
        }
        rhs[row] = sum / matrix[row * n + row];
    }
    true
}

fn invert_matrix(matrix: &[f64], inverse: &mut [f64], n: usize) -> bool {
    let mut work = matrix.to_vec();
    for i in 0..n {
        for j in 0..n {
            inverse[i * n + j] = if i == j { 1.0 } else { 0.0 };
        }
    }
    for col in 0..n {
        let mut pivot_row = col;
        let mut pivot_abs = work[col * n + col].abs();
        for row in (col + 1)..n {
            let value = work[row * n + col].abs();
            if value > pivot_abs {
                pivot_abs = value;
                pivot_row = row;
            }
        }
        if pivot_abs < PIVOT_GUARD {
            return false;
        }
        if pivot_row != col {
            for k in 0..n {
                work.swap(col * n + k, pivot_row * n + k);
                inverse.swap(col * n + k, pivot_row * n + k);
            }
        }
        let pivot = work[col * n + col];
        for k in 0..n {
            work[col * n + k] /= pivot;
            inverse[col * n + k] /= pivot;
        }
        for row in 0..n {
            if row == col {
                continue;
            }
            let factor = work[row * n + col];
            for k in 0..n {
                work[row * n + k] -= factor * work[col * n + k];
                inverse[row * n + k] -= factor * inverse[col * n + k];
            }
        }
    }
    true
}

fn broyden_update(inverse: &mut [f64], dx: &[f64], df: &[f64], n: usize) {
    let mut h_df = vec![0.0; n];
    for i in 0..n {
        let mut sum = 0.0;
        for j in 0..n {
            sum += inverse[i * n + j] * df[j];
        }
        h_df[i] = sum;
    }
    let mut dx_h = vec![0.0; n];
    for j in 0..n {
        let mut sum = 0.0;
        for i in 0..n {
            sum += dx[i] * inverse[i * n + j];
        }
        dx_h[j] = sum;
    }
    let denom: f64 = (0..n).map(|j| dx_h[j] * df[j]).sum();
    if denom.abs() < PIVOT_GUARD {
        return;
    }
    let inv_denom = 1.0 / denom;
    for i in 0..n {
        let num = (dx[i] - h_df[i]) * inv_denom;
        for j in 0..n {
            inverse[i * n + j] += num * dx_h[j];
        }
    }
}

fn limit_step(
    dx: &[f64],
    x_type: &[f64],
    zeta: f64,
    p: usize,
    initial: f64,
    max_rel_step: f64,
) -> f64 {
    let mut max_step = initial;
    for k in 0..p {
        let proposed = x_type[k] + max_step * dx[k];
        if proposed < 1.0e-15 {
            let limit = max_rel_step * x_type[k] / dx[k].abs();
            max_step = max_step.min(limit);
        }
        if proposed > 1.0 {
            let limit = (1.0 - x_type[k]) / dx[k];
            max_step = max_step.min(limit.max(0.1));
        }
    }
    let proposed_zeta = zeta + max_step * dx[p];
    if proposed_zeta < 1.0e-10 {
        let limit = max_rel_step * zeta / dx[p].abs();
        max_step = max_step.min(limit);
    }
    if proposed_zeta > 1.0 - 1.0e-10 {
        let limit = (1.0 - 1.0e-10 - zeta) / dx[p];
        max_step = max_step.min(limit.max(0.1));
    }
    if dx[p].abs() / zeta.max(1.0e-10) > 0.3 {
        max_step = max_step.min(0.3 * zeta / dx[p].abs());
    }
    max_step
}

fn apply_step(x_type: &mut [f64], zeta: &mut f64, dx: &[f64], max_step: f64) {
    let p = x_type.len();
    for k in 0..p {
        x_type[k] = (x_type[k] + max_step * dx[k]).clamp(1.0e-15, 1.0);
    }
    *zeta = (*zeta + max_step * dx[p]).clamp(1.0e-10, 1.0 - 1.0e-10);
}

fn residual_vector(eval: &Evaluated, p: usize) -> Vec<f64> {
    let mut residual = Vec::with_capacity(p + 1);
    residual.extend_from_slice(&eval.residual_x);
    residual.push(eval.residual_h);
    residual
}

fn start(ctx: &Context<'_>) -> (f64, Vec<f64>) {
    let p = ctx.basis.sites;
    let zeta = ctx.initial_zeta();
    let mut x_type: Vec<f64> = vec![1.0; p];
    let needs_init = x_type
        .iter()
        .any(|value| !value.is_finite() || *value <= 1.0e-15 || *value >= 1.0);
    if needs_init {
        x_type.fill(0.5);
        let v = ctx.b_vol / zeta;
        let g = ctx.rdf(v).g;
        ctx.warm_up(zeta, g, &mut x_type, 10);
    }
    (zeta, x_type)
}

fn evaluate_with_guard(ctx: &Context<'_>, zeta: &mut f64, x_type: &[f64]) -> Evaluated {
    let v = ctx.b_vol / *zeta;
    let mut rdf = ctx.rdf(v);
    if rdf.g < 0.0 {
        *zeta = 1.0;
        rdf = ctx.rdf(ctx.b_vol / *zeta);
    }
    ctx.evaluate(*zeta, x_type, &rdf)
}

fn fully_implicit(ctx: &Context<'_>) -> CoupledOutcome {
    let p = ctx.basis.sites;
    let dim = p + 1;
    let (mut zeta, mut x_type) = start(ctx);
    let mut iterations = 0;
    let mut jacobian_evals = 0;
    let mut converged = false;
    let mut damping: f64 = 1.0;
    let mut prev_max = f64::MAX;
    let mut stall_count = 0;
    let mut restart_count = 0;
    let mut ss_recovery_count = 0;
    while iterations < MAX_ITERATIONS {
        iterations += 1;
        let eval = evaluate_with_guard(ctx, &mut zeta, &x_type);
        if eval.max_residual < CONVERGENCE_TOL && iterations > 1 {
            converged = true;
            break;
        }
        if eval.max_residual > prev_max * 0.999 && iterations > 2 {
            stall_count += 1;
            damping = (damping * 0.5).max(0.1);
        } else {
            stall_count = 0;
            damping = (damping * 1.5).min(1.0);
        }
        prev_max = eval.max_residual;
        if stall_count >= 4 && ss_recovery_count < 3 {
            ss_recovery_count += 1;
            stall_count = 0;
            damping = 1.0;
            ctx.warm_up(zeta, eval.g, &mut x_type, 5);
            continue;
        }
        if stall_count >= 6 && restart_count < 2 {
            restart_count += 1;
            stall_count = 0;
            damping = 1.0;
            // numerics-ok: NeqSim's restart writes Double.MAX_VALUE to the same
            // previous-residual seed the initial value uses; it is the paired
            // comparison seed, not a bound.
            prev_max = f64::MAX;
            zeta = if restart_count == 1 {
                ctx.restart_zeta()
            } else {
                0.3_f64.clamp(1.0e-8, 1.0 - 1.0e-8)
            };
            x_type.fill(0.5);
            ctx.warm_up(zeta, eval.g, &mut x_type, 10);
            continue;
        }
        let mut jac = ctx.jacobian(&eval, &x_type, zeta);
        let mut dx = residual_vector(&eval, p);
        for value in &mut dx {
            *value = -*value;
        }
        jacobian_evals += 1;
        if !solve_linear(&mut jac, &mut dx, dim) {
            if ss_recovery_count < 3 {
                ss_recovery_count += 1;
                ctx.warm_up(zeta, eval.g, &mut x_type, 10);
                continue;
            }
            break;
        }
        let max_step = limit_step(&dx, &x_type, zeta, p, damping, MAX_REL_STEP);
        apply_step(&mut x_type, &mut zeta, &dx, max_step);
    }
    CoupledOutcome {
        z_factor: converged.then_some(ctx.b_mix / zeta),
        ran: true,
        iterations,
        jacobian_evals,
        broyden_updates: 0,
        num_types: p,
        full_sites: ctx.basis.full,
    }
}

fn broyden_implicit(ctx: &Context<'_>) -> CoupledOutcome {
    let p = ctx.basis.sites;
    let dim = p + 1;
    let (mut zeta, mut x_type) = start(ctx);
    let mut iterations = 0;
    let mut jacobian_evals = 0;
    let mut broyden_updates = 0;
    let mut converged = false;
    let mut restart_triggered = false;
    let mut use_broyden = false;
    let mut stall_count = 0;
    let mut prev_res_norm = f64::MAX;
    let mut x_old = vec![0.0; dim];
    let mut residual_old = vec![0.0; dim];
    while iterations < MAX_ITERATIONS {
        iterations += 1;
        let eval = evaluate_with_guard(ctx, &mut zeta, &x_type);
        let residual = residual_vector(&eval, p);
        if eval.max_residual < CONVERGENCE_TOL && iterations > 1 {
            converged = true;
            break;
        }
        let mut jacobian = vec![0.0; dim * dim];
        let mut inverse = vec![0.0; dim * dim];
        if !use_broyden || iterations <= MIN_NEWTON_STEPS || eval.max_residual > BROYDEN_SWITCH_TOL
        {
            jacobian = ctx.jacobian(&eval, &x_type, zeta);
            if !invert_matrix(&jacobian, &mut inverse, dim) {
                return CoupledOutcome {
                    z_factor: None,
                    ran: true,
                    iterations,
                    jacobian_evals,
                    broyden_updates,
                    num_types: p,
                    full_sites: ctx.basis.full,
                };
            }
            jacobian_evals += 1;
            if eval.max_residual <= BROYDEN_SWITCH_TOL && iterations > MIN_NEWTON_STEPS {
                use_broyden = true;
            }
            stall_count = 0;
        } else {
            let df: Vec<f64> = (0..dim).map(|i| residual[i] - residual_old[i]).collect();
            let mut dx_prev = vec![0.0; dim];
            dx_prev[..p].copy_from_slice(&x_type);
            dx_prev[p] = zeta;
            for i in 0..p {
                dx_prev[i] -= x_old[i];
            }
            dx_prev[p] -= x_old[p];
            broyden_update(&mut inverse, &dx_prev, &df, dim);
            broyden_updates += 1;
            if eval.max_residual > prev_res_norm {
                jacobian = ctx.jacobian(&eval, &x_type, zeta);
                if !invert_matrix(&jacobian, &mut inverse, dim) {
                    return CoupledOutcome {
                        z_factor: None,
                        ran: true,
                        iterations,
                        jacobian_evals,
                        broyden_updates,
                        num_types: p,
                        full_sites: ctx.basis.full,
                    };
                }
                jacobian_evals += 1;
                stall_count = 0;
            } else if eval.max_residual > prev_res_norm * STALL_RATIO {
                stall_count += 1;
                if stall_count >= 2 {
                    jacobian = ctx.jacobian(&eval, &x_type, zeta);
                    if !invert_matrix(&jacobian, &mut inverse, dim) {
                        return CoupledOutcome {
                            z_factor: None,
                            ran: true,
                            iterations,
                            jacobian_evals,
                            broyden_updates,
                            num_types: p,
                            full_sites: ctx.basis.full,
                        };
                    }
                    jacobian_evals += 1;
                    stall_count = 0;
                }
            } else {
                stall_count = 0;
            }
        }
        prev_res_norm = eval.max_residual;
        x_old[..p].copy_from_slice(&x_type);
        x_old[p] = zeta;
        residual_old.clone_from(&residual);
        let mut dx = vec![0.0; dim];
        for i in 0..dim {
            let mut sum = 0.0;
            for j in 0..dim {
                sum += inverse[i * dim + j] * residual[j];
            }
            dx[i] = -sum;
        }
        let max_step = limit_step(&dx, &x_type, zeta, p, 1.0, MAX_REL_STEP);
        apply_step(&mut x_type, &mut zeta, &dx, max_step);
        if iterations > 20 && eval.max_residual > 0.1 && !restart_triggered {
            restart_triggered = true;
            use_broyden = false;
            zeta = ctx.restart_zeta();
            x_type.fill(0.5);
        }
    }
    CoupledOutcome {
        z_factor: converged.then_some(ctx.b_mix / zeta),
        ran: true,
        iterations,
        jacobian_evals,
        broyden_updates,
        num_types: p,
        full_sites: ctx.basis.full,
    }
}

fn fully_implicit_reduced(ctx: &Context<'_>) -> CoupledOutcome {
    let p = ctx.basis.sites;
    let dim = p + 1;
    let (mut zeta, mut x_type) = start(ctx);
    let mut iterations = 0;
    let mut jacobian_evals = 0;
    let mut converged = false;
    let mut restart_triggered = false;
    while iterations < MAX_ITERATIONS {
        iterations += 1;
        let eval = evaluate_with_guard(ctx, &mut zeta, &x_type);
        if eval.max_residual < CONVERGENCE_TOL && iterations > 1 {
            converged = true;
            break;
        }
        let mut jac = ctx.jacobian(&eval, &x_type, zeta);
        jacobian_evals += 1;
        let mut dx = residual_vector(&eval, p);
        for value in &mut dx {
            *value = -*value;
        }
        if !solve_linear(&mut jac, &mut dx, dim) {
            return CoupledOutcome {
                z_factor: None,
                ran: true,
                iterations,
                jacobian_evals,
                broyden_updates: 0,
                num_types: p,
                full_sites: ctx.basis.full,
            };
        }
        let max_step = limit_step(&dx, &x_type, zeta, p, 1.0, MAX_REL_STEP);
        apply_step(&mut x_type, &mut zeta, &dx, max_step);
        if iterations > 20 && eval.max_residual > 0.1 && !restart_triggered {
            restart_triggered = true;
            zeta = ctx.restart_zeta();
            x_type.fill(0.5);
        }
    }
    CoupledOutcome {
        z_factor: converged.then_some(ctx.b_mix / zeta),
        ran: true,
        iterations,
        jacobian_evals,
        broyden_updates: 0,
        num_types: p,
        full_sites: ctx.basis.full,
    }
}

fn reduced(ctx: &Context<'_>) -> CoupledOutcome {
    let p = ctx.basis.sites;
    let dim = p + 1;
    let (mut zeta, mut x_type) = start(ctx);
    let mut iterations = 0;
    let mut jacobian_evals = 0;
    let mut broyden_updates = 0;
    let mut converged = false;
    let mut restart_triggered = false;
    let mut use_broyden = false;
    let mut stall_count = 0;
    let mut prev_res_norm = f64::MAX;
    let mut x_old = vec![0.0; dim];
    let mut residual_old = vec![0.0; dim];
    while iterations < MAX_ITERATIONS {
        iterations += 1;
        let eval = evaluate_with_guard(ctx, &mut zeta, &x_type);
        let residual = residual_vector(&eval, p);
        if eval.max_residual < CONVERGENCE_TOL && iterations > 1 {
            converged = true;
            break;
        }
        let mut jacobian = vec![0.0; dim * dim];
        let mut inverse = vec![0.0; dim * dim];
        if !use_broyden || iterations <= MIN_NEWTON_STEPS || eval.max_residual > BROYDEN_SWITCH_TOL
        {
            jacobian = ctx.jacobian(&eval, &x_type, zeta);
            if !invert_matrix(&jacobian, &mut inverse, dim) {
                return CoupledOutcome {
                    z_factor: None,
                    ran: true,
                    iterations,
                    jacobian_evals,
                    broyden_updates,
                    num_types: p,
                    full_sites: ctx.basis.full,
                };
            }
            jacobian_evals += 1;
            if eval.max_residual <= BROYDEN_SWITCH_TOL && iterations > MIN_NEWTON_STEPS {
                use_broyden = true;
            }
            stall_count = 0;
        } else {
            let df: Vec<f64> = (0..dim).map(|i| residual[i] - residual_old[i]).collect();
            let mut dx_prev = vec![0.0; dim];
            dx_prev[..p].copy_from_slice(&x_type);
            dx_prev[p] = zeta;
            for i in 0..p {
                dx_prev[i] -= x_old[i];
            }
            dx_prev[p] -= x_old[p];
            broyden_update(&mut inverse, &dx_prev, &df, dim);
            broyden_updates += 1;
            if eval.max_residual > prev_res_norm {
                jacobian = ctx.jacobian(&eval, &x_type, zeta);
                if !invert_matrix(&jacobian, &mut inverse, dim) {
                    return CoupledOutcome {
                        z_factor: None,
                        ran: true,
                        iterations,
                        jacobian_evals,
                        broyden_updates,
                        num_types: p,
                        full_sites: ctx.basis.full,
                    };
                }
                jacobian_evals += 1;
                stall_count = 0;
            } else if eval.max_residual > prev_res_norm * STALL_RATIO {
                stall_count += 1;
                if stall_count >= 2 {
                    jacobian = ctx.jacobian(&eval, &x_type, zeta);
                    if !invert_matrix(&jacobian, &mut inverse, dim) {
                        return CoupledOutcome {
                            z_factor: None,
                            ran: true,
                            iterations,
                            jacobian_evals,
                            broyden_updates,
                            num_types: p,
                            full_sites: ctx.basis.full,
                        };
                    }
                    jacobian_evals += 1;
                    stall_count = 0;
                }
            } else {
                stall_count = 0;
            }
        }
        prev_res_norm = eval.max_residual;
        x_old[..p].copy_from_slice(&x_type);
        x_old[p] = zeta;
        residual_old.clone_from(&residual);
        let mut dx = vec![0.0; dim];
        for i in 0..dim {
            let mut sum = 0.0;
            for j in 0..dim {
                sum += inverse[i * dim + j] * residual[j];
            }
            dx[i] = -sum;
        }
        let max_step = limit_step(&dx, &x_type, zeta, p, 1.0, MAX_REL_STEP_REDUCED);
        apply_step(&mut x_type, &mut zeta, &dx, max_step);
        if iterations > 20 && eval.max_residual > 0.1 && !restart_triggered {
            restart_triggered = true;
            use_broyden = false;
            zeta = ctx.restart_zeta();
            x_type.fill(0.5);
        }
    }
    CoupledOutcome {
        z_factor: converged.then_some(ctx.b_mix / zeta),
        ran: true,
        iterations,
        jacobian_evals,
        broyden_updates,
        num_types: p,
        full_sites: ctx.basis.full,
    }
}

/// Run the chosen coupled solve for a state, or report that the parent path applies.
///
/// # Errors
/// Propagates the mixture's parameter resolution. A guard (no association, gas side,
/// non-positive `B`, no reduction) returns an outcome with `ran == false`.
pub(crate) fn solve(
    mixture: &Mixture,
    reduced_params: &ReducedParameters,
    x: &[f64],
    side: RootSide,
    variant: CoupledVariant,
) -> Result<CoupledOutcome> {
    let Some(association) = mixture.association() else {
        return Ok(CoupledOutcome::parent(0));
    };
    let ns = association.site_count();
    if ns == 0
        || side == RootSide::Vapour
        || !mixture.components().is_empty() && x.len() != mixture.len()
    {
        return Ok(CoupledOutcome::parent(ns));
    }
    let (a_mix, b_mix) = mixture.mixture_parameters(reduced_params, x);
    if b_mix <= 0.0 {
        return Ok(CoupledOutcome::parent(ns));
    }
    let r_t = crate::association::R * reduced_params.t_kelvin;
    let p = reduced_params.pressure;
    let covolumes: Vec<f64> = reduced_params.b.iter().map(|b| b * r_t / p).collect();
    let delta_nog = association.delta_nog_matrix(&covolumes, reduced_params.t_kelvin);
    let basis = if variant.is_reduced() {
        let basis = Basis::reduced(&association, &delta_nog);
        if basis.sites == 0 || basis.sites == ns {
            return Ok(CoupledOutcome::parent(ns));
        }
        basis
    } else {
        Basis::full(&association)
    };
    let tc_pseudo: f64 = mixture
        .components()
        .iter()
        .zip(x)
        .map(|(component, xi)| component.tc.value * xi)
        .sum();
    let ctx = Context {
        association,
        x,
        covolumes,
        b_vol: b_mix * r_t / p,
        b_mix,
        a_mix,
        t: reduced_params.t_kelvin,
        tc_pseudo,
        cubic: mixture.cubic(),
        basis,
        delta_nog,
    };
    let outcome = match variant {
        CoupledVariant::FullyImplicit => fully_implicit(&ctx),
        CoupledVariant::BroydenImplicit => broyden_implicit(&ctx),
        CoupledVariant::FullyImplicitReduced => fully_implicit_reduced(&ctx),
        CoupledVariant::Reduced => reduced(&ctx),
    };
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use azoth_core::units::{kelvins, pascals};

    use super::*;
    use crate::alpha_term::CpaAlpha;
    use crate::association::RdfForm;

    fn statoil_mixture() -> Mixture {
        let (mixture, _) =
            crate::databank::associating_mixture_of(&["water", "methanol"], Cubic::Srk, None)
                .unwrap();
        mixture
            .with_rdf_form(RdfForm::Chapman)
            .with_cpa_alpha(CpaAlpha::Statoil)
    }

    #[test]
    fn all_coupled_variants_reach_the_capture_state() {
        let mixture = statoil_mixture();
        let reduced = mixture
            .reduced_parameters(kelvins(356.0), pascals(1.0e5))
            .unwrap();
        let x = [0.6, 0.4];
        for variant in [
            CoupledVariant::FullyImplicit,
            CoupledVariant::BroydenImplicit,
            CoupledVariant::FullyImplicitReduced,
            CoupledVariant::Reduced,
        ] {
            let outcome = solve(&mixture, &reduced, &x, RootSide::Liquid, variant).unwrap();
            let z = outcome.z_factor.unwrap_or_else(|| {
                panic!(
                    "{variant:?} did not converge: iters {} jac {} broy {}",
                    outcome.iterations, outcome.jacobian_evals, outcome.broyden_updates
                )
            });
            println!(
                "{variant:?} z={z:.15e} iters={} jac={} broy={} types={}",
                outcome.iterations,
                outcome.jacobian_evals,
                outcome.broyden_updates,
                outcome.num_types
            );
            assert!(
                (z - 0.0009409128237829594).abs() < 1.0e-10,
                "{variant:?}: z={z}"
            );
        }
    }

    fn statoil_mixture_of(names: &[&str]) -> Mixture {
        let (mixture, _) =
            crate::databank::associating_mixture_of(names, Cubic::Srk, None).unwrap();
        mixture
            .with_rdf_form(RdfForm::Chapman)
            .with_cpa_alpha(CpaAlpha::Statoil)
    }

    #[test]
    fn coupled_paths_run_and_defer_where_the_source_says() {
        let mixture = statoil_mixture();
        let reduced = mixture
            .reduced_parameters(kelvins(356.0), pascals(1.0e5))
            .unwrap();
        let x = [0.6, 0.4];
        for variant in [
            CoupledVariant::FullyImplicit,
            CoupledVariant::BroydenImplicit,
            CoupledVariant::FullyImplicitReduced,
            CoupledVariant::Reduced,
        ] {
            let vapour = solve(&mixture, &reduced, &x, RootSide::Vapour, variant).unwrap();
            assert!(!vapour.ran, "{variant:?} on the vapour side");
        }

        let methanol = statoil_mixture_of(&["methanol"]);
        let reduced_methanol = methanol
            .reduced_parameters(kelvins(300.0), pascals(1.0e6))
            .unwrap();
        for variant in [
            CoupledVariant::FullyImplicit,
            CoupledVariant::BroydenImplicit,
        ] {
            let outcome = solve(
                &methanol,
                &reduced_methanol,
                &[1.0],
                RootSide::Liquid,
                variant,
            )
            .unwrap();
            assert!(outcome.ran, "{variant:?} on pure methanol");
            assert!(outcome.iterations > 0);
        }
        for variant in [
            CoupledVariant::FullyImplicitReduced,
            CoupledVariant::Reduced,
        ] {
            let outcome = solve(
                &methanol,
                &reduced_methanol,
                &[1.0],
                RootSide::Liquid,
                variant,
            )
            .unwrap();
            assert!(!outcome.ran, "{variant:?} has no site reduction");
        }

        let water = statoil_mixture_of(&["water"]);
        let reduced_water = water
            .reduced_parameters(kelvins(300.0), pascals(1.0e6))
            .unwrap();
        for variant in [
            CoupledVariant::FullyImplicitReduced,
            CoupledVariant::Reduced,
        ] {
            let outcome = solve(&water, &reduced_water, &[1.0], RootSide::Liquid, variant).unwrap();
            assert!(outcome.ran, "{variant:?} on pure water");
            assert_eq!(outcome.num_types, 2);
            assert_eq!(outcome.full_sites, 4);
        }

        let gases = statoil_mixture_of(&["methane", "ethane"]);
        let reduced_gases = gases
            .reduced_parameters(kelvins(300.0), pascals(5.0e6))
            .unwrap();
        let outcome = solve(
            &gases,
            &reduced_gases,
            &[0.9, 0.1],
            RootSide::Vapour,
            CoupledVariant::FullyImplicit,
        )
        .unwrap();
        assert!(!outcome.ran);
    }
}
