#!/usr/bin/env python3
"""Compile the vendored OpenPnID symbols into the Rust table and its manifest.

The bytes under `crates/azoth-pnid/data/openpnid/symbols/` are the pinned
OpenPnID files, unmodified. This generator is the one place that reads them:
it writes `databank/openpnid/manifest.toml` (per-file hash and provenance) and
`crates/azoth-pnid/src/symbols_gen.rs` (the const table the browser carries).

    python tools/gen_pnid_symbols.py            # write
    python tools/gen_pnid_symbols.py --check    # fail if the tree is not what this emits

Licence: all 143 files are distributed under AGPL-3.0-only. 23 of them carry
`source` text naming DEXPI C01/C02 reference drawings, which the upstream
project records as CC BY 4.0; the manifest records that upstream licence and
the attribution, while the distribution licence stays AGPL-3.0-only. The
per-file `source` field is authoritative; the upstream README's 29/93/20
aggregate does not match it and is not repeated.
"""

from __future__ import annotations

import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SYMBOL_DIR = ROOT / "crates" / "azoth-pnid" / "data" / "openpnid" / "symbols"
TAG_FILE = SYMBOL_DIR.parent / "tag_letters.toml"
OPERATED_FILE = ROOT / "validation" / "openpnid" / "captures" / "operated_valves.toml"
SENSING_FILE = ROOT / "validation" / "openpnid" / "captures" / "sensing_locations.toml"
MANIFEST = ROOT / "databank" / "openpnid" / "manifest.toml"
OUT = ROOT / "crates" / "azoth-pnid" / "src" / "symbols_gen.rs"
PIN = "4dd152a4121948a25197cc0f0e1e157e7e2232b6"
RETRIEVED = "2026-12-04"

EXPECTED = {
    "files": 143,
    "annotations": 10,
    "geometryless": 1,
    "equipment": 76,
    "piping_component": 52,
    "actuator": 1,
    "off_page": 4,
    "polyline": 425,
    "circle": 68,
    "arc": 63,
    "text": 8,
    "ccby": 23,
    "iso": 93,
    "operated": 11,
    "sensing": 51,
}

KIND = {
    "equipment": "Equipment",
    "piping_component": "PipingComponent",
    "off_page": "OffPage",
    "actuator": "Actuator",
    "annotation": "Annotation",
}
SIDE = {
    "west": "West",
    "east": "East",
    "north": "North",
    "south": "South",
}
FILL = {"white": "White", "stroke": "Stroke"}


def fail(message: str) -> None:
    sys.exit(f"gen_pnid_symbols: {message}")


def sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def rust_string(text: str) -> str:
    out = []
    for char in text:
        if char == "\\":
            out.append("\\\\")
        elif char == '"':
            out.append('\\"')
        elif char == "\n":
            out.append("\\n")
        elif char == "\r":
            out.append("\\r")
        elif char == "\t":
            out.append("\\t")
        else:
            out.append(char)
    return '"' + "".join(out) + '"'


def toml_string(text: str) -> str:
    return json.dumps(text, ensure_ascii=False)


def option(text: str | None) -> str:
    return "None" if text is None else f"Some({rust_string(text)})"


def number(value: float) -> str:
    return repr(float(value))


def english_label(symbol: dict) -> str:
    """A Latin palette label derived from the DEXPI class, not a translation.

    The vendored `label` is Chinese and stays untouched; the bundled fonts
    are Latin, so the palette needs a derived name beside it.
    """
    source = symbol.get("dexpi_class") or symbol["key"]
    words = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", " ", source)
    words = re.sub(r"(?<=[A-Z])(?=[A-Z][a-z])", " ", words)
    words = words.replace("_", " ").strip()
    return " ".join(word.capitalize() for word in words.split())


