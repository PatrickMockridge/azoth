"""Phase study for the rich-gas case, with the declared TBP card as the base.

The declared characterization is the Pedersen TBP card built by
``characterization.tbp_fraction_component`` from n-alkane molar masses and
normal liquid densities.  The databank n-alkane card is a named sensitivity.

All values come from azoth: ``pvt.saturation_test``, ``pvt.constant_volume_depletion``,
``eos.pt_phase_envelope``, ``eos.critical_point`` and ``eos.umr_pru_flash``.
The module writes ``data/phase_study.json``, ``data/phase_envelope.csv``,
``data/cvd_liquid_volume.csv`` and two figures.  Nothing is hand-edited.
"""

from __future__ import annotations

import csv
import json
import math
import traceback
from pathlib import Path

import azoth
from azoth.characterization import tbp_fraction_component
from azoth.core.units import quantity as q
from azoth.eos import critical_point, pt_phase_envelope, umr_pru_flash
from azoth.eos.components import mixture_of
from azoth.pvt import constant_volume_depletion, saturation_test

P_ATM = 101325.0
DECLARED = [0.21, 7.98, 79.38, 7.91, 2.82, 0.44, 0.53, 0.28, 0.20, 0.11, 0.09, 0.05, 0.01]
DECLARED_SUM = sum(DECLARED) + 0.00  # C10 = 0.00
Z0 = [v / DECLARED_SUM for v in DECLARED]
NAMES = [
    "nitrogen", "co2", "methane", "ethane", "propane", "i-butane", "n-butane",
    "i-pentane", "n-pentane", "n-hexane", "n-heptane", "n-octane", "n-nonane",
]
PSEUDO = {
    "C7": dict(molar_mass=0.100205, density=690.0, databank="n-heptane"),
    "C8": dict(molar_mass=0.114232, density=708.0, databank="n-octane"),
    "C9": dict(molar_mass=0.128258, density=722.0, databank="n-nonane"),
}

_CARD_CACHE = {}


def tbp_card():
    """The full Pedersen TBP card for C7/C8/C9, as quantities."""
    if _CARD_CACHE:
        return _CARD_CACHE
    for key, p in PSEUDO.items():
        r = tbp_fraction_component(q(p["molar_mass"], "kg/mol"), q(p["density"], "kg/m**3"))
        _CARD_CACHE[key] = dict(
            molar_mass=q(p["molar_mass"], "kg/mol"),
            density=q(p["density"], "kg/m**3"),
            critical_temperature=r.critical_temperature,
            critical_pressure=r.critical_pressure,
            acentric_factor=q(r.acentric_factor, "dimensionless"),
            critical_volume=r.critical_volume,
            racket_z=q(r.racket_z, "dimensionless"),
            parachor=q(r.parachor, "dimensionless"),
            critical_viscosity=r.critical_viscosity,
            triple_point_temperature=r.triple_point_temperature,
            heat_of_fusion=r.heat_of_fusion,
            ideal_gas_enthalpy_of_formation=r.ideal_gas_enthalpy_of_formation,
            cp_a=r.cp_a, cp_b=r.cp_b, cp_c=r.cp_c, cp_d=r.cp_d,
            method="Pedersen TBP (characterization.tbp_fraction_component)",
        )
    return _CARD_CACHE


