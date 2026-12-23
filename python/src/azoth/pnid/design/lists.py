"""The lists that go with a P&ID set, generated from the same design model.

Adapted from ``pidgen/lists.py`` (MIT, Scott Duncan, AI-PID-Generator at
commit 758c26caaf34462b3e79640b3771fe61bd506e89). The canonical output is
TOML; the CSV files are derived deliverables.

- Equipment list: tag, service, type, size, design conditions, material,
  driver, contents and sheet.
- Line list: line number, service, class, insulation, fluid, phase, hazards,
  ends, sheets and notes.
- Instrument index: tag, measured variable, functions, location, SIS, alarms,
  service, mounting, loop, interlock and sheet.
- Valve and specialty item list: every valve, check valve, control valve,
  relief device, strainer, trap, blind, orifice and flow element.
- Off-page connector list: each pair with both drawings and zones.
"""

from __future__ import annotations

import csv
from pathlib import Path

from .isa import ISA_FUNCTIONS, ISA_MEASURED, parse_isa_tag
from .model import Item, PidModel, status_of
from .profile import Profile, format_size
from .sheets import SheetView, split

VALVE_KINDS = {
    "valve",
    "check_valve",
    "control_valve",
    "psv",
    "rupture_disc",
    "steam_trap",
    "strainer",
    "blind",
    "restriction_orifice",
    "flow_element",
    "sight_glass",
    "flame_arrester",
    "expansion_joint",
    "hose_connection",
}

HEADERS: dict[str, list[str]] = {
    "equipment": [
        "Tag",
        "Service",
        "Type",
        "Size / capacity",
        "Design pressure (barg)",
        "Design temperature (°C)",
        "Material",
        "Driver",
        "Contents",
        "Sheet",
        "Status",
        "Origin",
    ],
    "line": [
        "Line number",
        "Sequence",
        "Size (in)",
        "Service",
        "Service description",
        "Piping class",
        "Insulation",
        "Fluid",
        "Phase",
        "Hazards",
        "From",
        "To",
        "Sheets",
        "Notes",
        "Status",
        "Origin",
    ],
    "instrument": [
        "Tag",
        "Measured variable",
        "Functions",
        "Location",
        "SIS",
        "Alarms",
        "Service",
        "Mounted on",
        "Loop",
        "Interlock",
        "Sheet",
    ],
    "valve": [
        "Tag or id",
        "Kind",
        "Body / type",
        "Size (in)",
        "Role",
        "Normal position",
        "Fail position",
        "SIS",
        "On",
        "Origin",
        "Status",
        "Sheet",
    ],
    "connector": [
        "Connector",
        "Kind",
        "Line number",
        "TO sheet",
        "TO zone",
        "FROM sheet",
        "FROM zone",
        "Leaving towards",
        "Arriving from",
    ],
}

FIELDS: dict[str, list[str]] = {
    "equipment": [
        "tag",
        "service",
        "type",
        "size",
        "design_pressure_barg",
        "design_temperature_c",
        "material",
        "driver",
        "contents",
        "sheet",
        "status",
        "origin",
    ],
    "line": [
        "line_number",
        "sequence",
        "size_in",
        "service",
        "service_description",
        "piping_class",
        "insulation",
        "fluid",
        "phase",
        "hazards",
        "from",
        "to",
        "sheets",
        "notes",
        "status",
        "origin",
    ],
    "instrument": [
        "tag",
        "measured_variable",
        "functions",
        "location",
        "sis",
        "alarms",
        "service",
        "mounted_on",
        "loop",
        "interlock",
        "sheet",
    ],
    "valve": [
        "tag_or_id",
        "kind",
        "body_or_type",
        "size_in",
        "role",
        "normal_position",
        "fail_position",
        "sis",
        "on",
        "origin",
        "status",
        "sheet",
    ],
    "connector": [
        "connector",
        "kind",
        "line_number",
        "to_sheet",
        "to_zone",
        "from_sheet",
        "from_zone",
        "leaving_towards",
        "arriving_from",
    ],
}


def _sheet_maps(views: list[SheetView]):
    eq, inst, line = {}, {}, {}
    for view in views:
        for e in view.model.equipment:
            eq[e.tag] = view.number
        for i in view.model.instruments:
            inst.setdefault(i.tag, view.number)
        for ln in view.model.lines:
            line.setdefault(ln.seq, [])
            if view.number not in line[ln.seq]:
                line[ln.seq].append(view.number)
    return eq, inst, line


