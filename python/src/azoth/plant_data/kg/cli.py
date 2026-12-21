"""`python -m azoth.plant_data.kg`: build and query a P&ID knowledge graph.

Commands:
    probe PDF --work DIR [--pages 47-60] [--plant-name NAME]
    render WORK [--pages ...] [--rotation 90]
    hints WORK [--pages ...] [--no-ocr]
    crop WORK --page N --bbox X0 Y0 X1 Y1
    build WORK [--out DIR]
    from-native DRAWING_OR_SET --out DIR [--plant-name NAME]
    query KG stats|describe|upstream|downstream|path|loops|loop|instruments|sql ...
    eval KG GOLD.toml

Canonical data is TOML: ``manifest.toml``, ``extract/page_NN.toml``,
``hints/page_NN.toml``, ``graph.toml`` and the gold file. ``graph.sqlite``,
``summary.md`` and ``qa_report.md`` are derived outputs.
"""

from __future__ import annotations

import argparse
import json
import re
import sqlite3
import sys
import tomllib
from pathlib import Path
from typing import Any

from azoth._toml import dumps as toml_dumps

from . import ocr
from .build import BuildError, build_graph, load_extractions
from .isa import normalize_tag
from .loops import point_label, sensed_points
from .models import KnowledgeGraph
from .native import native_pages
from .qa import run_qa, write_report
from .store import Graph, write_sqlite
from .summary import write_summary

OVERVIEW_LONG_EDGE = 1568
BLANK_INK = 0.0002
PREVIEW_EDGE = 2400
TARGET_TEXT_BOX = 32
MIN_EDGE, MAX_EDGE = 3000, 8000
DEFAULT_VECTOR_EDGE, DEFAULT_RASTER_EDGE = 5000, 4000


