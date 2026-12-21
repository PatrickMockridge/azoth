"""Charts and the written report (Markdown and a self-contained HTML page)."""

from __future__ import annotations

import base64
import csv
import html
from pathlib import Path

import pandas as pd

__all__ = ["write_report"]

INK = "#1f2933"
MUTED = "#6b7785"
GRID = "#e4e7eb"
C1 = "#2f6db5"
C2 = "#c2571a"
C3 = "#3a8a5f"
SHADE = "#f3d9cc"


def _style(ax):
    ax.spines[["top", "right"]].set_visible(False)
    ax.spines[["left", "bottom"]].set_color(MUTED)
    ax.tick_params(colors=MUTED, labelsize=9)
    ax.grid(axis="y", color=GRID, lw=0.8)
    ax.set_axisbelow(True)


def _shade(ax, incidents):
    for inc in incidents:
        ax.axvspan(
            pd.Timestamp(inc["start"]), pd.Timestamp(inc["end"]), color=SHADE, lw=0, zorder=0
        )


def _charts(run, out: Path) -> list[tuple[str, str]]:
    """Draw the charts into `out` (the supporting files folder)."""
    try:
        import matplotlib

        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
    except ImportError:
        return []
    s = run["summary"]
    R = run["R"]
    det = run["det"]
    incidents = s["incidents"]
    charts = []

    # 1. daily closure of each balance, as % of inflow
    cl = {c["constraint"]: c for c in s["baseline_closure"]}
    bal = [c for c in R.columns if cl[c]["inflow"]]
    if bal:
        fig, axes = plt.subplots(
            len(bal), 1, figsize=(10, 2.4 * len(bal)), sharex=True, squeeze=False
        )
        for ax, c in zip(axes[:, 0], bal, strict=False):
            d = R[c].resample("1D").mean() / cl[c]["inflow"] * 100
            unc = 2 * cl[c]["stated_uncertainty_1sigma"] / cl[c]["inflow"] * 100
            _shade(ax, incidents)
            ax.axhspan(-unc, unc, color=GRID, lw=0, zorder=0.5)
            ax.axhline(0, color=MUTED, lw=0.8)
            ax.plot(d.index, d.values, color=C1, lw=1.6, marker="o", ms=2.5)
            ax.set_ylabel("% of in", color=MUTED, fontsize=9)
            ax.set_title(
                f"{c}: in minus out minus accumulation (daily)", loc="left", fontsize=10, color=INK
            )
            _style(ax)
        axes[-1, 0].text(
            0,
            -0.35,
            "Grey band: plus or minus twice the uncertainty from stated meter accuracy. "
            "Shaded: incidents.",
            transform=axes[-1, 0].transAxes,
            fontsize=8,
            color=MUTED,
        )
        fig.tight_layout()
        f = out / "chart_closure.png"
        fig.savefig(f, dpi=130)
        plt.close(fig)
        charts.append(("Balance closure", f.name))

    # 2. detection statistic
    fig, ax = plt.subplots(figsize=(10, 2.8))
    _shade(ax, incidents)
    g = det["global"].clip(lower=1e-2)
    ax.semilogy(g.index, g.values, color=C1, lw=1.2)
    ax.axhline(det.attrs.get("threshold", s["detection"]["threshold"]), color=C2, lw=1, ls="--")
    ax.set_title(
        "Change from baseline in all balances together (chi-square, rolling "
        f"{s['detection']['window']})",
        loc="left",
        fontsize=10,
        color=INK,
    )
    ax.text(
        1.0,
        1.02,
        "dashed: alarm threshold",
        transform=ax.transAxes,
        ha="right",
        fontsize=8,
        color=C2,
    )
    _style(ax)
    fig.tight_layout()
    f = out / "chart_detection.png"
    fig.savefig(f, dpi=130)
    plt.close(fig)
    charts.append(("Detection", f.name))

    # 3. volume vs mass in the baseline
    vc = s["volume_vs_mass"]
    if vc:
        fig, ax = plt.subplots(figsize=(6, 2.6))
        labels, vals, cols = [], [], []
        for v in vc:
            labels += [f"{v['envelope']}\nby volume", f"{v['envelope']}\nby mass"]
            vals += [v["volume_gap_pct"], v["mass_gap_pct"]]
            cols += [C2, C1]
        ax.barh(labels, vals, color=cols)
        ax.axvline(0, color=MUTED, lw=0.8)
        for i, v in enumerate(vals):
            ax.text(
                v,
                i,
                f" {v:+.2f} %",
                va="center",
                ha="left" if v >= 0 else "right",
                fontsize=9,
                color=INK,
            )
        ax.set_title("Baseline gap, in minus out, % of in", loc="left", fontsize=10, color=INK)
        _style(ax)
        ax.grid(axis="x", color=GRID)
        lo, hi = min([*vals, 0]), max([*vals, 0])
        pad = 0.35 * (hi - lo or 1)
        ax.set_xlim(lo - pad, hi + pad)
        fig.tight_layout()
        f = out / "chart_volume_vs_mass.png"
        fig.savefig(f, dpi=130)
        plt.close(fig)
        charts.append(("Volume versus mass", f.name))
    return charts


