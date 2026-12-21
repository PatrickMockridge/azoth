"""Turn the balance model plus historian data into per-window balance problems.

For every balance window (default one hour) this builds:

* the **measured variables**: each meter reading in base units, each density and
  composition used, each inventory accumulation, with a standard uncertainty;
* the **constraints**: total mass and, where every crossing stream has a
  composition, each component, for each envelope; plus a density-consistency
  constraint for every stream that has both a measured density and a density
  relation to check it against.

Stated accuracies are taken as 95 % confidence, so the standard uncertainty is
half the stated figure.
"""

from __future__ import annotations

from dataclasses import dataclass, field

import numpy as np
import pandas as pd

from .data import TagInfo
from .properties import density as density_fn
from .units import quantity_of, to_base

__all__ = ["Problem", "build_problem", "inventory_mass", "series_of", "stream_mass_flows"]

FREE_SIGMA = 1e7  # standard uncertainty given to an unmeasured (free) variable


def series_of(spec, wide: pd.DataFrame, tags: dict[str, TagInfo], quantity: str | None = None):
    """A tag reference or fixed value as a base-unit series on the data grid."""
    n = len(wide.index)
    if spec is None:
        return None
    if isinstance(spec, (int, float)):
        return np.full(n, float(spec))
    if "value" in spec and "tag" not in spec:
        v = float(spec["value"])
        units = spec.get("units")
        if units:
            v = float(to_base(v, units, quantity))
        return np.full(n, v)
    tag = spec["tag"]
    units = spec.get("units") or (tags[tag].units if tag in tags else "")
    q = quantity or quantity_of(units)
    raw = wide[tag].to_numpy(dtype=float)
    if q == "fraction" and quantity_of(units) == "percent":
        return raw * 0.01
    return to_base(raw, units, q)


def _density_series(spec, wide, tags, temp_series=None, w_series=None):
    """Density (kg/m3) from a tag, a relation, or a value."""
    if spec is None or isinstance(spec, str):
        return None
    if "correlation" in spec:
        w = (
            series_of(spec.get("w", {"value": 0.0}), wide, tags, "fraction")
            if spec.get("w") is not None
            else w_series
        )
        T = (
            series_of(spec.get("T"), wide, tags, "temperature")
            if spec.get("T") is not None
            else temp_series
        )
        if w is None:
            w = np.zeros(len(wide.index))
        if T is None:
            raise ValueError(f"density relation {spec['correlation']} needs a temperature")
        return density_fn(spec["correlation"], w, T, spec.get("params"))
    return series_of(spec, wide, tags, "density")


def _density_sigma(spec) -> float:
    if not isinstance(spec, dict):
        return 5.0
    return float(spec.get("accuracy_abs", 3.0 if "correlation" in spec else 1.0)) / 2.0


def stream_mass_flows(model, wide, tags) -> dict[str, dict]:
    """Per stream: mass flow (kg/h), volumetric flow (m3/h), density and compositions."""
    out = {}
    for s in model["streams"]:
        if not s.get("include", True):
            continue
        rec = {"id": s["id"], "name": s.get("name", s["id"])}
        temp = (
            series_of(s.get("temperature"), wide, tags, "temperature")
            if s.get("temperature")
            else None
        )
        comps = {}
        for c, spec in (s.get("composition") or {}).items():
            comps[c] = series_of(spec, wide, tags, "fraction")
        rec["composition"] = comps
        first_w = next(iter(comps.values())) if comps else None
        flow = s.get("flow")
        if flow:
            q = "mass_flow" if flow.get("basis") == "mass" else "volume_flow"
            f = series_of(flow, wide, tags, q)
            if q == "mass_flow":
                rec["mass"] = f
                rho = _density_series(
                    s.get("density_reading") or s.get("density"), wide, tags, temp, first_w
                )
                rec["density"] = rho
                rec["volume"] = f / rho if rho is not None else None
            else:
                rho = _density_series(s.get("density"), wide, tags, temp, first_w)
                rec["density"] = rho
                rec["volume"] = f
                rec["mass"] = f * rho if rho is not None else None
            if s.get("density_check"):
                rec["density_check"] = _density_series(
                    s["density_check"], wide, tags, temp, first_w
                )
        else:
            est = s.get("estimate")
            if isinstance(est, dict):
                rec["mass"] = np.full(len(wide.index), float(est.get("value_kgh", 0.0)))
            else:
                rec["mass"] = None
            rec["volume"] = None
            rec["density"] = None
        out[s["id"]] = rec
    return out


