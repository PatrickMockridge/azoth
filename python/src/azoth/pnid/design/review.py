"""Visual review workflow over native P&ID SVG sheets.

    python -m azoth.pnid.design review --svgs svg-dir [--set set.toml]
                                        [--model model.design.toml] -o out
    python -m azoth.pnid.design signoff out

``review`` cuts each native SVG into vector close-up crops named by the sheet
zones they cover, writes the canonical ``review.toml`` and the sign-off file
``visual-review.toml``, and derives ``summary.md``. Rasterising to PNG is
optional: when no renderer is installed the crops stay vector SVGs and both
files state that rendering was unavailable.

``signoff`` passes only when there is no blocking finding and every close-up
has the same content hash as when the review was written and its verdict is
``clean``. A close-up that changes returns to ``pending`` on the next review.
"""

from __future__ import annotations

import hashlib
import json
import re
import shutil
import subprocess
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any

from azoth._toml import dumps as toml_dumps

from .project import zone_of

SVG_NS = "http://www.w3.org/2000/svg"
ET.register_namespace("", SVG_NS)

CROP_GRID = (3, 2)

LOOK_FOR = [
    "A line, signal or label sits on, under or along something it is not part of",
    "A signal line runs along or through a process line, or vanishes into one",
    "A line, signal or arrow ends in empty space or leads nowhere a reader can follow",
    "A valve stem or actuator is missing, broken, or drawn as an arrow instead of a line",
    "A fitting (reducer, strainer, valve) sits inside an equipment symbol",
    "A label is hidden, clipped, or too far from what it names",
    "A line runs unrealistically close to equipment it does not connect to",
    "Instruments or valves are crowded so that it is unclear what belongs to what",
    "An arrangement no plant would build (a relief valve upside down, a drain pointing up)",
]

FILE = "review.toml"
SIGNOFF = "visual-review.toml"


def _stem(number: str) -> str:
    return "".join(ch if ch.isalnum() or ch in "._-" else "" for ch in number) or "sheet"


def _digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()[:16]


def _read_toml(path: Path) -> dict[str, Any]:
    return tomllib.loads(path.read_text(encoding="utf-8")) if path.is_file() else {}


def _svg_size(root: ET.Element) -> tuple[float, float]:
    view = root.get("viewBox")
    if view:
        parts = [float(value) for value in view.replace(",", " ").split()]
        if len(parts) == 4:
            return parts[2], parts[3]

    def number(text: str | None) -> float:
        if not text:
            raise ValueError("SVG has no size")
        match = re.match(r"\s*([0-9.]+)", text)
        if not match:
            raise ValueError(f"SVG size {text!r} is not a length")
        return float(match.group(1))

    return number(root.get("width")), number(root.get("height"))


def crop_svg(source: Path, target: Path, box: tuple[float, float, float, float]) -> None:
    """Write a vector close-up of one SVG: same content, a cropped viewBox."""
    root = ET.parse(source).getroot()
    x, y, width, height = box
    crop = ET.Element(f"{{{SVG_NS}}}svg")
    for key, value in root.attrib.items():
        if key not in ("width", "height", "viewBox"):
            crop.set(key, value)
    crop.set("width", f"{width:g}mm")
    crop.set("height", f"{height:g}mm")
    crop.set("viewBox", f"{x:g} {y:g} {width:g} {height:g}")
    for child in root:
        crop.append(child)
    target.parent.mkdir(parents=True, exist_ok=True)
    ET.ElementTree(crop).write(target, encoding="utf-8", xml_declaration=True)
    text = target.read_text(encoding="utf-8")
    target.write_text(text + "\n", encoding="utf-8", newline="\n")