def card_json():
    out = {}
    for key, c in tbp_card().items():
        out[key] = {
            "molar_mass_kg_mol": c["molar_mass"].to("kg/mol").magnitude,
            "density_kg_m3": c["density"].to("kg/m**3").magnitude,
            "critical_temperature_K": c["critical_temperature"].to("K").magnitude,
            "critical_pressure_Pa": c["critical_pressure"].to("Pa").magnitude,
            "critical_pressure_bar": c["critical_pressure"].to("bar").magnitude,
            "acentric_factor": c["acentric_factor"].magnitude,
            "critical_volume_m3_mol": c["critical_volume"].to("m**3/mol").magnitude,
            "racket_z": c["racket_z"].magnitude,
            "parachor": c["parachor"].magnitude,
            "critical_viscosity_Pa_s": c["critical_viscosity"].to("Pa*s").magnitude,
            "triple_point_temperature_K": c["triple_point_temperature"].to("K").magnitude,
            "heat_of_fusion_J_mol": c["heat_of_fusion"].to("J/mol").magnitude,
            "ideal_gas_enthalpy_of_formation_J_mol": c["ideal_gas_enthalpy_of_formation"].to("J/mol").magnitude,
            "cp_a": c["cp_a"].to("J/(mol*K)").magnitude,
            "cp_b": c["cp_b"].to("J/(mol*K**2)").magnitude,
            "cp_c": c["cp_c"].to("J/(mol*K**3)").magnitude,
            "cp_d": c["cp_d"].to("J/(mol*K**4)").magnitude,
            "method": c["method"],
        }
    return out


def card_rows(z=None, card="tbp"):
    """A pvt characterization row list for the named card.

    ``card='tbp'`` uses the full Pedersen TBP card on C7/C8/C9 and marks those
    rows ``pseudo_component=True``.  ``card='databank'`` uses the databank
    n-alkane components and is a named sensitivity.
    """
    z = Z0 if z is None else z
    out = []
    cards = tbp_card()
    for i, name in enumerate(NAMES):
        if card == "tbp" and name in ("n-heptane", "n-octane", "n-nonane"):
            key = {"n-heptane": "C7", "n-octane": "C8", "n-nonane": "C9"}[name]
            c = cards[key]
            row = dict(fluid=0, name=key, pseudo_component=True, moles=q(z[i], "mol"))
            for field in ("molar_mass", "density", "critical_temperature", "critical_pressure",
                          "acentric_factor", "critical_volume", "racket_z", "parachor",
                          "critical_viscosity", "triple_point_temperature", "heat_of_fusion",
                          "ideal_gas_enthalpy_of_formation", "cp_a", "cp_b", "cp_c", "cp_d"):
                row[field] = c[field]
            out.append(row)
        else:
            out.append(dict(fluid=0, name=name, pseudo_component=False, moles=q(z[i], "mol")))
    return out


def c6_scaled(factor):
    z = list(Z0)
    for i in range(9, 13):  # n-hexane, C7, C8, C9
        z[i] *= factor
    s = sum(z)
    return [v / s for v in z]


def _sat(rows, eos_name, T):
    r = saturation_test(rows, "pressure", eos=eos_name, temperature=q(T, "K"))
    if r.saturation_pressure is None:
        return None
    p = r.saturation_pressure.to("Pa").magnitude
    if not math.isfinite(p) or p >= 9.5e7:
        return None
    return p


def scan(card, eos_name, z, temps):
    rows = card_rows(z, card)
    curve = []
    for T in temps:
        try:
            p = _sat(rows, eos_name, T)
        except Exception as exc:  # noqa: BLE001
            curve.append(dict(T_K=T, P_Pa=None, error=str(exc)))
            continue
        curve.append(dict(T_K=T, P_Pa=p))
    finite = [p for p in curve if p["P_Pa"] is not None]
    if not finite:
        return curve, {"error": "no bracketed saturation pressures"}
    best = max(finite, key=lambda p: p["P_Pa"])
    lo, hi = best["T_K"] - 3.0, best["T_K"] + 3.0
    for _ in range(14):
        m1 = lo + (hi - lo) / 3
        m2 = hi - (hi - lo) / 3
        p1 = _sat(rows, eos_name, m1)
        p2 = _sat(rows, eos_name, m2)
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
    Tcb = 0.5 * (lo + hi)
    Pcb = _sat(rows, eos_name, Tcb)
    summary = {
        "card": card,
        "cricondenbar_Pa": Pcb,
        "cricondenbar_K": Tcb,
        "cricondenbar_bara": None if Pcb is None else Pcb / 1e5,
        "cricondenbar_barg": None if Pcb is None else (Pcb - P_ATM) / 1e5,
        "cricondentherm_K_last_finite": max(p["T_K"] for p in finite),
        "grid_T_max_K": max(p["T_K"] for p in curve),
        "n_finite": len(finite),
        "dew_bara": {},
    }
    for tc in (273.15, 278.15, 283.15, 288.15):
        p = _sat(rows, eos_name, tc)
        summary["dew_bara"][str(round(tc - 273.15))] = None if p is None else p / 1e5
    return curve, summary


