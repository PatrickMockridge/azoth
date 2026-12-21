"""Find when the balances changed, and what best explains it.

The constraint residuals of each balance window are averaged over the detection
window (default 24 h). Each average is compared with a **reference**: the mean of
the recent past ending two days earlier, skipping any time already in alarm. Its
slope is a robust fit over several weeks (slow calibration drift) and its level the
median of the last two weeks. An alarm that lasts longer than ``max_alarm_days`` is
reported as a persisting change, and the reference restarts from the new level.
Comparing with a reference rather than with zero matters twice over:

* every real plant has standing meter biases, so a balance that misses by 0.3 %
  every day is normal for that plant;
* meters and analyzers drift slowly between calibrations, so the miss grows a
  little every week. That drift is reported on its own (:func:`drift`), and it must
  not turn into one endless alarm or distort the explanation of a sudden change.

For each window this computes a global statistic and the generalised likelihood
ratio (GLR) of every hypothesis. Runs of windows above the threshold become
**incidents**. For each incident the best hypothesis, its size, the hypotheses
with the same signature, and evidence from outside the balance are reported.
"""

from __future__ import annotations

from dataclasses import dataclass, field

import numpy as np
import pandas as pd

from .reconcile import Hypothesis
from .stats import chi2_isf, theilslopes_slope

__all__ = ["Incident", "detect", "drift", "utility_evidence", "valve_evidence"]


@dataclass
class Incident:
    start: pd.Timestamp
    end: pd.Timestamp
    onset: pd.Timestamp
    peak_stat: float
    best: str
    best_label: str
    magnitude: float
    magnitude_units: str
    shape: str
    equivalent: list[str]
    ranking: list[tuple[str, float, float]]  # key, mean GLR, size
    explained: float | None = None
    evidence: list[str] = field(default_factory=list)
    verdict: str = ""
    persisting: bool = False


def _units_for(h: Hypothesis, kinds: dict) -> str:
    if h.kind == "loss":
        return "kg/h"
    k = kinds.get(h.variable, "")
    for u in ("kg/h", "m3/h", "kg/m3", "mass fraction"):
        if u in k:
            return u
    return ""


def _glr(Z, W, hyps):
    """GLR statistic and size of every hypothesis for each row of Z."""
    out = {}
    for h in hyps:
        f = h.signature
        fwf = float(f @ W @ f)
        if fwf <= 0:
            continue
        num = np.nan_to_num(Z) @ W @ f
        T = num**2 / fwf
        T[np.isnan(Z).any(axis=1)] = np.nan
        out[h.key] = (T, num / fwf, fwf)
    return out


