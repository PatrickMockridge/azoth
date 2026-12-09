#!/usr/bin/env python3
"""Build data/AZ-FEED-09-Workbook.xlsx from the model/*.json evidence files.

Rules this script keeps:
  * it reads the JSON and copies values; it never re-derives and never re-runs azoth;
  * every row carries the file and JSON path it came from, plus its calc_id,
    verification, skipped_checks and warnings;
  * where a JSON row is internally inconsistent with the report, the value is copied
    as found and the discrepancy is written into the row's Note column (see FLAGS).

Run from case-studies/azoth-feed-09 with the repo venv:

    python build/make_workbook.py

Output: data/AZ-FEED-09-Workbook.xlsx
"""

from __future__ import annotations

import json
import re
from pathlib import Path

from openpyxl import Workbook
from openpyxl.styles import Alignment, Border, Font, PatternFill, Side
from openpyxl.utils import get_column_letter
from openpyxl.worksheet.properties import PageSetupProperties

ROOT = Path(__file__).resolve().parents[1]
MODEL = ROOT / "model"
OUT = ROOT / "data"
OUT.mkdir(parents=True, exist_ok=True)

WB_PATH = OUT / "AZ-FEED-09-Workbook.xlsx"

# ----------------------------------------------------------------------------------
# evidence files. The seven result files are the deliverable set; the frozen basis
# file is included only for the Basis sheet and is labelled as a basis, not a calc.
# ----------------------------------------------------------------------------------
RESULTS = [
    ("HMB", "hmb_results.json"),
    ("EQUIP", "equipment_results.json"),
    ("H2", "core_h2_results.json"),
    ("RELIEF", "relief_results.json"),
    ("CONSEQ", "consequence_results.json"),
    ("PVT", "pvt_results.json"),
    ("FIELD", "field_results.json"),
]
BASIS_FILE = "feed09_basis.json"

# shared column layout for the eight-column claim tables (#, item, value, unit, calc_id, ...)
W_CLAIM = [5, 44, 26, 16, 28, 18, 26, 22, 50]

# Discrepancies found while assembling the workbook. Each entry is
# (file, label substring, note). The value itself is left exactly as the JSON has it.
FLAGS = [
    (
        "hmb_results.json",
        "Condensate flow",
        "UNIT FLAG: 134.46 mol/s x 18.015 g/mol = 2.4222 kg/s, i.e. 8.72 t/h. The row "
        "labels 2.4222 as 't/h'; that is a kg/s value with the wrong label. Report s3 and "
        "hazop/basis.md both quote 8.72 t/h, which is the correct figure.",
    ),
    (
        "equipment_results.json",
        "H2 product compressor",
        "CROSS-FILE FLAG: this row says 31 -> 45.8 -> 71 bara (the notebook value). "
        "core_h2_results.json finds the least-power interstage at 46.915 bara and "
        "basis.md/report quote 46.9. The duty is unaffected (0.852 vs 0.852 MW).",
    ),
    (
        "equipment_results.json",
        "All consumers",
        "ACCOUNTING FLAG: -8.943 MW here excludes CO2 compression at the hmb "
        "energy_closure value (4.37 MW) and uses the azoth 1.611 MW; the hmb route gives "
        "a 9.84 MW shortfall. Both are shown in the HMB sheet.",
    ),
]
FLAG_INDEX = {}
for _f, _lbl, _note in FLAGS:
    FLAG_INDEX.setdefault(_f, []).append((_lbl, _note))

# ----------------------------------------------------------------------------------
# style
# ----------------------------------------------------------------------------------
TITLE_FONT = Font(bold=True, size=14, color="1F3864")
SUB_FONT = Font(bold=True, size=10, color="1F3864")
HDR_FONT = Font(bold=True, size=9, color="FFFFFF")
HDR_FILL = PatternFill("solid", fgColor="1F3864")
BODY = Font(size=9)
MONO = Font(size=8, name="Consolas")
THIN = Side(style="thin", color="BFBFBF")
BORDER = Border(left=THIN, right=THIN, top=THIN, bottom=THIN)
WRAP = Alignment(wrap_text=True, vertical="top")
TOPLEFT = Alignment(wrap_text=True, vertical="top", horizontal="left")

_ILLEGAL = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f]")


def clean(value):
    if isinstance(value, str):
        return _ILLEGAL.sub(" ", value)
    return value


def fmt(value):
    """A compact, lossless-enough text form of a scalar."""
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        if value != value:
            return "nan"
        if value in (float("inf"), float("-inf")):
            return "inf" if value > 0 else "-inf"
        a = abs(value)
        if a != 0.0 and (a < 1e-3 or a >= 1e5):
            return "%.4e" % value
        if a >= 1000.0:
            return "%.4f" % value
        return "%.6g" % value
    return str(value)