def _crops_for(svg: Path, sheet: str, out: Path, grid: tuple[int, int]) -> list[dict[str, str]]:
    root = ET.parse(svg).getroot()
    width, height = _svg_size(root)
    left, bottom = 20.0, 10.0
    draw_w, draw_h = width - 30.0, height - 20.0
    cols, rows = grid
    cw, rh = draw_w / cols, draw_h / rows
    pad = 24.0
    made: list[dict[str, str]] = []
    for row in range(rows):
        for col in range(cols):
            x0 = max(0.0, left + col * cw - pad)
            x1 = min(width, left + (col + 1) * cw + pad)
            # SVG y is down; the native zone helper is y up.
            y0 = max(0.0, bottom + row * rh - pad)
            y1 = min(height, bottom + (row + 1) * rh + pad)
            # In sheet coordinates (Y up), the top-left of the crop is (x0, height-y0).
            z0 = zone_of(x0 + 1.0, height - (y0 + 1.0), width, height)
            z1 = zone_of(x1 - 1.0, height - (y1 - 1.0), width, height)
            name = f"{_stem(sheet)}-{z0}-{z1}.svg"
            target = out / "review" / name
            crop_svg(svg, target, (x0, y0, x1 - x0, y1 - y0))
            made.append(
                {
                    "name": name,
                    "sheet": sheet,
                    "path": f"review/{name}",
                    "zones": f"{z0} to {z1}",
                    "hash": _digest(target),
                }
            )
    return made


def _render_png(svg: Path, png: Path) -> str | None:
    """Rasterise one SVG if an optional renderer is installed; return its name."""
    try:
        import cairosvg  # type: ignore[import-not-found]
    except ImportError:
        return None
    png.parent.mkdir(parents=True, exist_ok=True)
    cairosvg.svg2png(url=str(svg), write_to=str(png))
    return "cairosvg"