def cvd(card, eos_name, z):
    schedule = [180, 150, 130, 115, 105, 100, 95, 90, 85, 80, 70, 60, 50]
    r = constant_volume_depletion(
        card_rows(z, card), pressures=[q(p, "bar") for p in schedule],
        temperature=q(283.15, "K"), eos=eos_name,
    )
    pts = []
    for pt in r.points:
        pts.append({
            "P_bara": pt.pressure.to("bar").magnitude,
            "relative_liquid_volume": pt.liquid_volume_relative_to_vsat,
            "cumulative_mole_fraction_depleted": pt.cumulative_mole_fraction_depleted,
        })
    return {
        "card": card,
        "eos": eos_name,
        "saturation_bara": r.saturation_pressure.to("bar").magnitude,
        "points": pts,
    }


def umr_pru_dew():
    """UMR-PRU dew pressures on the databank names (no TBP pseudo card)."""
    out = {"card": "databank names only", "dew_bara": {}, "coarse_grid": []}
    try:
        for T in (273.15, 278.15, 283.15, 288.15):
            twophase = []
            for Pbar in range(60, 121):
                try:
                    r = umr_pru_flash(NAMES, q(T, "K"), q(Pbar * 1e5, "Pa"), Z0)
                    if r.phase.value == "two_phase" or (
                        r.vapour_fraction is not None and 0.0 < r.vapour_fraction < 1.0
                    ):
                        twophase.append(Pbar)
                except Exception:  # noqa: BLE001
                    pass
            if not twophase:
                out["dew_bara"][str(round(T - 273.15))] = None
                continue
            hi = max(twophase)
            lo = hi
            a, b = float(hi), float(hi + 1)
            for _ in range(12):
                mid = 0.5 * (a + b)
                try:
                    r = umr_pru_flash(NAMES, q(T, "K"), q(mid * 1e5, "Pa"), Z0)
                    two = r.phase.value == "two_phase" or (
                        r.vapour_fraction is not None and 0.0 < r.vapour_fraction < 1.0
                    )
                except Exception:  # noqa: BLE001
                    two = False
                if two:
                    a = mid
                else:
                    b = mid
            out["dew_bara"][str(round(T - 273.15))] = 0.5 * (a + b)
        for T in range(250, 301, 10):
            for Pbar in range(80, 116, 5):
                try:
                    r = umr_pru_flash(NAMES, q(float(T), "K"), q(Pbar * 1e5, "Pa"), Z0)
                    if r.phase.value == "two_phase":
                        out["coarse_grid"].append(dict(T_K=T, P_bara=Pbar))
                except Exception:  # noqa: BLE001
                    pass
    except Exception as exc:  # noqa: BLE001
        out["error"] = str(exc)
    out["limitation"] = (
        "eos.umr_pru_flash resolves databank component names; it cannot take the "
        "TBP pseudo-component rows, so this is a databank-card sensitivity only."
    )
    return out