def as_text(value):
    if value is None:
        return ""
    if isinstance(value, list):
        return "; ".join(as_text(v) for v in value)
    if isinstance(value, dict):
        return "; ".join("%s=%s" % (k, as_text(v)) for k, v in value.items())
    return fmt(value)


def cell_value(value):
    """A value openpyxl can hold: scalars pass, containers become text."""
    if value is None or isinstance(value, (str, int, float, bool)):
        return value
    return as_text(value)


def flatten(obj, prefix="", out=None):
    """Flatten a block to [(path, value_text)]; {'value','unit'} stays one entry."""
    if out is None:
        out = []
    if isinstance(obj, dict):
        if "value" in obj and "unit" in obj:
            unit = obj.get("unit") or ""
            out.append((prefix, (fmt(obj["value"]) + " " + str(unit)).strip()))
            return out
        for key in obj:
            path = (prefix + "." + str(key)) if prefix else str(key)
            flatten(obj[key], path, out)
        return out
    if isinstance(obj, list):
        if all(not isinstance(x, (dict, list)) for x in obj):
            out.append((prefix, "[" + ", ".join(fmt(x) for x in obj) + "]"))
            return out
        for i, item in enumerate(obj):
            flatten(item, prefix + "[" + str(i) + "]", out)
        return out
    out.append((prefix, fmt(obj)))
    return out


def flat_rows(obj, prefix="", out=None):
    """[(parameter, value, unit, note)] for a nested block, keeping 'source' notes."""
    if out is None:
        out = []
    if isinstance(obj, dict):
        if "value" in obj and "unit" in obj:
            out.append(
                (
                    prefix,
                    fmt(obj.get("value")),
                    str(obj.get("unit") or ""),
                    str(obj.get("source") or obj.get("basis") or ""),
                )
            )
            return out
        for key in obj:
            if key == "source" and prefix:
                out.append((prefix, fmt(obj[key]), "", "source note"))
                continue
            path = (prefix + "." + str(key)) if prefix else str(key)
            flat_rows(obj[key], path, out)
        return out
    if isinstance(obj, list):
        if all(not isinstance(x, (dict, list)) for x in obj):
            out.append((prefix, "[" + ", ".join(fmt(x) for x in obj) + "]", "", ""))
            return out
        for i, item in enumerate(obj):
            flat_rows(item, prefix + "[%d]" % i, out)
        return out
    out.append((prefix, fmt(obj), "", ""))
    return out


def load(name):
    with (MODEL / name).open(encoding="utf-8") as fh:
        return json.load(fh)


def file_script(doc):
    for key in ("script", "module", "generated_by", "produced_by"):
        value = doc.get(key)
        if isinstance(value, str) and value:
            return value
    return ""


def iter_rows(node, path=""):
    """Yield (path, dict) for every dict that carries a calc_id key."""
    if isinstance(node, dict):
        if "calc_id" in node:
            yield path, node
            return
        for key in node:
            child = (path + "." + str(key)) if path else str(key)
            for item in iter_rows(node[key], child):
                yield item
        return
    if isinstance(node, list):
        for i, item in enumerate(node):
            for found in iter_rows(item, path + "[%d]" % i):
                yield found


def row_label(node, path):
    for key in ("claim", "case", "name", "line", "service"):
        value = node.get(key)
        if value:
            text = str(value)
            tag = node.get("tag")
            if key == "case" and tag:
                return "%s - %s" % (tag, text)
            return text
    if node.get("tag"):
        return str(node["tag"])
    return path.split(".")[-1]


def row_flags(filename, label):
    notes = []
    for needle, note in FLAG_INDEX.get(filename, []):
        if needle.lower() in label.lower():
            notes.append(note)
    return " ".join(notes)


# ----------------------------------------------------------------------------------
# sheet primitives
# ----------------------------------------------------------------------------------
def heading(ws, row, text, font=TITLE_FONT, width_cols=8):
    cell = ws.cell(row=row, column=1, value=clean(text))
    cell.font = font
    return row + 1


def note_line(ws, row, text):
    cell = ws.cell(row=row, column=1, value=clean(text))
    cell.font = Font(size=8, italic=True, color="404040")
    cell.alignment = TOPLEFT
    return row + 1


def table(ws, row, headers, rows, widths=None):
    for j, header in enumerate(headers, start=1):
        cell = ws.cell(row=row, column=j, value=clean(header))
        cell.font = HDR_FONT
        cell.fill = HDR_FILL
        cell.alignment = Alignment(wrap_text=True, vertical="center")
        cell.border = BORDER
    for i, values in enumerate(rows, start=row + 1):
        for j, value in enumerate(values, start=1):
            cell = ws.cell(row=i, column=j, value=clean(value))
            cell.font = BODY if j <= 2 else MONO
            cell.alignment = WRAP
            cell.border = BORDER
    if widths:
        for j, width in enumerate(widths, start=1):
            letter = get_column_letter(j)
            # first table on the sheet wins: a later table must not resize shared columns
            if ws.column_dimensions[letter].width in (None, 0):
                ws.column_dimensions[letter].width = width
    return row + 1 + len(rows)


