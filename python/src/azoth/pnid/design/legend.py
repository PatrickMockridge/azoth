"""The legend sheet: what every symbol, line, code and letter on the set means.

The legend is generated from what the set actually uses, so it never shows a
symbol that is not on a sheet or leaves one out. It holds the drawing index,
the symbols, the line types, the line number key, the abbreviations and the
instrument letters used.
"""

from __future__ import annotations

import re
from typing import Any

from . import data
from .isa import ISA_FUNCTIONS, ISA_MEASURED, ISA_VARIABLE_MODIFIERS, parse_isa_tag
from .model import Item, PidModel
from .profile import Profile
from .sheets import SheetView

LEGEND_NUMBER = "P&ID-000"

POSITIONS = {
    "NC": "normally closed",
    "NO": "normally open",
    "CSO": "car-sealed open",
    "CSC": "car-sealed closed",
    "LO": "locked open",
    "LC": "locked closed",
}
FAILS = {
    "FC": "fail closed",
    "FO": "fail open",
    "FL": "fail last (locked)",
    "FI": "fail indeterminate",
}
OTHER = {
    "BL": "battery limit",
    "TEMP": "temporary strainer",
    "SET": "relief set pressure",
    "SIS": "safety instrumented system",
    "NTS": "not to scale",
    "HOLD": "unresolved item, see holds",
}
LABELS = {
    "ControlledActuator": "control valve actuator",
    "SpringLoadedGlobeSafetyValve": "pressure safety valve",
    "SwingCheckValve": "check valve (swing)",
    "GlobeCheckValve": "check valve (lift)",
    "FlowInPipeOffPageConnector": "off-page connector, arriving",
    "FlowOutPipeOffPageConnector": "off-page connector, leaving",
    "FlowInSignalOffPageConnector": "signal off-page connector, arriving",
    "FlowOutSignalOffPageConnector": "signal off-page connector, leaving",
    "instrumentation_bubble_shape_field": "instrument, field mounted",
    "instrumentation_bubble_shape_central": "instrument, main panel or DCS",
    "instrumentation_interlock_shape": "interlock (cause and effect)",
}


def legend_number(profile: Profile) -> str:
    return profile.data.get("sheet", {}).get("legend_number", LEGEND_NUMBER)


def wanted(model: PidModel) -> bool:
    return model.legend if model.legend is not None else len(model.sheets) > 1


def _label(key: str) -> str:
    if key in LABELS:
        return LABELS[key]
    words = re.sub(r"(?<=[a-z0-9])([A-Z])", r" \1", key).replace("_", " ")
    return words.lower()


def _native_symbols() -> dict[str, dict]:
    document = data.path("native_symbols.toml").read_text(encoding="utf-8")
    import tomllib

    return {row["key"]: row for row in tomllib.loads(document)["symbol"]}


def used_symbols(model: PidModel, views: list[SheetView]) -> list[str]:
    """Every native symbol the set draws, in a stable reading order."""
    from .project import _equipment_key, _native_for_upstream
    from .symbol_map import UnmappedItem, symbol_for

    def item_key(it: Item) -> str:
        try:
            symbol, _ = symbol_for(it)
        except UnmappedItem:
            return "StraightwayValve"
        if symbol is None:
            return "StraightwayValve"
        return _native_for_upstream(symbol)

    seen: list[str] = []

    def add(key: str | None) -> None:
        if key and key not in seen:
            seen.append(key)

    for e in model.equipment:
        add(_equipment_key(e))
    items = [it for ln in model.lines for it in ln.items] + [
        it for e in model.equipment for n in e.nozzles for it in n.items
    ]
    for it in items:
        if not isinstance(it, Item):
            continue
        add(item_key(it))
        if it.kind == "control_valve":
            add("ControlledActuator")
        if it.kind in ("valve", "other") and it in [
            x for e in model.equipment for n in e.nozzles for x in n.items
        ]:
            add("BlindFlange")
    for inst in model.instruments:
        add(
            "instrumentation_bubble_shape_field"
            if inst.location == "field"
            else "instrumentation_bubble_shape_central"
        )
    if model.interlocks:
        add("instrumentation_interlock_shape")
    ends = {ep.split(":", 1)[0] for ln in model.lines for ep in (ln.from_, ln.to)}
    if "bl" in ends or "utility" in ends or "open" in ends:
        add("FlowInPipeOffPageConnector")
        add("FlowOutPipeOffPageConnector")
    kinds = {c.kind for v in views for c in v.connectors}
    if "line" in kinds:
        add("FlowInPipeOffPageConnector")
        add("FlowOutPipeOffPageConnector")
    if "signal" in kinds:
        add("FlowInSignalOffPageConnector")
        add("FlowOutSignalOffPageConnector")
    order = ("equipment", "piping_component", "off_page", "actuator", "annotation")
    native = _native_symbols()
    return sorted(
        seen,
        key=lambda key: (
            order.index(native[key]["kind"]) if key in native else 9,
            key,
        ),
    )


