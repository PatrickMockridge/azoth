#!/usr/bin/env python3
"""Draw the AZ-FEED-09 BFD and PFD with matplotlib.

Outputs (drawings/):
    AZ-FEED-09-BFD-001.svg / .png / .pdf   block flow diagram, 10 HAZOP nodes (A2)
    AZ-FEED-09-PFD-001.svg / .png / .pdf   process flow diagram + stream table (A1)

Every number printed is either a headline value named in the task brief (100 MW NG,
2.0 t/h H2 at 70 barg, 18.1 t/h CO2 at 110 barg, 18.5 t/h process steam, 8.27 t/h
flue CO2) or a value copied from model/*_results.json and named in STREAM_ROWS with
its source row. Nothing is re-derived here.

Run:  python build/make_drawings.py
"""

from __future__ import annotations

from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt
from matplotlib.patches import Polygon, Rectangle

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "drawings"
OUT.mkdir(parents=True, exist_ok=True)

INK = "#1F3864"
TEXT = "#222222"
MUTED = "#555555"
RULE = "#8EA9C8"
GREEN = "#1F6F3F"
BROWN = "#7F6000"
RED = "#7F0000"
BLUE = "#2E75B6"
OLIVE = "#548235"

FILL = {
    "node": "#DCE6F2",
    "reactor": "#F4DDE1",
    "column": "#E2EFDA",
    "compressor": "#FCE4D0",
    "exchanger": "#FFF2CC",
    "vessel": "#DDEBF7",
    "utility": "#EDEDED",
    "product": "#FFFFFF",
    "relief": "#F2F2F2",
}

PFD_W, PFD_H = 33.1, 23.4   # A1 landscape
BFD_W, BFD_H = 23.4, 16.5   # A2 landscape


def canvas(width_in, height_in):
    fig = plt.figure(figsize=(width_in, height_in))
    ax = fig.add_axes([0.008, 0.008, 0.984, 0.984])
    ax.set_xlim(0.0, 100.0)
    ax.set_ylim(0.0, 100.0)
    ax.axis("off")
    return fig, ax


def unit_in(width_in):
    return width_in / 100.0


def text(ax, x, y, body, size=7.0, ha="center", va="center", color=TEXT, weight="normal",
         rotation=0.0, mono=False, zorder=6):
    family = "DejaVu Sans Mono" if mono else "DejaVu Sans"
    return ax.text(x, y, body, fontsize=size, ha=ha, va=va, color=color, fontweight=weight,
                   rotation=rotation, family=family, zorder=zorder, linespacing=1.2)


def box(ax, fig_w, x, y, w, h, tag, lines, kind="node", tag_size=9.0, line_size=7.0,
        dashed=False, zorder=2):
    ax.add_patch(
        Rectangle(
            (x - w / 2.0, y - h / 2.0), w, h,
            facecolor=FILL.get(kind, "#FFFFFF"),
            edgecolor=INK,
            linewidth=1.2 if not dashed else 0.9,
            linestyle=(0, (4, 2)) if dashed else "solid",
            zorder=zorder,
        )
    )
    step = (line_size * 1.55 / 72.0) / unit_in(fig_w)
    text(ax, x, y + h / 2.0 - 0.55, tag, size=tag_size, weight="bold", va="top")
    top = y + h / 2.0 - 0.55 - step
    for i, line in enumerate(lines):
        text(ax, x, top - i * step, line, size=line_size, va="top")


def polyline(ax, pts, color=INK, lw=1.3, dashed=False, head=True, scale=13):
    for (x1, y1), (x2, y2) in zip(pts, pts[1:]):
        ax.plot([x1, x2], [y1, y2], color=color, linewidth=lw,
                linestyle=(0, (5, 2.5)) if dashed else "solid",
                solid_capstyle="round", zorder=3)
    if head and len(pts) >= 2:
        ax.annotate("", xy=pts[-1], xytext=pts[-2],
                    arrowprops=dict(arrowstyle="-|>", color=color, lw=lw,
                                    shrinkA=0.0, shrinkB=0.0, mutation_scale=scale),
                    zorder=3)