def set_widths(ws, widths):
    """Fix the column widths once per sheet, so every table on it shares them."""
    for j, width in enumerate(widths, start=1):
        ws.column_dimensions[get_column_letter(j)].width = width


def claim_rows(ws, row, claims, filename, heading_text):
    row = heading(ws, row, heading_text, SUB_FONT)
    rows = []
    for i, node in enumerate(claims, start=1):
        label = row_label(node, "claim[%d]" % i)
        note = " ".join(
            part
            for part in (
                as_text(node.get("note")),
                as_text(node.get("reconciliation")),
                row_flags(filename, label),
            )
            if part
        )
        rows.append(
            [
                i,
                label,
                cell_value(node.get("value", "")),
                node.get("unit", ""),
                as_text(node.get("calc_id")) or "(none)",
                as_text(node.get("verification")),
                as_text(node.get("skipped_checks")),
                as_text(node.get("warnings")),
                note,
            ]
        )
    return table(
        ws,
        row,
        ["#", "Item", "Value", "Unit", "calc_id", "Verification", "Skipped checks", "Warnings", "Note"],
        rows,
        [5, 46, 14, 16, 30, 18, 30, 24, 60],
    )


def block_rows(ws, row, blocks, filename, heading_text):
    row = heading(ws, row, heading_text, SUB_FONT)
    rows = []
    for block_name, block in blocks:
        for item in flatten(block, ""):
            path = block_name + "." + item[0] if item[0] else block_name
            rows.append(["", path, item[1], "model/" + filename])
    if not rows:
        return row
    return table(ws, row, ["", "JSON path (block.key)", "Value", "Source file"], rows)


# ----------------------------------------------------------------------------------
# sheets
# ----------------------------------------------------------------------------------
def sheet_basis(wb, basis):
    ws = wb.create_sheet("Basis")
    set_widths(ws, [22, 42, 18, 16, 60])
    row = 1
    row = heading(ws, row, "AZ-FEED-09 - frozen basis")
    row = note_line(
        ws,
        row,
        "Source: model/%s. This sheet is the frozen interface basis (notebook 09, PR #149); "
        "it is not a calculation result and carries no calc_id. Result numbers are on the "
        "discipline sheets and on Calculations." % BASIS_FILE,
    )
    row = note_line(ws, row, "Status: %s" % basis.get("status", ""))
    row = note_line(ws, row, "Pressure convention: %s" % basis.get("pressure_convention", ""))
    row += 1

    rows = []
    for section in basis:
        if section in ("schema", "case", "title", "status", "source", "pressure_convention", "units"):
            continue
        for param, value, unit, src in flat_rows(basis[section], ""):
            rows.append([section, param, value, unit, src])
    return table(
        ws,
        row,
        ["Section", "Parameter", "Value", "Unit", "Source note (JSON)"],
        rows,
        [22, 40, 18, 16, 60],
    )


def sheet_hmb(wb, doc):
    ws = wb.create_sheet("HMB")
    set_widths(ws, W_CLAIM)
    row = heading(ws, 1, "Heat and material balance, capture split and fuel/flue balance")
    row = note_line(ws, row, "Source: model/hmb_results.json (%s)." % doc.get("schema", ""))
    row = note_line(ws, row, "Revision: %s" % doc.get("revision", ""))
    row += 1
    row = claim_rows(ws, row, doc.get("claims", []), "hmb_results.json", "A. Claims")
    row += 1
    blocks = [
        ("capture_split", doc.get("capture_split", {})),
        ("fuel_balance", doc.get("fuel_balance", {})),
        ("energy_closure", doc.get("energy_closure", {})),
        ("flue_gas", doc.get("flue_gas", {})),
        ("amine_duty", doc.get("amine_duty", {})),
        ("lvhs", doc.get("lvhs", {})),
        ("formulation_note", doc.get("formulation_note", {})),
    ]
    row = block_rows(ws, row, blocks, "hmb_results.json", "B. Balance blocks")
    return ws