def inventory_mass(model, wide, tags, flows) -> dict[str, dict]:
    """Per inventory: contents mass (kg) and component masses, as series."""
    out = {}
    for inv in model["inventories"]:
        if not inv.get("include", True):
            continue
        lvl = series_of(inv["level"], wide, tags, "length")
        geo = inv["geometry"]
        if geo["type"] == "vertical_cylinder":
            area = np.pi * geo["diameter_m"] ** 2 / 4.0
            vol = geo.get("fixed_volume_m3", 0.0) + area * (lvl - geo.get("level_offset_m", 0.0))
            dvdl = area
        elif geo["type"] == "horizontal_cylinder":
            r = geo["diameter_m"] / 2.0
            L = geo["length_m"]
            h = np.clip(lvl - geo.get("level_offset_m", 0.0), 0, 2 * r)
            seg = r * r * np.arccos((r - h) / r) - (r - h) * np.sqrt(
                np.maximum(2 * r * h - h * h, 0)
            )
            vol = geo.get("fixed_volume_m3", 0.0) + L * seg
            hm = float(np.nanmean(h))
            dvdl = 2.0 * L * np.sqrt(max(2.0 * r * hm - hm * hm, 1e-9))
        elif geo["type"] == "table":
            lv = np.asarray(geo["level"], float)
            vv = np.asarray(geo["volume_m3"], float)
            vol = np.interp(lvl, lv, vv)
            dvdl = float(np.mean(np.diff(vv) / np.diff(lv)))
        else:
            raise ValueError(f"unknown geometry type {geo['type']}")
        dens_spec = inv.get("density")
        if isinstance(dens_spec, dict) and dens_spec.get("same_as_stream"):
            rho = flows[dens_spec["same_as_stream"]]["density"]
        else:
            rho = _density_series(dens_spec, wide, tags)
        comps = {}
        comp_spec = inv.get("composition")
        if isinstance(comp_spec, dict):
            if comp_spec.get("same_as_stream"):
                comps = flows[comp_spec["same_as_stream"]]["composition"]
            else:
                comps = {c: series_of(sp, wide, tags, "fraction") for c, sp in comp_spec.items()}
        lvl_sigma = float(inv["level"].get("accuracy_abs", 0.01))
        lu = inv["level"].get("units") or (
            tags[inv["level"]["tag"]].units if inv["level"]["tag"] in tags else "m"
        )
        lvl_sigma = (
            float(to_base(lvl_sigma, lu, "length")) if quantity_of(lu) == "length" else lvl_sigma
        )
        out[inv["equipment"]] = {
            "mass": vol * rho,
            "rho": rho,
            "composition": comps,
            "level_sigma_m": lvl_sigma,
            "dvdl": float(np.nanmean(dvdl)),
        }
    return out