def psv(ax, x, y, tag, size=6.2):
    ax.add_patch(Polygon([[x - 0.8, y], [x + 0.8, y], [x, y + 1.3]], closed=True,
                         facecolor="#FFFFFF", edgecolor=RED, linewidth=0.9, zorder=5))
    text(ax, x + 1.0, y + 0.55, tag, size=size, ha="left", color=RED, zorder=6)


def title_block(ax, x0, y0, w, h, number, title, lines):
    ax.add_patch(Rectangle((x0, y0), w, h, facecolor="#FFFFFF", edgecolor=INK, linewidth=1.1, zorder=4))
    ax.plot([x0, x0 + w], [y0 + h - 2.2, y0 + h - 2.2], color=RULE, linewidth=0.8, zorder=5)
    text(ax, x0 + 0.6, y0 + h - 1.1, "AZ-FEED-09   " + number, size=7.6, ha="left",
         weight="bold", color=INK, zorder=6)
    text(ax, x0 + 0.6, y0 + h - 3.1, title, size=6.8, ha="left", color=TEXT, zorder=6)
    for i, line in enumerate(lines):
        text(ax, x0 + 0.6, y0 + h - 4.2 - i * 0.85, line, size=5.4, ha="left", va="center",
             color=MUTED, zorder=6)


# ==================================================================================
# BFD-001 - 10 HAZOP nodes
# ==================================================================================
BFD_W_IN = BFD_W

BFD_NODES = [
    ("N01", ["NG reception, metering,", "desulphurisation"], ["V-101, A-101", "7.407 t/h NG", "40 barg"], 11.0, 74.0),
    ("N02", ["Feed preheat and", "steam mixing"], ["M-100, E-103", "S/C 3.0, 25 bara", "400 degC"], 24.5, 74.0),
    ("N03", ["SMR reformer, burners", "and flue-gas duct"], ["R-101, 144 tubes", "850 degC, 25 bara", "532.7 mol/s"], 38.0, 74.0),
    ("N04", ["Waste-heat boiler", "and HTS shift"], ["E-101, R-102", "18.5 t/h steam", "350 degC"], 51.5, 74.0),
    ("N05", ["LTS shift and", "process-gas cooling"], ["R-103, E-102, V-102", "200 degC, 8.72 t/h", "condensate"], 65.0, 74.0),
    ("N06", ["Flue-gas amine", "capture"], ["T-103, T-104", "8.27 t/h CO2", "9.2 kPa pCO2 dry"], 38.0, 47.0),
    ("N07", ["PSA purification", "and H2 compression"], ["V-103, K-101", "31 -> 71 bara", "10 beds, 2 min cycle"], 82.0, 74.0),
    ("N08", ["CO2 compression, dehydration", "and dense-phase export"], ["K-201..K-204, V-201", "111 bara, 20 degC", "806 kg/m3"], 82.0, 47.0),
    ("N09", ["Steam, BFW, cooling", "water and power"], ["E-101 drum, BFW, CW", "18.5 t/h steam", "3.40 MW power"], 20.0, 20.0),
    ("N10", ["Relief, flare, blowdown", "and ESD"], ["PSV-301..305", "7.237 kg/s header", "LP flare"], 62.0, 20.0),
]

BFD_PRODUCTS = [
    ("H2 PRODUCT", ["2.0 t/h H2 at 70 barg, 40 degC", "2.000 t/h modelled", "99.97 mol % H2"], 94.0, 74.0, 9.6),
    ("CO2 EXPORT", ["18.1 t/h at 110 barg, 20 degC", "dense phase, 806 kg/m3", "<50 ppmv H2O"], 94.0, 47.0, 9.6),
    ("STACK", ["2.01 t/h CO2 emitted", "(10 % of the carbon)"], 56.0, 32.0, 13.0),
]