def sheet_equipment(wb, doc):
    ws = wb.create_sheet("Equipment")
    set_widths(ws, [12, 40, 12, 36, 10, 10, 26, 22, 18, 26, 36, 32])
    row = heading(ws, 1, "Equipment list (task-7) - tags frozen by hazop/basis.md")
    row = note_line(ws, row, "Source: model/equipment_results.json, key 'equipment'. Sizes are screening.")
    row += 1
    rows = []
    for item in doc.get("equipment", []):
        rows.append(
            [
                item.get("tag", ""),
                item.get("service", ""),
                item.get("duty_mw", ""),
                item.get("size", ""),
                item.get("design_p_barg", ""),
                item.get("design_t_c", ""),
                item.get("material", ""),
                as_text(item.get("calc_id")) or "(none)",
                as_text(item.get("verification")),
                as_text(item.get("warnings")),
                as_text(item.get("basis")),
                row_flags("equipment_results.json", as_text(item.get("service"))),
            ]
        )
    row = table(
        ws,
        row,
        [
            "Tag",
            "Service",
            "Duty (MW)",
            "Size",
            "Design P (barg)",
            "Design T (C)",
            "Material",
            "calc_id",
            "Verification",
            "Warnings",
            "Basis",
            "Flag",
        ],
        rows,
        [12, 34, 9, 44, 10, 10, 30, 22, 20, 30, 40, 40],
    )
    row += 1
    row = claim_rows(ws, row, doc.get("claims", []), "equipment_results.json", "B. Energy and sizing claims")
    row += 1
    blocks = [
        ("energy_verdict", doc.get("energy_verdict", {})),
        ("reformer_duty", doc.get("reformer_duty", {})),
        ("catalyst_and_beds", doc.get("catalyst_and_beds", {})),
        ("vessels_hand_basis", doc.get("vessels_hand_basis", {})),
    ]
    row = block_rows(ws, row, blocks, "equipment_results.json", "C. Duty, catalyst and vessel blocks")
    return ws


def sheet_h2(wb, doc):
    ws = wb.create_sheet("H2")
    set_widths(ws, W_CLAIM)
    row = heading(ws, 1, "Hydrogen thermodynamics, two-stage compression and export line")
    row = note_line(ws, row, "Source: model/core_h2_results.json (%s)." % doc.get("schema", ""))
    row = note_line(ws, row, "Product: %s t/h modelled against the 2.0 t/h frozen basis." % fmt(doc.get("basis", {}).get("product_t_per_h")))
    row += 1
    row = claim_rows(ws, row, doc.get("claims", []), "core_h2_results.json", "A. Claims")
    row += 1
    blocks = [
        ("state_71bar_313K", doc.get("state_71bar_313K", {})),
        ("compression", doc.get("compression", {})),
        ("cubic_cross_check", doc.get("cubic_cross_check", {})),
        ("stage_ratio", doc.get("stage_ratio", {})),
        ("joule_thomson", doc.get("joule_thomson", {})),
        ("hydraulics", doc.get("hydraulics", {})),
        ("inventory", doc.get("inventory", {})),
        ("fatigue", doc.get("fatigue", {})),
    ]
    row = block_rows(ws, row, blocks, "core_h2_results.json", "B. State, compression, line and inventory blocks")
    return ws


def sheet_co2(wb, doc):
    ws = wb.create_sheet("CO2")
    set_widths(ws, [14, 40, 18, 44, 44, 26, 18, 18, 34])
    row = heading(ws, 1, "CO2 compression and conditioning to 111 bara / 20 C")
    row = note_line(
        ws,
        row,
        "Source: model/equipment_results.json ('co2_train', 'azoth_results' co2_* rows) and the CO2 claims. "
        "Dense state is eos.co2_srk_density; the stage power is PR cubic (labelled limitation).",
    )
    row += 1
    rows = []
    for key, node in doc.get("azoth_results", {}).items():
        if not key.startswith("co2"):
            continue
        rows.append(
            [
                key,
                as_text(node.get("calc_id")),
                as_text(node.get("verification")),
                "; ".join("%s=%s" % (a, b) for a, b in flatten(node.get("inputs", {}))),
                "; ".join("%s=%s" % (a, b) for a, b in flatten(node.get("outputs", {}))),
                as_text(node.get("warnings")),
            ]
        )
    row = table(
        ws,
        row,
        ["Stage", "calc_id", "Verification", "Inputs", "Outputs", "Warnings"],
        rows,
        [14, 24, 18, 50, 50, 30],
    )
    row += 1
    co2_claims = [c for c in doc.get("claims", []) if "CO2" in as_text(c.get("claim"))]
    row = claim_rows(ws, row, co2_claims, "equipment_results.json", "B. CO2 claims")
    row += 1
    row = block_rows(ws, row, [("co2_train", doc.get("co2_train", {}))], "equipment_results.json", "C. Train block")
    return ws