def _symbol_item(key: str, x: float, y: float, number: int) -> dict[str, Any]:
    native = _native_symbols().get(key)
    if native is None:
        raise ValueError(f"native symbol {key!r} is not in the catalogue")
    return {
        "id": f"{key}-legend-{number}",
        "dexpi_class": native["dexpi_class"],
        "kind": native["kind"],
        "x": round(x, 3),
        "y": round(y, 3),
        "tag": None,
        "ports": [],
        "attrs": {},
        "rotation": 0.0,
        "mirrored": False,
        "chambers": {},
    }


def build_legend_document(
    model: PidModel,
    profile: Profile,
    views: list[SheetView],
    number: str,
    sheet_no: int,
    sheet_count: int,
) -> dict[str, Any]:
    """The legend sheet as a native ``PnidDocument`` mapping."""
    native = _native_symbols()
    width = float(profile.data.get("sheet", {}).get("width_in", 34)) * 25.4
    height = float(profile.data.get("sheet", {}).get("height_in", 22)) * 25.4
    notes: list[dict[str, Any]] = []
    items: list[dict[str, Any]] = []
    note_counter = 0

    def note(text: str, x: float, y: float, size: float = 3.0) -> None:
        nonlocal note_counter
        note_counter += 1
        notes.append(
            {
                "id": f"Note-{note_counter}",
                "text": text,
                "x": round(x, 3),
                "y": round(y, 3),
                "number": None,
                "size": size,
                "about": [],
            }
        )

    left = 32.0
    col_w = (width - 2 * left) / 3.0
    top = height - 45.0
    note("LEGEND AND DRAWING INDEX", left, top, 5.0)

    # Column 1: drawing index, line types, line number key.
    y = top - 18.0
    index_rows = ["DRAWING INDEX"]
    if sheet_no == 1 and sheet_count > 1:
        index_rows.append(f"{number}   Legend and drawing index")
    for view in views:
        title = view.sheet.title if view.sheet else view.number
        index_rows.append(f"{view.number}   {title}")
    index_rows += ["", "LINE TYPES", "process or utility line", "signal or impulse line"]
    index_rows += ["", "LINE NUMBER"]
    fmt = profile.data["line_number"]["format"] + profile.data["line_number"].get(
        "insulation_suffix", ""
    )
    index_rows.append(fmt.upper())
    services = sorted({line.service for line in model.lines})
    if services:
        index_rows.append("")
        for service in services:
            index_rows.append(f"{service}   {profile.services.get(service, '?')}")
    specs = sorted({line.spec for line in model.lines})
    if specs:
        index_rows.append("")
        for spec in specs:
            index_rows.append(f"{spec}   {profile.specs.get(spec, {}).get('description', '?')}")
    insulation = sorted({line.insulation for line in model.lines if line.insulation})
    if insulation:
        index_rows.append("")
        for code in insulation:
            index_rows.append(f"{code}   {profile.insulation.get(code, '?')}")
    note("\n".join(index_rows), left, y, 2.6)
    y -= 4.2 * len(index_rows) + 8.0
    note(
        "NOTES\nSymbols and codes shown are those used on this set.\n"
        "Line numbers per the line number key.",
        left,
        y,
        2.4,
    )

    # Columns 2 and 3: symbols, then abbreviations and instrument letters.
    keys = used_symbols(model, views)
    symbol_cols = [left + col_w, left + 2 * col_w]
    col = 0
    y_base = top - 18.0
    cell = 29.0
    row = 0
    for key in keys:
        if row >= 14:
            col += 1
            row = 0
        if col >= len(symbol_cols):
            note(
                f"{len(keys)} symbols do not fit on the legend sheet",
                left + col_w,
                y_base,
                2.4,
            )
            break
        x = symbol_cols[col]
        cy = y_base - row * cell
        native_row = native.get(key, {})
        bbox = native_row.get("bbox") or {
            "min_x": -10.0,
            "min_y": -10.0,
            "max_x": 10.0,
            "max_y": 10.0,
        }
        cx = x + 6.0 - bbox["min_x"]
        items.append(_symbol_item(key, cx, cy, len(items) + 1))
        note(_label(key).upper(), x + 48.0, cy - 1.0, 2.3)
        row += 1
    heading_y = y_base + 9.0
    note("SYMBOLS", left + col_w, heading_y, 3.2)

    # Abbreviations and instrument letters, beneath the symbols or in column 1.
    items_flat = [it for ln in model.lines for it in ln.items] + [
        it for e in model.equipment for n in e.nozzles for it in n.items
    ]
    pos = sorted({it.position for it in items_flat if isinstance(it, Item) and it.position})
    fails = sorted({it.fail for it in items_flat if isinstance(it, Item) and it.fail})
    first, succ = set(), set()
    tags = [i.tag for i in model.instruments] + [
        it.tag
        for it in items_flat
        if isinstance(it, Item) and it.tag and it.kind != "restriction_orifice"
    ]
    for tag in tags:
        parsed = parse_isa_tag(tag)
        if not parsed:
            continue
        first.add(parsed.letters[0])
        rest = parsed.letters[1:]
        if (rest[:1] in ISA_VARIABLE_MODIFIERS and parsed.letters[0] != "P") or (
            rest[:1] == "D" and parsed.letters[0] == "P"
        ):
            rest = rest[1:]
        succ.update(rest)
    code_rows = ["ABBREVIATIONS"]
    for key in pos:
        code_rows.append(f"{key}   {POSITIONS.get(key, key)}")
    for key in fails:
        code_rows.append(f"{key}   {FAILS.get(key, key)}")
    for key, value in OTHER.items():
        code_rows.append(f"{key}   {value}")
    code_rows.append("")
    code_rows.append("INSTRUMENT LETTERS")
    code_rows.append(
        "FIRST   "
        + ", ".join(f"{letter} {ISA_MEASURED.get(letter, '?')}" for letter in sorted(first))
    )
    code_rows.append(
        "THEN   "
        + ", ".join(f"{letter} {ISA_FUNCTIONS.get(letter, '?')}" for letter in sorted(succ))
    )
    code_x = symbol_cols[col] if col < len(symbol_cols) else left + col_w
    code_y = (y_base - row * cell) if col < len(symbol_cols) else y_base - 14 * cell
    note("\n".join(code_rows), code_x, max(code_y, 100.0), 2.3)

    first_sheet = model.sheets[0] if model.sheets else None
    revisions = []
    if first_sheet is not None:
        for revision in first_sheet.revisions:
            revisions.append(
                {
                    "rev": revision.rev,
                    "date": revision.date,
                    "note": revision.description,
                    "by": revision.by,
                    "checked": revision.checked,
                    "approved": revision.approved,
                }
            )
    latest = revisions[-1] if revisions else {}
    title_block = {
        "project": model.project,
        "title": "Legend and drawing index",
        "drawing_no": number,
        "revision": latest.get("rev", "0"),
        "scale": "NTS",
        "date": latest.get("date", ""),
        "sheet": f"{sheet_no} OF {sheet_count}",
        "designer": latest.get("by", ""),
        "checker": latest.get("checked", ""),
        "reviewer": "",
        "approver": latest.get("approved", ""),
        "revisions": revisions,
    }
    doc_attrs = {
        "azoth.design.project": model.project,
        "azoth.design.profile": model.profile,
        "azoth.design.legend": "true",
    }
    if model.holds:
        doc_attrs["azoth.design.holds"] = "\n".join(model.holds)
    return {
        "schema_version": 1,
        "id": number,
        "width": round(width, 3),
        "height": round(height, 3),
        "title_block": title_block,
        "items": items,
        "pipes": [],
        "lines": {},
        "relations": [],
        "actuations": [],
        "bubbles": [],
        "signals": [],
        "trips": [],
        "notes": notes,
        "doc_attrs": doc_attrs,
        "meta_attrs": {"azoth.legend": "true"},
    }