@dataclass
class Problem:
    """A set of balance constraints over named variables, evaluated window by window."""

    names: list[str]
    kinds: dict[str, str]  # variable -> description for reports
    free: set[str]
    constraints: list[tuple[str, object]]  # (name, function(xdict) -> residual)
    values: pd.DataFrame  # window x variable, base units
    sigmas: pd.DataFrame  # window x variable
    envelope_of: dict[str, str] = field(default_factory=dict)  # constraint -> envelope
    leak_signatures: dict[str, dict[str, float]] = field(default_factory=dict)
    notes: list[str] = field(default_factory=list)
    #: window x constraint: the inflow each balance is measured against (kg/h), used
    #: to express residuals as a share of throughput
    scales: pd.DataFrame | None = None

    def g(self, x: np.ndarray) -> np.ndarray:
        xd = dict(zip(self.names, x, strict=False))
        return np.array([fn(xd) for _, fn in self.constraints])

    def jac(self, x: np.ndarray) -> np.ndarray:
        g0 = self.g(x)
        J = np.zeros((len(g0), len(x)))
        for i in range(len(x)):
            h = 1e-6 * max(abs(x[i]), 1.0)
            xp = x.copy()
            xp[i] += h
            J[:, i] = (self.g(xp) - g0) / h
        return J


def _window_means(arr, index, window):
    s = pd.Series(arr, index=index)
    return s.resample(window).mean()


def _window_count(arr, index, window):
    s = pd.Series(arr, index=index)
    return s.resample(window).count()