def geometry_source(symbol: dict) -> str:
    source = symbol.get("source") or ""
    if "CC BY 4.0" in source:
        if "C01" in source:
            return "dexpi_c01"
        if "C02" in source:
            return "dexpi_c02"
        return "dexpi"
    if "表 2 的图样" in source or "手写矢量" in source:
        return "iso_10628_2"
    if "自绘" in source:
        return "openpnid"
    return "unknown"


def upstream_licence(symbol: dict) -> str:
    return "CC-BY-4.0" if "CC BY 4.0" in (symbol.get("source") or "") else "AGPL-3.0-only"


def read_symbols() -> list[dict]:
    paths = sorted(path for path in SYMBOL_DIR.glob("*.json") if not path.name.startswith("_"))
    if len(paths) != EXPECTED["files"]:
        fail(f"expected {EXPECTED['files']} symbol files, found {len(paths)}")
    letters = tomllib.loads(TAG_FILE.read_text(encoding="utf-8")).get("letters") or {}
    operated = set(
        tomllib.loads(OPERATED_FILE.read_text(encoding="utf-8")).get("operated") or []
    )
    sensing = set(
        tomllib.loads(SENSING_FILE.read_text(encoding="utf-8")).get("sensing_locations") or []
    )
    rows = []
    for path in paths:
        raw = json.loads(path.read_text(encoding="utf-8"))
        key = raw.get("key")
        if key != path.stem:
            fail(f"{path.name}: key {key!r} does not match the filename")
        if raw.get("kind") not in KIND:
            fail(f"{path.name}: unknown kind {raw.get('kind')!r}")
        geometry = raw.get("geometry") or []
        for primitive in geometry:
            if primitive.get("type") not in {"polyline", "circle", "arc", "text"}:
                fail(f"{path.name}: unknown primitive {primitive.get('type')!r}")
        rows.append(
            {
                "path": path.name,
                "key": key,
                "sha256": sha256(path),
                "raw": raw,
                "licence": upstream_licence(raw),
                "geometry_source": geometry_source(raw),
                "tag_letter": letters.get(raw.get("dexpi_class")),
                "operated": raw.get("dexpi_class") in operated,
                "sensing_location": raw.get("dexpi_class") in sensing,
            }
        )
    rows.sort(key=lambda row: row["key"])
    return rows