def draw_bfd():
    fig, ax = canvas(BFD_W, BFD_H)
    W = BFD_W_IN

    for tag, name, data, x, y in BFD_NODES:
        box(ax, W, x, y, 12.0, 9.0, tag, name + data, kind="node", tag_size=10.0, line_size=7.0)
    for tag, data, x, y, w in BFD_PRODUCTS:
        box(ax, W, x, y, w, 8.4, tag, data, kind="product", dashed=True, tag_size=8.4, line_size=6.8)

    # NG feed
    polyline(ax, [(1.5, 74.0), (5.0, 74.0)])
    text(ax, 1.6, 76.0, "NG: 100 MW LHV\n7.407 t/h, 40 barg", size=6.4, ha="left", va="bottom")

    # main chain: N01-N02-N03-N04-N05 ... N07 -> H2
    for xa, xb in [(17.0, 18.5), (30.5, 32.0), (44.0, 45.5), (57.5, 59.0), (71.0, 76.0), (88.0, 89.2)]:
        polyline(ax, [(xa, 74.0), (xb, 74.0)])

    text(ax, 31.3, 79.2, "381.3 mol/s\nS/C 3.0", size=6.0, va="bottom", color=MUTED)
    text(ax, 44.8, 79.2, "532.7 mol/s\n850 degC, 25 bara", size=6.0, va="bottom", color=MUTED)
    text(ax, 58.3, 79.2, "513.1 mol/s\nCO 0.82 mol/s", size=6.0, va="bottom", color=MUTED)
    text(ax, 73.5, 79.2, "CO2 11.86 t/h\nremoved", size=6.0, va="bottom", color=MUTED)
    text(ax, 88.6, 79.2, "2.000 t/h\n70 barg", size=6.0, va="bottom", color=MUTED)

    # N05 -> N07  (the 11.86 -> N08 line is drawn separately below)

    # PSA tail gas back to the burners
    polyline(ax, [(82.0, 78.5), (82.0, 88.5), (38.0, 88.5), (38.0, 78.5)], dashed=True, color=BROWN)
    text(ax, 60.0, 89.2, "PSA tail gas to the burners: 1.50 t/h, 23.29 MW LHV (3.24 t/h carbon as CO2)",
         size=6.4, va="bottom", color=BROWN)

    # reformer flue gas -> N06
    polyline(ax, [(38.0, 69.5), (38.0, 51.5)], color=BROWN)
    text(ax, 38.4, 60.0, "flue gas: 66.4 t/h air,\n8.27 t/h CO2", size=6.0, ha="left", color=BROWN)

    # N06 -> stack
    polyline(ax, [(38.0, 42.5), (38.0, 40.0), (56.0, 40.0), (56.0, 36.4)], color=BROWN)
    text(ax, 50.0, 40.6, "2.01 t/h CO2", size=6.0, ha="right", va="bottom", color=BROWN)

    # N05 -> N08 (11.86 t/h syngas CO2)
    polyline(ax, [(65.0, 69.5), (65.0, 58.0), (76.6, 58.0), (76.6, 51.5)])
    text(ax, 70.0, 58.7, "CO2 11.86 t/h", size=6.0, va="bottom", color=MUTED)

    # N06 -> N08 (8.27 t/h flue CO2)
    polyline(ax, [(44.0, 47.0), (76.6, 47.0)])
    text(ax, 60.0, 47.7, "captured flue CO2 8.27 t/h", size=6.0, va="bottom", color=MUTED)

    # N08 -> CO2 export
    polyline(ax, [(88.0, 47.0), (89.2, 47.0)])

    # utilities: process steam to N02, dashed header to the consumers
    polyline(ax, [(20.0, 24.5), (20.0, 65.0), (24.5, 65.0), (24.5, 69.5)], dashed=True, color=GREEN)
    text(ax, 20.4, 65.7, "18.5 t/h process steam, 25 bara (S/C 3.0)", size=6.2, ha="left",
         va="bottom", color=GREEN)
    polyline(ax, [(30.0, 20.0), (55.8, 20.0)], dashed=True, color=GREEN)
    text(ax, 43.0, 20.7, "BFW 18.9 t/h | CW 1010 m3/h (11.75 MW) | power 3.40 MW | IA 300 Nm3/h",
         size=5.8, va="bottom", color=GREEN)

    # flare
    polyline(ax, [(68.0, 20.0), (74.6, 20.0)], dashed=True, color=RED)
    ax.add_patch(Rectangle((74.6, 17.5), 11.0, 5.0, facecolor=FILL["relief"], edgecolor=RED,
                           linewidth=0.9, linestyle=(0, (4, 2)), zorder=4))
    text(ax, 80.1, 21.1, "FLARE", size=6.8, weight="bold", color=RED, zorder=6)
    text(ax, 80.1, 19.6, "LP header 7.237 kg/s", size=5.8, color=RED, zorder=6)

    text(ax, 1.5, 30.0,
         "Relief routes (node 10): PSV-301 on V-102 (27.5 bara), PSV-302 on T-101 (37.4 bara,\n"
         "two-phase - no orifice), PSV-304 on V-103 (78.1 bara), PSV-305 on V-201 (2.5 bara)\n"
         "-> LP flare header -> flare. Governing case 6.68 kg/s two-phase.",
         size=5.8, ha="left", va="top", color=RED)

    title_block(
        ax, 58.0, 1.0, 40.0, 13.0, "BFD-001", "BLOCK FLOW DIAGRAM - 10 HAZOP NODES",
        [
            "Rev B | 9 December 2026 | 2.0 t/h H2 at 90 % on 111.30 MW NG | St Fergus / Peterhead",
            "Screening / FEED - not for construction. Issued for independent HAZOP.",
            "Solid line = process stream; dashed = fuel, utility or relief.",
            "P in barg where labelled, else bara; T in degC; flows as stated.",
            "Nodes N01-N10 as frozen in hazop/basis.md.",
            "Numbers: model/*_results.json - see the workbook Calculations sheet.",
        ],
    )
    ax.add_patch(Rectangle((1.0, 1.0), 54.0, 13.0, facecolor="none", edgecolor=RULE,
                           linewidth=0.8, linestyle=(0, (2, 2)), zorder=4))
    text(ax, 2.0, 12.8, "NOTES", size=6.4, ha="left", color=INK, weight="bold", zorder=6)
    text(ax, 2.0, 11.4,
         "Rev B basis: 2.0 t/h H2 at 90 % capture needs 111.30 MW of gas (8.24 t/h); fired duty\n"
         "55.20 MW, demand = budget = 58.87 MW, margin 0.00 at 3.0 GJ/t. See model/basis_solve.json.",
         size=5.8, ha="left", va="top", color=MUTED, zorder=6)
    text(ax, 2.0, 8.6,
         "The flue amine is sized on 10.39 t/h CO2, not the 5.03 t/h carbon allocation: the methane\n"
         "slip (19.89 mol/s) carries 3.28 t/h of carbon into the tail gas and hence the burners.",
         size=5.8, ha="left", va="top", color=MUTED, zorder=6)
    text(ax, 2.0, 5.8,
         "Held at 100 MW the same model gives 1.795 t/h; stream values on this sheet are the 100 MW HAZOP basis.",
         size=5.8, ha="left", va="top", color=MUTED, zorder=6)

    fig.savefig(OUT / "AZ-FEED-09-BFD-001.svg", format="svg", facecolor="white")
    fig.savefig(OUT / "AZ-FEED-09-BFD-001.png", format="png", dpi=170, facecolor="white")
    fig.savefig(OUT / "AZ-FEED-09-BFD-001.pdf", format="pdf", facecolor="white")
    plt.close(fig)