def pr_envelope_databank():
    out = {"card": "databank", "eos": "pr"}
    try:
        mix, _ = mixture_of(NAMES, eos="pr")
        env = pt_phase_envelope(mix, q(1.0, "bar"), Z0)
        out.update(
            dew_temperature_K=[x.to("K").magnitude for x in env.dew_temperature],
            dew_pressure_Pa=[x.to("Pa").magnitude for x in env.dew_pressure],
            bubble_temperature_K=[x.to("K").magnitude for x in env.bubble_temperature],
            bubble_pressure_Pa=[x.to("Pa").magnitude for x in env.bubble_pressure],
            cricondenbar_Pa=None if env.cricondenbar_pressure is None else env.cricondenbar_pressure.to("Pa").magnitude,
            cricondenbar_K=None if env.cricondenbar_temperature is None else env.cricondenbar_temperature.to("K").magnitude,
            cricondentherm_Pa=None if env.cricondentherm_pressure is None else env.cricondentherm_pressure.to("Pa").magnitude,
            cricondentherm_K=None if env.cricondentherm_temperature is None else env.cricondentherm_temperature.to("K").magnitude,
            critical_Pa=None if env.critical_pressure is None else env.critical_pressure.to("Pa").magnitude,
            critical_K=None if env.critical_temperature is None else env.critical_temperature.to("K").magnitude,
            iterations=env.iterations,
            residual_K=None if env.residual is None else env.residual.to("K").magnitude,
        )
    except Exception as exc:  # noqa: BLE001
        out["error"] = str(exc)
    try:
        cp = critical_point(mixture_of(NAMES, eos="pr")[0], Z0)
        out["critical_point"] = {"Tc_K": cp.tc.to("K").magnitude, "Pc_Pa": cp.pc.to("Pa").magnitude}
    except Exception as exc:  # noqa: BLE001
        out["critical_point"] = {"error": str(exc), "status": "not converged; not reported"}
    out["note"] = (
        "The envelope trace is Peng-Robinson and databank-card only. The TBP-card "
        "dew curve is the saturation grid; its lower branch is not traced."
    )
    return out


def clean_json(x):
    """Non-finite floats become null so the JSON is strictly machine-readable."""
    if isinstance(x, float) and not math.isfinite(x):
        return None
    if isinstance(x, dict):
        return {k: clean_json(v) for k, v in x.items()}
    if isinstance(x, list):
        return [clean_json(v) for v in x]
    return x


def make_figures(out, fig_dir: Path):
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
    except Exception as exc:  # noqa: BLE001
        print("figures skipped:", exc)
        return
    fig, ax = plt.subplots(figsize=(8.0, 6.0))
    colors = {"tbp": ("#1f77b4", "#d62728"), "databank": ("#17becf", "#ff7f0e")}
    for card in ("tbp", "databank"):
        for j, eos_name in enumerate(("srk", "pr")):
            curve = out["curves"][card][eos_name]
            xs = [p["T_K"] for p in curve if p["P_Pa"] is not None]
            ys = [p["P_Pa"] / 1e5 for p in curve if p["P_Pa"] is not None]
            label = f"{card.upper()} {eos_name.upper()}"
            ax.plot(xs, ys, color=colors[card][j], lw=1.8, label=label)
    env = out.get("pr_envelope_databank", {})
    if "dew_temperature_K" in env:
        ax.plot(env["dew_temperature_K"], [p / 1e5 for p in env["dew_pressure_Pa"]],
                color="k", ls="--", lw=1.0, label="PR envelope dew (databank)")
        ax.plot(env["bubble_temperature_K"], [p / 1e5 for p in env["bubble_pressure_Pa"]],
                color="k", ls=":", lw=1.0, label="PR envelope bubble (databank)")
    path = [(283.15, 180.0), (281.15, 130.0), (278.15, 80.0), (278.15, 50.0), (288.15, 200.0)]
    ax.plot([p[0] for p in path], [p[1] for p in path], "s-", color="green", lw=1.2,
            ms=5, label="operating path")
    for (T, P), name in zip(path, ("initial", "settle", "blowdown 80", "blowdown 50", "restart 200")):
        ax.annotate(name, (T, P), textcoords="offset points", xytext=(4, 4), fontsize=8)
    ax.set_xlabel("Temperature (K)")
    ax.set_ylabel("Pressure (bara)")
    ax.set_title("Rich-gas phase envelopes and operating path")
    ax.set_xlim(235, 335)
    ax.set_ylim(0, 210)
    ax.grid(alpha=0.3)
    ax.legend(fontsize=7, loc="upper left")
    fig.tight_layout()
    fig.savefig(fig_dir / "phase_diagram.png", dpi=160)
    plt.close(fig)

    fig, ax = plt.subplots(figsize=(7.5, 5.2))
    for card in ("tbp", "databank"):
        for eos_name in ("srk", "pr"):
            c = out["cvd"][card][eos_name]
            pts = [p for p in c["points"] if p["relative_liquid_volume"] is not None]
            ax.plot([p["P_bara"] for p in pts], [p["relative_liquid_volume"] for p in pts],
                    marker="o", ms=3, lw=1.4, label=f"{card.upper()} {eos_name.upper()}")
    ax.set_xlabel("Pressure (bara)")
    ax.set_ylabel("Liquid volume / saturation volume")
    ax.set_title("Equilibrium liquid dropout at 10 °C (CVD)")
    ax.grid(alpha=0.3)
    ax.legend(fontsize=8)
    fig.tight_layout()
    fig.savefig(fig_dir / "cvd_liquid_volume.png", dpi=160)
    plt.close(fig)


