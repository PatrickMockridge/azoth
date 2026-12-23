"""Data reconciliation and gross error detection.

Methods (see ``azoth.plant_data.provenance.MASS_BALANCE`` for the citations):

* **Reconciliation**: weighted least squares adjustment of the measurements so that
  every constraint holds exactly, solved by successive linearisation for the
  bilinear component balances (Crowe 1986; Narasimhan and Jordache 2000).
* **Global test**: ``r' (J V J')^-1 r``, chi-square with as many degrees of freedom
  as independent constraints.
* **Measurement test**: normalised adjustment of each measurement.
* **Generalised likelihood ratio (GLR)**: for each hypothesis (a bias on one
  measurement, or a loss of material from one envelope) the likelihood ratio
  statistic and the size of the bias or loss that best explains the residuals
  (Narasimhan and Mah 1987). Hypotheses with the same signature cannot be told
  apart from the balance alone; they are reported as an equivalent set.
"""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np
import pandas as pd

from .engine import FREE_SIGMA, Problem
from .stats import chi2_sf

__all__ = ["Hypothesis", "WindowResult", "hypotheses", "reconcile_window", "residual_series"]


@dataclass
class WindowResult:
    x_meas: np.ndarray
    x_rec: np.ndarray
    sigma: np.ndarray
    residual: np.ndarray  # constraint residuals at the measurements
    global_stat: float
    dof: int
    p_value: float
    mt: np.ndarray  # normalised adjustments


def _set_window(prob: Problem, t):
    for _, fn in prob.constraints:
        if hasattr(fn, "T_series"):
            v = fn.T_series.get(t, np.nan)
            fn.T = float(v) if np.isfinite(v) else float(np.nanmean(fn.T_series))


def reconcile_window(prob: Problem, t, iterations: int = 6) -> WindowResult | None:
    x = prob.values.loc[t].to_numpy(dtype=float)
    s = prob.sigmas.loc[t].to_numpy(dtype=float)
    if not np.all(np.isfinite(x)) or not np.all(np.isfinite(s)):
        return None
    _set_window(prob, t)
    V = np.diag(s**2)
    xr = x.copy()
    for _ in range(iterations):
        J = prob.jac(xr)
        g = prob.g(xr)
        A = J @ V @ J.T
        Ai = np.linalg.pinv(A, rcond=1e-12)
        xr_new = x - V @ J.T @ Ai @ (g + J @ (x - xr))
        if np.allclose(xr_new, xr, rtol=1e-10, atol=1e-9):
            xr = xr_new
            break
        xr = xr_new
    J = prob.jac(x)
    r = prob.g(x)
    A = J @ V @ J.T
    Ai = np.linalg.pinv(A, rcond=1e-12)
    free_idx = [i for i, n in enumerate(prob.names) if n in prob.free]
    # each free variable that appears in a constraint uses up one degree of freedom
    used = sum(1 for i in free_idx if np.any(np.abs(J[:, i]) > 0))
    dof = max(len(r) - used, 0)
    gamma = float(r @ Ai @ r)
    p = float(chi2_sf(gamma, dof)) if dof > 0 else 1.0
    adj = x - xr
    cov_adj = V @ J.T @ Ai @ J @ V
    d = np.sqrt(np.clip(np.diag(cov_adj), 1e-30, None))
    mt = np.where(s < FREE_SIGMA / 10, adj / d, 0.0)
    return WindowResult(
        x_meas=x, x_rec=xr, sigma=s, residual=r, global_stat=gamma, dof=dof, p_value=p, mt=mt
    )


@dataclass
class Hypothesis:
    key: str
    label: str
    kind: str  # "bias" or "loss"
    variable: str | None
    envelope: str | None
    signature: np.ndarray


def hypotheses(prob: Problem, x_ref: np.ndarray) -> list[Hypothesis]:
    """One hypothesis per measured variable (a bias) and two per envelope (a loss)."""
    J = prob.jac(x_ref)
    out = []
    cidx = {name: i for i, (name, _) in enumerate(prob.constraints)}
    for i, n in enumerate(prob.names):
        # unmeasured and estimated flows are not meters, and an inventory cannot
        # accumulate in one direction for long: none of them can carry a lasting bias
        if (
            n in prob.free
            or ".acc" in n
            or "estimated" in prob.kinds.get(n, "")
            or n.endswith(".rho_rel_err")
        ):
            continue
        f = J[:, i].copy()
        if np.allclose(f, 0):
            continue
        # scale to a bias of one standard deviation of a typical reading
        out.append(
            Hypothesis(
                key=f"bias:{n}",
                label=f"bias on {prob.kinds.get(n, n)}",
                kind="bias",
                variable=n,
                envelope=None,
                signature=f,
            )
        )
    for env, leak in prob.leak_signatures.items():
        comp_cons = [c for c in leak["components"] if c in cidx]
        for src, ws in leak["sources"].items():
            f = np.zeros(len(prob.constraints))
            f[cidx[leak["total"]]] = 1.0  # a loss makes in minus out positive
            for cname, w in ws.items():
                f[cidx[cname]] = w
            where = src if src.startswith("at ") else f"from {src}"
            out.append(
                Hypothesis(
                    key=f"loss:{env}:{src}",
                    label=f"unmetered loss of liquid {where}",
                    kind="loss",
                    variable=None,
                    envelope=env,
                    signature=f,
                )
            )
        if comp_cons or not leak["sources"]:
            f2 = np.zeros(len(prob.constraints))
            f2[cidx[leak["total"]]] = 1.0
            label = (
                "unmetered loss of component-free material (e.g. vapour or water) from " + env
                if comp_cons
                else f"unmetered loss of material from {env}"
            )
            out.append(
                Hypothesis(
                    key=f"loss_solvent:{env}",
                    label=label,
                    kind="loss",
                    variable=None,
                    envelope=env,
                    signature=f2,
                )
            )
    return out


def residual_series(prob: Problem) -> tuple[pd.DataFrame, list[WindowResult | None], np.ndarray]:
    """Constraint residuals and reconciliation results for every window."""
    rows, results = [], []
    for t in prob.values.index:
        res = reconcile_window(prob, t)
        results.append(res)
        rows.append(res.residual if res is not None else np.full(len(prob.constraints), np.nan))
    R = pd.DataFrame(rows, index=prob.values.index, columns=[c for c, _ in prob.constraints])
    good = prob.values.dropna()
    x_ref = good.median().to_numpy() if len(good) else prob.values.iloc[0].to_numpy()
    return R, results, x_ref