def _t(s) -> str:
    """An ISO time as 2024-03-24 07:00."""
    return str(s)[:16].replace("T", " ") if s else "-"


def _d(s) -> str:
    """An ISO time as Mar 24, 2024."""
    t = pd.Timestamp(s)
    return f"{t:%b} {t.day}, {t.year}"


CHARTS = (
    ("chart_closure.png", "Each balance over time"),
    ("chart_detection.png", "Detection"),
    ("chart_volume_vs_mass.png", "Volume versus mass"),
)


def _md(s: dict, charts: dict) -> str:
    """The report, from a result in the results.toml format. `charts` maps file name to title."""
    from .result import SUPPORT

    L = []
    w = L.append
    q = s["data_quality"]
    w(f"# Mass balance: {s['plant']}")
    w("")
    w(
        f"Data from {_d(q['start'])} to {_d(q['end'])}. Normal operation (the baseline): {_d(s['baseline']['start'])} "
        f"to {_d(s['baseline']['end'])}."
    )
    w("")
    w("## Key takeaways")
    w("")
    for t in s["takeaways"]:
        w(f"- {t}")
    for n in s.get("engineer_notes", []):
        w(f"- **Engineer's note:** {n}")
    w("")
    w("## Actions")
    w("")
    for k, a in enumerate(s["actions"], 1):
        w(f"{k}. {a}")
    w("")
    w("These are statistical signatures in plant data. Confirm them in the field before acting.")
    w("")

    w("## Incidents")
    w("")
    if not s["incidents"]:
        w("No incidents: the balances stayed within their normal behaviour for the whole record.")
        w("")
    for inc in s["incidents"]:
        w(f"### {inc['verdict']}")
        w("")
        w(
            f"- **Finding:** `{inc['id']}`, {inc['category'].lower()}, severity {inc['severity'] or 'not rated'}."
        )
        w(
            f"- **When:** estimated onset {_t(inc['onset_estimate'])}; alarm {_t(inc['start'])} to {_t(inc['end'])}."
        )
        if inc["ongoing_at_end_of_data"]:
            w("- **Still present at the end of the data.** Confirm whether it has been corrected.")
        size = inc["magnitude_text"]
        if inc.get("size_pct") is not None:
            size += f", {inc['size_pct']:.1f} % of {'inflow' if inc['size_pct_of'] == 'inflow' else 'its reading'}"
        w(
            f"- **Size:** {size} ({inc['shape']}). This explanation accounts for "
            f"{(inc['explained_by_verdict'] or 0) * 100:.0f} % of the change in the balances."
        )
        for e in inc["evidence"]:
            w(f"- {e}")
        if inc.get("checks"):
            w("- **Field checks:** " + " ".join(inc["checks"]))
        w(
            "- **Other explanations, by likelihood ratio:** "
            + "; ".join(f"{r['hypothesis']} ({r['mean_glr']:.0f})" for r in inc["ranking"][:4])
        )
        w("")
    for f in ("chart_closure.png", "chart_detection.png"):
        if f in charts:
            w(f"![{charts[f]}]({f})")
            w("")
    if "chart_closure.png" in charts:
        w(
            "Top: each balance, day by day, as % of inflow. The grey band is what the meter accuracies allow; "
            "shaded periods are incidents. Bottom: all balances together against the alarm threshold."
        )
        w("")

    w("## How well the plant balances in normal operation")
    w("")
    w(
        "| Balance | Mean gap | Day-to-day spread | Expected from meter accuracy (1 sigma) | Gap, % of in | Within accuracy? |"
    )
    w("|---|---|---|---|---|---|")
    for c in s["baseline_closure"]:
        pct = (
            f"{c['baseline_closure_pct']:+.2f} %" if c["baseline_closure_pct"] is not None else "-"
        )
        ok = {True: "yes", False: "no", None: "-"}[c["within_stated_accuracy"]]
        unc = (
            "-"
            if c["stated_uncertainty_1sigma"] is None
            else f"{c['stated_uncertainty_1sigma']:,.1f}"
        )
        w(
            f"| {c['constraint']} | {c['baseline_mean']:+,.1f} {c['units']} | {c['baseline_sd']:,.1f} | "
            f"{unc} | {pct} | {ok} |"
        )
    w("")
    if s["volume_vs_mass"]:
        for v in s["volume_vs_mass"]:
            extra = (
                f" (metered streams only; {', '.join(v['left_out'])} left out)"
                if v.get("left_out")
                else ""
            )
            w(
                f"**Volume versus mass.** On envelope {v['envelope']}{extra}, the raw volumes miss by "
                f"{v['volume_gap_pct']:+.2f} % while the same streams on a mass basis miss by {v['mass_gap_pct']:+.2f} %. "
                "Volumes are not conserved when densities and temperatures differ between streams; only the mass "
                "basis is meaningful."
            )
            w("")
        if "chart_volume_vs_mass.png" in charts:
            w(f"![{charts['chart_volume_vs_mass.png']}](chart_volume_vs_mass.png)")
            w("")

    d = s["drift"]
    w("## Slow drift between calibrations")
    w("")
    if d["significant"]:
        w(
            f"Outside the incidents, the balances drift steadily over the record. The single explanation "
            f"that fits best: **{d['finding']}** (it accounts for {(d['explained_by_best'] or 0) * 100:.0f} % of the "
            f"drift). Next best: {d['runner_up']}. Slow drift like this is normal between calibrations; "
            "it is the instrument to check first at the next calibration round."
        )
    elif d["assessed"]:
        w(
            "No significant drift: the balances close as well at the end of the record as at the start."
        )
    else:
        w("Not enough normal operation outside incidents to judge drift.")
    w("")

    w("## Technical details")
    w("")
    w("### What was balanced")
    w("")
    for e in s["envelopes"]:
        w(
            f"- **{e['id']}**: {', '.join(e['equipment'])}. In: {', '.join(e.get('in', [])) or 'none'}. "
            f"Out: {', '.join(e.get('out', [])) or 'none'}. Inventories: {', '.join(e.get('inventories', [])) or 'none'}."
        )
    for n in s["notes"]:
        w(f"- Note: {n}")
    w(
        f"- Data: `{Path(q['source']).name}` ({q['shape']} format), {_t(q['start'])} to {_t(q['end'])}, "
        f"{q['tags_loaded']} tags used, resampled to {q['grid']}."
    )
    w("")
    w("### Reconciled values (baseline average)")
    w("")
    w("| Variable | Measured | Reconciled | Uncertainty (1 sigma) | Mean normalised adjustment |")
    w("|---|---|---|---|---|")
    for r in s["reconciliation_baseline"]:
        m = "unmeasured" if r["measured"] is None else f"{r['measured']:,.4g}"
        sg = "-" if r["sigma"] is None else f"{r['sigma']:,.3g}"
        na = (
            "-"
            if r["mean_normalised_adjustment"] is None
            else f"{r['mean_normalised_adjustment']:+.2f}"
        )
        rec = "-" if r["reconciled"] is None else f"{r['reconciled']:,.4g}"
        w(f"| {r['description']} | {m} | {rec} | {sg} | {na} |")
    w("")
    gt = s["baseline_global_test"]
    if gt["mean_statistic"] is not None:
        w(
            f"Global test in the baseline: mean statistic {gt['mean_statistic']:.1f} on {gt['dof']} degrees of "
            f"freedom; {(gt['share_of_windows_failing_at_5pct'] or 0) * 100:.0f} % of hourly windows fail at the 5 % "
            "level. A mean adjustment above about 2 in the table marks a meter that disagrees with the others even in "
            "normal operation: a standing bias worth a calibration check."
        )
        w("")
    w("### Data quality")
    w("")
    if q["bad_fraction"]:
        w(
            "Share of samples flagged bad: "
            + ", ".join(f"{k} {v * 100:.2f} %" for k, v in q["bad_fraction"].items())
            + "."
        )
    if q["frozen_stretches"]:
        w(
            "Readings that did not change for 6 h or more (possible frozen transmitter): "
            + ", ".join(
                f"{k} ({len(v)} stretch{'es' if len(v) > 1 else ''})"
                for k, v in q["frozen_stretches"].items()
            )
            + "."
        )
    if not q["bad_fraction"] and not q["frozen_stretches"]:
        w("No bad-quality samples and no frozen readings among the tags used.")
    w("")
    w("### Limits")
    w("")
    w(
        "- Findings are statistical signatures in plant data, not proven causes. Confirm in the field before acting."
    )
    w(
        "- Hypotheses with the same signature in the balances cannot be separated by the balances alone. "
        "The report says which evidence, if any, separated them."
    )
    w("- Results depend on the baseline being normal operation and on the stated meter accuracies.")
    w("")
    w("## Files")
    w("")
    w(
        f"This report is the only file you need. The numbers behind it are in the `{SUPPORT}` folder next to it, "
        "for Excel or other tools:"
    )
    w("")
    w("- `results.toml`: everything in this report, machine-readable.")
    w("- `results.xlsx`: the supporting CSV tables as one workbook.")
    w("- `stream_mass_flows_daily.csv`: each stream in kg/h, daily.")
    w(
        "- `measured_variables_hourly.csv` and `constraint_residuals_hourly.csv`: measured values and balance "
        "residuals, hourly."
    )
    w("- `detection.csv`: hourly detection statistics.")
    w("- The charts as PNG files, and this report as Markdown. `README.txt` lists every file.")
    return "\n".join(L)