def _end_text(ep: str) -> str:
    kind, _, rest = ep.partition(":")
    if kind == "bl":
        return f"battery limit: {rest}"
    if kind == "utility":
        return f"utility: {rest}"
    if kind == "open":
        return f"open: {rest}"
    if kind == "tee":
        return f"tee {rest}"
    if kind == "offpage":
        return f"off-page {rest}"
    return f"{kind} nozzle {rest}"


def equipment_rows(model: PidModel, eq_sheet) -> list[dict]:
    fluids = {f.id: f.name for f in model.fluids}
    return [
        {
            "tag": e.tag,
            "service": e.name,
            "type": e.kind,
            "size": e.size or "",
            "design_pressure_barg": e.design_p_barg,
            "design_temperature_c": e.design_t_c,
            "material": e.material or "",
            "driver": e.driver or "",
            "contents": fluids.get(e.contents, e.contents or ""),
            "sheet": eq_sheet.get(e.tag, ""),
            "status": status_of(e),
            "origin": e.origin or "",
        }
        for e in model.equipment
    ]


def line_rows(model: PidModel, profile: Profile, line_sheets) -> list[dict]:
    fluids = {f.id: f for f in model.fluids}
    rows = []
    for ln in model.lines:
        f = fluids.get(ln.fluid)
        rows.append(
            {
                "line_number": profile.line_number(ln),
                "sequence": ln.seq,
                "size_in": format_size(ln.size),
                "service": ln.service,
                "service_description": profile.services.get(ln.service, ""),
                "piping_class": ln.spec,
                "insulation": ln.insulation or "",
                "fluid": f.name if f else ln.fluid,
                "phase": f.phase if f else "",
                "hazards": ", ".join(f.hazards) if f else "",
                "from": _end_text(ln.from_),
                "to": _end_text(ln.to),
                "sheets": ", ".join(line_sheets.get(ln.seq, [])),
                "notes": "; ".join(ln.notes),
                "status": status_of(ln),
                "origin": ln.origin or "",
            }
        )
    return rows


def _mounting(model: PidModel) -> dict[str, str]:
    out = {}
    for ln in model.lines:
        for it in ln.items:
            if isinstance(it, Item) and it.tag and it.kind in ("tap", "thermowell"):
                out[it.tag] = f"line {ln.seq}"
            if isinstance(it, Item) and it.tag and it.kind == "flow_element":
                out[it.tag.replace("FE", "FT", 1)] = f"line {ln.seq} ({it.tag})"
    for e in model.equipment:
        for nozzle in e.nozzles:
            for it in nozzle.items:
                if it.tag:
                    out[it.tag] = f"{e.tag} nozzle {nozzle.id}"
    return out


def instrument_rows(model: PidModel, inst_sheet) -> list[dict]:
    mount = _mounting(model)
    loops: dict[str, list[str]] = {}
    for lp in model.loops:
        for tag in [lp.measurement, lp.controller, *lp.final]:
            loops.setdefault(tag, []).append(lp.id)
    trips: dict[str, list[str]] = {}
    for il in model.interlocks:
        for tag in [*il.causes, *il.effects]:
            trips.setdefault(tag, []).append(il.id)
    rows = []
    for i in model.instruments:
        parsed = parse_isa_tag(i.tag)
        first = ISA_MEASURED.get(parsed.letters[0], "") if parsed else ""
        funcs = ", ".join(ISA_FUNCTIONS.get(c, c) for c in (parsed.letters[1:] if parsed else ""))
        rows.append(
            {
                "tag": i.tag,
                "measured_variable": first,
                "functions": funcs,
                "location": i.location,
                "sis": "yes" if i.sis else "",
                "alarms": " ".join(i.alarms),
                "service": i.service or "",
                "mounted_on": mount.get(i.tag, ""),
                "loop": ", ".join(loops.get(i.tag, [])),
                "interlock": ", ".join(trips.get(i.tag, [])),
                "sheet": inst_sheet.get(i.tag, ""),
            }
        )
    return rows