def assert_counts(rows: list[dict]) -> None:
    kinds: dict[str, int] = {}
    primitive_counts: dict[str, int] = {}
    geometryless = 0
    annotations = 0
    ccby = 0
    iso = 0
    classes: dict[str, int] = {}
    for row in rows:
        raw = row["raw"]
        kind = raw["kind"]
        kinds[kind] = kinds.get(kind, 0) + 1
        annotations += kind == "annotation"
        geometry = raw.get("geometry") or []
        if not geometry:
            geometryless += 1
        for primitive in geometry:
            primitive_counts[primitive["type"]] = primitive_counts.get(primitive["type"], 0) + 1
        ccby += row["licence"] == "CC-BY-4.0"
        iso += row["geometry_source"] == "iso_10628_2"
        if raw.get("dexpi_class"):
            classes[raw["dexpi_class"]] = classes.get(raw["dexpi_class"], 0) + 1
    if kinds.get("annotation") != EXPECTED["annotations"]:
        fail(f"expected {EXPECTED['annotations']} annotations, found {kinds.get('annotation')}")
    if geometryless != EXPECTED["geometryless"]:
        fail(f"expected {EXPECTED['geometryless']} geometry-less symbol, found {geometryless}")
    for kind, expected in (
        ("equipment", EXPECTED["equipment"]),
        ("piping_component", EXPECTED["piping_component"]),
        ("actuator", EXPECTED["actuator"]),
        ("off_page", EXPECTED["off_page"]),
    ):
        if kinds.get(kind) != expected:
            fail(f"expected {expected} {kind} symbols, found {kinds.get(kind)}")
    for primitive, expected in (
        ("polyline", EXPECTED["polyline"]),
        ("circle", EXPECTED["circle"]),
        ("arc", EXPECTED["arc"]),
        ("text", EXPECTED["text"]),
    ):
        if primitive_counts.get(primitive) != expected:
            fail(
                f"expected {expected} {primitive} primitives, "
                f"found {primitive_counts.get(primitive)}"
            )
    if ccby != EXPECTED["ccby"]:
        fail(f"expected {EXPECTED['ccby']} files naming CC BY 4.0, found {ccby}")
    if iso != EXPECTED["iso"]:
        fail(f"expected {EXPECTED['iso']} ISO-redrawn files, found {iso}")
    if len(classes) != 132 or sum(classes.values()) != 133:
        fail(
            "expected 133 DEXPI class rows / 132 unique classes, "
            f"found {sum(classes.values())}/{len(classes)}"
        )
    letters = tomllib.loads(TAG_FILE.read_text(encoding="utf-8")).get("letters") or {}
    if set(letters) != set(classes):
        fail(
            "tag_letters.toml does not cover exactly the symbol classes: "
            f"missing {sorted(set(classes) - set(letters))[:4]}, "
            f"extra {sorted(set(letters) - set(classes))[:4]}"
        )
    for row in rows:
        if row["raw"].get("todo"):
            fail(f"{row['path']}: draft symbol (todo)")
        if row["raw"].get("dexpi_class") and not row["tag_letter"]:
            fail(f"{row['path']}: no tag letter for {row['raw']['dexpi_class']}")

    operated = set(
        tomllib.loads(OPERATED_FILE.read_text(encoding="utf-8")).get("operated") or []
    )
    sensing = set(
        tomllib.loads(SENSING_FILE.read_text(encoding="utf-8")).get("sensing_locations") or []
    )
    if len(operated) != EXPECTED["operated"]:
        fail(f"expected {EXPECTED['operated']} operated classes, found {len(operated)}")
    if len(sensing) != EXPECTED["sensing"]:
        fail(f"expected {EXPECTED['sensing']} sensing classes, found {len(sensing)}")
    for label, classes_in_capture in (("operated", operated), ("sensing", sensing)):
        unknown = sorted(classes_in_capture - set(classes))
        if unknown:
            fail(f"{label} capture names classes with no symbol: {unknown[:4]}")

    groups = json.loads((SYMBOL_DIR / "_groups.json").read_text(encoding="utf-8"))
    sections = groups.get("sections") or {}
    entries = groups.get("groups") or {}
    if not sections or not entries:
        fail("_groups.json has no sections or groups")
    unknown = sorted(set(entries) - {row["key"] for row in rows})
    if unknown:
        fail(f"_groups.json names symbols not in the tree: {unknown}")


def rust_geometry(primitive: dict) -> str:
    kind = primitive["type"]
    if kind == "polyline":
        points = ", ".join(f"({number(x)}, {number(y)})" for x, y in primitive["points"])
        fill = primitive.get("fill")
        fill_value = "None" if fill is None else f"Some(Fill::{FILL[fill]})"
        return (
            "SymbolPrimitive::Polyline { points: &["
            f"{points}"
            f"], width: {number(primitive['width'])}, fill: {fill_value} }}"
        )
    if kind == "circle":
        cx, cy = primitive["center"]
        fill = primitive.get("fill")
        fill_value = "None" if fill is None else f"Some(Fill::{FILL[fill]})"
        return (
            "SymbolPrimitive::Circle { center: "
            f"({number(cx)}, {number(cy)}), radius: {number(primitive['radius'])}, "
            f"width: {number(primitive['width'])}, fill: {fill_value} }}"
        )
    if kind == "arc":
        cx, cy = primitive["center"]
        return (
            "SymbolPrimitive::Arc { center: "
            f"({number(cx)}, {number(cy)}), radius: {number(primitive['radius'])}, "
            f"start: {number(primitive['start'])}, end: {number(primitive['end'])}, "
            f"width: {number(primitive['width'])} }}"
        )
    ax, ay = primitive["at"]
    return (
        "SymbolPrimitive::Text { at: "
        f"({number(ax)}, {number(ay)}), text: {rust_string(primitive['text'])}, "
        f"height: {number(primitive['height'])} }}"
    )