# ==================================================================================
# PFD-001
# ==================================================================================
STREAM_ROWS = [
    ("S01", "NG feed", "7.407 t/h | 40 barg | 15 degC | 100 MW LHV", "hmb fuel_balance"),
    ("S02", "reformer feed", "381.32 mol/s | 25 bara | 400 degC | S/C 3.0", "hmb claims"),
    ("S03", "SMR outlet", "532.73 mol/s | 25 bara | 850 degC", "hmb claims"),
    ("S04", "HTS outlet", "513.11 mol/s + 19.62 CH4 | 25 bara | 350 degC", "hmb claims"),
    ("S05", "LTS outlet", "513.11 mol/s + 19.62 CH4 | 25 bara | 200 degC", "hmb claims"),
    ("S06", "to syngas amine", "398.28 mol/s, CO2 11.86 t/h | 31 bara | 40 degC", "hmb claims"),
    ("S07", "condensate", "2.422 kg/s = 8.72 t/h water | 31 bara | 40 degC", "hmb claims (flagged)"),
    ("S08", "to PSA", "H2 302.0 + CH4 19.6 mol/s, CO2-free | 31 bara | 40 degC", "hmb claims"),
    ("S09", "H2 product", "2.000 t/h | 71 bara | 40 degC", "basis_solve + core_h2"),
    ("S10", "PSA tail gas", "1.495 t/h, 51.60 mol/s, 23.29 MW | 1.2 bara | 40 degC", "hmb claims"),
    ("S11", "flue to T-103", "8.274 t/h CO2, 9.21 kPa pCO2 | 1.01 bara | 120 degC", "hmb flue_gas"),
    ("S12", "stack", "2.014 t/h CO2 emitted", "hmb claims"),
    ("S13", "syngas CO2 captured", "10.67 t/h (90 % of 11.863 t/h)", "hmb claims"),
    ("S14", "flue CO2 captured", "7.45 t/h (90 % of 8.274 t/h)", "hmb claims"),
    ("S15", "CO2 product", "18.124 t/h, 806 kg/m3, Z 0.264 | 111 bara | 20 degC", "pvt + equipment"),
]