def sheet_relief(wb, doc):
    ws = wb.create_sheet("Relief")
    set_widths(ws, [4, 44, 30, 26, 18, 56, 22, 46])
    row = heading(ws, 1, "Relief case by vessel tag (screening, not a design orifice)")
    row = note_line(ws, row, "Source: model/relief_results.json. Governing case: %s" % doc.get("governing_case", ""))
    row = note_line(ws, row, "Set-pressure basis: %s" % doc.get("set_pressure_assumption", ""))
    row += 1
    rows = []
    for i, node in enumerate(doc.get("rows", []), start=1):
        label = row_label(node, "rows[%d]" % i)
        rows.append(
            [
                i,
                node.get("tag", ""),
                node.get("case", ""),
                as_text(node.get("calc_id")),
                as_text(node.get("verification")),
                "; ".join("%s=%s" % (a, b) for a, b in flatten(node.get("outputs", {}))),
                as_text(node.get("warnings")),
                as_text(node.get("note")),
            ]
        )
    row = table(
        ws,
        row,
        ["#", "Tag", "Case", "calc_id", "Verification", "Outputs", "Warnings", "Note"],
        rows,
        [4, 10, 32, 30, 22, 70, 26, 60],
    )
    row += 1
    row = heading(ws, row, "Coverage", SUB_FONT)
    coverage = [
        ["V-301 = V-102 (condensate drum)", "blocked outlet, 6.68 kg/s vapour, M orifice"],
        ["V-302 = T-101 (syngas absorber / PSA feed)", "blocked outlet, 6.68 kg/s two-phase - NO ORIFICE"],
        ["V-304 = V-103 (PSA product buffer)", "blocked outlet, 0.556 kg/s vapour, E orifice"],
        ["V-305 = V-201 (CO2 dehydration)", "fire, 0.776 kg/s, K orifice, set 2.5 bara"],
        ["Header", "LP flare, 7.237 kg/s simultaneous"],
    ]
    row = table(ws, row, ["Relief tag", "Governing case and device"], coverage, [4, 10])
    row += 1
    row = table(ws, row, ["Open items (verbatim from JSON)"], [[t] for t in doc.get("open_items", [])], [4])
    return ws


def sheet_consequence(wb, doc):
    ws = wb.create_sheet("Consequence")
    set_widths(ws, [4, 44, 32, 26, 18, 10, 50, 20, 46])
    row = heading(ws, 1, "Consequence screening (H2 dispersion and jet fire; CO2 dense-phase state)")
    row = note_line(ws, row, "SCREENING STATEMENT: %s" % doc.get("screening_statement", ""))
    row += 1
    rows = []
    for i, node in enumerate(doc.get("rows", []), start=1):
        rows.append(
            [
                i,
                node.get("tag", ""),
                node.get("case", ""),
                as_text(node.get("calc_id")),
                as_text(node.get("verification")),
                "YES" if node.get("screening") else "no",
                "; ".join("%s=%s" % (a, b) for a, b in flatten(node.get("outputs", {}))),
                as_text(node.get("warnings")),
                as_text(node.get("note")),
            ]
        )
    row = table(
        ws,
        row,
        ["#", "Tag", "Case", "calc_id", "Verification", "Screening", "Outputs", "Warnings", "Note"],
        rows,
        [4, 10, 34, 30, 22, 10, 60, 24, 60],
    )
    row += 1
    row = table(ws, row, ["Open items (verbatim from JSON)"], [[t] for t in doc.get("open_items", [])], [4])
    return ws


def sheet_co2_export(wb, doc):
    ws = wb.create_sheet("CO2 export")
    set_widths(ws, [6, 40, 20, 16, 26, 18, 24, 26, 46])
    row = heading(ws, 1, "CO2 dense-phase export line and storage injectivity screen")
    row = note_line(ws, row, "Source: model/pvt_results.json (%s)." % doc.get("schema", ""))
    row = note_line(ws, row, "Status: %s" % doc.get("status", ""))
    row += 1
    rows = []
    for node in doc.get("claims", []):
        label = row_label(node, "claim")
        rows.append(
            [
                as_text(node.get("id")),
                label,
                cell_value(node.get("value", "")),
                node.get("unit", ""),
                as_text(node.get("calc_id")) or "(none)",
                as_text(node.get("verification")),
                as_text(node.get("skipped_checks")),
                as_text(node.get("warnings")),
                as_text(node.get("note")),
            ]
        )
    row = table(
        ws,
        row,
        ["ID", "Item", "Value", "Unit", "calc_id", "Verification", "Skipped checks", "Warnings", "Note"],
        rows,
        [6, 40, 14, 14, 28, 20, 26, 30, 60],
    )
    row += 1
    blocks = [
        ("dense_phase_margin", doc.get("dense_phase_margin", {})),
        ("line_hydraulics", doc.get("line_hydraulics", {})),
        ("injectivity_screen", doc.get("injectivity_screen", {})),
        ("purity_and_dry_ice", doc.get("purity_and_dry_ice", {})),
    ]
    row = block_rows(ws, row, blocks, "pvt_results.json", "B. Margin, hydraulics, injectivity, purity")
    return ws