def rust_rows(rows: list[dict]) -> str:
    out = []
    for row in rows:
        raw = row["raw"]
        ports = []
        for port in raw.get("ports") or []:
            ports.append(
                "PortSpec { name: "
                f"{rust_string(port['name'])}, side: Side::{SIDE[port['side']]}, "
                f"dx: {number(port['dx'])}, dy: {number(port['dy'])}, "
                f"nozzle_class: {option(port.get('nozzle_class'))} }}"
            )
        geometry = [rust_geometry(primitive) for primitive in raw.get("geometry") or []]
        datasheet = ", ".join(rust_string(item) for item in raw.get("datasheet") or [])
        out.append(
            "\n".join(
                [
                    "    SymbolSpec {",
                    f"        key: {rust_string(raw['key'])},",
                    f"        shape: {option(raw.get('shape'))},",
                    f"        element: {rust_string(raw.get('element') or 'PipingComponent')},",
                    f"        dexpi_class: {option(raw.get('dexpi_class'))},",
                    f"        kind: SymbolKind::{KIND[raw['kind']]},",
                    f"        rdl: {option(raw.get('rdl'))},",
                    f"        iso_symbol: {option(raw.get('iso_symbol'))},",
                    f"        tag_letter: {option(row['tag_letter'])},",
                    f"        label: {rust_string(raw.get('label') or raw['key'])},",
                    f"        label_en: {rust_string(english_label(raw))},",
                    f"        role: {rust_string(raw.get('role') or 'other')},",
                    f"        scale: {number(raw.get('scale') or 1.0)},",
                    f"        datasheet: &[{datasheet}],",
                    "        ports: &[",
                    *[f"            {port}," for port in ports],
                    "        ],",
                    "        geometry: &[",
                    *[f"            {item}," for item in geometry],
                    "        ],",
                    f"        piped: {str(bool(raw.get('piped', True))).lower()},",
                    f"        label_above: {str(bool(raw.get('label_above'))).lower()},",
                    f"        operated: {str(row['operated']).lower()},",
                    f"        sensing_location: {str(row['sensing_location']).lower()},",
                    "    },",
                ]
            )
        )
    return "\n".join(out)


def rust_groups() -> tuple[str, str]:
    groups = json.loads((SYMBOL_DIR / "_groups.json").read_text(encoding="utf-8"))
    sections = groups.get("sections") or {}
    entries = groups.get("groups") or {}
    section_lines = "\n".join(
        f"    Section {{ key: {rust_string(key)}, label: {rust_string(label)} }},"
        for key, label in sorted(sections.items())
    )
    group_lines = "\n".join(
        "    SymbolGroup { key: "
        f"{rust_string(key)}, group: {rust_string(value.get('group') or key)}, "
        f"label: {rust_string(value.get('label') or '')} }},"
        for key, value in sorted(entries.items())
    )
    return section_lines, group_lines


def rust_source(rows: list[dict]) -> str:
    sections, groups = rust_groups()
    return f"""\
//! The vendored OpenPnID symbol table.
//!
//! Generated by `tools/gen_pnid_symbols.py` from
//! `crates/azoth-pnid/data/openpnid/symbols/` at OpenPnID commit
//! `{PIN}`. Do not edit; run the generator.

use crate::symbol::{{
    Fill, PortSpec, Section, Side, SymbolGroup, SymbolKind, SymbolPrimitive, SymbolSpec,
}};

/// The six palette sections from `_groups.json`.
pub static SECTIONS: &[Section] = &[
{sections}
];

/// The DEXPI parent group of each symbol, from `_groups.json`.
pub static GROUPS: &[SymbolGroup] = &[
{groups}
];

/// Every symbol, sorted by key.
pub static SYMBOLS: &[SymbolSpec] = &[
{rust_rows(rows)}
];
"""


