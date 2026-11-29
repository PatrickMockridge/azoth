#!/usr/bin/env python3
"""Rich-gas pipeline depressurisation and restart screening study.

The declared fluid is the Pedersen TBP card; the phase study lives in
``phase_study.py`` and is called by ``--mode phase``.  The databank n-alkane card
is a named sensitivity.  Every phase value is computed by an azoth kernel:
``pvt.saturation_test``, ``pvt.constant_volume_depletion``,
``eos.pt_phase_envelope``, ``eos.critical_point`` and ``eos.umr_pru_flash``.

The transient classes below are the **failed attempt** retained as evidence.  Do
not read their event times as results: the acoustic CFL was 31-41 s against a
300 s step, the P-T table was clipped to 40-200 bara / 270-312 K, and only a
total-mass error (1.47%) was computed.  ``eos.transient_pipe`` is isothermal and
refuses the energy balance, but it does return ``mass_inventory`` and
``liquid_holdup_profile``; the earlier "no liquid-inventory output" was imprecise.

Usage:
    PYTHONPATH=python/src python case-studies/azoth-richgas/model/richgas_study.py --mode selftest
    ... --mode phase
    ... --mode transient --quick
    ... --mode all

Outputs are written beside this file under ../data and ../figures.
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import os
import sys
import time
import traceback
import warnings
from dataclasses import dataclass, field
from pathlib import Path

import azoth
from azoth.core.units import quantity as q
from azoth.eos import (
    critical_point,
    molar_enthalpy_entropy,
    pt_phase_envelope,
    tp_multiflash,
    vu_flash,
)
from azoth.eos.components import mixture_of, umr_pru_mixture_of
from azoth.pvt import constant_volume_depletion, saturation_test

import phase_study as phase_mod

R = 8.314462618  # J/(mol K), CODATA; only used for the initial molar-volume estimate
P_ATM = 101325.0

HERE = Path(__file__).resolve().parent
CASE = HERE.parent
DATA = CASE / "data"
FIGS = CASE / "figures"
REPORT = CASE / "report"
for d in (DATA, FIGS, REPORT):
    d.mkdir(parents=True, exist_ok=True)

# ---------------------------------------------------------------------------
# Fluid definition
# ---------------------------------------------------------------------------

NAMES = [
    "nitrogen", "co2", "methane", "ethane", "propane", "i-butane", "n-butane",
    "i-pentane", "n-pentane", "n-hexane", "n-heptane", "n-octane", "n-nonane",
]
# Declared mol%, including the zero C10 row.  The sum is 100.01 mol%.
DECLARED = [
    0.21, 7.98, 79.38, 7.91, 2.82, 0.44, 0.53, 0.28, 0.20, 0.11, 0.09, 0.05, 0.01,
]
DECLARED_SUM = sum(DECLARED) + 0.00  # C10 = 0.00
Z0 = [v / DECLARED_SUM for v in DECLARED]

# Pseudo-component screening cards (Pedersen TBP correlation, azoth
# characterization.tbp_fraction_component), MH = n-alkane molar mass and density.
PSEUDO = {
    "C7": dict(molar_mass=0.100205, density=690.0,
               Tc=533.8416625882936, Pc=2680868.9001709935, omega=0.479767325387487),
    "C8": dict(molar_mass=0.114232, density=708.0,
               Tc=556.4506418573644, Pc=2380369.3045940436, omega=0.5201748981697292),
    "C9": dict(molar_mass=0.128258, density=722.0,
               Tc=576.5953043448615, Pc=2150914.574740624, omega=0.5599062289762307),
}


def rows(z=None, card="tbp"):
    """The PVT row list for the declared TBP card (base) or databank sensitivity.

    The TBP rows carry the full Pedersen card and ``pseudo_component=True``;
    the databank rows are the n-alkane sensitivity.  The transient evidence in
    this file was produced with the databank card and is not rebuilt.
    """
    return phase_mod.card_rows(z, card)


def build(eos_name="srk"):
    mix, ig = mixture_of(NAMES, eos=eos_name)
    return mix, ig


def mw_of(comp):
    return sum(c * mix_mw[i] for i, c in enumerate(comp))


_MW_CACHE = {}


def molar_masses(mix):
    key = id(mix)
    if key not in _MW_CACHE:
        _MW_CACHE[key] = [c.molar_mass.to("kg/mol").magnitude for c in mix.components]
    return _MW_CACHE[key]


def phase_rows(state, mix):
    """Return [(fraction, composition, Z)] with the gas phase first."""
    rows_ = list(zip(state.phase_fractions, state.x, state.z_factor))
    rows_.sort(key=lambda r: -r[2])  # descending Z: gas first
    return rows_


def tp_state(mix, ig, T, P, z):
    return tp_multiflash(mix, q(T, "K"), q(P, "Pa"), list(z))


def h_phase(mix, ig, T, P, comp, Z):
    r = molar_enthalpy_entropy(mix, ig, q(T, "K"), q(P, "Pa"), list(comp), float(Z))
    return r.h.to("J/mol").magnitude


def h_mix(mix, ig, T, P, state):
    rows_ = phase_rows(state, mix)
    return sum(f * h_phase(mix, ig, T, P, comp, Z) for f, comp, Z in rows_)


def mw_mix(mix, comp):
    mw = molar_masses(mix)
    return sum(c * mw[i] for i, c in enumerate(comp))


def mix_mass(mix, state):
    rows_ = phase_rows(mix=mix, state=state)
    return sum(f * mw_mix(mix, comp) for f, comp, _ in rows_)


def v_phase(mix, T, P, comp, Z):
    return Z * R * T / P - mix.volume_shift(list(comp))


def v_mix(mix, T, P, state):
    return sum(f * v_phase(mix, T, P, comp, Z) for f, comp, Z in phase_rows(state, mix))


# ---------------------------------------------------------------------------
# Phase study
# ---------------------------------------------------------------------------

def sat_pressure(rows_, eos_name, T):
    r = saturation_test(rows_, "pressure", eos=eos_name, temperature=q(T, "K"))
    if r.saturation_pressure is None:
        return None
    p = r.saturation_pressure.to("Pa").magnitude
    # The class's unbracketed grid top is 1000 bar; it is not a saturation state.
    if not math.isfinite(p) or p >= 9.5e7:
        return None
    return p


def phase_study_legacy(with_umr=False, quick=False):
    """Superseded by phase_study.run_phase_study; retained only as earlier evidence."""
    out = {"version": azoth.__version__, "declared_sum_mol_percent": DECLARED_SUM,
           "normalized": dict(zip(NAMES, Z0)), "pseudo": PSEUDO}
    out["normalization_factor"] = 1.0 / DECLARED_SUM
    temps = [240 + 2.0 * i for i in range(46)] if not quick else [250 + 5.0 * i for i in range(15)]
    curves = {}
    for eos_name in ("srk", "pr"):
        pts = []
        for T in temps:
            try:
                P = sat_pressure(rows(), eos_name, T)
            except Exception as exc:  # noqa: BLE001
                pts.append(dict(T=T, P=None, error=str(exc)))
                continue
            pts.append(dict(T=T, P=P))
        curves[eos_name] = pts

    # Refine around the maximum of each curve.
    summary = {}
    for eos_name, pts in curves.items():
        finite = [p for p in pts if p["P"] is not None]
        if not finite:
            summary[eos_name] = {"error": "no bracketed saturation pressures"}
            continue
        best = max(finite, key=lambda p: p["P"])
        lo, hi = best["T"] - 3.0, best["T"] + 3.0
        for _ in range(12):
            m1 = lo + (hi - lo) / 3
            m2 = hi - (hi - lo) / 3
            p1 = sat_pressure(rows(), eos_name, m1)
            p2 = sat_pressure(rows(), eos_name, m2)
            if p1 is None:
                lo = m1
                continue
            if p2 is None:
                hi = m2
                continue
            if p1 < p2:
                lo = m1
            else:
                hi = m2
        Tcb = (lo + hi) / 2
        Pcb = sat_pressure(rows(), eos_name, Tcb)
        Tc = max(p["T"] for p in finite)
        summary[eos_name] = {
            "cricondenbar_Pa": Pcb,
            "cricondenbar_K": Tcb,
            "cricondenbar_barg": None if Pcb is None else (Pcb - P_ATM) / 1e5,
            "cricondentherm_K": Tc,
            "n_points": len(finite),
            "dew_pressures_bara": {},
        }
        for tc in (273.15, 278.15, 283.15, 288.15):
            p = sat_pressure(rows(), eos_name, tc)
            summary[eos_name]["dew_pressures_bara"][str(round(tc - 273.15))] = (
                None if p is None else p / 1e5
            )

    # PR envelope and critical point (the general flash is PR).
    pr_mix, pr_ig = build("pr")
    try:
        env = pt_phase_envelope(pr_mix, q(1.0, "bar"), Z0)
        out["pr_envelope"] = {
            "dew_temperature_K": [x.to("K").magnitude for x in env.dew_temperature],
            "dew_pressure_Pa": [x.to("Pa").magnitude for x in env.dew_pressure],
            "bubble_temperature_K": [x.to("K").magnitude for x in env.bubble_temperature],
            "bubble_pressure_Pa": [x.to("Pa").magnitude for x in env.bubble_pressure],
            "cricondenbar_Pa": None if env.cricondenbar_pressure is None else env.cricondenbar_pressure.to("Pa").magnitude,
            "cricondenbar_K": None if env.cricondenbar_temperature is None else env.cricondenbar_temperature.to("K").magnitude,
            "cricondentherm_Pa": None if env.cricondentherm_pressure is None else env.cricondentherm_pressure.to("Pa").magnitude,
            "cricondentherm_K": None if env.cricondentherm_temperature is None else env.cricondentherm_temperature.to("K").magnitude,
            "critical_Pa": None if env.critical_pressure is None else env.critical_pressure.to("Pa").magnitude,
            "critical_K": None if env.critical_temperature is None else env.critical_temperature.to("K").magnitude,
            "iterations": env.iterations,
            "residual_K": None if env.residual is None else env.residual.to("K").magnitude,
        }
    except Exception as exc:  # noqa: BLE001
        out["pr_envelope"] = {"error": str(exc), "trace": traceback.format_exc(limit=2)}

    try:
        cp = critical_point(pr_mix, Z0)
        out["pr_critical"] = {"Tc_K": cp.tc.to("K").magnitude, "Pc_Pa": cp.pc.to("Pa").magnitude,
                              "Vc_m3_mol": cp.vc.to("m**3/mol").magnitude}
    except Exception as exc:  # noqa: BLE001
        out["pr_critical"] = {"error": str(exc), "status": "not converged; not reported"}

    # Liquid dropout at 10 C, SRK and PR.
    schedule = [180, 150, 130, 115, 105, 100, 95, 90, 85, 80, 70, 60, 50]
    for eos_name in ("srk", "pr"):
        try:
            cvd = constant_volume_depletion(
                rows(), pressures=[q(p, "bar") for p in schedule],
                temperature=q(283.15, "K"), eos=eos_name,
            )
            pts = []
            for pt in cvd.points:
                pts.append({
                    "P_bara": pt.pressure.to("bar").magnitude,
                    "liquid_volume_relative_to_vsat": pt.liquid_volume_relative_to_vsat,
                    "mu": pt.cumulative_mole_fraction_depleted,
                })
            out[f"cvd_{eos_name}"] = {
                "saturation_bara": cvd.saturation_pressure.to("bar").magnitude,
                "points": pts,
            }
        except Exception as exc:  # noqa: BLE001
            out[f"cvd_{eos_name}"] = {"error": str(exc)}

    if with_umr:
        try:
            um, uig = umr_pru_mixture_of(NAMES)
            # Coarse retrograde-region scan around the PR cricondenbar.
            hits = []
            for T in range(250, 301, 5):
                for Pbar in range(70, 121, 2):
                    try:
                        st = tp_state(um, uig, float(T), Pbar * 1e5, Z0)
                        if st.phase_count >= 2:
                            hits.append((T, Pbar))
                    except Exception:  # noqa: BLE001
                        pass
            out["umr_pru"] = {"two_phase_grid_hits": hits,
                              "max_P_bara": max((p for _, p in hits), default=None),
                              "temperature_range_K": [min((t for t, _ in hits), default=None),
                                                      max((t for t, _ in hits), default=None)]}
        except Exception as exc:  # noqa: BLE001
            out["umr_pru"] = {"error": str(exc)}

    out["saturation_curves"] = curves
    out["summary"] = summary
    (DATA / "phase_study.json").write_text(json.dumps(out, indent=2, default=str))
    # A tidy curve CSV.
    with (DATA / "phase_envelope.csv").open("w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["eos", "T_K", "P_Pa"])
        for eos_name, pts in curves.items():
            for p in pts:
                w.writerow([eos_name, p["T"], p["P"]])
    print(json.dumps(summary, indent=2, default=str))
    if "pr_envelope" in out and "error" not in out["pr_envelope"]:
        print("PR envelope:", {k: out["pr_envelope"][k] for k in
              ("cricondenbar_Pa", "cricondenbar_K", "cricondentherm_Pa", "cricondentherm_K")})
    if "pr_critical" in out:
        print("PR critical:", out["pr_critical"])
    return out


# ---------------------------------------------------------------------------
# Segmented finite-volume model
# ---------------------------------------------------------------------------

@dataclass
class Params:
    length_m: float = 707_000.0
    diameter_m: float = 0.90
    roughness_m: float = 45e-6
    n_cells: int = 50
    dt_s: float = 300.0
    u_w_m2k: float = 5.0
    sea_t_k: float = 278.15
    t0_k: float = 283.15
    p0_pa: float = 180e5
    eos: str = "pr"
    rate_near_boundary_bar_per_h: float = 5.0
    final_pa: float = 80e5
    hold_h: float = 12.0
    ramp_h: float = 12.0
    inlet_p_pa: float = 200e5
    inlet_t_k: float = 288.15
    outlet_max_pa: float = 130e5
    umr: bool = False
    z0: list = field(default_factory=lambda: list(Z0))


@dataclass
class Recorder:
    t_s: list = field(default_factory=list)
    stage: list = field(default_factory=list)
    p_in: list = field(default_factory=list)
    p_mid: list = field(default_factory=list)
    p_out: list = field(default_factory=list)
    t_in: list = field(default_factory=list)
    t_mid: list = field(default_factory=list)
    t_out: list = field(default_factory=list)
    liq_m3: list = field(default_factory=list)
    liq_t: list = field(default_factory=list)
    m_dot_out: list = field(default_factory=list)
    m_dot_in: list = field(default_factory=list)
    c3_out: list = field(default_factory=list)
    min_t: list = field(default_factory=list)
    mean_p: list = field(default_factory=list)
    mass_error: list = field(default_factory=list)
    n_liq_cells: list = field(default_factory=list)
    first_liq_cell: list = field(default_factory=list)
    liq_max_cell: list = field(default_factory=list)
    liq_max_cell_m3: list = field(default_factory=list)


class Pipeline:
    def __init__(self, p: Params):
        self.p = p
        self.mix, self.ig = build(p.eos)
        self.mw = molar_masses(self.mix)
        self.ncell = p.n_cells
        self.dx = p.length_m / p.n_cells
        self.area = math.pi * p.diameter_m ** 2 / 4
        self.vcell = self.area * self.dx
        self.z = list(p.z0)
        self.n = [[self.z[i] * 1.0 for i in range(len(self.z))] for _ in range(self.ncell)]
        self.U = [0.0] * self.ncell
        self.states = [None] * self.ncell
        self.rec = Recorder()
        self.mass_in = 0.0
        self.mass_out = 0.0
        self.moles_in = [0.0] * len(self.z)
        self.moles_out = [0.0] * len(self.z)
        self.energy_in = 0.0
        self.energy_out = 0.0
        self.heat = 0.0
        self.initial_mass = 0.0
        self.initial_moles = [0.0] * len(self.z)
        self.failures = 0
        self.last_good = [None] * self.ncell
        self._initialise()

    # -- state -------------------------------------------------------------
    def state(self, i):
        tot = sum(self.n[i])
        if tot <= 1e-12:
            raise RuntimeError(f"cell {i} has no moles")
        z = [v / tot for v in self.n[i]]
        st = vu_flash(self.mix, self.ig, q(self.vcell / tot, "m**3/mol"),
                      q(self.U[i] / tot, "J/mol"), z)
        return st

    def refresh_states(self):
        for i in range(self.ncell):
            try:
                st = self.state(i)
                self.states[i] = st
                self.last_good[i] = st
            except Exception:
                self.failures += 1
                if self.last_good[i] is None:
                    raise
                self.states[i] = self.last_good[i]

    def _initialise(self):
        st = tp_state(self.mix, self.ig, self.p.t0_k, self.p.p0_pa, self.z)
        h = h_mix(self.mix, self.ig, self.p.t0_k, self.p.p0_pa, st)
        v = v_mix(self.mix, self.p.t0_k, self.p.p0_pa, st)
        u = h - self.p.p0_pa * v
        n_cell = self.vcell / v  # moles that fill one cell at the initial state
        for i in range(self.ncell):
            self.n[i] = [z * n_cell for z in self.z]
            self.U[i] = n_cell * u
            self.states[i] = st
        self.initial_mass = self.ncell * n_cell * mw_mix(self.mix, self.z)
        self.initial_moles = [self.ncell * n_cell * z for z in self.z]

    # -- properties --------------------------------------------------------
    def cell_props(self, i):
        st = self.states[i]
        tot = sum(self.n[i])
        z = [v / tot for v in self.n[i]]
        T = st.T.to("K").magnitude
        P = st.P.to("Pa").magnitude
        rho = mw_mix(self.mix, z) * tot / self.vcell
        rows_ = phase_rows(st, self.mix)
        beta = rows_[0][0] if len(rows_) > 1 else (1.0 if st.phase.value == "all_vapour" else 0.0)
        liq_m3 = 0.0
        liq_kg = 0.0
        if len(rows_) > 1:
            for f, comp, Z in rows_[1:]:
                vv = max(v_phase(self.mix, T, P, comp, Z), 1e-9)
                liq_m3 += f * tot * vv
                liq_kg += f * tot * mw_mix(self.mix, comp)
        return T, P, z, rho, liq_m3, liq_kg, beta

    def h_flow(self, i=None, T=None, P=None, comp=None):
        if i is not None:
            st = self.states[i]
            tot = sum(self.n[i])
            z = [v / tot for v in self.n[i]]
            return h_mix(self.mix, self.ig, st.T.to("K").magnitude,
                          st.P.to("Pa").magnitude, st) / mw_mix(self.mix, z)
        return h_mix(self.mix, self.ig, T, P,
                     tp_state(self.mix, self.ig, T, P, comp)) / mw_mix(self.mix, comp)

    def mu_gas(self, i):
        # Constant per case: computed once from the initial gas state.
        return self._mu

    def friction(self, Re):
        eps = self.p.roughness_m / self.p.diameter_m
        return (-1.8 * math.log10((eps / 3.7) ** 1.11 + 6.9 / max(Re, 1.0))) ** -2

    def face_flow(self, j, P_up, P_dn, rho_up, mu):
        dP = P_up - P_dn
        if abs(dP) < 1.0:
            return 0.0
        sign = 1.0 if dP > 0 else -1.0
        dP = abs(dP)
        v = 1.0
        for _ in range(4):
            Re = max(rho_up * abs(v) * self.p.diameter_m / mu, 1.0)
            f = self.friction(Re)
            v = math.sqrt(2.0 * dP / (f * self.dx / self.p.diameter_m * rho_up + 1e-12))
        return sign * rho_up * self.area * v

    # -- one explicit step -------------------------------------------------
    def step(self, dt, inlet_mode="closed", outlet_mode="closed",
             outlet_p=None, outlet_mdot=None, inlet_p=None):
        self.refresh_states()
        props = [self.cell_props(i) for i in range(self.ncell)]
        face = [0.0] * (self.ncell + 1)  # face 0 inlet, face ncell outlet
        m_in = 0.0
        m_out = 0.0
        z_in = list(self.z)
        h_in = 0.0
        if inlet_mode == "pressure":
            Pg = self.p.inlet_p_pa if inlet_p is None else inlet_p
            m_in = max(0.0, self.face_flow(0, Pg, props[0][1], props[0][3], self._mu))
            if m_in > 0:
                h_in = self.h_flow(T=self.p.inlet_t_k, P=Pg, comp=self.z)
        elif inlet_mode == "flow":
            m_in = max(0.0, outlet_mdot or 0.0)
            h_in = self.h_flow(T=self.p.inlet_t_k, P=self.p.inlet_p_pa, comp=self.z)
        face[0] = m_in
        for j in range(1, self.ncell):
            P_l, P_r = props[j - 1][1], props[j][1]
            if P_l >= P_r:
                face[j] = self.face_flow(j, P_l, P_r, props[j - 1][3], self._mu)
            else:
                face[j] = -self.face_flow(j, P_r, P_l, props[j][3], self._mu)
        if outlet_mode in ("pressure", "capacity"):
            Pout = self.p.outlet_max_pa if outlet_p is None else outlet_p
            m_out = max(0.0, self.face_flow(self.ncell, props[-1][1], Pout,
                                            props[-1][3], self._mu))
        elif outlet_mode == "flow":
            m_out = max(0.0, outlet_mdot or 0.0)
        face[self.ncell] = -m_out

        # Limit the step so no cell loses more than 40 % of its moles.
        dt_eff = dt
        for i in range(self.ncell):
            mw = max(mw_mix(self.mix, props[i][2]), 1e-6)
            out_mol = 0.0
            if face[i] < 0:
                out_mol += -face[i] / mw
            if face[i + 1] > 0:
                out_mol += face[i + 1] / mw
            if out_mol > 0 and dt_eff * out_mol > 0.4 * sum(self.n[i]):
                dt_eff = min(dt_eff, 0.4 * sum(self.n[i]) / out_mol)
        dt = max(dt_eff, 1.0)

        dm = [[0.0] * len(self.z) for _ in range(self.ncell)]
        dU = [0.0] * self.ncell
        for i in range(self.ncell):
            Tin = props[i][0]
            # left face: positive enters cell i, negative leaves it
            f = face[i]
            if f > 0:
                donor = i - 1 if i > 0 else -1
                zz = z_in if donor < 0 else [v / sum(self.n[donor]) for v in self.n[donor]]
                hh = h_in if donor < 0 else self.h_flow(donor)
                mw = mw_mix(self.mix, zz)
                for k in range(len(self.z)):
                    dm[i][k] += f * zz[k] / mw
                dU[i] += f * hh
            elif f < 0:
                zz = props[i][2]
                mw = mw_mix(self.mix, zz)
                for k in range(len(self.z)):
                    dm[i][k] += f * zz[k] / mw
                dU[i] += f * self.h_flow(i)
            # right face: positive leaves cell i, negative enters it
            f = face[i + 1]
            if f > 0:
                zz = props[i][2]
                mw = mw_mix(self.mix, zz)
                for k in range(len(self.z)):
                    dm[i][k] -= f * zz[k] / mw
                dU[i] -= f * self.h_flow(i)
            elif f < 0:
                donor = i + 1
                zz = [v / sum(self.n[donor]) for v in self.n[donor]]
                mw = mw_mix(self.mix, zz)
                for k in range(len(self.z)):
                    dm[i][k] += (-f) * zz[k] / mw
                dU[i] += (-f) * self.h_flow(donor)
            Q = self.p.u_w_m2k * math.pi * self.p.diameter_m * self.dx * (self.p.sea_t_k - Tin)
            dU[i] += Q
            self.heat += Q * dt

        for i in range(self.ncell):
            for k in range(len(self.z)):
                self.n[i][k] = max(0.0, self.n[i][k] + dt * dm[i][k])
            self.U[i] = max(0.0, self.U[i] + dt * dU[i])
        if m_in > 0:
            self.mass_in += m_in * dt
            mw = mw_mix(self.mix, z_in)
            for k in range(len(self.z)):
                self.moles_in[k] += m_in * z_in[k] / mw * dt
            self.energy_in += m_in * h_in * dt
        if m_out > 0:
            zout = props[-1][2]
            self.mass_out += m_out * dt
            mw = mw_mix(self.mix, zout)
            for k in range(len(self.z)):
                self.moles_out[k] += m_out * zout[k] / mw * dt
            self.energy_out += m_out * self.h_flow(self.ncell - 1) * dt
        return m_in, m_out

    # -- recording ---------------------------------------------------------
    def record(self, t, stage, m_in=0.0, m_out=0.0):
        props = [self.cell_props(i) for i in range(self.ncell)]
        mid = self.ncell // 2
        liq = sum(p[4] for p in props)
        liq_t = sum(p[5] for p in props) / 1000.0
        c3 = sum(props[-1][2][4:8])
        mean_p = sum(p[1] for p in props) / self.ncell
        self.rec.t_s.append(t)
        self.rec.stage.append(stage)
        self.rec.p_in.append(props[0][1])
        self.rec.p_mid.append(props[mid][1])
        self.rec.p_out.append(props[-1][1])
        self.rec.t_in.append(props[0][0])
        self.rec.t_mid.append(props[mid][0])
        self.rec.t_out.append(props[-1][0])
        self.rec.liq_m3.append(liq)
        self.rec.liq_t.append(liq_t)
        self.rec.min_t.append(min(p[0] for p in props))
        self.rec.c3_out.append(c3)
        self.rec.mean_p.append(mean_p)
        # mass balance (instantaneous inventory + discharged)
        inv = sum(sum(self.n[i]) * mw_mix(self.mix, props[i][2]) for i in range(self.ncell))
        err = (inv + self.mass_out - self.mass_in - self.initial_mass) / max(self.initial_mass, 1e-9)
        self.rec.mass_error.append(err)

    def run_to(self, t_end, dt, **kw):
        t = self.rec.t_s[-1] if self.rec.t_s else 0.0
        while t < t_end:
            self.step(dt, **kw)
            t += dt
            self.record(t, kw.get("stage", ""))
        return t


def nominal_mdot(params):
    n_dot = 70e6 / 86400.0 / (R * 288.15 / P_ATM)
    mix, _ = build(params.eos)
    return n_dot * mw_mix(mix, params.z0)


def run_case(name, p: Params, max_hours=120.0):
    # The earlier failed transient was run with PR on a false premise:
    # molar_enthalpy_entropy works for SRK (h = -4277.3 J/mol against PR -4358.4
    # at 180 bara/10 C).  The failure evidence is retained; this route is not rebuilt.
    pipe = TablePipeline(p)
    t = 0.0
    dt = p.dt_s
    pipe.record(t, "A_initial")
    # Stage B: deliver to 130 bara, then isolate and settle 12 h.
    tB = 0.0
    while tB < 8 * 3600:
        pipe.step(dt, outlet_mode="pressure", outlet_p=p.outlet_max_pa)
        t += dt; tB += dt
        pipe.record(t, "B_delivery")
        if pipe.rec.mean_p[-1] <= p.outlet_max_pa + 0.5e5:
            break
    for _ in range(int(12 * 3600 / dt)):
        pipe.step(dt, outlet_mode="closed")
        t += dt
        pipe.record(t, "B_settle")
    # Stage C: track an average-pressure trajectory with a bounded discharge flow.
    target = pipe.rec.mean_p[-1]
    m_ctrl = 0.0
    while (target > p.final_pa + 0.2e5 or pipe.rec.mean_p[-1] > p.final_pa + 0.5e5) and t < max_hours * 3600:
        if target > 105e5:
            rate = 5.0
        elif target > 100e5:
            rate = p.rate_near_boundary_bar_per_h
        else:
            rate = 5.0
        target = max(p.final_pa, target - rate * dt / 3600.0 * 1e5)
        Pavg = pipe.rec.mean_p[-1]
        inv = sum(pipe.M)
        # Flow that removes (Pavg - target) of the line pack over ~30 min.
        m_req = max(0.0, (Pavg - target) * inv / (max(Pavg, 1e5) * 1800.0))
        m_ctrl = min(2500.0, m_req)
        pipe.step(dt, outlet_mode="flow", outlet_mdot=m_ctrl)
        t += dt
        pipe.record(t, "C_blowdown")
    # Stage D: hold at the final pressure, closed.
    for _ in range(int(p.hold_h * 3600 / dt)):
        pipe.step(dt, outlet_mode="closed")
        t += dt
        pipe.record(t, "D_hold")
    # Stage E: restart, inlet 200 bara / 15 C, downstream closed until P_in >= 110 bara.
    tE = 0.0
    while tE < 6 * 3600 and pipe.rec.p_in[-1] < 110e5:
        pipe.step(dt, inlet_mode="pressure", outlet_mode="closed")
        t += dt; tE += dt
        pipe.record(t, "E_pressurise")
    m_nom = nominal_mdot(p)
    t_open = t
    while t - t_open < 48 * 3600 and t < (max_hours + 48) * 3600:
        frac = min(1.0, (t - t_open) / (p.ramp_h * 3600.0))
        m = m_nom * frac
        pipe.step(dt, inlet_mode="pressure", outlet_mode="flow", outlet_mdot=m)
        t += dt
        pipe.record(t, "E_restart")
        if pipe.rec.liq_m3[-1] < 1e-4 and t - t_open > 2 * 3600:
            # continue a little to confirm single phase, then stop
            if t - t_open > 4 * 3600:
                break
    # close out
    rec = pipe.rec
    liq = rec.liq_m3
    first = next((i for i, v in enumerate(liq) if v > 1.0), None)
    imax = max(range(len(liq)), key=lambda i: liq[i]) if liq else None
    revap = None
    complete = None
    if imax is not None:
        revap = next((i for i in range(imax + 1, len(liq)) if liq[i] < 0.99 * liq[imax]), None)
        complete = next((i for i in range(imax + 1, len(liq)) if liq[i] < 1.0), None)
    imin = min(range(len(rec.min_t)), key=lambda i: rec.min_t[i]) if rec.min_t else None
    ic3 = max(range(len(rec.c3_out)), key=lambda i: rec.c3_out[i]) if rec.c3_out else None

    def ev(i, cell_key=None):
        if i is None:
            return None
        return {"time_h": rec.t_s[i] / 3600.0, "stage": rec.stage[i],
                "P_bara": rec.mean_p[i] / 1e5, "T_C": rec.min_t[i] - 273.15,
                "cell": rec.first_liq_cell[i] if cell_key == "first" else (
                    rec.liq_max_cell[i] if cell_key == "max" else None)}

    summary = {
        "name": name,
        "params": p.__dict__,
        "final": {
            "mean_P_bara": rec.mean_p[-1] / 1e5,
            "min_T_C": min(rec.min_t) - 273.15,
            "max_liq_m3": max(liq) if liq else 0.0,
            "max_liq_t": max(rec.liq_t) if rec.liq_t else 0.0,
            "final_liq_m3": liq[-1] if liq else 0.0,
            "max_c3_out": max(rec.c3_out) if rec.c3_out else None,
            "mass_error": rec.mass_error[-1],
            "failures": pipe.failures,
        },
        "events": {
            "first_liquid": ev(first, "first"),
            "max_liquid": ev(imax, "max"),
            "revap_start": ev(revap),
            "complete_revap": ev(complete),
            "min_temperature": ev(imin),
            "peak_c3_out": ev(ic3),
        },
        "history": pipe.rec.__dict__,
    }
    # CSV history
    with (DATA / f"{name}.csv").open("w", newline="") as fh:
        w = csv.writer(fh)
        keys = list(pipe.rec.__dict__)
        w.writerow(keys)
        for row in zip(*(pipe.rec.__dict__[k] for k in keys)):
            w.writerow(row)
    return summary, pipe


# ---------------------------------------------------------------------------
# Azoth-built P-T property table and table-driven FVM
# ---------------------------------------------------------------------------

TABLES = {}


def build_table(eos_name="pr", nP=30, nT=15):
    """Equilibrium properties of the fixed feed on a P-T grid, from azoth flashes."""
    key = (eos_name, nP, nT)
    if key in TABLES:
        return TABLES[key]
    mix, ig = build(eos_name)
    Pg = [40e5 + (200e5 - 40e5) * i / (nP - 1) for i in range(nP)]
    Tg = [270.0 + (312.0 - 270.0) * j / (nT - 1) for j in range(nT)]
    v = [[None] * nP for _ in range(nT)]
    u = [[None] * nP for _ in range(nT)]
    h = [[None] * nP for _ in range(nT)]
    beta = [[None] * nP for _ in range(nT)]
    liq_m3 = [[None] * nP for _ in range(nT)]
    liq_kg = [[None] * nP for _ in range(nT)]
    c3 = [[None] * nP for _ in range(nT)]
    for j, T in enumerate(Tg):
        for i, P in enumerate(Pg):
            try:
                st = tp_state(mix, ig, T, P, Z0)
                rows_ = phase_rows(st, mix)
                # A sub-threshold phase is a flash artefact, not a phase for this table.
                rows_ = [r for r in rows_ if r[0] > 1e-6]
                if not rows_:
                    continue
                hm = h_mix(mix, ig, T, P, st)
                vm = v_mix(mix, T, P, st)
                mw = mw_mix(mix, Z0)
                gas_frac = rows_[0][0] if len(rows_) > 1 else (
                    1.0 if rows_[0][2] > 0.3 else 0.0)
                lm3 = 0.0
                lkg = 0.0
                if len(rows_) > 1:
                    for f, comp, Z in rows_[1:]:
                        lm3 += f * v_phase(mix, T, P, comp, Z) / mw
                        lkg += f * mw_mix(mix, comp) / mw
                gas_comp = rows_[0][1] if gas_frac > 0 else Z0
                v[j][i] = vm / mw
                h[j][i] = hm / mw
                u[j][i] = (hm - P * vm) / mw
                beta[j][i] = gas_frac
                liq_m3[j][i] = lm3
                liq_kg[j][i] = lkg
                c3[j][i] = sum(gas_comp[4:])
            except Exception:
                pass
    # Fill holes from the nearest valid neighbours and record how many.
    holes = 0
    for field, grid in (("v", v), ("u", u), ("h", h), ("beta", beta),
                        ("liq_m3", liq_m3), ("liq_kg", liq_kg), ("c3", c3)):
        for j in range(nT):
            for i in range(nP):
                if grid[j][i] is not None:
                    continue
                holes += 1
                for radius in range(1, max(nP, nT)):
                    vals = []
                    for dj in range(-radius, radius + 1):
                        for di in range(-radius, radius + 1):
                            jj, ii = j + dj, i + di
                            if 0 <= jj < nT and 0 <= ii < nP and grid[jj][ii] is not None:
                                vals.append(grid[jj][ii])
                    if vals:
                        grid[j][i] = sum(vals) / len(vals)
                        break
    tab = dict(P=Pg, T=Tg, v=v, u=u, h=h, beta=beta, liq_m3=liq_m3, liq_kg=liq_kg, c3=c3,
               eos=eos_name, mix=mix, ig=ig, mw=mw_mix(mix, Z0), holes=holes)
    TABLES[key] = tab
    return tab


def _bracket(grid, x):
    if x <= grid[0]:
        return 0, 0, 0.0
    if x >= grid[-1]:
        return len(grid) - 1, len(grid) - 1, 0.0
    lo = 0
    hi = len(grid) - 1
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if grid[mid] <= x:
            lo = mid
        else:
            hi = mid
    return lo, hi, (x - grid[lo]) / (grid[hi] - grid[lo])


def interp(tab, P, T, field):
    i0, i1, fx = _bracket(tab["P"], P)
    j0, j1, fy = _bracket(tab["T"], T)
    a = tab[field][j0][i0]
    b = tab[field][j0][i1]
    c = tab[field][j1][i0]
    d = tab[field][j1][i1]
    if a is None or b is None or c is None or d is None:
        # nearest available
        cand = [x for x in (a, b, c, d) if x is not None]
        return sum(cand) / len(cand) if cand else None
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


def invert(tab, v_target, u_target, guessP, guessT):
    P, T = guessP, guessT
    for _ in range(15):
        vt = interp(tab, P, T, "v")
        ut = interp(tab, P, T, "u")
        if vt is None or ut is None:
            break
        r1 = (vt - v_target) / v_target
        r2 = (ut - u_target) / max(abs(u_target), 1e4)
        if abs(r1) < 2e-7 and abs(r2) < 2e-7:
            return P, T
        dP, dT = 5e4, 0.25
        vP = interp(tab, P + dP, T, "v")
        uP = interp(tab, P + dP, T, "u")
        vT = interp(tab, P, T + dT, "v")
        uT = interp(tab, P, T + dT, "u")
        if None in (vP, uP, vT, uT):
            break
        j11 = (vP - vt) / dP
        j12 = (vT - vt) / dT
        j21 = (uP - ut) / dP
        j22 = (uT - ut) / dT
        det = j11 * j22 - j12 * j21
        if abs(det) < 1e-30:
            break
        dx1 = (-r1 * j22 + r2 * j12) / det
        dx2 = (-r2 * j11 + r1 * j21) / det
        P += max(-5e5, min(5e5, dx1))
        T += max(-3.0, min(3.0, dx2))
        P = max(tab["P"][0], min(tab["P"][-1], P))
        T = max(tab["T"][0], min(tab["T"][-1], T))
    # coarse fallback: best grid point
    best = None
    for j, TT in enumerate(tab["T"]):
        for i, PP in enumerate(tab["P"]):
            vv, uu = tab["v"][j][i], tab["u"][j][i]
            if vv is None or uu is None:
                continue
            score = ((vv - v_target) / v_target) ** 2 + ((uu - u_target) / max(abs(u_target), 1e4)) ** 2
            if best is None or score < best[0]:
                best = (score, PP, TT)
    return (best[1], best[2]) if best else (guessP, guessT)


class TablePipeline:
    def __init__(self, p: Params):
        self.p = p
        self.tab = build_table(p.eos)
        self.mix = self.tab["mix"]
        self.ncell = p.n_cells
        self.dx = p.length_m / p.n_cells
        self.area = math.pi * p.diameter_m ** 2 / 4
        self.vcell = self.area * self.dx
        v0 = interp(self.tab, p.p0_pa, p.t0_k, "v")
        u0 = interp(self.tab, p.p0_pa, p.t0_k, "u")
        self.M0 = self.vcell / v0
        self.M = [self.M0] * self.ncell
        self.U = [self.M0 * u0] * self.ncell
        self.rec = Recorder()
        self.mass_in = 0.0
        self.mass_out = 0.0
        self.energy_in = 0.0
        self.energy_out = 0.0
        self.heat = 0.0
        self.initial_mass = self.ncell * self.M0
        self.failures = 0
        self.last_m_in = 0.0
        self.last_m_out = 0.0
        # gas viscosity at the initial state
        try:
            from azoth.eos import phase_transport
            st = tp_state(self.mix, self.tab["ig"], p.t0_k, p.p0_pa, Z0)
            gas = phase_rows(st, self.mix)[0][1]
            self._mu = phase_transport(P=q(p.p0_pa, "Pa"), T=q(p.t0_k, "K"),
                                       components=NAMES, phase="gas", z=list(gas)).mu.to("Pa*s").magnitude
        except Exception:
            self._mu = 1.5e-5
        self.P = [p.p0_pa] * self.ncell
        self.T = [p.t0_k] * self.ncell
        self.props = [dict(v=v0, u=u0, h=interp(self.tab, p.p0_pa, p.t0_k, "h"),
                           rho=1.0 / v0, beta=interp(self.tab, p.p0_pa, p.t0_k, "beta"),
                           liq_m3=interp(self.tab, p.p0_pa, p.t0_k, "liq_m3"),
                           liq_kg=interp(self.tab, p.p0_pa, p.t0_k, "liq_kg"),
                           c3=interp(self.tab, p.p0_pa, p.t0_k, "c3"))] * self.ncell

    def props_at(self, P, T):
        return dict(v=interp(self.tab, P, T, "v"), u=interp(self.tab, P, T, "u"),
                    h=interp(self.tab, P, T, "h"), rho=1.0 / interp(self.tab, P, T, "v"),
                    beta=interp(self.tab, P, T, "beta"),
                    liq_m3=interp(self.tab, P, T, "liq_m3"),
                    liq_kg=interp(self.tab, P, T, "liq_kg"),
                    c3=interp(self.tab, P, T, "c3"))

    def refresh(self):
        for i in range(self.ncell):
            try:
                P, T = invert(self.tab, self.vcell / self.M[i], self.U[i] / self.M[i],
                              self.P[i], self.T[i])
                self.P[i], self.T[i] = P, T
                self.props[i] = self.props_at(P, T)
            except Exception:
                self.failures += 1

    def cell_props(self, i):
        pr = self.props[i]
        return self.T[i], self.P[i], pr["rho"], pr["liq_m3"] * self.M[i], pr["liq_kg"] * self.M[i], pr["c3"]

    def friction(self, Re):
        eps = self.p.roughness_m / self.p.diameter_m
        return (-1.8 * math.log10((eps / 3.7) ** 1.11 + 6.9 / max(Re, 1.0))) ** -2

    def face_flow(self, P_up, P_dn, rho_up):
        dP = P_up - P_dn
        if abs(dP) < 1.0:
            return 0.0
        sign = 1.0 if dP > 0 else -1.0
        dP = abs(dP)
        v = 1.0
        for _ in range(4):
            Re = max(rho_up * abs(v) * self.p.diameter_m / self._mu, 1.0)
            f = self.friction(Re)
            v = math.sqrt(2.0 * dP / (f * self.dx / self.p.diameter_m * rho_up + 1e-12))
        return sign * rho_up * self.area * v

    def step(self, dt, inlet_mode="closed", outlet_mode="closed",
             outlet_p=None, outlet_mdot=None, inlet_p=None):
        self.refresh()
        m_in = 0.0
        m_out = 0.0
        if inlet_mode == "pressure":
            Pg = self.p.inlet_p_pa if inlet_p is None else inlet_p
            m_in = max(0.0, self.face_flow(Pg, self.P[0], self.props[0]["rho"]))
        elif inlet_mode == "flow":
            m_in = max(0.0, outlet_mdot or 0.0)
        if outlet_mode in ("pressure", "capacity"):
            Pout = self.p.outlet_max_pa if outlet_p is None else outlet_p
            m_out = max(0.0, self.face_flow(self.P[-1], Pout, self.props[-1]["rho"]))
        elif outlet_mode == "flow":
            m_out = max(0.0, outlet_mdot or 0.0)
        face = [0.0] * (self.ncell + 1)
        face[0] = m_in
        for j in range(1, self.ncell):
            if self.P[j - 1] >= self.P[j]:
                face[j] = self.face_flow(self.P[j - 1], self.P[j], self.props[j - 1]["rho"])
            else:
                face[j] = -self.face_flow(self.P[j], self.P[j - 1], self.props[j]["rho"])
        face[self.ncell] = m_out
        # limit step for positivity
        dt_eff = dt
        for i in range(self.ncell):
            out = (max(0.0, -face[i]) + max(0.0, face[i + 1])) / max(self.M[i], 1e-9)
            if out > 0:
                dt_eff = min(dt_eff, 0.4 / out)
        dt = max(dt_eff, 1.0)
        dM = [0.0] * self.ncell
        dU = [0.0] * self.ncell
        for i in range(self.ncell):
            f = face[i]
            if f > 0:
                donor = i - 1 if i > 0 else -1
                hh = (interp(self.tab, self.p.inlet_p_pa, self.p.inlet_t_k, "h")
                      if donor < 0 else self.props[donor]["h"])
                dM[i] += f
                dU[i] += f * hh
            elif f < 0:
                dM[i] += f
                dU[i] += f * self.props[i]["h"]
            f = face[i + 1]
            if f > 0:
                dM[i] -= f
                dU[i] -= f * self.props[i]["h"]
            elif f < 0:
                donor = i + 1
                dM[i] += (-f)
                dU[i] += (-f) * self.props[donor]["h"]
            Q = self.p.u_w_m2k * math.pi * self.p.diameter_m * self.dx * (self.p.sea_t_k - self.T[i])
            dU[i] += Q
            self.heat += Q * dt
        for i in range(self.ncell):
            self.M[i] = max(1e-9, self.M[i] + dt * dM[i])
            self.U[i] = self.U[i] + dt * dU[i]
        if m_in > 0:
            self.mass_in += m_in * dt
            hh = interp(self.tab, self.p.inlet_p_pa, self.p.inlet_t_k, "h")
            self.energy_in += m_in * hh * dt
        if m_out > 0:
            self.mass_out += m_out * dt
            self.energy_out += m_out * self.props[-1]["h"] * dt
        self.last_m_in = m_in
        self.last_m_out = m_out
        return m_in, m_out

    def record(self, t, stage, m_in=0.0, m_out=0.0):
        self.refresh()
        props = [self.cell_props(i) for i in range(self.ncell)]
        mid = self.ncell // 2
        self.rec.t_s.append(t)
        self.rec.stage.append(stage)
        self.rec.p_in.append(self.P[0])
        self.rec.p_mid.append(self.P[mid])
        self.rec.p_out.append(self.P[-1])
        self.rec.t_in.append(self.T[0])
        self.rec.t_mid.append(self.T[mid])
        self.rec.t_out.append(self.T[-1])
        self.rec.liq_m3.append(sum(p[3] for p in props))
        self.rec.liq_t.append(sum(p[4] for p in props) / 1000.0)
        self.rec.min_t.append(min(self.T))
        self.rec.c3_out.append(self.props[-1]["c3"])
        self.rec.mean_p.append(sum(self.P) / self.ncell)
        self.rec.mass_error.append(
            (sum(self.M) + self.mass_out - self.mass_in - self.initial_mass) / self.initial_mass)
        self.rec.m_dot_in.append(self.last_m_in)
        self.rec.m_dot_out.append(self.last_m_out)
        liq_cells = [p[3] for p in props]
        self.rec.n_liq_cells.append(sum(1 for x in liq_cells if x > 1e-3))
        self.rec.first_liq_cell.append(next((i for i, x in enumerate(liq_cells) if x > 1e-3), -1))
        imax = max(range(self.ncell), key=lambda i: liq_cells[i])
        self.rec.liq_max_cell.append(imax)
        self.rec.liq_max_cell_m3.append(liq_cells[imax])


# ---------------------------------------------------------------------------
# Self test and main
# ---------------------------------------------------------------------------

def calibrate_offset(mix, ig, T, P):
    """Find the constant added to the enthalpy-derived U so vu_flash returns (T, P)."""
    st = tp_state(mix, ig, T, P, Z0)
    h = h_mix(mix, ig, T, P, st)
    v = v_mix(mix, T, P, st)
    u = h - P * v
    lo, hi = -30000.0, 30000.0
    for _ in range(40):
        mid = 0.5 * (lo + hi)
        try:
            r = vu_flash(mix, ig, q(v, "m**3/mol"), q(u + mid, "J/mol"), Z0)
            err = r.T.to("K").magnitude - T
        except Exception:
            err = -1.0
        if err < 0:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi), v, u


def selftest():
    print("azoth", azoth.__version__)
    for eos_name in ("srk", "pr"):
        mix, ig = build(eos_name)
        off1, v1, u1 = calibrate_offset(mix, ig, 283.15, 180e5)
        off2, v2, u2 = calibrate_offset(mix, ig, 278.15, 130e5)
        print(eos_name, "offset @180/283", round(off1, 3), "@130/278", round(off2, 3),
              "difference", round(off1 - off2, 3))
        for T, P, v, u, off in ((283.15, 180e5, v1, u1, off1), (278.15, 130e5, v2, u2, off2)):
            r = vu_flash(mix, ig, q(v, "m**3/mol"), q(u + off, "J/mol"), Z0)
            print("   ", T, P, "->", r.T, r.P, r.phase)
    print("mass of feed", mw_mix(build("pr")[0], Z0), "kg/mol")
    print("nominal mdot", nominal_mdot(Params()), "kg/s")


def sanitize_json_file():
    """Replace non-finite JSON floats with null; the numbers are unchanged."""
    path = DATA / "phase_study.json"
    obj = json.loads(path.read_text())

    def clean(x):
        if isinstance(x, float) and not math.isfinite(x):
            return None
        if isinstance(x, dict):
            return {k: clean(v) for k, v in x.items()}
        if isinstance(x, list):
            return [clean(v) for v in x]
        return x

    path.write_text(json.dumps(clean(obj), indent=2, default=str))


def tbpcheck():
    """Check the TBP row payload and one saturation before the full scan."""
    print(json.dumps(phase_mod.card_json(), indent=2))
    r = phase_mod.card_rows(Z0, "tbp")
    for x in r:
        print(x["name"], x["pseudo_component"], x.get("critical_temperature"))
    for eos_name in ("srk", "pr"):
        print(eos_name, "10 C saturation bara", phase_mod._sat(r, eos_name, 283.15) / 1e5)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", default="selftest",
                    choices=["selftest", "tbpcheck", "phase", "sanitize", "transient", "all"])
    ap.add_argument("--quick", action="store_true")
    ap.add_argument("--umr", action="store_true")
    args = ap.parse_args()
    t0 = time.time()
    if args.mode in ("selftest",):
        selftest()
        return
    if args.mode == "tbpcheck":
        tbpcheck()
        return
    if args.mode == "sanitize":
        sanitize_json_file()
        return
    if args.mode in ("phase", "all"):
        phase_mod.run_phase_study(DATA, FIGS, quick=args.quick)
    if args.mode in ("transient", "all"):
        cases = []
        cases.append(("base_pr_50", Params()))
        if not args.quick:
            cases += [
                ("mesh_25", Params(n_cells=25)),
                ("mesh_100", Params(n_cells=100)),
                ("dt_150", Params(dt_s=150)),
                ("slow", Params(rate_near_boundary_bar_per_h=1.0)),
                ("fast", Params(rate_near_boundary_bar_per_h=10.0)),
                ("t0_5C", Params(t0_k=278.15)),
                ("t0_15C", Params(t0_k=288.15)),
                ("final_50", Params(final_pa=50e5)),
                ("final_100", Params(final_pa=100e5)),
                ("hold_0", Params(hold_h=0.0)),
                ("hold_48", Params(hold_h=48.0)),
                ("u_2", Params(u_w_m2k=2.0)),
                ("u_10", Params(u_w_m2k=10.0)),
                ("ramp_6", Params(ramp_h=6.0)),
                ("ramp_24", Params(ramp_h=24.0)),
            ]
        summaries = []
        for name, p in cases:
            print("running", name, flush=True)
            try:
                s, pipe = run_case(name, p)
                summaries.append(s)
                print("  ", s["final"], flush=True)
            except Exception as exc:  # noqa: BLE001
                print("  FAILED", name, exc)
                traceback.print_exc()
                summaries.append({"name": name, "error": str(exc)})
        (DATA / "transient_summary.json").write_text(json.dumps(summaries, indent=2, default=str))
    print("elapsed", round(time.time() - t0, 1), "s")


if __name__ == "__main__":
    main()