def _run_azoth(azoth: str | None, args: list[str]) -> tuple[dict | None, str]:
    binary = azoth or shutil.which("azoth")
    if not binary:
        return None, "azoth CLI not found"
    try:
        completed = subprocess.run(
            [binary, *args],
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        return None, str(error)
    try:
        return json.loads(completed.stdout), ""
    except json.JSONDecodeError:
        return None, (completed.stderr or completed.stdout).strip()[:300] or "no JSON output"


def _collect_findings(
    model_path: str | None,
    set_path: str | None,
    azoth: str | None,
) -> tuple[list[dict[str, Any]], dict[str, Any], list[str], list[str]]:
    findings: list[dict[str, Any]] = []
    status: dict[str, Any] = {}
    assumptions: list[str] = []
    holds: list[str] = []
    if model_path:
        from .check_model import basis_register, check
        from .model import load, status_of
        from .profile import Profile

        model = load(model_path)
        profile = Profile.load(model.profile)
        for finding in check(model, profile):
            findings.append(
                {
                    "source": "design",
                    "rule": finding.rule,
                    "severity": finding.severity,
                    "where": finding.where,
                    "message": finding.message,
                }
            )
        assumptions = [f"{rule} {where}: {reason}" for where, rule, reason in basis_register(model)]
        holds = list(model.holds)
        status["design"] = "run"
        status["derived_items"] = sum(
            1 for equipment in model.equipment if status_of(equipment) == "derived"
        )
    if set_path:
        payload, problem = _run_azoth(
            azoth, ["pnid", "set", "check", "--input", set_path, "--json"]
        )
        if payload is None:
            status["native_set"] = f"not run: {problem}"
        else:
            status["native_set"] = "run"
            for issue in payload.get("issues", []):
                findings.append(
                    {
                        "source": "native-set",
                        "rule": issue.get("code", "SET"),
                        "severity": issue.get("severity", "error"),
                        "where": issue.get("where", ""),
                        "message": issue.get("message", ""),
                    }
                )
        manifest = _read_toml(Path(set_path))
        base = Path(set_path).parent
        for entry in manifest.get("sheet", []):
            document = base / entry["file"]
            if not document.is_file():
                continue
            sheet_payload, problem = _run_azoth(
                azoth, ["pnid", "check", "--input", str(document), "--json"]
            )
            if sheet_payload is None:
                status.setdefault("native_sheets", {})[entry["number"]] = f"not run: {problem}"
                continue
            status.setdefault("native_sheets", {})[entry["number"]] = "run"
            for issue in sheet_payload.get("issues", []):
                findings.append(
                    {
                        "source": f"native-sheet:{entry['number']}",
                        "rule": issue.get("kind", "PNID"),
                        "severity": "error",
                        "where": str(issue.get("item") or issue.get("port") or ""),
                        "message": issue.get("detail", ""),
                    }
                )
    return findings, status, assumptions, holds


def _sheet_list(
    svgs: Path,
    model_path: str | None,
    set_path: str | None,
) -> list[dict[str, str]]:
    if set_path:
        manifest = _read_toml(Path(set_path))
        return [
            {
                "number": entry["number"],
                "title": entry.get("title", ""),
                "svg": str(svgs / f"{_stem(entry['number'])}.svg"),
            }
            for entry in manifest.get("sheet", [])
        ]
    if model_path:
        from .model import load

        model = load(model_path)
        sheets = model.sheets or []
        if sheets:
            return [
                {
                    "number": sheet.number,
                    "title": sheet.title,
                    "svg": str(svgs / f"{_stem(sheet.number)}.svg"),
                }
                for sheet in sheets
            ]
        return [
            {
                "number": "P&ID-101",
                "title": model.title,
                "svg": str(svgs / f"{_stem('P&ID-101')}.svg"),
            }
        ]
    return [
        {"number": path.stem, "title": path.stem, "svg": str(path)}
        for path in sorted(svgs.glob("*.svg"))
    ]


def review(
    svgs: str | Path,
    out: str | Path,
    *,
    model_path: str | None = None,
    set_path: str | None = None,
    azoth: str | None = None,
    grid: tuple[int, int] = CROP_GRID,
) -> dict[str, Any]:
    svgs = Path(svgs)
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    if (out / "review").is_dir():
        for old in (out / "review").glob("*.svg"):
            old.unlink()
    findings, checks, assumptions, holds = _collect_findings(model_path, set_path, azoth)
    sheets = _sheet_list(svgs, model_path, set_path)
    crops: list[dict[str, str]] = []
    rendered: list[str] = []
    renderer: str | None = None
    render_note = "crops are vector SVG viewBox crops; PNG rendering was not attempted"
    for sheet in sheets:
        svg = Path(sheet["svg"])
        if not svg.is_file():
            findings.append(
                {
                    "source": "review",
                    "rule": "REVIEW-01",
                    "severity": "error",
                    "where": sheet["number"],
                    "message": f"SVG not found: {svg}",
                }
            )
            continue
        made = _crops_for(svg, sheet["number"], out, grid)
        crops.extend(made)
        sheet["crops"] = [crop["path"] for crop in made]
        png = out / "rendered" / f"{_stem(sheet['number'])}.png"
        name = _render_png(svg, png)
        if name:
            renderer = name
            rendered.append(str(png.relative_to(out)))
    if renderer:
        render_note = f"overview PNGs rendered with {renderer}; close-ups remain vector SVG"
    else:
        render_note = "no SVG rasteriser installed; close-ups are vector SVG and no PNG was made"

    old_signoff = _read_toml(out / SIGNOFF)
    old_verdicts = {
        entry["name"]: entry for entry in old_signoff.get("crop", []) if entry.get("name")
    }
    signoff_rows = []
    for crop in crops:
        previous = old_verdicts.get(crop["name"])
        keep = previous is not None and previous.get("hash") == crop["hash"]
        signoff_rows.append(
            {
                "name": crop["name"],
                "sheet": crop["sheet"],
                "hash": crop["hash"],
                "verdict": previous.get("verdict", "pending") if keep else "pending",
                "defects": previous.get("defects", "") if keep else "",
            }
        )
    signoff_doc = {
        "schema_version": 1,
        "look_for": LOOK_FOR,
        "crop": signoff_rows,
    }
    (out / SIGNOFF).write_text(toml_dumps(signoff_doc), encoding="utf-8", newline="\n")
    document = {
        "schema_version": 1,
        "sheet": sheets,
        "crop": crops,
        "finding": findings,
        "assumptions": assumptions,
        "holds": holds,
        "checks": checks,
        "rendering": {
            "available": renderer is not None,
            "renderer": renderer or "",
            "png": rendered,
            "note": render_note,
        },
    }
    (out / FILE).write_text(toml_dumps(document), encoding="utf-8", newline="\n")
    (out / "summary.md").write_text(
        render_summary(document, signoff_rows), encoding="utf-8", newline="\n"
    )
    return document


def render_summary(document: dict[str, Any], signoff: list[dict[str, Any]]) -> str:
    errors = [f for f in document["finding"] if f["severity"] == "error"]
    pending = [c for c in signoff if c["verdict"] != "clean"]
    lines = ["# Visual review", ""]
    if errors or pending:
        lines.append(
            f"**Status: NOT DELIVERABLE.** {len(errors)} blocking finding(s), "
            f"{len(pending)} close-up(s) not marked clean."
        )
    else:
        lines.append("**Status: signed off.** No blocking findings; every close-up is clean.")
    lines += ["", f"Rendering: {document['rendering']['note']}", ""]
    lines += ["## Findings", ""]
    if document["finding"]:
        lines += [
            f"- [{f['severity']}] **{f['rule']}** {f['where']}: {f['message']}"
            for f in document["finding"]
        ]
    else:
        lines.append("None.")
    lines += ["", "## Close-ups", ""]
    if signoff:
        lines += [
            f"- `{c['name']}` — {c['verdict']}" + (f": {c['defects']}" if c.get("defects") else "")
            for c in signoff
        ]
    else:
        lines.append("None.")
    if document["assumptions"]:
        lines += ["", "## Assumptions register", ""] + [
            f"- {row}" for row in document["assumptions"]
        ]
    if document["holds"]:
        lines += ["", "## Holds", ""] + [f"- {row}" for row in document["holds"]]
    lines.append("")
    return "\n".join(lines)


def refresh_summary(out: str | Path) -> None:
    """Rewrite summary.md from review.toml and the current sign-off verdicts."""
    out = Path(out)
    document = _read_toml(out / FILE)
    if not document:
        return
    signoff = _read_toml(out / SIGNOFF)
    (out / "summary.md").write_text(
        render_summary(document, signoff.get("crop", [])), encoding="utf-8", newline="\n"
    )


def signoff_problems(out: str | Path) -> list[str]:
    out = Path(out)
    document = _read_toml(out / FILE)
    if not document:
        return [f"{FILE} is missing: run review first"]
    problems: list[str] = []
    for finding in document.get("finding", []):
        if finding.get("severity") == "error":
            problems.append(
                f"{finding.get('source')} {finding.get('rule')} {finding.get('where')}: "
                f"{finding.get('message')}"
            )
    signoff = _read_toml(out / SIGNOFF)
    entries = {row["name"]: row for row in signoff.get("crop", []) if row.get("name")}
    crops = document.get("crop", [])
    if not crops:
        problems.append("no close-ups: review with an SVG sheet")
    for crop in crops:
        path = out / crop["path"]
        if not path.is_file():
            problems.append(f"{crop['name']}: close-up file is missing")
            continue
        if _digest(path) != crop["hash"]:
            problems.append(f"{crop['name']}: changed since the review was written")
        entry = entries.get(crop["name"])
        if entry is None:
            problems.append(f"{crop['name']}: not in {SIGNOFF}; run review again")
        elif entry.get("verdict") != "clean":
            problems.append(
                f"{crop['name']}: verdict is '{entry.get('verdict', 'pending')}'"
                + (f" ({entry.get('defects')})" if entry.get("defects") else "")
            )
    review_dir = out / "review"
    if review_dir.is_dir():
        listed = {Path(crop["path"]).name for crop in crops}
        for path in sorted(review_dir.glob("*.svg")):
            if path.name not in listed:
                problems.append(f"{path.name}: not in {FILE}; run review again")
    return problems