def valve_rows(model: PidModel, line_sheets) -> list[dict]:
    rows = []

    def add(it: Item, where: str, size: float | None, sheet: str) -> None:
        ident = it.tag or it.id or f"{where}/{it.kind}"
        sz = it.size if it.size else (size if it.in_path else None)
        if it.kind != "tap":
            rows.append(
                {
                    "tag_or_id": ident,
                    "kind": it.kind.replace("_", " "),
                    "body_or_type": it.type or "",
                    "size_in": format_size(sz) if sz else "",
                    "role": it.role or "",
                    "normal_position": it.position or "",
                    "fail_position": it.fail or "",
                    "sis": "yes" if it.sis else "",
                    "on": where,
                    "origin": it.origin or "",
                    "status": status_of(it),
                    "sheet": sheet,
                }
            )
        elif it.root:
            rows.append(
                {
                    "tag_or_id": f"{it.tag} root",
                    "kind": "valve",
                    "body_or_type": it.root,
                    "size_in": "",
                    "role": "root",
                    "normal_position": "",
                    "fail_position": "",
                    "sis": "",
                    "on": where,
                    "origin": it.origin or "",
                    "status": status_of(it),
                    "sheet": sheet,
                }
            )

    for ln in model.lines:
        sheet = ", ".join(line_sheets.get(ln.seq, []))
        for it in ln.items:
            if not isinstance(it, Item):
                continue
            if it.kind in VALVE_KINDS or (it.kind == "tap" and it.root):
                add(it, f"line {ln.seq}", ln.size, sheet)
    for e in model.equipment:
        for nozzle in e.nozzles:
            for it in nozzle.items:
                if it.kind in VALVE_KINDS or (it.kind == "tap" and it.root):
                    add(it, f"{e.tag} {nozzle.id}", nozzle.size, "")
    return rows


def connector_rows(views: list[SheetView]) -> list[dict]:
    pairs: dict[str, dict] = {}
    for view in views:
        for c in view.connectors:
            pairs.setdefault(c.id, {"kind": c.kind})[c.which] = c
    rows = []
    for cid, pair in sorted(pairs.items()):
        to, fr = pair.get("to"), pair.get("from")
        rows.append(
            {
                "connector": cid,
                "kind": pair["kind"],
                "line_number": (to or fr).line_number or "",
                "to_sheet": to.sheet if to else "",
                "to_zone": (to.zone or "") if to else "",
                "from_sheet": fr.sheet if fr else "",
                "from_zone": (fr.zone or "") if fr else "",
                "leaving_towards": to.remote if to else "",
                "arriving_from": fr.remote if fr else "",
            }
        )
    return rows


def build_lists(
    model: PidModel, profile: Profile | None = None, views: list[SheetView] | None = None
) -> dict[str, list[dict]]:
    profile = profile or Profile.load(model.profile)
    if views is None:
        views = split(model, profile)
        from .project import fill_connector_zones

        fill_connector_zones(views, profile)
    eq_sheet, inst_sheet, line_sheets = _sheet_maps(views)
    return {
        "equipment": equipment_rows(model, eq_sheet),
        "line": line_rows(model, profile, line_sheets),
        "instrument": instrument_rows(model, inst_sheet),
        "valve": valve_rows(model, line_sheets),
        "connector": connector_rows(views),
    }


def lists_document(model: PidModel, tables: dict[str, list[dict]]) -> dict:
    return {
        "schema_version": 1,
        "project": model.project,
        "title": model.title,
        **{name: rows for name, rows in tables.items()},
    }


CSV_NAMES = {
    "equipment": "equipment-list.csv",
    "line": "line-list.csv",
    "instrument": "instrument-index.csv",
    "valve": "valve-list.csv",
    "connector": "connector-list.csv",
}


def write_csv(
    tables: dict[str, list[dict]],
    out_dir: Path,
) -> list[Path]:
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    written = []
    for name, rows in tables.items():
        path = out_dir / CSV_NAMES[name]
        with path.open("w", newline="", encoding="utf-8-sig") as handle:
            writer = csv.writer(handle)
            writer.writerow(HEADERS[name])
            for row in rows:
                writer.writerow(
                    [
                        row.get(field, "") if row.get(field) is not None else ""
                        for field in FIELDS[name]
                    ]
                )
        written.append(path)
    return written
