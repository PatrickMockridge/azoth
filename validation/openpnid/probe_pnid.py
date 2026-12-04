"""Capture OpenPnID's answers at the pinned revision.

One probe, all the state the Rust port compares against: every symbol, every
authored sheet's native document and routed geometry, every edit command's
before/after document, and the DEXPI XML for the connected sheet.

The checkout is not vendored. Put it where `--root` says (or set
`OPENPNID_ROOT`), check out `PIN`, and run:

    PYTHONPATH=/tmp/openpnid-check python validation/openpnid/probe_pnid.py --all

The probe imports OpenPnID's own modules, so it runs against the same source
the Rust port reads. Persistent UUIDs are stripped from the captures: OpenPnID
mints a fresh identity for every object, and a comparison that included them
would fail on every run for no behavioural reason.

This file is not part of the Python package and is never imported by CI. The
committed captures are what CI reads.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
import pathlib
import re
import sys
import uuid
from dataclasses import asdict

PIN = "4dd152a4121948a25197cc0f0e1e157e7e2232b6"
DEFAULT_ROOT = pathlib.Path("/tmp/openpnid-check")
HERE = pathlib.Path(__file__).resolve().parent
CAPTURES = HERE / "captures"

#: Fields OpenPnID mints with `uuid.uuid4()`; their values are not behaviour.
VOLATILE = {"persistent_id"}


def _canonical(value):
    """A JSON value with the volatile identities removed and keys ordered."""
    if isinstance(value, dict):
        return {key: _canonical(item) for key, item in sorted(value.items()) if key not in VOLATILE}
    if isinstance(value, (list, tuple)):
        return [_canonical(item) for item in value]
    return value


def _write_json(path: pathlib.Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(_canonical(value), ensure_ascii=False, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )


def _import_openpnid(root: pathlib.Path):
    if not (root / "openpnid").is_dir():
        raise SystemExit(
            f"OpenPnID is not at {root}. Clone it and check out {PIN}; "
            "see validation/openpnid/README.md."
        )
    sys.path.insert(0, str(root))
    import openpnid.catalog as catalog
    import openpnid.dexpi_xml_write as dexpi_xml_write
    import openpnid.flow as flow
    import openpnid.model as model
    import openpnid.routing as routing
    import openpnid.shapes as shapes
    import openpnid.sheet as sheet
    import openpnid.tags as tags

    return {
        "catalog": catalog,
        "dexpi": dexpi_xml_write,
        "flow": flow,
        "model": model,
        "routing": routing,
        "shapes": shapes,
        "sheet": sheet,
        "tags": tags,
    }


def _symbol_capture(api) -> dict:
    library = api["shapes"].library()
    rows = []
    for key in sorted(library):
        symbol = library[key]
        geometry = [dict(prim) for prim in symbol.geometry]
        rows.append(
            {
                "key": symbol.key,
                "shape": symbol.shape,
                "element": symbol.element,
                "dexpi_class": symbol.dexpi_class,
                "kind": symbol.kind,
                "rdl": symbol.rdl,
                "iso_symbol": symbol.iso_symbol,
                "label": symbol.label,
                "role": symbol.role,
                "scale": symbol.scale,
                "datasheet": list(symbol.datasheet),
                "ports": [asdict(port) for port in symbol.ports],
                "geometry": geometry,
                "bbox": list(symbol.bbox()),
                "width": symbol.w,
                "height": symbol.h,
                "source": symbol.source,
                "todo": list(symbol.todo),
                "rdl_verified": symbol.rdl_verified,
                "piped": symbol.piped,
                "label_above": symbol.label_above,
                "geometry_sha256": hashlib.sha256(
                    json.dumps(geometry, sort_keys=True, ensure_ascii=False).encode()
                ).hexdigest(),
            }
        )
    return {"pin": PIN, "count": len(rows), "symbols": rows}


def _item_capture(api, item) -> dict:
    catalog = api["catalog"]
    spec = catalog.spec(item.dexpi_class)
    local = list(spec.bbox())
    corners = [
        api["shapes"].place_point(x, y, item.rotation, item.mirrored)
        for x in (local[0], local[2])
        for y in (local[1], local[3])
    ]
    xs = [item.x + point[0] for point in corners]
    ys = [item.y + point[1] for point in corners]
    return {
        "id": item.id,
        "dexpi_class": item.dexpi_class,
        "kind": item.kind,
        "x": item.x,
        "y": item.y,
        "tag": item.tag,
        "rotation": item.rotation,
        "mirrored": item.mirrored,
        "attrs": dict(item.attrs),
        "chambers": dict(item.chambers),
        "bbox": [min(xs), min(ys), max(xs), max(ys)],
        "ports": [
            {
                **asdict(port),
                "at": list(item.xy(port)),
                "angle": item.port_angle(port),
            }
            for port in item.ports
        ],
    }


def _pipe_capture(drawing, pipe) -> dict:
    return {
        "id": pipe.id,
        "from_item": pipe.from_item,
        "from_port": pipe.from_port,
        "to_item": pipe.to_item,
        "to_port": pipe.to_port,
        "line_number": pipe.line_number,
        "fluid_code": pipe.fluid_code,
        "dn": pipe.dn,
        "piping_class": pipe.piping_class,
        "insulation": pipe.insulation,
        "slope": pipe.slope,
        "material": pipe.material,
        "design_p": pipe.design_p,
        "design_t": pipe.design_t,
        "line": pipe.line,
        "inferred_end": pipe.inferred_end,
        "route_points": pipe.route_points,
        "route_anchor": pipe.route_anchor,
        "attrs": dict(pipe.attrs),
        "ends": [list(point) for point in drawing.endpoints(pipe)],
        "route": [list(point) for point in drawing.route(pipe)],
    }


def _sheet_capture(api, name: str, drawing) -> dict:
    return {
        "name": name,
        "pin": PIN,
        "document": drawing.to_dict(),
        "items": [_item_capture(api, item) for item in drawing.items],
        "pipes": [_pipe_capture(drawing, pipe) for pipe in drawing.pipes],
        "routes": {
            pipe.id: [list(point) for point in drawing.route(pipe)] for pipe in drawing.pipes
        },
        "issues": drawing.issues(),
        "obstacles": [asdict(obstacle) for obstacle in drawing._obstacles()],
    }


def _flow_capture(api, drawing) -> dict:
    """The flow analysis and the alignment it drives, around the same sheet."""
    flow = api["flow"]
    before = _sheet_capture(api, "flow", drawing)
    inferred, unknown = flow.infer(copy.deepcopy(drawing))
    against = flow.against_flow(drawing)
    backwards = flow.backwards(drawing)
    turned = drawing.align_to_flow()
    after = _sheet_capture(api, "flow", drawing)
    return {
        "name": "flow",
        "pin": PIN,
        "before": before,
        "infer": {
            "flow": {key: value for key, value in sorted(inferred.items())},
            "unknown": sorted(unknown),
        },
        "against_flow": against,
        "backwards": backwards,
        "turned": turned,
        "after": after,
    }


def _blank(api) -> object:
    model = api["model"]
    return model.Drawing(drawing_no="PID-101", width=420.0, height=297.0)


def sheet_blank(api):
    return _blank(api)


def sheet_place(api):
    drawing = _blank(api)
    drawing.place("CentrifugalPump", 100.0, 150.0, tag="P-101")
    drawing.place("BallValve", 160.0, 150.0, tag="XV-101")
    drawing.place("Tank", 240.0, 150.0, tag="T-101")
    return drawing


def sheet_rotate_mirror(api):
    drawing = _blank(api)
    pump = drawing.place("CentrifugalPump", 100.0, 150.0, tag="P-101")
    drawing.rotate(pump.id, 90.0)
    tank = drawing.place("Tank", 240.0, 150.0, tag="T-101")
    tank.mirrored = True
    valve = drawing.place("GlobeValve", 160.0, 200.0, tag="FV-101")
    drawing.rotate(valve.id, 180.0)
    valve.mirrored = True
    return drawing


def sheet_connect(api):
    drawing = _blank(api)
    model = api["model"]
    pump = drawing.place("CentrifugalPump", 100.0, 150.0, tag="P-101")
    valve = drawing.place("BallValve", 160.0, 150.0, tag="XV-101")
    tank = drawing.place("Tank", 240.0, 150.0, tag="T-101")
    drawing.connect(
        pump.id,
        "discharge",
        valve.id,
        "in",
        line_number="L-101",
        fluid_code="P",
        dn="DN50",
        piping_class="A1A",
        follow_flow=True,
    )
    drawing.connect(
        valve.id,
        "out",
        tank.id,
        "in",
        line_number="L-101",
        fluid_code="P",
        dn="DN50",
        piping_class="A1A",
        follow_flow=True,
    )
    drawing.lines["L-101"] = model.LineSpec(
        attrs={
            "LineNumber": "L-101",
            "FluidCode": "P",
            "PipingClassCode": "A1A",
            "NominalDiameterRepresentation": "DN50",
        }
    )
    return drawing


def sheet_insert(api):
    drawing = sheet_connect(api)
    pipe = drawing.pipes[0]
    drawing.insert_on_pipe(pipe.id, "BallValve", 130.0, 150.0, tag="XV-102")
    return drawing


def sheet_branch(api):
    drawing = sheet_connect(api)
    tee, free = drawing.branch_from_pipe(drawing.pipes[0].id, 130.0, 150.0, tag="TEE-101")
    branch = drawing.place("BallValve", 130.0, 210.0, tag="XV-103")
    ports = sorted(free, key=lambda name: tee.xy(tee.port(name))[1], reverse=True)
    drawing.connect(
        tee.id,
        ports[0],
        branch.id,
        "in",
        line_number="L-102",
        fluid_code="P",
        dn="DN50",
        piping_class="A1A",
        follow_flow=True,
    )
    return drawing


def sheet_route(api):
    drawing = _blank(api)
    pump = drawing.place("CentrifugalPump", 60.0, 150.0, tag="P-101")
    drawing.place("Tank", 210.0, 150.0, tag="T-102")
    tank = drawing.place("Tank", 360.0, 150.0, tag="T-101")
    drawing.connect(
        pump.id,
        "discharge",
        tank.id,
        "in",
        line_number="L-201",
        fluid_code="P",
        dn="DN80",
        piping_class="A1A",
        follow_flow=True,
    )
    return drawing


def sheet_flow(api):
    drawing = _blank(api)
    drawing.place("CentrifugalPump", 80.0, 150.0, tag="P-101")
    drawing.place("SwingCheckValve", 160.0, 150.0, tag="CV-101")
    drawing.place("Tank", 260.0, 150.0, tag="T-101")
    pump, check, tank = drawing.items
    drawing.connect(pump.id, "discharge", check.id, "out", line_number="L-301", follow_flow=False)
    drawing.connect(check.id, "in", tank.id, "in", line_number="L-301", follow_flow=False)
    return drawing


SHEETS = {
    "blank": sheet_blank,
    "place": sheet_place,
    "rotate_mirror": sheet_rotate_mirror,
    "connect": sheet_connect,
    "insert": sheet_insert,
    "branch": sheet_branch,
    "route": sheet_route,
    "flow": sheet_flow,
}


def _command_capture(api) -> list[dict]:
    """Each command as the model answers it, with the server's own wrappers.

    The server adds tag allocation, duplicate-tag refusal, snapping and the
    mirror toggle; these helpers are that wrapper, not a second behaviour.
    """
    tags = api["tags"]
    rows: list[dict] = []

    def run(name: str, base, change):
        drawing = copy.deepcopy(base)
        before = _sheet_capture(api, name, drawing)
        outcome = change(drawing)
        rows.append(
            {
                "name": name,
                "before": before,
                "after": _sheet_capture(api, name, drawing),
                "outcome": outcome,
            }
        )

    base = sheet_place(api)

    def place(drawing):
        tag = tags.next_tag(drawing, "BallValve")
        item = drawing.place("BallValve", 300.0, 100.0, tag=tag)
        return {"placed": item.id, "tag": tag}

    run("place", base, place)

    def move(drawing):
        item = drawing.items[0]
        drawing.move(item.id, 110.0, 160.0)
        return {"moved": item.id}

    run("move", base, move)

    def rotate(drawing):
        item = drawing.items[0]
        drawing.rotate(item.id, 90.0)
        return {"turned": [item.id]}

    run("rotate", base, rotate)

    def mirror(drawing):
        item = drawing.items[0]
        item.mirrored = not item.mirrored
        return {"mirrored": item.id, "state": item.mirrored}

    run("mirror", base, mirror)

    def delete(drawing):
        item = drawing.items[1]
        return drawing.remove(item.id)

    run("delete", base, delete)

    def duplicate(drawing):
        return {"placed": drawing.duplicate([drawing.items[0].id])}

    run("duplicate", base, duplicate)

    def update(drawing):
        item = drawing.items[0]
        drawing.update_item(item.id, tag="P-201")
        return {"updated": item.id, "tag": item.tag}

    run("update_item", base, update)

    def batch(drawing):
        pump, valve, _ = drawing.items
        drawing.apply_batch(
            [
                {"kind": "item", "id": pump.id, "set": {"tag": "P-101", "Service": "crude"}},
                {"kind": "item", "id": valve.id, "set": {"tag": "XV-101", "Service": "crude"}},
            ]
        )
        return {"changed": [pump.id, valve.id]}

    run("batch", base, batch)

    def tags_refused(drawing):
        tag = "P-101"
        if tags.taken(drawing, tag):
            return {"refused": f"位号 {tag} 图上已经有了"}
        drawing.place("BallValve", 300.0, 100.0, tag=tag)
        return {"refused": None}

    run("duplicate_tag", base, tags_refused)

    def move_many(drawing):
        ids = [drawing.items[0].id, drawing.items[1].id]
        drawing.move_many(ids, 10.0, -5.0)
        return {"moved": ids}

    run("move_many", base, move_many)

    def delete_many(drawing):
        ids = [drawing.items[0].id, drawing.items[1].id]
        drawing.remove_many(ids)
        return {"removed": ids}

    run("delete_many", base, delete_many)

    def add_nozzle(drawing):
        item = drawing.items[0]
        drawing.add_nozzle(item.id, "n1", "north", 0.0, 10.0)
        return {"item": item.id, "port": "n1"}

    run("add_nozzle", base, add_nozzle)

    def remove_nozzle(drawing):
        item = drawing.items[0]
        drawing.add_nozzle(item.id, "n1", "north", 0.0, 10.0)
        drawing.remove_nozzle(item.id, "n1")
        return {"item": item.id, "port": "n1"}

    run("remove_nozzle", base, remove_nozzle)

    connected = sheet_connect(api)

    def insert(drawing):
        item, rest = drawing.insert_on_pipe(drawing.pipes[0].id, "BallValve", 130.0, 150.0)
        return {"placed": item.id, "rest": rest.id}

    run("insert_on_pipe", connected, insert)

    def branch(drawing):
        tee, free = drawing.branch_from_pipe(drawing.pipes[0].id, 130.0, 150.0)
        return {"placed": tee.id, "ports": free}

    run("branch", connected, branch)

    def set_route(drawing):
        pipe = drawing.pipes[0]
        pipe.route_points = [(100.0, 150.0), (130.0, 180.0), (160.0, 150.0)]
        pipe.route_anchor = drawing.endpoints(pipe)
        return {"pinned": pipe.id, "route": [list(point) for point in drawing.route(pipe)]}

    run("set_route", connected, set_route)

    def update_pipe(drawing):
        pipe = drawing.pipes[0]
        drawing.update_pipe(pipe.id, dn="DN80", fluid_code="PG")
        return {"pipe": pipe.id, "dn": pipe.dn, "fluid_code": pipe.fluid_code}

    run("update_pipe", connected, update_pipe)

    def reverse(drawing):
        return {"turned": drawing.reverse(drawing.pipes[0].id)}

    run("reverse", connected, reverse)

    flow_base = sheet_flow(api)

    def align_flow(drawing):
        return {"turned": drawing.align_to_flow()}

    run("align_flow", flow_base, align_flow)

    def pull_in(drawing):
        drawing.items[0].x = -50.0
        drawing.items[0].y = -50.0
        moved = drawing.pull_onto_sheet()
        return {"pulled": moved}

    run("pull_in", base, pull_in)

    def title_block(drawing):
        drawing.set_title_block(title="Test sheet", drawing_no="PID-201", revision="A")
        return {"drawing_no": drawing.drawing_no}

    run("set_title_block", base, title_block)

    return rows


UUID = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")


def _stable_xml(xml: str) -> str:
    """Replace minted identities and the export clock with stable stand-ins.

    The export is otherwise byte-identical between runs; the UUIDs OpenPnID
    mints and `ExportDateTime` are the two volatile fields. A deterministic
    UUID keeps the document schema-valid while making the capture stable.
    """
    seen: dict[str, str] = {}

    def replace_uuid(match: re.Match[str]) -> str:
        value = match.group(0)
        if value not in seen:
            seen[value] = str(uuid.UUID(int=len(seen) + 1))
        return seen[value]

    xml = UUID.sub(replace_uuid, xml)
    return re.sub(
        r'(<Data property="ExportDateTime">\s*<DateTime>).*?(</DateTime>)',
        r"\g<1>1970-01-01T00:00:00\g<2>",
        xml,
        flags=re.DOTALL,
    )


def _dexpi_capture(api, output: pathlib.Path) -> dict:
    drawing = sheet_connect(api)
    _, report = api["dexpi"].build(drawing)
    xml = _stable_xml(api["dexpi"].dumps(drawing))
    output.mkdir(parents=True, exist_ok=True)
    (output / "sheet_connect.xml").write_text(xml, encoding="utf-8")
    return {
        "pin": PIN,
        "sheet": "connect",
        "xml_sha256": hashlib.sha256(xml.encode()).hexdigest(),
        "written": report.written,
        "dropped": report.dropped,
        "stand_ins": report.stand_ins,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=pathlib.Path,
        default=pathlib.Path(os.environ.get("OPENPNID_ROOT", DEFAULT_ROOT)),
    )
    parser.add_argument("--out", type=pathlib.Path, default=CAPTURES)
    parser.add_argument("--symbols", action="store_true")
    parser.add_argument("--sheets", action="store_true")
    parser.add_argument("--commands", action="store_true")
    parser.add_argument("--dexpi", action="store_true")
    parser.add_argument("--all", action="store_true")
    args = parser.parse_args()
    if not any((args.symbols, args.sheets, args.commands, args.dexpi, args.all)):
        args.all = True
    api = _import_openpnid(args.root)
    args.out.mkdir(parents=True, exist_ok=True)

    if args.all or args.symbols:
        _write_json(args.out / "symbols.json", _symbol_capture(api))
    if args.all or args.sheets:
        for name, build in SHEETS.items():
            drawing = build(api)
            capture = (
                _flow_capture(api, drawing)
                if name == "flow"
                else _sheet_capture(api, name, drawing)
            )
            _write_json(args.out / f"sheet_{name}.json", capture)
    if args.all or args.commands:
        _write_json(args.out / "commands.json", _command_capture(api))
    if args.all or args.dexpi:
        _write_json(args.out / "dexpi_report.json", _dexpi_capture(api, args.out / "dexpi"))
    print(f"captures written to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