def sheet_cost(wb, doc):
    ws = wb.create_sheet("Cost")
    set_widths(ws, [40, 14, 16, 18, 18, 36])
    row = heading(ws, 1, "Cost screen (AACE class 4, 2025 USD, location factor 1.15)")
    row = note_line(ws, row, "Source: model/field_results.json. %s" % doc.get("screening", ""))
    row += 1
    capex = doc.get("capex", {})
    row = heading(ws, row, "A. Capital cost by item", SUB_FONT)
    rows = []
    for item in capex.get("items", []):
        rows.append(
            [
                item.get("name", ""),
                item.get("type", ""),
                item.get("purchased_musd", ""),
                item.get("total_module_musd", ""),
                item.get("grass_roots_musd", ""),
                capex.get("calc_id", ""),
            ]
        )
    row = table(
        ws,
        row,
        ["Item", "Class kind", "Purchased (MUSD)", "Total module (MUSD)", "Grass roots (MUSD)", "calc_id"],
        rows,
        [40, 14, 16, 18, 18, 50],
    )
    row += 1
    row = heading(ws, row, "B. OPEX lines", SUB_FONT)
    rows = []
    for line in doc.get("opex", {}).get("lines", []):
        rows.append([line.get("line", ""), line.get("basis", ""), line.get("value_musd", "")])
    row = table(ws, row, ["Line", "Basis", "MUSD/yr"], rows, [40, 14, 16])
    row += 1
    blocks = [
        ("capex", {k: v for k, v in capex.items() if k != "items"}),
        ("opex", {k: v for k, v in doc.get("opex", {}).items() if k != "lines"}),
        ("levelised_proxy", doc.get("levelised_proxy", {})),
        ("atr_screen", doc.get("atr_screen", {})),
        ("emissions", doc.get("emissions", {})),
    ]
    row = block_rows(ws, row, blocks, "field_results.json", "C. Cost, ATR and emissions blocks")
    return ws


def md_tables(text):
    """Pull pipe tables out of a markdown file: [[row, row, ...], ...]."""
    tables = []
    current = None
    for raw in text.splitlines():
        line = raw.strip()
        if line.startswith("|") and line.endswith("|"):
            cells = [c.strip() for c in line.strip("|").split("|")]
            if all(set(c) <= set("-: ") and c for c in cells):
                continue
            if current is None:
                current = []
            current.append(cells)
        else:
            if current:
                tables.append(current)
                current = None
    if current:
        tables.append(current)
    return tables


def sheet_schedule(wb):
    ws = wb.create_sheet("Schedule")
    set_widths(ws, [8, 56, 10, 12, 10, 16, 10])
    schedule_md = ROOT / "report" / "schedule.md"
    row = heading(ws, 1, "FEED-to-energisation schedule (53 weeks)")
    row = note_line(
        ws,
        row,
        "Source: report/schedule.md (the task-5 deliverable). The schedule is not an azoth "
        "calculation: no calc_id applies and none is invented. start + duration = finish.",
    )
    row += 1
    if not schedule_md.exists():
        return table(ws, row, ["Status"], [["report/schedule.md not found"]])
    tables = md_tables(schedule_md.read_text(encoding="utf-8"))
    if not tables:
        return table(ws, row, ["Status"], [["no table found in report/schedule.md"]])
    activities = tables[0]
    row = heading(ws, row, "A. Activities", SUB_FONT)
    rows = []
    for cells in activities[1:]:
        cells = (cells + [""] * 7)[:7]
        numbers = []
        for value in (cells[2], cells[3], cells[4]):
            try:
                numbers.append(int(value))
            except ValueError:
                numbers.append(value)
        rows.append([cells[0], cells[1], numbers[0], numbers[1], numbers[2], cells[5], cells[6]])
    row = table(
        ws,
        row,
        ["ID", "Activity", "Start wk", "Duration wk", "Finish wk", "Predecessors", "Critical"],
        rows,
        [8, 62, 10, 12, 10, 16, 10],
    )
    row += 1
    if len(tables) > 1:
        row = heading(ws, row, "B. Milestones", SUB_FONT)
        milestones = tables[1]
        rows = []
        for cells in milestones[1:]:
            cells = (cells + [""] * 3)[:3]
            try:
                week = int(cells[0])
            except ValueError:
                week = cells[0]
            rows.append([week, cells[1], cells[2]])
        row = table(ws, row, ["Week", "Milestone", "Acceptance criterion"], rows, [10, 40, 70])
    return ws