def _write(path: Path, document: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(toml_dumps(document), encoding="utf-8", newline="\n")


def _read(path: Path) -> dict[str, Any]:
    return tomllib.loads(path.read_text(encoding="utf-8")) if path.is_file() else {}


def parse_pages(spec: str | None, n: int, default: list[int] | None = None) -> list[int]:
    if not spec:
        return [p for p in default if 1 <= p <= n] if default else list(range(1, n + 1))
    out: list[int] = []
    for part in spec.split(","):
        if "-" in part:
            first, last = part.split("-")
            out.extend(range(int(first), int(last) + 1))
        else:
            out.append(int(part))
    return [p for p in out if 1 <= p <= n]


def _write_graph(
    kg: KnowledgeGraph,
    out: Path,
    work_dir: Path | None,
) -> int:
    sev: dict[str, int] = {}
    for issue in kg.issues:
        sev[issue["severity"]] = sev.get(issue["severity"], 0) + 1
    kg.stats["issues_by_severity"] = sev
    out.mkdir(parents=True, exist_ok=True)
    (out / "graph.toml").write_text(kg.to_toml(), encoding="utf-8", newline="\n")
    write_sqlite(kg, out / "graph.sqlite")
    (out / "summary.md").write_text(write_summary(kg), encoding="utf-8", newline="\n")
    write_report(kg, kg.issues, out / "qa_report.md", work_dir)
    print(f"{kg.plant.name}: {kg.stats['nodes']} nodes, {kg.stats['edges']} edges -> {out}")
    print("  nodes: " + ", ".join(f"{k} {v}" for k, v in kg.stats["nodes_by_type"].items()))
    print("  edges: " + ", ".join(f"{k} {v}" for k, v in kg.stats["edges_by_type"].items()))
    if kg.stats.get("loops_by_type"):
        print("  loops: " + ", ".join(f"{k} {v}" for k, v in kg.stats["loops_by_type"].items()))
    print(
        f"  issues: {sev.get('error', 0)} errors, {sev.get('warning', 0)} warnings, "
        f"{sev.get('info', 0)} info (see qa_report.md)"
    )
    return 1 if sev.get("error") else 0


def command_probe(args: argparse.Namespace) -> int:
    from .pdf import probe_pdf

    if not args.pdf.exists():
        print(f"error: {args.pdf} not found", file=sys.stderr)
        return 2
    name = args.plant_name or args.pdf.stem
    plant_id = args.plant_id or re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
    probes = probe_pdf(str(args.pdf))
    args.work.mkdir(parents=True, exist_ok=True)
    manifest_path = args.work / "manifest.toml"
    old = _read(manifest_path)
    previous = {entry["page"]: entry for entry in old.get("page", [])}
    pages = []
    for probe in probes:
        entry = {k: v for k, v in probe.to_dict().items() if v is not None}
        if previous.get(probe.page, {}).get("rotation") is not None:
            entry["rotation"] = previous[probe.page]["rotation"]
            entry["rotation_source"] = previous[probe.page].get("rotation_source")
        pages.append(entry)
    selected = parse_pages(args.pages, len(probes)) if args.pages else None
    if args.pages and not selected:
        print(
            f"error: --pages {args.pages} selects no page of a {len(probes)}-page PDF",
            file=sys.stderr,
        )
        return 2
    manifest: dict[str, Any] = {
        "schema_version": 1,
        "source_pdf": str(args.pdf.resolve()),
        "plant_id": plant_id,
        "plant_name": name,
        "page": pages,
    }
    if selected:
        manifest["selected_pages"] = selected
    _write(manifest_path, manifest)
    shown = [p for p in probes if not selected or p.page in selected]
    print(f"{args.pdf.name}: {len(probes)} pages -> {manifest_path}")
    if selected:
        print(f"using {len(selected)} selected pages: {args.pages}")
    print(f"{'page':>4}  {'class':<17} {'chars':>6} {'paths':>6} {'img cov':>7}  notes")
    for p in shown:
        print(
            f"{p.page:>4}  {p.page_class:<17} {p.text_chars:>6} {p.path_objects:>6} "
            f"{p.max_image_coverage:>7.2f}  {'; '.join(p.notes)}"
        )
    return 0


def _cores(tiles, key_lo, key_hi, total):
    spans = sorted({(t["px"][key_lo], t["px"][key_hi]) for t in tiles})
    cores = {}
    for i, (lo, hi) in enumerate(spans):
        c_lo = 0 if i == 0 else (spans[i - 1][1] + lo) / 2
        c_hi = total if i == len(spans) - 1 else (hi + spans[i + 1][0]) / 2
        cores[i + 1] = (c_lo, c_hi)
    return cores


def _draw_grid(overview, tiles, scale, width, height):
    from PIL import ImageDraw, ImageFont

    img = overview.convert("RGB")
    draw = ImageDraw.Draw(img)
    try:
        font = ImageFont.truetype("arial.ttf", 22)
    except OSError:
        font = ImageFont.load_default()
    xs = _cores(tiles, 0, 2, width)
    ys = _cores(tiles, 1, 3, height)
    for tile in tiles:
        x0, x1 = xs[tile["col"]]
        y0, y1 = ys[tile["row"]]
        x0, y0, x1, y1 = (round(v * scale) for v in (x0, y0, x1, y1))
        colour = (170, 170, 170) if tile.get("blank") else (220, 30, 30)
        draw.rectangle([x0, y0, x1, y1], outline=colour, width=1)
        draw.text((x0 + 5, y0 + 3), tile["name"], fill=colour, font=font)
    return img


def command_render(args: argparse.Namespace) -> int:
    from PIL import Image

    from .pdf import ink_fraction, render_page, tile_grid

    manifest_path = args.work / "manifest.toml"
    manifest = _read(manifest_path)
    pdf = manifest["source_pdf"]
    pages = parse_pages(args.pages, len(manifest["page"]), manifest.get("selected_pages"))
    can_ocr = ocr.available()
    if not can_ocr and not args.no_auto_rotate and args.rotation is None:
        print(f"note: {ocr.maybe_import_error()}")
    for page_no in pages:
        info = manifest["page"][page_no - 1]
        cls = info["page_class"]
        if cls == "blank":
            print(f"page {page_no}: blank, skipped")
            continue
        rotation = info.get("rotation")
        text_box = None
        if args.rotation is not None:
            rotation, info["rotation_source"] = args.rotation, "user"
        if can_ocr and ((rotation is None and not args.no_auto_rotate) or args.long_edge is None):
            preview = render_page(
                pdf,
                page_no,
                cls,
                0,
                vector_long_edge=PREVIEW_EDGE,
                raster_long_edge=PREVIEW_EDGE,
            )
            if rotation is None and not args.no_auto_rotate:
                rotation, scores, text_box = ocr.detect_rotation(preview)
                info["rotation_source"], info["rotation_scores"] = "ocr", scores
            else:
                _, _, text_box = ocr.detect_rotation(preview, rotations=(rotation or 0,))
            if text_box:
                text_box = text_box / max(preview.size)
        if rotation is None:
            rotation, info["rotation_source"] = 0, "default (unverified)"
        info["rotation"] = rotation
        long_edge = args.long_edge
        if long_edge is None and text_box:
            long_edge = round(TARGET_TEXT_BOX / text_box)
            long_edge = max(MIN_EDGE, min(MAX_EDGE, long_edge))
            info["text_box_fraction"] = round(text_box, 5)
        img = render_page(
            pdf,
            page_no,
            cls,
            rotation,
            vector_long_edge=long_edge or DEFAULT_VECTOR_EDGE,
            raster_long_edge=long_edge or DEFAULT_RASTER_EDGE,
        )
        out = args.work / "pages" / f"page_{page_no:02d}"
        (out / "tiles").mkdir(parents=True, exist_ok=True)
        for old in (out / "tiles").glob("*.png"):
            old.unlink()
        img.save(out / "page.png")
        tiles = tile_grid(img.width, img.height, args.tile, args.overlap)
        for tile in tiles:
            crop = img.crop(tuple(tile["px"]))
            tile["ink"] = round(ink_fraction(crop), 5)
            tile["blank"] = tile["ink"] < BLANK_INK
            crop.save(out / "tiles" / f"{tile['name']}.png")
        scale = OVERVIEW_LONG_EDGE / max(img.size)
        overview = img.resize((round(img.width * scale), round(img.height * scale)), Image.LANCZOS)
        overview.save(out / "overview.png")
        _draw_grid(overview, tiles, scale, img.width, img.height).save(out / "overview_grid.png")
        _write(
            out / "tiles.toml",
            {
                "page": page_no,
                "page_class": cls,
                "rotation": rotation,
                "rotation_source": info.get("rotation_source"),
                "width": img.width,
                "height": img.height,
                "tile": args.tile,
                "overlap": args.overlap,
                "tiles": tiles,
            },
        )
        info["rendered"] = {
            "width": img.width,
            "height": img.height,
            "tiles": len(tiles),
            "non_blank_tiles": sum(not t["blank"] for t in tiles),
        }
        _write(manifest_path, manifest)
        print(
            f"page {page_no}: {cls}, rotation {rotation} ({info.get('rotation_source')}), "
            f"{img.width}x{img.height}, {info['rendered']['non_blank_tiles']}/{len(tiles)} "
            f"non-blank tiles -> {out}"
        )
    return 0


def _tiles_for(bbox: list[float], tiles: list[dict]) -> list[str]:
    cx, cy = (bbox[0] + bbox[2]) / 2, (bbox[1] + bbox[3]) / 2
    return [
        tile["name"]
        for tile in tiles
        if tile["norm"][0] <= cx <= tile["norm"][2] and tile["norm"][1] <= cy <= tile["norm"][3]
    ]


def command_hints(args: argparse.Namespace) -> int:
    from PIL import Image

    from .pdf import text_runs

    manifest = _read(args.work / "manifest.toml")
    use_ocr = not args.no_ocr and ocr.available()
    if not args.no_ocr and not use_ocr:
        print(f"note: {ocr.maybe_import_error()}")
    (args.work / "hints").mkdir(exist_ok=True)
    for page_no in parse_pages(args.pages, len(manifest["page"]), manifest.get("selected_pages")):
        info = manifest["page"][page_no - 1]
        cls = info["page_class"]
        page_dir = args.work / "pages" / f"page_{page_no:02d}"
        tiles_file = page_dir / "tiles.toml"
        if not tiles_file.is_file():
            print(f"page {page_no}: not rendered yet (run render), skipped")
            continue
        meta = _read(tiles_file)
        runs: list[dict] = []
        sources: list[str] = []
        if cls in {"vector_text", "raster_with_text", "hybrid"}:
            runs += [
                dict(run, source="text_layer")
                for run in text_runs(manifest["source_pdf"], page_no, meta["rotation"])
            ]
            sources.append("text_layer")
        if cls in {"vector_outlined", "raster", "hybrid"} and use_ocr:
            for tile in meta["tiles"]:
                if tile.get("blank"):
                    continue
                img = Image.open(page_dir / "tiles" / f"{tile['name']}.png")
                for run in ocr.ocr_image(img):
                    if run["conf"] < 0.5 or not run["text"]:
                        continue
                    runs.append(
                        {
                            "text": run["text"],
                            "conf": round(run["conf"], 3),
                            "source": "ocr",
                            "bbox": ocr.to_norm(
                                run["bbox"], tile["px"], meta["width"], meta["height"]
                            ),
                        }
                    )
            sources.append("ocr")
        runs = ocr.dedupe_runs(runs)
        runs = ocr.join_bubbles(runs)
        candidates = ocr.tag_candidates(runs)
        for candidate in candidates:
            candidate["tiles"] = _tiles_for(candidate["bbox"], meta["tiles"])
        _write(
            args.work / "hints" / f"page_{page_no:02d}.toml",
            {
                "page": page_no,
                "source": "+".join(sources) or "none",
                "page_class": cls,
                "tag_candidate": candidates,
                "run": runs,
            },
        )
        print(
            f"page {page_no}: {len(runs)} text runs, {len(candidates)} tag candidates "
            f"({'+'.join(sources) or 'none'})"
        )
    return 0


def command_crop(args: argparse.Namespace) -> int:
    from PIL import Image

    page_dir = args.work / "pages" / f"page_{args.page:02d}"
    source = page_dir / "page.png"
    if not source.exists():
        print(f"error: {source} not found; run render first", file=sys.stderr)
        return 2
    img = Image.open(source)
    x0, y0, x1, y1 = args.bbox
    box = (
        round(min(x0, x1) * img.width),
        round(min(y0, y1) * img.height),
        round(max(x0, x1) * img.width),
        round(max(y0, y1) * img.height),
    )
    crop = img.crop(box)
    scale = args.size / max(crop.size)
    crop = crop.resize(
        (max(1, round(crop.width * scale)), max(1, round(crop.height * scale))), Image.LANCZOS
    )
    out = args.out or page_dir / "crops" / f"crop_{x0:.2f}_{y0:.2f}_{x1:.2f}_{y1:.2f}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    crop.save(out)
    print(out)
    return 0


def command_build(args: argparse.Namespace) -> int:
    manifest = _read(args.work / "manifest.toml")
    plant_name = args.plant_name or manifest.get("plant_name") or args.work.name
    plant_id = args.plant_id or manifest.get("plant_id") or args.work.name
    source = Path(manifest["source_pdf"]).name if manifest.get("source_pdf") else None
    try:
        pages = load_extractions(args.work / "extract")
    except BuildError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    if args.pages:
        keep = set(parse_pages(args.pages, max(page.page for page in pages)))
        pages = [page for page in pages if page.page in keep]
        if not pages:
            print(f"error: no extracted pages in {args.pages}", file=sys.stderr)
            return 1
    kg = build_graph(pages, plant_id, plant_name, source)
    kg.issues.extend(run_qa(kg, args.work))
    out = args.out or (args.work / "kg")
    return _write_graph(kg, out, args.work)


def command_from_native(args: argparse.Namespace) -> int:
    source = Path(args.drawing)
    pages = native_pages(source)
    if not pages:
        print(f"error: {source} has no process sheets", file=sys.stderr)
        return 1
    name = (
        args.plant_name or source.parent.name
        if source.name == "set.toml"
        else args.plant_name or source.stem
    )
    plant_id = args.plant_id or re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
    kg = build_graph(pages, plant_id, name, str(source))
    kg.issues.extend(run_qa(kg, None))
    return _write_graph(kg, Path(args.out), None)


def _node_brief(graph: Graph, nid: str) -> dict[str, Any]:
    node = graph.nodes[nid]
    brief = {"id": node.id, "type": node.type, "label": node.label}
    if node.kind:
        brief["kind"] = node.kind
    if node.name:
        brief["name"] = node.name
    return brief


def _resolve_paths(path: Path) -> tuple[Path, Path]:
    if path.is_dir():
        return path / "graph.toml", path / "graph.sqlite"
    if path.suffix == ".sqlite":
        return path.with_name("graph.toml"), path
    return path, path.with_name("graph.sqlite")


TERMINAL = ("Equipment", "Boundary")


def _local_piping(graph: Graph, start: str, limit: int = 8) -> set[str]:
    found: set[str] = set()
    for direction in ("down", "up"):
        frontier = [start]
        while frontier and len(found) < 500:
            nxt = []
            for cur in frontier:
                edges = graph.out[cur] if direction == "down" else graph.inn[cur]
                for edge in edges:
                    if edge.type != "FLOWS_TO":
                        continue
                    other = edge.target if direction == "down" else edge.source
                    if other in found or other == start or graph.nodes[other].type in TERMINAL:
                        continue
                    found.add(other)
                    nxt.append(other)
            frontier = nxt
            limit -= 1
            if limit <= 0:
                break
    return found


def command_query(args: argparse.Namespace) -> int:
    graph_path, index_path = _resolve_paths(args.kg)
    if args.command == "sql":
        query = " ".join(args.args)
        con = sqlite3.connect(str(index_path))
        con.row_factory = sqlite3.Row
        try:
            rows = [dict(row) for row in con.execute(query).fetchall()]
        finally:
            con.close()
        if args.json:
            print(json.dumps(rows, indent=1, default=str))
        else:
            for row in rows:
                print(", ".join(f"{k}: {v}" for k, v in row.items()))
        return 0
    graph = Graph.load(graph_path, include_pfd=args.include_pfd)

    def need(count: int) -> list[str]:
        if len(args.args) < count:
            raise SystemExit(f"'{args.command}' needs {count} item reference(s)")
        ids = []
        for ref in args.args[:count]:
            nid = graph.find(ref)
            if nid is None:
                print(f"error: '{ref}' not found in the graph", file=sys.stderr)
                sys.exit(2)
            ids.append(nid)
        return ids

    if args.command == "stats":
        result: Any = {"plant": graph.kg.plant.model_dump(), **graph.kg.stats}
    elif args.command == "describe":
        (nid,) = need(1)
        node = graph.nodes[nid]
        result = {
            **node.model_dump(exclude_none=True, exclude={"provenance"}),
            "relations": graph.neighbors(nid),
        }
        if node.type == "PipeSegment":
            result["location"] = point_label(nid, graph.nodes, graph.kg.edges)
    elif args.command in ("upstream", "downstream"):
        (nid,) = need(1)
        hits = graph.walk(
            nid, "down" if args.command == "downstream" else "up", max_depth=args.depth
        )
        rows = [
            {**_node_brief(graph, hit), "hops": depth}
            for hit, depth in hits
            if not args.equipment or graph.nodes[hit].type in TERMINAL
        ]
        result = {"from": _node_brief(graph, nid), "direction": args.command, "items": rows}
    elif args.command == "path":
        start, end = need(2)
        path = graph.path(start, end) or graph.path(end, start)
        result = (
            {"path": [_node_brief(graph, nid) for nid in path]}
            if path
            else {"path": None, "note": "no directed flow path between these items"}
        )
    elif args.command == "loops":
        result = [
            {
                "id": n.id,
                "loop": n.label,
                "type": n.kind,
                "description": n.attributes.get("description"),
            }
            for n in graph.kg.nodes
            if n.type == "ControlLoop" and (not args.type or n.kind == args.type)
        ]
    elif args.command == "loop":
        ref = args.args[0] if args.args else ""
        nid = graph.find(ref) or graph.find(f"LOOP:{ref}")
        if nid is None or graph.nodes[nid].type != "ControlLoop":
            member = graph.find(ref)
            nid = (
                next((e.target for e in graph.out.get(member, []) if e.type == "MEMBER_OF"), None)
                if member
                else None
            )
        if nid is None:
            print(f"error: loop '{ref}' not found", file=sys.stderr)
            return 2
        node = graph.nodes[nid]
        members = [
            {**_node_brief(graph, e.source), "role": e.attributes.get("role")}
            for e in graph.inn[nid]
            if e.type == "MEMBER_OF"
        ]
        result = {**node.model_dump(exclude_none=True, exclude={"provenance"}), "members": members}
    else:
        target_ids: set[str] | None = None
        if args.on:
            target = graph.find(args.on)
            if target is None:
                print(f"error: '{args.on}' not found", file=sys.stderr)
                return 2
            target_ids = {target} | _local_piping(graph, target)
        rows = []
        for node in graph.kg.nodes:
            if node.type != "Instrument":
                continue
            if (
                args.variable
                and args.variable.lower() not in (node.attributes.get("variable") or "").lower()
            ):
                continue
            measured = {e.target for e in graph.out[node.id] if e.type == "MEASURES"}
            if target_ids is not None and not ((measured | {node.id}) & target_ids):
                continue
            rows.append(
                {
                    "tag": node.label,
                    "variable": node.attributes.get("variable"),
                    "role": node.attributes.get("role"),
                    "location": node.attributes.get("location"),
                    "measures": sensed_points(node.id, graph.nodes, graph.kg.edges),
                    "loop": [
                        graph.nodes[e.target].label
                        for e in graph.out[node.id]
                        if e.type == "MEMBER_OF"
                    ],
                }
            )
        result = rows
    if args.json:
        print(json.dumps(result, indent=1, default=str))
    else:
        _print_text(result)
    return 0


def _print_text(obj: Any, indent: int = 0) -> None:
    pad = "  " * indent
    if isinstance(obj, list):
        if not obj:
            print(pad + "(none)")
        for item in obj:
            if isinstance(item, dict):
                print(pad + "- " + ", ".join(f"{k}: {_fmt(v)}" for k, v in item.items()))
            else:
                print(pad + f"- {item}")
    elif isinstance(obj, dict):
        for key, value in obj.items():
            if (
                isinstance(value, (dict, list))
                and value
                and any(
                    isinstance(x, (dict, list))
                    for x in (value.values() if isinstance(value, dict) else value)
                )
            ):
                print(f"{pad}{key}:")
                _print_text(value, indent + 1)
            else:
                print(f"{pad}{key}: {_fmt(value)}")
    else:
        print(pad + str(obj))


def _fmt(value: Any) -> str:
    if isinstance(value, list):
        return "[" + ", ".join(_fmt(x) for x in value) + "]"
    if isinstance(value, dict):
        return "{" + ", ".join(f"{k}: {_fmt(x)}" for k, x in value.items()) + "}"
    return str(value)


def _prf(pred: set, gold: set) -> dict[str, Any]:
    tp = len(pred & gold)
    precision = tp / len(pred) if pred else 0.0
    recall = tp / len(gold) if gold else 0.0
    f1 = 2 * precision * recall / (precision + recall) if precision + recall else 0.0
    return {
        "precision": round(precision, 3),
        "recall": round(recall, 3),
        "f1": round(f1, 3),
        "tp": tp,
        "false_positives": sorted(map(str, pred - gold)),
        "missed": sorted(map(str, gold - pred)),
    }


def _near_equipment(graph: Graph, nid: str, hops: int = 60) -> set[str]:
    node = graph.nodes[nid]
    if node.type == "Equipment":
        return {node.tag or node.label}
    found: set[str] = set()
    for direction in ("up", "down"):
        for other, _depth in graph.walk(nid, direction, max_depth=hops):
            if graph.nodes[other].type == "Equipment":
                found.add(graph.nodes[other].tag or graph.nodes[other].label)
                break
    return found


def evaluate(graph: Graph, gold: dict) -> dict:
    sheets = {f"SHEET:{normalize_tag(s)}" for s in gold.get("sheet", [])}
    on_sheet = {n.id for n in graph.kg.nodes if not sheets or set(n.sheets) & sheets}

    def find(tag: str):
        normalized = normalize_tag(tag)
        hits = [n.id for n in graph.kg.nodes if n.tag == normalized and n.id in on_sheet]
        return hits[0] if hits else graph.find(tag)

    pred_tags = {
        n.tag
        for n in graph.kg.nodes
        if n.tag and n.id in on_sheet and n.type in ("Equipment", "Instrument", "Component")
    }
    gold_tags = {normalize_tag(tag) for tag in gold.get("tag", [])}
    result: dict[str, Any] = {"tags": _prf(pred_tags, gold_tags)}
    scope = gold.get("feeds_scope", "all")
    feeds = [e for edges in graph.out.values() for e in edges if e.type == "FEEDS"]
    if scope == "within_sheets":
        feeds = [e for e in feeds if e.source in on_sheet and e.target in on_sheet]
    else:
        feeds = [e for e in feeds if e.source in on_sheet or e.target in on_sheet]
    if scope in ("equipment", "within_sheets"):
        feeds = [
            e
            for e in feeds
            if graph.nodes[e.source].type == "Equipment"
            and graph.nodes[e.target].type == "Equipment"
        ]
    pred_feeds = {
        (
            graph.nodes[e.source].tag or graph.nodes[e.source].label,
            graph.nodes[e.target].tag or graph.nodes[e.target].label,
        )
        for e in feeds
    }
    gold_feeds = {(normalize_tag(a) or a, normalize_tag(b) or b) for a, b in gold.get("feed", [])}
    norm_pred = {(normalize_tag(a) or a, normalize_tag(b) or b) for a, b in pred_feeds}
    result["flow"] = _prf(norm_pred, gold_feeds)
    instrument_at = {row["tag"]: row["equipment"] for row in gold.get("instrument_at", [])}
    placed, wrong = 0, []
    for tag, equipment in instrument_at.items():
        nid = find(tag)
        if nid is None:
            wrong.append({"tag": tag, "expected": equipment, "got": "missing"})
            continue
        targets = [e.target for e in graph.out[nid] if e.type == "MEASURES"]
        if graph.nodes[nid].attributes.get("inline"):
            targets.append(nid)
        got = (
            set().union(*(_near_equipment(graph, target) for target in targets))
            if targets
            else set()
        )
        if normalize_tag(equipment) in {normalize_tag(x.split("@")[0]) for x in got}:
            placed += 1
        else:
            wrong.append({"tag": tag, "expected": equipment, "got": sorted(got) or "unlocated"})
    total = len(instrument_at)
    result["instrument_placement"] = {
        "accuracy": round(placed / total, 3) if total else None,
        "correct": placed,
        "total": total,
        "errors": wrong,
    }
    loops_found, overlaps, loop_detail = 0, [], []
    loops = {row["key"]: row["members"] for row in gold.get("loops", [])}
    for key, members in loops.items():
        lid = next(
            (
                n.id
                for n in graph.kg.nodes
                if n.type == "ControlLoop"
                and n.label.split("@")[0] == key
                and set(n.sheets) & (sheets or set(n.sheets))
            ),
            None,
        )
        gold_members = {normalize_tag(member) for member in members}
        if lid is None:
            loop_detail.append({"loop": key, "found": False})
            continue
        loops_found += 1
        pred_members = {
            graph.nodes[e.source].tag or graph.nodes[e.source].label
            for e in graph.inn[lid]
            if e.type == "MEMBER_OF"
        }
        jaccard = (
            len(pred_members & gold_members) / len(pred_members | gold_members)
            if pred_members | gold_members
            else 1.0
        )
        overlaps.append(jaccard)
        loop_detail.append(
            {
                "loop": key,
                "found": True,
                "member_jaccard": round(jaccard, 3),
                "missing_members": sorted(gold_members - pred_members),
                "extra_members": sorted(pred_members - gold_members),
            }
        )
    result["loops"] = {
        "recall": round(loops_found / len(loops), 3) if loops else None,
        "mean_member_jaccard": round(sum(overlaps) / len(overlaps), 3) if overlaps else None,
        "detail": loop_detail,
    }
    return result


def command_eval(args: argparse.Namespace) -> int:
    graph_path, _ = _resolve_paths(args.kg)
    gold = _read(args.gold)
    result = evaluate(Graph.load(graph_path), gold)
    if args.json:
        print(json.dumps(result, indent=1))
        return 0
    tags, flow, placement, loops = (
        result["tags"],
        result["flow"],
        result["instrument_placement"],
        result["loops"],
    )
    print(
        f"Tags:   P {tags['precision']:.2f}  R {tags['recall']:.2f}  F1 {tags['f1']:.2f}"
        f"   missed: {', '.join(tags['missed']) or '-'}   "
        f"extra: {', '.join(tags['false_positives']) or '-'}"
    )
    print(
        f"Flow:   P {flow['precision']:.2f}  R {flow['recall']:.2f}  F1 {flow['f1']:.2f}"
        f"   missed: {flow['missed'] or '-'}   extra: {flow['false_positives'] or '-'}"
    )
    if placement["total"]:
        print(
            f"Instrument placement: {placement['correct']}/{placement['total']}"
            + "".join(
                f"\n   {w['tag']}: expected {w['expected']}, got {w['got']}"
                for w in placement["errors"]
            )
        )
    if loops["recall"] is not None:
        print(
            f"Loops:  recall {loops['recall']:.2f}, mean member overlap "
            f"{loops['mean_member_jaccard']}"
        )
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="azoth.plant_data.kg", description=__doc__.splitlines()[0]
    )
    sub = parser.add_subparsers(dest="command", required=True)

    p = sub.add_parser("probe", help="classify PDF pages and write manifest.toml")
    p.add_argument("pdf", type=Path)
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--plant-name")
    p.add_argument("--plant-id")
    p.add_argument("--pages")
    p.set_defaults(func=command_probe)

    p = sub.add_parser("render", help="render pages into tiles for visual reading")
    p.add_argument("work", type=Path)
    p.add_argument("--pages")
    p.add_argument("--rotation", type=int, choices=(0, 90, 180, 270))
    p.add_argument("--no-auto-rotate", action="store_true")
    p.add_argument("--long-edge", type=int)
    p.add_argument("--tile", type=int, default=1400)
    p.add_argument("--overlap", type=int, default=200)
    p.set_defaults(func=command_render)

    p = sub.add_parser("hints", help="collect text/OCR tag hints")
    p.add_argument("work", type=Path)
    p.add_argument("--pages")
    p.add_argument("--no-ocr", action="store_true")
    p.set_defaults(func=command_hints)

    p = sub.add_parser("crop", help="cut a zoomed crop from a rendered page")
    p.add_argument("work", type=Path)
    p.add_argument("--page", type=int, required=True)
    p.add_argument("--bbox", type=float, nargs=4, required=True, metavar=("X0", "Y0", "X1", "Y1"))
    p.add_argument("--size", type=int, default=1400)
    p.add_argument("--out", type=Path)
    p.set_defaults(func=command_crop)

    p = sub.add_parser("build", help="build graph.toml and the derived outputs from extractions")
    p.add_argument("work", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--plant-name")
    p.add_argument("--plant-id")
    p.add_argument("--pages")
    p.set_defaults(func=command_build)

    p = sub.add_parser("from-native", help="build the graph from a native drawing or set manifest")
    p.add_argument("drawing", type=Path)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--plant-name")
    p.add_argument("--plant-id")
    p.set_defaults(func=command_from_native)

    p = sub.add_parser("query", help="query a knowledge graph")
    p.add_argument("kg", type=Path)
    p.add_argument(
        "command",
        choices=[
            "stats",
            "describe",
            "upstream",
            "downstream",
            "path",
            "loops",
            "loop",
            "instruments",
            "sql",
        ],
    )
    p.add_argument("args", nargs="*")
    p.add_argument("--equipment", action="store_true")
    p.add_argument("--depth", type=int)
    p.add_argument("--type")
    p.add_argument("--on")
    p.add_argument("--variable")
    p.add_argument("--include-pfd", action="store_true")
    p.add_argument("--json", action="store_true")
    p.set_defaults(func=command_query)

    p = sub.add_parser("eval", help="score a graph against a gold TOML annotation")
    p.add_argument("kg", type=Path)
    p.add_argument("gold", type=Path)
    p.add_argument("--json", action="store_true")
    p.set_defaults(func=command_eval)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