def run_phase_study(data_dir: Path, fig_dir: Path, quick=False):
    data_dir.mkdir(parents=True, exist_ok=True)
    fig_dir.mkdir(parents=True, exist_ok=True)
    temps = [240 + 2.0 * i for i in range(46)] if not quick else [250 + 5.0 * i for i in range(15)]
    scan_temps = [250 + 2.5 * i for i in range(25)] if not quick else [250 + 5.0 * i for i in range(13)]
    out = {
        "version": azoth.__version__,
        "card_base": "Pedersen TBP card (characterization.tbp_fraction_component)",
        "card_sensitivity": "databank n-alkane card",
        "declared_sum_mol_percent": DECLARED_SUM,
        "normalization": {
            "declared_sum_mol_percent": DECLARED_SUM,
            "percent_to_fraction": 0.01,
            "normalization_multiplier": 100.0 / DECLARED_SUM,
            "correction_mol_percent": 100.0 - DECLARED_SUM,
            "note": "The earlier JSON's normalization_factor was 1/100.01 = percent-to-fraction (0.009999), not the multiplier; the multiplier is 100/100.01 = 0.99990001.",
        },
        "normalized": dict(zip(NAMES, Z0)),
        "pseudo_cards": card_json(),
        "curves": {},
        "summary": {},
        "cvd": {},
    }
    for card in ("tbp", "databank"):
        out["curves"][card] = {}
        out["summary"][card] = {}
        out["cvd"][card] = {}
        for eos_name in ("srk", "pr"):
            curve, summary = scan(card, eos_name, Z0, temps)
            out["curves"][card][eos_name] = curve
            out["summary"][card][eos_name] = summary
            out["cvd"][card][eos_name] = cvd(card, eos_name, Z0)

    out["c6plus_scans"] = []
    for card in ("tbp", "databank"):
        for factor in (0.8, 1.0, 1.2):
            z = c6_scaled(factor)
            for eos_name in ("srk", "pr"):
                _, summary = scan(card, eos_name, z, scan_temps)
                summary["factor"] = factor
                summary["eos"] = eos_name
                out["c6plus_scans"].append(summary)

    out["umr_pru"] = umr_pru_dew()
    out["pr_envelope_databank"] = pr_envelope_databank()
    out["cards"] = {
        "base": out["card_base"],
        "sensitivity": out["card_sensitivity"],
        "tbp_card_fields": card_json(),
    }
    (data_dir / "phase_study.json").write_text(json.dumps(clean_json(out), indent=2, default=str))

    with (data_dir / "phase_envelope.csv").open("w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["card", "eos", "T_K", "P_Pa"])
        for card in ("tbp", "databank"):
            for eos_name in ("srk", "pr"):
                for p in out["curves"][card][eos_name]:
                    w.writerow([card, eos_name, p["T_K"], p["P_Pa"]])
    with (data_dir / "cvd_liquid_volume.csv").open("w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["card", "eos", "P_bara", "relative_liquid_volume"])
        for card in ("tbp", "databank"):
            for eos_name in ("srk", "pr"):
                for p in out["cvd"][card][eos_name]["points"]:
                    w.writerow([card, eos_name, p["P_bara"], p["relative_liquid_volume"]])

    make_figures(out, fig_dir)
    return out