def _html(md_text: str, out: Path, title: str) -> str:
    """A small self-contained HTML rendering of the Markdown report."""
    lines = md_text.split("\n")
    body = []
    in_table = False
    in_list = False
    in_ol = False
    in_box = False
    for ln in lines:
        if ln[:1].isdigit() and ". " in ln[:4]:
            if not in_ol:
                body.append("<ol>")
                in_ol = True
            body.append(f"<li>{_inline(ln.split('. ', 1)[1])}</li>")
            continue
        if in_ol:
            body.append("</ol>")
            in_ol = False
        if ln.startswith("|"):
            cells = [c.strip() for c in ln.strip("|").split("|")]
            if set("".join(cells)) <= set("-: "):
                continue
            if not in_table:
                body.append("<table>")
                in_table = True
                body.append("<tr>" + "".join(f"<th>{_inline(c)}</th>" for c in cells) + "</tr>")
            else:
                body.append("<tr>" + "".join(f"<td>{_inline(c)}</td>" for c in cells) + "</tr>")
            continue
        if in_table:
            body.append("</table>")
            in_table = False
        if ln.startswith("- "):
            if not in_list:
                body.append("<ul>")
                in_list = True
            body.append(f"<li>{_inline(ln[2:])}</li>")
            continue
        if in_list:
            body.append("</ul>")
            in_list = False
        if ln.startswith("!["):
            alt = ln[2 : ln.index("]")]
            src = ln[ln.index("(") + 1 : -1]
            data = base64.b64encode((out / src).read_bytes()).decode()
            body.append(
                f'<figure><img alt="{html.escape(alt)}" src="data:image/png;base64,{data}"></figure>'
            )
        elif ln.startswith("### "):
            body.append(f"<h3>{_inline(ln[4:])}</h3>")
        elif ln.startswith("## "):
            title = ln[3:]
            if title == "Key takeaways" and not in_box:
                body.append('<section class="summary">')
                in_box = True
            elif in_box and title not in ("Key takeaways", "Actions"):
                body.append("</section>")
                in_box = False
            body.append(f"<h2>{_inline(title)}</h2>")
        elif ln.startswith("# "):
            body.append(f"<h1>{_inline(ln[2:])}</h1>")
        elif ln.strip():
            body.append(f"<p>{_inline(ln)}</p>")
    if in_table:
        body.append("</table>")
    if in_list:
        body.append("</ul>")
    if in_ol:
        body.append("</ol>")
    if in_box:
        body.append("</section>")
    css = """
:root{--bg:#ffffff;--ink:#1f2933;--muted:#6b7785;--rule:#e4e7eb;--accent:#2f6db5}
@media (prefers-color-scheme: dark){:root{--bg:#14181d;--ink:#e6e9ec;--muted:#9aa5b1;--rule:#2b3138;--accent:#7fb0ea}}
body{background:var(--bg);color:var(--ink);font:15px/1.55 system-ui,-apple-system,Segoe UI,Roboto,sans-serif;
max-width:980px;margin:0 auto;padding:24px 16px}
h1{font-size:26px;margin:0 0 8px}h2{font-size:19px;margin-top:32px;border-bottom:1px solid var(--rule);padding-bottom:4px}
h3{font-size:16px;margin-top:22px;color:var(--accent)}
table{border-collapse:collapse;width:100%;font-size:13px;margin:8px 0;display:block;overflow-x:auto}
th,td{border-bottom:1px solid var(--rule);padding:5px 8px;text-align:left;vertical-align:top}
th{color:var(--muted);font-weight:600}code{font-size:13px}
figure{margin:12px 0}img{max-width:100%;background:#fff;border-radius:4px}
.summary{border:1px solid var(--rule);border-left:4px solid var(--accent);border-radius:6px;padding:4px 20px 12px;
margin:20px 0}.summary h2{border:none;margin-top:16px}li{margin:4px 0}
"""
    return (
        f"<!doctype html><html><head><meta charset='utf-8'><meta name='viewport' "
        f"content='width=device-width,initial-scale=1'><title>{html.escape(title)}</title>"
        f"<style>{css}</style></head><body>{''.join(body)}</body></html>"
    )


