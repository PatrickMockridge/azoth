#!/usr/bin/env python3
"""Compile the native P&ID symbol geometry needed by the design projector.

The projection emits native `PnidDocument` TOML, so it needs the canonical
symbol keys, their DEXPI classes and their connection ports. Those live in
`crates/azoth-pnid/data/openpnid/symbols/`; this writes the small TOML view
under `databank/pidgen/` so the Python design package does not parse the
symbol JSON at runtime.

    python tools/gen_pidgen_native_symbols.py            # write
    python tools/gen_pidgen_native_symbols.py --check    # compare
"""

from __future__ import annotations

import argparse
import json
import pathlib
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent


def _toml_dumps():
    import importlib.util

    path = ROOT / "python" / "src" / "azoth" / "_toml.py"
    spec = importlib.util.spec_from_file_location("_azoth_toml_writer", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module.dumps


dumps = _toml_dumps()

SYMBOLS = ROOT / "crates" / "azoth-pnid" / "data" / "openpnid" / "symbols"
TAG_LETTERS = SYMBOLS.parent / "tag_letters.toml"
OUT = ROOT / "databank" / "pidgen" / "native_symbols.toml"


def bbox(data: dict) -> dict | None:
    xs: list[float] = []
    ys: list[float] = []
    for part in data.get("geometry", []):
        if "points" in part:
            xs.extend(float(p[0]) for p in part["points"])
            ys.extend(float(p[1]) for p in part["points"])
        if "center" in part:
            cx, cy = (float(v) for v in part["center"])
            radius = float(part.get("radius", 0.0))
            xs.extend((cx - radius, cx + radius))
            ys.extend((cy - radius, cy + radius))
        if "at" in part and part.get("type") == "text":
            xs.append(float(part["at"][0]))
            ys.append(float(part["at"][1]))
    if not xs:
        return None
    return {"min_x": min(xs), "min_y": min(ys), "max_x": max(xs), "max_y": max(ys)}


def build() -> str:
    rows = []
    letters = tomllib.loads(TAG_LETTERS.read_text(encoding="utf-8")).get("letters", {})
    for path in sorted(SYMBOLS.glob("*.json")):
        if path.name.startswith("_"):
            continue
        data = json.loads(path.read_text(encoding="utf-8"))
        bounds = bbox(data)
        dexpi_class = data.get("dexpi_class") or data["key"]
        row = {
            "key": data["key"],
            "kind": data["kind"],
            "dexpi_class": dexpi_class,
            "bbox": bounds,
            "ports": [
                {
                    "name": port["name"],
                    "side": port["side"],
                    "dx": float(port["dx"]),
                    "dy": float(port["dy"]),
                }
                for port in data.get("ports", [])
            ],
        }
        if letters.get(dexpi_class):
            row["tag_letter"] = letters[dexpi_class]
        rows.append(row)
    return dumps({"schema_version": 1, "symbol": rows})


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    rendered = build()
    if args.check:
        current = OUT.read_text(encoding="utf-8") if OUT.is_file() else ""
        if current != rendered:
            print("gen_pidgen_native_symbols: native_symbols.toml is stale", file=sys.stderr)
            return 1
        print("gen_pidgen_native_symbols: OK")
        return 0
    OUT.write_text(rendered, encoding="utf-8")
    print(f"gen_pidgen_native_symbols: wrote {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