def detect(
    R: pd.DataFrame,
    hyps: list[Hypothesis],
    kinds: dict,
    baseline: tuple,
    window: str = "24h",
    alpha: float = 0.001,
    min_hours: float = 12.0,
    theoretical_cov: np.ndarray | None = None,
    reference_days: float = 14.0,
    reference_gap: str = "48h",
    slope_days: float = 42.0,
    max_alarm_days: float = 10.0,
):
    """Detect changes in the balance residuals against a trailing reference.

    Returns (statistics frame, incidents).
    """
    step = R.index[1] - R.index[0]
    n_roll = max(int(pd.Timedelta(window) / step), 1)
    Rr = R.rolling(n_roll, min_periods=int(0.75 * n_roll)).mean()
    b0, b1 = pd.Timestamp(baseline[0]), pd.Timestamp(baseline[1])
    base = Rr.loc[b0:b1].dropna()
    if len(base) < 3 * n_roll:
        raise ValueError(
            "baseline too short: give at least three detection windows of normal operation"
        )
    # covariance of the rolling residuals around their own trend in the baseline
    tt = ((base.index - base.index[0]) / pd.Timedelta("1D")).to_numpy()
    detr = base.copy()
    for c in base.columns:
        p = np.polyfit(tt, base[c].to_numpy(), 1)
        detr[c] = base[c] - np.polyval(p, tt)
    cov = np.atleast_2d(np.cov(detr.to_numpy().T))
    floor = np.diag(np.maximum(np.diag(cov), 1e-12)) * 0.05
    if theoretical_cov is not None:
        floor = floor + np.diag(np.diag(theoretical_cov)) / n_roll * 0.1
    # the reference mean carries its own error, and overlapping windows make the
    # baseline estimate optimistic
    cov = cov * 2.0 + floor
    W = np.linalg.pinv(cov)
    m = R.shape[1]
    thr = chi2_isf(alpha, m)

    X = Rr.to_numpy()
    n = len(X)
    n_ref = int(pd.Timedelta(days=reference_days) / step)
    n_gap = int(pd.Timedelta(reference_gap) / step)
    base_mask = (R.index >= b0) & (R.index <= b1)
    # The reference follows the slow drift: a straight line fitted to the reference
    # window and extrapolated to now. While in alarm the line is held, so a fault
    # never becomes part of its own reference.
    tday = ((R.index - R.index[0]) / pd.Timedelta("1D")).to_numpy()
    good = ~np.isnan(X).any(axis=1)
    bt = tday[base_mask & good]
    bx = X[base_mask & good]
    n_slope = int(pd.Timedelta(days=slope_days) / step)
    max_alarm = int(pd.Timedelta(days=max_alarm_days) / step)

    def fit(t, x, t_level):
        # Slope: robust (Theil-Sen) over the long window, so a few days of a slowly
        # starting fault at its end barely tilt it. Level: median over the recent
        # part only, so the reference still follows the drift.
        sl = np.array(
            [
                theilslopes_slope(x[:: max(len(x) // 200, 1), j], t[:: max(len(x) // 200, 1)])
                for j in range(m)
            ]
        )
        recent = t >= t_level
        ic = np.median(x[recent] - np.outer(t[recent], sl), axis=0)
        return np.column_stack([sl, ic])

    coef = fit(bt, bx, bt.min())  # (slope, intercept)
    alarm = np.zeros(n, bool)
    persisted = np.zeros(n, bool)
    Z = np.full_like(X, np.nan)
    ref = np.full_like(X, np.nan)
    gam = np.full(n, np.nan)
    a_start = None
    reset_at = None  # index after which a persisting change is the new normal
    for i in range(n):
        if i > 0 and not alarm[i - 1] and tday[i] > bt.max():
            hi = max(i - n_gap, 0)
            lo_s = max(hi - n_slope, 0)
            if reset_at is not None:
                lo_s = max(lo_s, reset_at)
            keep = ~alarm[lo_s:hi] & good[lo_s:hi]
            if keep.sum() >= n_ref // 2:
                tt_ = tday[lo_s:hi][keep]
                xx_ = X[lo_s:hi][keep]
                coef = fit(tt_, xx_, tday[max(hi - n_ref, lo_s)])
        mu = coef[:, 0] * tday[i] + coef[:, 1]
        ref[i] = mu
        if not good[i]:
            continue
        Z[i] = X[i] - mu
        gam[i] = float(Z[i] @ W @ Z[i])
        # hold the alarm through short dips so a fault does not leak into the reference
        if gam[i] > thr or (i > 0 and alarm[i - 1] and gam[i] > 0.5 * thr):
            alarm[i] = True
            a_start = i if (i == 0 or not alarm[i - 1]) else a_start
            if i - a_start >= max_alarm:
                # A change that has lasted this long is the plant's present state: report
                # it as persisting and re-reference on what follows, so that one long
                # alarm cannot hide the next event.
                persisted[a_start : i + 1] = True
                alarm[i] = False
                reset_at = i
                n_new = max(n_ref // 4, 3 * n_roll)
                fut = slice(i, min(i + n_new, n))
                kf = good[fut]
                if kf.sum() >= n_roll:
                    xf = X[fut][kf]
                    tf = tday[fut][kf]
                    coef = np.column_stack(
                        [coef[:, 0], np.median(xf - np.outer(tf, coef[:, 0]), axis=0)]
                    )
        else:
            a_start = None
    out = pd.DataFrame({"global": gam, "alarm": alarm, "persisting": persisted}, index=R.index)
    for j, c in enumerate(R.columns):
        out[f"ref:{c}"] = ref[:, j]
        out[f"dev:{c}"] = Z[:, j]
    g = _glr(Z, W, hyps)
    norms = {}
    for k, (T, b, fwf) in g.items():
        out[f"T:{k}"] = T
        out[f"b:{k}"] = b
        norms[k] = fwf
    out.attrs["threshold"] = thr
    out.attrs["dof"] = m
    out.attrs["W"] = W

    runs = []
    i = 0
    while i < n:
        if alarm[i]:
            j = i
            while j + 1 < n and alarm[j + 1]:
                j += 1
            runs.append([i, j])
            i = j + 1
        else:
            i += 1
    merged = []
    gap = int(pd.Timedelta(hours=min_hours) / step)
    for r in runs:
        if merged and r[0] - merged[-1][1] <= gap:
            merged[-1][1] = r[1]
        else:
            merged.append(r)
    min_len = int(pd.Timedelta(hours=min_hours) / step)
    hmap = {h.key: h for h in hyps if h.key in g}
    incidents = []
    for a, bnd in merged:
        if bnd - a + 1 < min_len:
            continue
        # the baseline is normal operation by definition
        if base_mask[a : bnd + 1].mean() > 0.5:
            continue
        seg = out.iloc[a : bnd + 1]
        # judge the incident where it is strongest: the hours above the threshold
        core = seg[seg["global"] > thr]
        core = core if len(core) else seg
        ranking = []
        for k in hmap:
            ranking.append(
                (k, float(np.nanmean(core[f"T:{k}"])), float(np.nanmedian(core[f"b:{k}"])))
            )
        ranking.sort(key=lambda x: -x[1])
        best = hmap[ranking[0][0]]
        fb = best.signature
        eq = []
        for k, h in hmap.items():
            if k == best.key:
                continue
            c = float(h.signature @ W @ fb) / np.sqrt(norms[k] * norms[best.key])
            if abs(c) > 0.98:
                eq.append(k)
        # how much of the deviation the best single explanation accounts for
        zc = core[[f"dev:{c}" for c in R.columns]].to_numpy()
        zc = zc[~np.isnan(zc).any(axis=1)]
        explained = None
        if len(zc):
            zm = zc.mean(axis=0)
            tot = float(zm @ W @ zm)
            bb = float(fb @ W @ zm) / norms[best.key]
            res = zm - bb * fb
            explained = 1.0 - float(res @ W @ res) / tot if tot > 0 else None
        bser = out[f"b:{best.key}"]
        med = float(np.nanmedian(core[f"b:{best.key}"]))
        j = a
        lo = max(a - 4 * n_roll, 0)
        while (
            j > lo and np.sign(bser.iloc[j]) == np.sign(med) and abs(bser.iloc[j]) > 0.25 * abs(med)
        ):
            j -= 1
        onset = R.index[min(max(j - n_roll // 2, 0), n - 1)]
        q = max((bnd - a) // 4, 1)
        first = float(np.nanmedian(bser.iloc[a : a + q]))
        last = float(np.nanmedian(bser.iloc[bnd - q : bnd + 1]))
        shape = (
            "step"
            if abs(last - first) < 0.3 * abs(med)
            else ("growing" if abs(last) > abs(first) else "fading")
        )
        incidents.append(
            Incident(
                start=R.index[a],
                end=R.index[bnd],
                onset=onset,
                peak_stat=float(np.nanmax(seg["global"])),
                best=best.key,
                best_label=best.label,
                magnitude=med,
                magnitude_units=_units_for(best, kinds),
                shape=shape,
                equivalent=eq,
                ranking=ranking[:6],
                explained=explained,
                persisting=bool(persisted[bnd]) or bool(persisted[a : bnd + 1].any()),
            )
        )
    return out, incidents


def drift(
    det: pd.DataFrame, R: pd.DataFrame, hyps: list[Hypothesis], kinds: dict, window: str = "24h"
):
    """Slow drift of the balances over the whole record, outside incidents.

    Fits a straight line to each rolling residual over the hours not in alarm and
    attributes the change over the record to the hypotheses the way incidents are.
    """
    step = R.index[1] - R.index[0]
    n_roll = max(int(pd.Timedelta(window) / step), 1)
    Rr = R.rolling(n_roll, min_periods=int(0.75 * n_roll)).mean()
    ok = (~det["alarm"].to_numpy()) & (~Rr.isna().any(axis=1).to_numpy())
    if ok.sum() < 5 * n_roll:
        return None
    t = ((R.index - R.index[0]) / pd.Timedelta("1D")).to_numpy()[ok]
    slopes = []
    for c in R.columns:
        y = Rr[c].to_numpy()[ok]
        slopes.append(np.polyfit(t, y, 1)[0])
    s = np.array(slopes)
    W = det.attrs["W"]
    span = float(t.max() - t.min())
    total = s * span
    stat = float(total @ W @ total)
    if stat < chi2_isf(0.001, len(s)):
        return {
            "significant": False,
            "days": span,
            "slopes_per_day": dict(zip(R.columns, s.tolist(), strict=False)),
        }
    g = _glr(total[None, :], W, hyps)
    ranking = sorted(
        ((k, float(T[0]), float(b[0]) / span) for k, (T, b, _) in g.items()), key=lambda x: -x[1]
    )
    hm = {h.key: h for h in hyps}
    best = g[ranking[0][0]]
    fb = hm[ranking[0][0]].signature
    res = total - best[1][0] * fb
    explained = 1.0 - float(res @ W @ res) / stat
    return {
        "significant": True,
        "statistic": stat,
        "days": span,
        "explained_by_best": explained,
        "slopes_per_day": dict(zip(R.columns, s.tolist(), strict=False)),
        "change_over_record": dict(zip(R.columns, total.tolist(), strict=False)),
        "ranking": [
            {
                "key": k,
                "hypothesis": hm[k].label,
                "glr": T,
                "rate_per_day": r,
                "units": _units_for(hm[k], kinds),
            }
            for k, T, r in ranking[:5]
        ],
    }


def valve_evidence(
    flow_raw: pd.Series,
    valve_pos: pd.Series,
    baseline: tuple,
    start,
    end,
    min_r2: float = 0.5,
    before=None,
) -> dict:
    """Did the real flow change? Compare a meter with what its control valve says.

    On a pumped line with steady pressures, flow follows valve position. The baseline
    fits flow = a + b x position; in the incident, a meter error shows as the meter
    leaving that line while the valve stays put, and a real flow change moves both.
    """
    # hourly means: at the scan rate meter noise hides the flow-position relation
    df = pd.DataFrame({"f": flow_raw, "x": valve_pos}).dropna().resample("1h").mean().dropna()
    b0, b1 = pd.Timestamp(baseline[0]), pd.Timestamp(baseline[1])
    base = df.loc[b0:b1]
    if len(base) < 48 or base["x"].std() < 1e-6:
        return {"usable": False}
    A = np.vstack([np.ones(len(base)), base["x"]]).T
    coef, *_ = np.linalg.lstsq(A, base["f"].to_numpy(), rcond=None)
    resid_sd = float(np.std(base["f"] - A @ coef))
    # Only informative where flow really follows the valve. On a tight flow loop the
    # reading sits at setpoint and the valve moves with supply pressure instead.
    r2 = 1.0 - resid_sd**2 / max(float(base["f"].var(ddof=0)), 1e-30)
    if r2 < min_r2:
        return {
            "usable": False,
            "reason": f"flow does not follow valve position in the baseline (R2 {r2:.2f})",
        }
    inc = df.loc[pd.Timestamp(start) : pd.Timestamp(end)]
    # Compare with the two days before the change began (the estimated onset when
    # given): a slow drift is already well under way when the alarm is raised.
    t_ref = pd.Timestamp(before) if before is not None else pd.Timestamp(start) - pd.Timedelta("6h")
    pre = df.loc[t_ref - pd.Timedelta("2D") : t_ref]
    if len(inc) < 6 or len(pre) < 6:
        return {"usable": False}
    pred_inc = coef[0] + coef[1] * inc["x"].mean()
    pred_pre = coef[0] + coef[1] * pre["x"].mean()
    meas_change = float(inc["f"].mean() - pre["f"].mean())
    valve_change = float(pred_inc - pred_pre)
    return {
        "usable": True,
        "meter_change": meas_change,
        "valve_implied_change": valve_change,
        "fit_sd": resid_sd,
        "r2": r2,
        "valve_pos_change": float(inc["x"].mean() - pre["x"].mean()),
    }


def utility_evidence(
    series: dict[str, pd.Series], baseline: tuple, start, end
) -> list[tuple[str, float]]:
    """Utility-side measurements that changed during the incident, as z-scores against baseline."""
    out = []
    b0, b1 = pd.Timestamp(baseline[0]), pd.Timestamp(baseline[1])
    for tag, s in series.items():
        base = s.loc[b0:b1].dropna()
        inc = s.loc[pd.Timestamp(start) : pd.Timestamp(end)].dropna()
        if len(base) < 50 or len(inc) < 10:
            continue
        sd = float(base.resample("1h").mean().std()) or float(base.std()) or 1e-9
        z = float((inc.mean() - base.mean()) / sd)
        out.append((tag, z))
    out.sort(key=lambda x: -abs(x[1]))
    return out