def sheet_utilities(wb, doc):
    ws = wb.create_sheet("Utilities")
    set_widths(ws, [40, 14, 10, 38, 48])
    row = heading(ws, 1, "Utility summary")
    row = note_line(
        ws,
        row,
        "Source: model/equipment_results.json, keys 'utilities', 'claims' (cooling water, process steam) "
        "and 'energy_verdict.steam_note'. Hand-basis values carry no calc_id; that is stated, not hidden.",
    )
    row += 1
    util = doc.get("utilities", {})
    rows = [
        [
            "Process steam, 25 bara (S/C 3.0)",
            util.get("reaction_steam_t_per_h", ""),
            "t/h",
            "hand basis (claim: process steam at 25 bara)",
            "equipment_results.json / utilities.reaction_steam_t_per_h",
        ],
        [
            "BFW to E-101",
            util.get("bfw_t_per_h", ""),
            "t/h",
            "hand basis, A-12 enthalpy balance",
            "equipment_results.json / utilities.bfw_t_per_h",
        ],
        [
            "E-101 waste-heat boiler duty",
            util.get("e101_duty_mw", ""),
            "MW",
            "hand basis, A-12",
            "equipment_results.json / utilities.e101_duty_mw",
        ],
        [
            "Amine reboiler duty (total)",
            util.get("amine_reboiler_mw", ""),
            "MW",
            "hand basis, A-22 3.0 GJ/t",
            "equipment_results.json / utilities.amine_reboiler_mw",
        ],
        [
            "LP reboiler steam at 10 bara",
            util.get("amine_reboiler_lp_steam_t_per_h", ""),
            "t/h",
            "hand basis (2.10 GJ/t implied)",
            "equipment_results.json / utilities.amine_reboiler_lp_steam_t_per_h",
        ],
        [
            "LP reboiler steam, hmb derivation",
            doc.get("_hmb_amine_duty", {}).get("steam_t_per_h", ""),
            "t/h",
            "derived: 16.781 MW / 2.14 GJ/t latent",
            "hmb_results.json / amine_duty.steam_t_per_h",
        ],
        [
            "E-102 process-gas cooler",
            util.get("e102_duty_mw", ""),
            "MW",
            "hand basis, A-14",
            "equipment_results.json / utilities.e102_duty_mw",
        ],
        [
            "CO2 intercoolers",
            util.get("co2_intercooler_mw", ""),
            "MW",
            "sum of stages 1-3 (A-16)",
            "equipment_results.json / utilities.co2_intercooler_mw",
        ],
        [
            "E-204 CO2 product cooler",
            util.get("e204_final_cooler_mw", ""),
            "MW",
            "= stage 4 power (A-16)",
            "equipment_results.json / utilities.e204_final_cooler_mw",
        ],
        [
            "Cooling-water duty",
            util.get("cooling_water_mw", ""),
            "MW",
            "hand basis, A-19",
            "equipment_results.json / utilities.cooling_water_mw",
        ],
        [
            "Cooling water, 5-15 C supply, 10 C rise",
            util.get("cooling_water_m3_per_h", ""),
            "m3/h",
            "hand basis, A-19",
            "equipment_results.json / utilities.cooling_water_m3_per_h",
        ],
        [
            "Instrument air",
            util.get("instrument_air_nm3_per_h", ""),
            "Nm3/h",
            "hand basis, A-19",
            "equipment_results.json / utilities.instrument_air_nm3_per_h",
        ],
    ]
    row = table(
        ws,
        row,
        ["Utility", "Demand", "Unit", "Basis", "JSON path"],
        rows,
        [40, 12, 10, 40, 52],
    )
    row += 1
    row = heading(ws, row, "Electric power by user", SUB_FONT)
    rows = []
    for user, value in util.get("electric_mw_by_user", {}).items():
        rows.append([user, value, "MW", "equipment_results.json / utilities.electric_mw_by_user"])
    row = table(ws, row, ["User", "Power (MW)", "Unit", "JSON path"], rows, [40, 12, 10, 52])
    row += 1
    row = note_line(ws, row, "STEAM CAVEAT (energy_verdict.steam_note): %s" % doc.get("energy_verdict", {}).get("steam_note", ""))
    row = note_line(
        ws,
        row,
        "FLAG: the LP reboiler steam appears twice on record - 28.8 t/h in equipment_results "
        "utilities.amine_reboiler_lp_steam_t_per_h and 28.23 t/h in hmb_results "
        "amine_duty.steam_t_per_h (16.781 MW at 2.14 GJ/t). Both are listed above; the 2 % "
        "difference is an implied latent heat of 2.10 vs 2.14 GJ/t.",
    )
    return ws