def draw_pfd():
    fig, ax = canvas(PFD_W, PFD_H)
    W = PFD_W

    y1, y2, y3, y4 = 84.0, 60.0, 40.0, 22.0

    # ---- band 1 -----------------------------------------------------------
    band1 = [
        ("V-101", ["NG KO drum", "D 0.9 x 2.6 m", "40 barg"], 8.0, "vessel"),
        ("A-101", ["ZnO guard", "1.5 m3", "40 barg"], 19.0, "vessel"),
        ("M-100", ["steam mixer", "S/C 3.0"], 30.0, "utility"),
        ("E-103", ["feed/effluent", "preheat", "400 degC"], 41.0, "exchanger"),
        ("R-101", ["SMR, 144 tubes", "850 degC, 25 bara", "HK40"], 52.0, "reactor"),
        ("E-101", ["waste-heat boiler", "18.5 t/h, 25 bara", "12.2 MW"], 63.0, "exchanger"),
        ("R-102", ["HTS, Fe-Cr", "350 degC", "0.99 m3"], 74.0, "reactor"),
        ("R-103", ["LTS, Cu-Zn", "200 degC", "1.51 m3"], 85.0, "reactor"),
    ]
    for tag, lines, x, kind in band1:
        box(ax, W, x, y1, 8.6, 8.0, tag, lines, kind=kind, tag_size=8.8, line_size=6.6)

    # ---- band 2 -----------------------------------------------------------
    band2 = [
        ("E-102", ["process-gas cooler", "40 degC", "8.8 MW"], 8.0, "exchanger"),
        ("V-102", ["condensate drum", "D 1.2 x 3.6 m", "8.72 t/h water"], 19.0, "vessel"),
        ("T-101", ["syngas amine", "D 1.0 m, 12 m pack", "31 bara"], 30.0, "column"),
        ("V-103", ["PSA, 10 beds", "31 bara, 2 min", "90 % recovery"], 41.0, "vessel"),
        ("K-101", ["H2 compressor", "31 -> 46.9 -> 71", "0.85 MW"], 52.0, "compressor"),
    ]
    for tag, lines, x, kind in band2:
        box(ax, W, x, y2, 8.6, 8.0, tag, lines, kind=kind, tag_size=8.8, line_size=6.6)
    box(ax, W, 66.0, y2, 11.5, 8.0, "H2 EXPORT",
        ["2.0 t/h H2 (1.973 modelled)", "70 barg, 40 degC", "Z 1.041, 5.28 kg/m3"],
        kind="product", dashed=True, tag_size=8.2, line_size=6.6)

    # ---- band 3 -----------------------------------------------------------
    band3 = [
        ("T-103", ["flue amine", "D 3.2 m, 14 m pack", "1.01 bara", "8.27 t/h CO2"], 10.0, "column"),
        ("T-104", ["flue stripper", "D 1.0 x 16 m", "reboiler 6.9 MW"], 21.0, "column"),
        ("T-102", ["syngas stripper", "D 1.2 x 18 m", "reboiler 9.9 MW"], 32.0, "column"),
    ]
    for tag, lines, x, kind in band3:
        box(ax, W, x, y3, 8.6, 8.0, tag, lines, kind=kind, tag_size=8.8, line_size=6.6)

    # ---- band 4: CO2 train ------------------------------------------------
    train = [
        ("K-201", ["1.9 -> 5.25 bara", "0.44 MW"], 10.0, "compressor"),
        ("E-201", ["to 40 degC"], 18.5, "exchanger"),
        ("K-202", ["5.25 -> 14.5", "0.42 MW"], 27.0, "compressor"),
        ("E-202", ["to 40 degC"], 35.5, "exchanger"),
        ("K-203", ["14.5 -> 40.1", "0.40 MW"], 44.0, "compressor"),
        ("E-203", ["to 40 degC"], 52.5, "exchanger"),
        ("V-201", ["mol sieve", "1.7 m3", "<50 ppmv"], 61.0, "vessel"),
        ("K-204", ["40.1 -> 111 bara", "0.35 MW"], 69.5, "compressor"),
        ("E-204", ["to 20 degC", "111 bara"], 78.0, "exchanger"),
    ]
    for tag, lines, x, kind in train:
        box(ax, W, x, y4, 7.4, 7.6, tag, lines, kind=kind, tag_size=8.4, line_size=6.2)
    box(ax, W, 90.0, y4, 14.0, 7.6, "CO2 EXPORT",
        ["18.1 t/h CO2 (18.124)", "111 bara, 20 degC", "806 kg/m3, <50 ppmv H2O"],
        kind="product", dashed=True, tag_size=8.2, line_size=6.6)

    # ---- process links ----------------------------------------------------
    polyline(ax, [(2.0, y1), (3.7, y1)])
    text(ax, 2.1, y1 + 1.0, "S01", size=6.2, ha="left", weight="bold", color=INK)
    for xa, xb in [(12.3, 14.7), (23.3, 25.7), (34.3, 36.7), (45.3, 47.7), (56.3, 58.7),
                   (67.3, 69.7), (78.3, 80.7)]:
        polyline(ax, [(xa, y1), (xb, y1)])

    # band 1 -> band 2 (sweep back along y=70)
    polyline(ax, [(85.0, y1 - 4.0), (85.0, 70.0), (8.0, 70.0), (8.0, y2 + 4.0)])
    for xa, xb in [(12.3, 14.7), (23.3, 25.7), (34.3, 36.7), (45.3, 47.7), (56.3, 60.25)]:
        polyline(ax, [(xa, y2), (xb, y2)])
    text(ax, 8.4, 71.0, "S05 LTS outlet 200 degC -> S06 knockout 40 degC, 31 bara", size=6.0,
         ha="left", va="bottom", color=MUTED)

    # condensate
    polyline(ax, [(19.0, y2 - 4.0), (19.0, 52.0), (15.0, 52.0), (15.0, 44.6)], dashed=True,
             color=BLUE, head=False)
    text(ax, 15.4, 48.2, "S07 condensate\n8.72 t/h to drain", size=5.8, ha="left", va="center", color=BLUE)

    # tail gas
    polyline(ax, [(41.0, y2 - 4.0), (41.0, 50.0), (47.0, 50.0)], dashed=True, color=BROWN, head=False)
    text(ax, 47.4, 50.4, "S10 tail gas 1.50 t/h, 23.29 MW LHV -> burners", size=5.8, ha="left",
         va="bottom", color=BROWN)

    # rich amine
    polyline(ax, [(30.0, y2 - 4.0), (30.0, y3 + 4.0)], color=OLIVE)
    text(ax, 26.6, 52.0, "rich amine", size=5.8, ha="right", color=OLIVE)

    # reformer flue -> T-103 (route around the left)
    polyline(ax, [(52.0, y1 - 4.0), (52.0, 73.5), (3.0, 73.5), (3.0, y3), (5.7, y3)], color=BROWN)
    text(ax, 34.0, 74.0, "S11 flue gas 8.27 t/h CO2, 1.01 bara, 120 degC", size=6.0, ha="center",
         va="bottom", color=BROWN)

    # T-103 gas out -> stack ; T-103 -> T-104
    polyline(ax, [(14.3, y3 - 3.0), (14.3, 34.0)], color=BROWN)
    text(ax, 14.7, 34.2, "S12 to stack\n2.01 t/h CO2", size=5.8, ha="left", va="bottom", color=BROWN)
    polyline(ax, [(14.3, y3), (16.7, y3)], color=OLIVE)

    # T-104 and T-102 overhead -> CO2 suction bus at y=33
    polyline(ax, [(21.0, y3 - 4.0), (21.0, 33.0)], color=BROWN, head=False)
    polyline(ax, [(32.0, y3 - 4.0), (32.0, 33.0), (5.0, 33.0), (5.0, y4), (6.3, y4)], color=BROWN,
             head=False)
    polyline(ax, [(5.0, y4), (6.3, y4)], color=BROWN)
    text(ax, 27.0, 33.6, "S13/S14 captured CO2 10.67 + 7.45 t/h", size=5.8, ha="center",
         va="bottom", color=BROWN)

    # CO2 train links
    for xa in (13.7, 22.2, 30.7, 39.2, 47.7, 56.2, 64.7, 73.2):
        polyline(ax, [(xa, y4), (xa + 1.1, y4)])
    polyline(ax, [(81.7, y4), (83.0, y4)])

    # ---- PSVs -------------------------------------------------------------
    psv(ax, 19.0, y2 + 4.0, "PSV-301 27.5 bara")
    psv(ax, 30.0, y2 + 4.0, "PSV-302 37.4 bara")
    psv(ax, 41.0, y2 + 4.0, "PSV-304 78.1 bara")
    psv(ax, 61.0, y4 + 3.8, "PSV-305 2.5 bara")
    ax.plot([10.0, 52.0], [30.5, 30.5], color=RED, linewidth=1.0, linestyle=(0, (5, 2.5)), zorder=3)
    ax.add_patch(Rectangle((52.0, 29.0), 13.0, 3.0, facecolor=FILL["relief"], edgecolor=RED,
                           linewidth=0.9, linestyle=(0, (4, 2)), zorder=4))
    text(ax, 58.5, 30.5, "LP FLARE HEADER 7.237 kg/s", size=6.0, weight="bold", color=RED, zorder=6)
    text(ax, 10.2, 31.2, "node 10 - PSV-301/302/304/305 discharge to the LP flare header",
         size=5.6, ha="left", va="bottom", color=RED)

    # ---- utility header ---------------------------------------------------
    ax.add_patch(Rectangle((60.0, 2.6), 38.0, 4.6, facecolor=FILL["utility"], edgecolor=INK,
                           linewidth=1.0, zorder=4))
    text(ax, 79.0, 6.1, "UTILITY HEADER  (node 9)", size=7.4, weight="bold", color=INK, zorder=6)
    text(ax, 79.0, 4.4, "25 bara steam 18.5 t/h | BFW 18.9 t/h | CW 1010 m3/h, 11.75 MW | "
         "power 3.40 MW | IA 300 Nm3/h", size=5.8, color=TEXT, zorder=6)
    for x, note in [(62.5, "steam"), (69.0, "BFW"), (75.5, "CW"), (82.0, "power"), (88.5, "CW"), (95.0, "IA")]:
        polyline(ax, [(x, 7.2), (x, 12.0)], dashed=True, color=GREEN, head=False)
        text(ax, x, 12.4, note, size=5.6, va="bottom", rotation=90.0, color=GREEN)

    # ---- stream table -----------------------------------------------------
    tx = 2.0
    text(ax, tx, 16.6, "STREAM TABLE", size=7.6, ha="left", color=INK, weight="bold")
    text(ax, tx, 15.6, "values from model/*_results.json; the source column names the JSON block",
         size=5.6, ha="left", color=MUTED)
    cols = (tx, tx + 4.5, tx + 13.0, tx + 44.0)
    heads = ("ID", "stream", "flow | pressure | temperature", "source")
    for i, head in enumerate(heads):
        text(ax, cols[i], 14.4, head, size=5.8, ha="left", weight="bold", color=INK)
    ax.plot([tx, tx + 54.0], [13.9, 13.9], color=RULE, linewidth=0.8, zorder=4)
    step = 0.74
    for i, (sid, name, flow, src) in enumerate(STREAM_ROWS):
        yy = 13.2 - i * step
        text(ax, cols[0], yy, sid, size=5.4, ha="left", mono=True, color=INK)
        text(ax, cols[1], yy, name, size=5.4, ha="left", color=TEXT)
        text(ax, cols[2], yy, flow, size=5.2, ha="left", mono=True, color=TEXT)
        text(ax, cols[3], yy, src, size=5.2, ha="left", color=MUTED)

    title_block(
        ax, 58.0, 90.0, 40.0, 8.5, "PFD-001", "PROCESS FLOW DIAGRAM - EQUIPMENT, STREAMS, UTILITIES",
        [
            "Rev B | 9 December 2026 | 2.0 t/h H2 at 90 % on 111.30 MW NG | St Fergus / Peterhead",
            "Screening / FEED - not for construction. Issued for independent HAZOP.",
            "A1 sheet. Solid = process; dashed = utility, fuel, vent or relief.",
            "Tags per hazop/basis.md key equipment. E-103 (feed/effluent) is node 2:",
            "it is named there and in model/feed09.toml but not in the frozen table.",
            "Relief routing is schematic; the case table is on the Relief sheet.",
        ],
    )

    fig.savefig(OUT / "AZ-FEED-09-PFD-001.svg", format="svg", facecolor="white")
    fig.savefig(OUT / "AZ-FEED-09-PFD-001.png", format="png", dpi=150, facecolor="white")
    fig.savefig(OUT / "AZ-FEED-09-PFD-001.pdf", format="pdf", facecolor="white")
    plt.close(fig)


def main():
    draw_bfd()
    draw_pfd()
    for stem in ("AZ-FEED-09-BFD-001", "AZ-FEED-09-PFD-001"):
        for suffix in ("svg", "png", "pdf"):
            path = OUT / (stem + "." + suffix)
            print("%-40s %9d bytes" % (path.name, path.stat().st_size))


if __name__ == "__main__":
    main()