def manifest_source(rows: list[dict]) -> str:
    groups_path = SYMBOL_DIR / "_groups.json"
    groups = json.loads(groups_path.read_text(encoding="utf-8"))
    letters = tomllib.loads(TAG_FILE.read_text(encoding="utf-8")).get("letters") or {}
    lines = [
        "# Generated by tools/gen_pnid_symbols.py; do not edit.",
        "schema_version = 1",
        "",
        "[upstream]",
        'id = "openpnid"',
        'project = "OpenPnID"',
        'url = "https://github.com/DravenYe/OpenPnID"',
        f"commit = {toml_string(PIN)}",
        f"retrieved = {toml_string(RETRIEVED)}",
        'licence = "AGPL-3.0-only"',
        'notice = "NOTICE"',
        f"symbol_files = {len(rows)}",
        "",
        "[groups]",
        'vendored = "crates/azoth-pnid/data/openpnid/symbols/_groups.json"',
        f"sha256 = {toml_string(sha256(groups_path))}",
        f"sections = {len(groups.get('sections') or {})}",
        f"entries = {len(groups.get('groups') or {})}",
        "",
        "[tag_letters]",
        'vendored = "crates/azoth-pnid/data/openpnid/tag_letters.toml"',
        f"sha256 = {toml_string(sha256(TAG_FILE))}",
        f"entries = {len(letters)}",
        "",
    ]
    for row in rows:
        raw = row["raw"]
        lines += [
            "[[files]]",
            f"path = {toml_string(row['path'])}",
            f"vendored = {toml_string('crates/azoth-pnid/data/openpnid/symbols/' + row['path'])}",
            f"sha256 = {toml_string(row['sha256'])}",
            f"key = {toml_string(raw['key'])}",
            f"dexpi_class = {toml_string(raw.get('dexpi_class') or '')}",
            f"kind = {toml_string(raw['kind'])}",
            f"geometry_source = {toml_string(row['geometry_source'])}",
            f"upstream_licence = {toml_string(row['licence'])}",
        ]
        if row["licence"] == "CC-BY-4.0":
            attribution = "DEXPI e.V., DEXPI C01/C02 reference P&ID, CC BY 4.0"
            lines.append(f"attribution = {toml_string(attribution)}")
        lines += [
            f"iso_symbol = {toml_string(raw.get('iso_symbol') or '')}",
            f"source = {toml_string(raw.get('source') or '')}",
            "",
        ]
    return "\n".join(lines)


def format_rust(text: str) -> str:
    try:
        proc = subprocess.run(
            ["rustfmt", "--edition", "2024"],
            input=text,
            capture_output=True,
            text=True,
            check=False,
        )
    except FileNotFoundError:
        fail(
            "rustfmt is not on PATH; the generated file is compared against rustfmt's "
            "own output - install the Rust toolchain"
        )
    if proc.returncode != 0:
        fail(f"rustfmt refused the output:\n{proc.stderr}")
    return proc.stdout


def main() -> int:
    check = "--check" in sys.argv
    rows = read_symbols()
    assert_counts(rows)
    rust = format_rust(rust_source(rows))
    manifest = manifest_source(rows)

    if check:
        problems = []
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != rust:
            problems.append(str(OUT.relative_to(ROOT)))
        if not MANIFEST.exists() or MANIFEST.read_text(encoding="utf-8") != manifest:
            problems.append(str(MANIFEST.relative_to(ROOT)))
        if problems:
            fail("stale: " + ", ".join(problems) + " (run without --check)")
        print(f"gen_pnid_symbols: {len(rows)} symbols, current")
        return 0

    OUT.parent.mkdir(parents=True, exist_ok=True)
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(rust, encoding="utf-8")
    MANIFEST.write_text(manifest, encoding="utf-8")
    print(f"gen_pnid_symbols: wrote {len(rows)} symbols")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