def sheet_calculations(wb, docs, basis):
    ws = wb.create_sheet("Calculations")
    set_widths(ws, [9, 22, 24, 42, 14, 14, 32, 20, 26, 24, 55, 55, 32, 10, 46])
    row = heading(ws, 1, "Every azoth calculation / result row in the package")
    row = note_line(
        ws,
        row,
        "One row per JSON object that carries a calc_id. Ref = file key and ordinal. Values are "
        "copied from the JSON; nothing is re-run. 'Verification' is the JSON's own status: "
        "partially_verified, derived, hand basis, source_needed or ASSUMPTION.",
    )
    row += 1
    rows = []
    counts = {}
    for prefix, filename in RESULTS:
        doc = docs[filename]
        script = file_script(doc)
        ordinal = 0
        for path, node in iter_rows(doc):
            if node.get("calc_id") is None:
                continue
            # a refused attempt or a plan trip is evidence, not a calculation: it is kept
            # in its own JSON block and is not listed as a result row here
            if path.startswith("plan_register") or path.startswith("failed_attempts"):
                continue
            ordinal += 1
            counts[prefix] = counts.get(prefix, 0) + 1
            label = row_label(node, path)
            flag = row_flags(filename, label)
            rows.append(
                [
                    "%s-%02d" % (prefix, ordinal),
                    filename,
                    path,
                    label,
                    cell_value(node.get("value", "")),
                    node.get("unit", ""),
                    as_text(node.get("calc_id")),
                    as_text(node.get("verification")),
                    as_text(node.get("skipped_checks")),
                    as_text(node.get("warnings")),
                    "; ".join("%s=%s" % (a, b) for a, b in flatten(node.get("inputs", {}))),
                    "; ".join("%s=%s" % (a, b) for a, b in flatten(node.get("outputs", {}))),
                    node.get("script") or script,
                    "screening" if node.get("screening") else "",
                    " ".join(p for p in (as_text(node.get("note")), flag) if p),
                ]
            )
    header_row = row
    row = table(
        ws,
        row,
        [
            "Ref",
            "File",
            "JSON path",
            "Claim / row",
            "Value",
            "Unit",
            "calc_id",
            "Verification",
            "Skipped checks",
            "Warnings",
            "Inputs",
            "Outputs",
            "Script",
            "Screening",
            "Note / flag",
        ],
        rows,
        [9, 24, 26, 46, 14, 14, 34, 22, 28, 26, 60, 60, 34, 10, 50],
    )
    ws.freeze_panes = "E%d" % (header_row + 1)
    ws.auto_filter.ref = "A%d:O%d" % (header_row, row - 1)
    row += 1
    summary = ", ".join("%s %d" % (k, counts[k]) for k in sorted(counts))
    row = note_line(ws, row, "Rows with a calc_id: %s. Total %d." % (summary, sum(counts.values())))
    row = note_line(
        ws,
        row,
        "Rows in the JSON with calc_id null are still traced on their discipline sheet (for "
        "example the hand-basis equipment sizes and the pvt hydrate/corrosion rows).",
    )
    row = note_line(ws, row, "Basis file used for the Basis sheet: model/%s (no calc_id by nature)." % BASIS_FILE)
    row = note_line(
        ws,
        row,
        "Refused calls are not result rows: equipment_results.failed_attempts and "
        "pvt_results.plan_register.trips record them, with their own text.",
    )
    return ws


def main():
    docs = {}
    for prefix, filename in RESULTS:
        docs[filename] = load(filename)
    basis = load(BASIS_FILE)
    docs[BASIS_FILE] = basis

    hmb_doc = docs["hmb_results.json"]
    equip = docs["equipment_results.json"]
    # the utility sheet needs one cross-file value; keep it explicit rather than silent
    equip = dict(equip)
    equip["_hmb_amine_duty"] = hmb_doc.get("amine_duty", {})

    wb = Workbook()
    first = wb.active
    if first is not None:
        wb.remove(first)

    sheet_basis(wb, basis)
    sheet_hmb(wb, hmb_doc)
    sheet_equipment(wb, docs["equipment_results.json"])
    sheet_h2(wb, docs["core_h2_results.json"])
    sheet_co2(wb, docs["equipment_results.json"])
    sheet_relief(wb, docs["relief_results.json"])
    sheet_consequence(wb, docs["consequence_results.json"])
    sheet_co2_export(wb, docs["pvt_results.json"])
    sheet_cost(wb, docs["field_results.json"])
    sheet_schedule(wb)
    sheet_utilities(wb, equip)
    sheet_calculations(wb, docs, basis)

    for ws in wb.worksheets:
        ws.sheet_view.zoomScale = 85
        ws.sheet_properties.pageSetUpPr = PageSetupProperties(fitToPage=True)
        ws.page_setup.orientation = "landscape"
        ws.page_setup.fitToWidth = 1

    wb.save(WB_PATH)
    print("wrote %s" % WB_PATH)
    print("sheets: %s" % ", ".join(ws.title for ws in wb.worksheets))


if __name__ == "__main__":
    main()