def _inline(s: str) -> str:
    import re

    s = html.escape(s)
    s = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", s)
    s = re.sub(r"(?<![*\w])\*(?!\s)(.+?)(?<!\s)\*(?![*\w])", r"<em>\1</em>", s)
    return re.sub(r"`(.+?)`", r"<code>\1</code>", s)


def write_workbook(out_dir) -> Path | None:
    """Write the derived supporting CSV tables as one XLSX workbook."""
    try:
        from openpyxl import Workbook
    except ImportError:
        return None
    out = Path(out_dir)
    sup = out / "supporting_files"
    wb = Workbook()
    wb.remove(wb.active)
    for csv_path in sorted(sup.glob("*.csv")):
        ws = wb.create_sheet(csv_path.stem[:31])
        with csv_path.open(encoding="utf-8", newline="") as handle:
            for row in csv.reader(handle):
                ws.append(row)
    path = sup / "results.xlsx"
    wb.save(path)
    return path


def render(out_dir) -> tuple[Path, Path]:
    """Write the Markdown and HTML report from results.toml and the charts already drawn."""
    from .result import REPORT, SUPPORT, read

    out = Path(out_dir)
    sup = out / SUPPORT
    s = read(out)
    charts = {f: t for f, t in CHARTS if (sup / f).is_file()}
    md = _md(s, charts)
    p_md = sup / "mass_balance_report.md"
    p_md.write_text(md, encoding="utf-8")
    p_html = out / REPORT
    p_html.write_text(_html(md, sup, f"Mass balance: {s['plant']}"), encoding="utf-8")
    return p_md, p_html


def write_report(run, out_dir) -> tuple[Path, Path]:
    """Draw the charts, then write the report. results.toml must already be written."""
    from .result import SUPPORT, write

    out = Path(out_dir)
    sup = out / SUPPORT
    sup.mkdir(parents=True, exist_ok=True)
    notes = run["summary"].setdefault("notes", [])
    charts = _charts(run, sup)
    if not charts and not any("Charts not rendered" in n for n in notes):
        try:
            import matplotlib  # noqa: F401
        except ImportError:
            notes.append("Charts not rendered: matplotlib is not installed.")
    if write_workbook(out) is None and not any("Workbook not written" in n for n in notes):
        notes.append("Workbook not written: openpyxl is not installed.")
    write(run["summary"], out)  # lists the charts among the files
    p_md, p_html = render(out)
    write(run["summary"], out)  # and now the report too
    return p_md, p_html