def build_problem(model, wide, tags) -> tuple[Problem, dict, dict]:
    """Variables, uncertainties and constraints for every balance window."""
    window = model.get("windows", {}).get("balance", "1h")
    flows = stream_mass_flows(model, wide, tags)
    invs = inventory_mass(model, wide, tags, flows)
    idx = wide.index
    cols, sig = {}, {}
    kinds, free = {}, set()
    notes = []
    smodel = {s["id"]: s for s in model["streams"] if s.get("include", True)}
    full = _window_count(np.ones(len(idx)), idx, window)

    def add(name, arr, sigma_arr, kind):
        m = _window_means(arr, idx, window)
        # a window with less than 80 % of its samples is not used
        n = _window_count(arr, idx, window)
        m[n < 0.8 * full] = np.nan
        cols[name] = m
        sig[name] = (
            sigma_arr if isinstance(sigma_arr, pd.Series) else pd.Series(sigma_arr, index=m.index)
        )
        kinds[name] = kind

    for sid, rec in flows.items():
        s = smodel[sid]
        flow = s.get("flow")
        if flow:
            q = "mass_flow" if flow.get("basis") == "mass" else "volume_flow"
            raw = rec["mass"] if q == "mass_flow" else rec["volume"]
            acc = float(flow.get("accuracy_pct", 2.0)) / 100.0 / 2.0
            m = _window_means(raw, idx, window)
            add(
                f"{sid}.flow",
                raw,
                (m.abs() * acc).clip(lower=1e-6),
                f"{s.get('name', sid)}: {flow['tag']} ({'kg/h' if q == 'mass_flow' else 'm3/h'})",
            )
            if q == "volume_flow":
                if rec["density"] is None:
                    notes.append(f"{sid}: no density, stream left out of the mass balance")
                    continue
                add(
                    f"{sid}.rho",
                    rec["density"],
                    _density_sigma(s.get("density")),
                    f"{s.get('name', sid)}: density (kg/m3)",
                )
            if rec.get("density_check") is not None and q == "volume_flow":
                add(
                    f"{sid}.rho_rel_err",
                    np.zeros(len(idx)),
                    _density_sigma(s.get("density_check")),
                    f"{s.get('name', sid)}: density relation error (kg/m3)",
                )
        else:
            est = s.get("estimate")
            if est == "internal":
                continue
            if isinstance(est, dict):
                add(
                    f"{sid}.flow",
                    rec["mass"],
                    float(est.get("sigma_kgh", 0.5 * abs(est.get("value_kgh", 1.0)))),
                    f"{s.get('name', sid)}: estimated, unmetered (kg/h)",
                )
            else:
                add(
                    f"{sid}.flow",
                    np.zeros(len(idx)),
                    FREE_SIGMA,
                    f"{s.get('name', sid)}: unmeasured (kg/h)",
                )
                free.add(f"{sid}.flow")
        for c, w in rec["composition"].items():
            spec = s["composition"][c]
            if isinstance(spec, dict) and "tag" in spec:
                u = spec.get("units") or tags.get(spec["tag"], TagInfo(spec["tag"])).units
                a = float(spec.get("accuracy_abs", 0.01))
                a = (
                    float(to_base(a, u, "fraction"))
                    if quantity_of(u) in ("fraction", "percent")
                    else a
                )
                add(
                    f"{sid}.w.{c}",
                    w,
                    a / 2.0,
                    f"{s.get('name', sid)}: {c} ({spec['tag']}, mass fraction)",
                )
    for eq, inv in invs.items():
        step_h = (idx[1] - idx[0]) / pd.Timedelta("1h")
        mass = pd.Series(inv["mass"], index=idx)
        # accumulation over each window from the contents at its two ends (kg/h)
        m_s = mass.rolling(5, center=True, min_periods=1).mean()
        ends = m_s.resample(window).last()
        starts = m_s.resample(window).first()
        hours = pd.Timedelta(window) / pd.Timedelta("1h")
        acc = (ends - starts) / max(hours - step_h, step_h)
        rho_mean = float(np.nanmean(inv["rho"]))
        s_acc = rho_mean * inv["dvdl"] * inv["level_sigma_m"] / 2.0 * np.sqrt(2) / hours
        cols[f"{eq}.acc"] = acc
        sig[f"{eq}.acc"] = pd.Series(s_acc, index=acc.index)
        kinds[f"{eq}.acc"] = f"{eq}: accumulation (kg/h)"
        for c, w in inv["composition"].items():
            mc = pd.Series(inv["mass"] * w, index=idx).rolling(5, center=True, min_periods=1).mean()
            accc = (mc.resample(window).last() - mc.resample(window).first()) / max(
                hours - step_h, step_h
            )
            cols[f"{eq}.acc.{c}"] = accc
            sig[f"{eq}.acc.{c}"] = pd.Series(s_acc * float(np.nanmean(w)) + 1e-6, index=acc.index)
            kinds[f"{eq}.acc.{c}"] = f"{eq}: {c} accumulation (kg/h)"

    values = pd.DataFrame(cols)
    sigmas = pd.DataFrame(sig).reindex(values.index)
    names = list(values.columns)

    constraints = []
    envelope_of = {}
    scale_cols = {}

    def _mass_of(sid):
        m = flows[sid].get("mass")
        return m if m is not None else np.zeros(len(idx))

    def _comp_of(sid, c):
        w = flows[sid]["composition"].get(c)
        if w is None:
            spec = (smodel[sid].get("composition") or {}).get(c, {})
            w = float(spec.get("value", 0.0)) if isinstance(spec, dict) else 0.0
        return w

    leak = {}
    components = model.get("components") or []

    def stream_mass_expr(sid):
        s = smodel[sid]
        flow = s.get("flow")
        if flow and flow.get("basis") != "mass":
            return lambda x, sid=sid: x[f"{sid}.flow"] * x[f"{sid}.rho"]
        return lambda x, sid=sid: x[f"{sid}.flow"]

    def comp_expr(sid, c):
        spec = (smodel[sid].get("composition") or {}).get(c)
        mass = stream_mass_expr(sid)
        if spec is None:
            return None
        if isinstance(spec, dict) and "tag" in spec:
            return lambda x, sid=sid, c=c, mass=mass: mass(x) * x[f"{sid}.w.{c}"]
        val = float(spec["value"]) if isinstance(spec, dict) else float(spec)
        if isinstance(spec, dict) and spec.get("units"):
            val = float(to_base(val, spec["units"], "fraction"))
        return lambda x, mass=mass, val=val: mass(x) * val

    for env in model["envelopes"]:
        inside = set(env["equipment"])
        ins = [
            sid
            for sid, s in smodel.items()
            if s["to"] in inside and s["from"] not in inside and f"{sid}.flow" in values.columns
        ]
        outs = [
            sid
            for sid, s in smodel.items()
            if s["from"] in inside and s["to"] not in inside and f"{sid}.flow" in values.columns
        ]
        accs = [eq for eq in invs if eq in inside]
        if not ins and not outs:
            continue
        fi = [stream_mass_expr(s) for s in ins]
        fo = [stream_mass_expr(s) for s in outs]
        name = f"{env['id']}: total mass"
        constraints.append(
            (
                name,
                lambda x, fi=fi, fo=fo, accs=accs: (
                    sum(f(x) for f in fi) - sum(f(x) for f in fo) - sum(x[f"{a}.acc"] for a in accs)
                ),
            )
        )
        envelope_of[name] = env["id"]
        scale_cols[name] = _window_means(np.nansum([_mass_of(s) for s in ins], axis=0), idx, window)
        env_streams = {"in": ins, "out": outs, "inventories": accs}
        env["_resolved"] = env_streams
        lw = {}
        for c in components:
            ci = [comp_expr(s, c) for s in ins]
            co = [comp_expr(s, c) for s in outs]
            if any(f is None for f in ci + co):
                missing = [s for s, f in zip(ins + outs, ci + co, strict=False) if f is None]
                notes.append(
                    f"{env['id']}: no {c} balance, {', '.join(missing)} have no {c} composition"
                )
                continue
            ac = [a for a in accs if f"{a}.acc.{c}" in values.columns]
            cname = f"{env['id']}: {c}"
            constraints.append(
                (
                    cname,
                    lambda x, ci=ci, co=co, ac=ac, c=c: (
                        sum(f(x) for f in ci)
                        - sum(f(x) for f in co)
                        - sum(x[f"{a}.acc.{c}"] for a in ac)
                    ),
                )
            )
            envelope_of[cname] = env["id"]
            scale_cols[cname] = _window_means(
                np.nansum([_mass_of(s) * _comp_of(s, c) for s in ins], axis=0), idx, window
            )
            # a loss of material from each vessel in the envelope, at its composition
            for a in accs:
                if c in invs[a]["composition"]:
                    lw.setdefault(a, {})[cname] = float(np.nanmean(invs[a]["composition"][c]))
            if not accs:
                for s_ in outs:
                    if c in flows[s_]["composition"]:
                        lw.setdefault(f"at outlet {s_}", {})[cname] = float(
                            np.nanmean(flows[s_]["composition"][c])
                        )
        leak[env["id"]] = {
            "total": name,
            "sources": lw,
            "components": [f"{env['id']}: {c}" for c in components],
        }

    for sid, s in smodel.items():
        if f"{sid}.rho_rel_err" in values.columns:
            spec = s["density_check"]
            T_spec = spec.get("T") or s.get("temperature")
            w_spec = spec.get("w")
            c_name = None
            if isinstance(w_spec, dict) and "tag" in w_spec:
                for c, cs in (s.get("composition") or {}).items():
                    if isinstance(cs, dict) and cs.get("tag") == w_spec["tag"]:
                        c_name = c
            T_mean = _window_means(series_of(T_spec, wide, tags, "temperature"), idx, window)
            cols_T = T_mean
            name = f"{sid}: measured density vs relation"

            def fn(x, sid=sid, c_name=c_name, spec=spec):
                w = x[f"{sid}.w.{c_name}"] if c_name else 0.0
                T = fn.T
                return (
                    x[f"{sid}.rho"]
                    - float(density_fn(spec["correlation"], w, T, spec.get("params")))
                    - x[f"{sid}.rho_rel_err"]
                )

            fn.T = float(np.nanmean(cols_T))
            fn.T_series = cols_T
            constraints.append((name, fn))
            envelope_of[name] = "property"

    scales = pd.DataFrame(
        {c: scale_cols.get(c, pd.Series(1.0, index=values.index)) for c, _ in constraints}
    ).reindex(values.index)
    prob = Problem(
        names=names,
        kinds=kinds,
        free=free,
        constraints=constraints,
        values=values,
        sigmas=sigmas,
        envelope_of=envelope_of,
        leak_signatures=leak,
        notes=notes,
        scales=scales,
    )
    return prob, flows, invs
