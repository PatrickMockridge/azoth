"""The FEED package: its folder, its manifest and the check that gates the issue.

The manifest is the register of record. A file under a deliverable folder that the manifest
does not name is a finding, not an attachment; a drawing without its DEXPI validation, a
calculation sheet without its record, an economics metric without a band, or a blocking open
risk is a finding too. The check reads files and hashes; the guard reads plan state. Neither
pretends to be the other.
"""

from __future__ import annotations

import hashlib
import json
import tomllib
import zipfile
from pathlib import Path
from typing import Any

from azoth.feed import risk as risk_register
from azoth.feed import toml as toml_writer
from azoth.feed import workspaces as workspace_registry

SCHEMA = "azoth.feed-package/1"
DIRECTORIES = (
    "report",
    "calculations",
    "drawings",
    "model",
    "data",
    "hazop",
    "risks",
    "economics",
)
IGNORED = {"manifest.toml", "SHA256SUMS"}
IGNORED_PREFIXES = ("build/", ".git/")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def init(root: Path, *, case: str, revision: str = "A") -> list[Path]:
    """Scaffold the folder. Refuses a directory that already holds deliverables."""
    root = Path(root)
    if root.exists() and any(root.iterdir()):
        raise FileExistsError(f"{root} is not empty")
    written: list[Path] = []
    for directory in DIRECTORIES:
        (root / directory).mkdir(parents=True, exist_ok=True)
    (root / "materials").mkdir(parents=True, exist_ok=True)
    (root / "model" / "records").mkdir(parents=True, exist_ok=True)
    manifest = {
        "schema": SCHEMA,
        "case": case,
        "revision": revision,
        "status": "draft",
        "document": [],
        "calculation": [],
        "drawing": [],
        "signoff": [],
    }
    files = {
        "README.md": f"# {case} FEED package\n\nRevision {revision}.\n",
        "assumptions.md": "# Assumptions\n",
        "verification.md": "# Verification\n",
        "manifest.toml": toml_writer.dumps(manifest),
        "evidence.toml": f'schema = "azoth.evidence/1"\ncase = {json.dumps(case)}\n',
        "risks/risk_register.toml": toml_writer.dumps(
            {"schema": risk_register.SCHEMA, "case": case, "risk": []}
        ),
        "economics/economics.toml": toml_writer.dumps(
            {"schema": "azoth.feed-economics/1", "case": case}
        ),
    }
    for name, text in files.items():
        path = root / name
        _write(path, text)
        written.append(path)
    return written


def _manifest(root: Path) -> dict[str, Any]:
    path = root / "manifest.toml"
    if not path.is_file():
        raise FileNotFoundError(f"{path} is missing")
    return tomllib.loads(path.read_text(encoding="utf-8"))


def _listed_paths(manifest: dict[str, Any]) -> set[str]:
    listed: set[str] = set()
    for document in manifest.get("document", []):
        listed.add(str(document.get("path", "")))
    for calculation in manifest.get("calculation", []):
        sheet = str(calculation.get("sheet", ""))
        record = str(calculation.get("record", ""))
        listed.update({sheet, record})
        if sheet.endswith(".md"):
            listed.add(sheet[:-3] + ".ipynb")
    for drawing in manifest.get("drawing", []):
        for key in ("dexpi", "validation", "dxf", "svg", "pdf", "source", "register"):
            value = drawing.get(key)
            if value:
                listed.add(str(value))
    for signoff in manifest.get("signoff", []):
        evidence = signoff.get("evidence")
        if evidence:
            listed.add(str(evidence))
    listed.update(
        {
            "risks/risk_register.toml",
            "economics/economics.toml",
            "materials/materials.toml",
        }
    )
    listed.discard("")
    return listed


def _unlisted(root: Path, manifest: dict[str, Any]) -> list[str]:
    listed = _listed_paths(manifest)
    findings: list[str] = []
    for directory in (*DIRECTORIES, "materials"):
        base = root / directory
        if not base.is_dir():
            continue
        for path in sorted(base.rglob("*")):
            if not path.is_file():
                continue
            relative = path.relative_to(root).as_posix()
            if relative in listed or relative in IGNORED:
                continue
            if any(relative.startswith(prefix) for prefix in IGNORED_PREFIXES):
                continue
            if path.name == ".gitignore":
                continue
            findings.append(f"{relative}: not listed in the manifest")
    return findings


def _check_drawings(root: Path, manifest: dict[str, Any], *, require_pdf: bool) -> list[str]:
    findings: list[str] = []
    for drawing in manifest.get("drawing", []):
        number = str(drawing.get("number", "drawing?"))
        for key in ("dexpi", "validation", "svg"):
            value = drawing.get(key)
            if not value:
                findings.append(f"{number}: {key} is not named")
                continue
            path = root / str(value)
            if not path.is_file():
                findings.append(f"{number}: {value} is missing")
        if require_pdf and not drawing.get("pdf"):
            findings.append(f"{number}: no PDF was issued")
        validation = drawing.get("validation")
        if validation and (root / str(validation)).is_file():
            try:
                report = json.loads((root / str(validation)).read_text(encoding="utf-8"))
            except json.JSONDecodeError:
                findings.append(f"{number}: the validation report is not JSON")
            else:
                if report.get("ok") is not True and not report.get("valid", False):
                    findings.append(f"{number}: the DEXPI validation did not pass")
        if not drawing.get("dexpi_profile"):
            findings.append(f"{number}: no DEXPI profile is declared")
        if not drawing.get("checked_by"):
            findings.append(f"{number}: no independent checker is recorded")
    return findings


def _check_calculations(root: Path, manifest: dict[str, Any]) -> list[str]:
    findings: list[str] = []
    for calculation in manifest.get("calculation", []):
        identifier = str(calculation.get("id", calculation.get("sheet", "calculation?")))
        sheet = calculation.get("sheet")
        record = calculation.get("record")
        if not sheet or not (root / str(sheet)).is_file():
            findings.append(f"{identifier}: the sheet is missing")
        if not record or not (root / str(record)).is_file():
            findings.append(f"{identifier}: the run record is missing")
        if sheet and (root / str(sheet)).is_file():
            text = (root / str(sheet)).read_text(encoding="utf-8")
            for heading in (
                "## Calculation and purpose",
                "## Method and source",
                "## Inputs",
                "## Outputs",
                "## Checks",
                "## Provenance",
                "## Reproduce",
                "## Limits",
            ):
                if heading not in text:
                    findings.append(f"{identifier}: {heading} is missing")
        if record and (root / str(record)).is_file():
            try:
                envelope = json.loads((root / str(record)).read_text(encoding="utf-8"))
            except json.JSONDecodeError:
                findings.append(f"{identifier}: the record is not JSON")
            else:
                if not (envelope.get("record") or {}).get("record_sha256"):
                    findings.append(f"{identifier}: the record carries no hash")
    return findings


def _check_risks(root: Path) -> list[str]:
    path = root / "risks" / "risk_register.toml"
    if not path.is_file():
        return ["risks/risk_register.toml is missing"]
    register = tomllib.loads(path.read_text(encoding="utf-8"))
    findings = risk_register.validate(register)
    blocking = [
        row.get("id")
        for row in register.get("risk", [])
        if row.get("gate") == "blocks-headline" and row.get("status") != "closed"
    ]
    if blocking:
        findings.append(f"the headline gate is blocked by {', '.join(map(str, blocking))}")
    return findings


def _check_economics(root: Path) -> list[str]:
    path = root / "economics" / "economics.toml"
    if not path.is_file():
        return ["economics/economics.toml is missing"]
    document = tomllib.loads(path.read_text(encoding="utf-8"))
    gate = document.get("headline_gate") or {}
    if gate.get("status") != "clear":
        return [f"the economics gate is {gate.get('status') or 'missing'}"]
    findings: list[str] = []
    for metric in ("capex", "opex", "levelised"):
        block = document.get(metric)
        if not isinstance(block, dict):
            findings.append(f"economics: {metric} is missing")
            continue
        if not all(key in block for key in ("central", "low", "high")):
            findings.append(f"economics: {metric} has no central/low/high band")
    npv = document.get("npv")
    if isinstance(npv, dict) and not all(key in npv for key in ("central", "low", "high")):
        findings.append("economics: npv has no central/low/high band")
    return findings


def _check_revision(manifest: dict[str, Any]) -> list[str]:
    revision = manifest.get("revision")
    if not revision:
        return ["manifest: no revision"]
    findings: list[str] = []
    for document in manifest.get("document", []):
        if document.get("role") == "report" and document.get("revision") not in (None, revision):
            findings.append(
                f"report revision {document.get('revision')} does not match manifest {revision}"
            )
    for drawing in manifest.get("drawing", []):
        if drawing.get("revision") not in (None, revision):
            findings.append(
                f"{drawing.get('number')} revision {drawing.get('revision')} does not match "
                f"manifest {revision}"
            )
    return findings


DOCUMENT_KINDS = {
    "report": "report",
    "figure": "figure",
    "data": "data-analysis",
    "data-analysis": "data-analysis",
    "economics": "economics-table",
    "risk": "risk-row",
    "package": "package",
}


def _check_workspaces(
    manifest: dict[str, Any], workspaces: dict[str, dict[str, Any]] | None
) -> list[str]:
    if not workspaces:
        return []
    findings: list[str] = []
    drawing_workspace = workspace_registry.for_kind(workspaces, "drawing")
    for drawing in manifest.get("drawing", []):
        label = str(drawing.get("number") or drawing.get("id") or "drawing")
        for key in ("dexpi", "validation", "dxf", "svg", "pdf"):
            value = drawing.get(key)
            if value:
                findings += workspace_registry.check_path(
                    workspaces, "drawing", str(value), f"{label}: {key}"
                )
        checked = drawing.get("checked_by")
        if (
            checked
            and drawing_workspace
            and drawing_workspace.get("checker")
            and checked != drawing_workspace["checker"]
        ):
            findings.append(f"{label}: checked_by {checked} is not {drawing_workspace['checker']}")
    calculation_workspace = workspace_registry.for_kind(workspaces, "calculation-sheet")
    for calculation in manifest.get("calculation", []):
        label = str(calculation.get("id") or calculation.get("sheet") or "calculation")
        for key in ("sheet", "record"):
            value = calculation.get(key)
            if value:
                findings += workspace_registry.check_path(
                    workspaces, "calculation-sheet", str(value), f"{label}: {key}"
                )
        checked = calculation.get("checked_by")
        if (
            checked
            and calculation_workspace
            and calculation_workspace.get("checker")
            and checked != calculation_workspace["checker"]
        ):
            findings.append(
                f"{label}: checked_by {checked} is not {calculation_workspace['checker']}"
            )
    for document in manifest.get("document", []):
        role = str(document.get("role", ""))
        kind = DOCUMENT_KINDS.get(role)
        if kind is None:
            continue
        path = document.get("path")
        if path:
            findings += workspace_registry.check_path(workspaces, kind, str(path), f"{role} {path}")
        checked = document.get("checked_by")
        workspace = workspace_registry.for_kind(workspaces, kind)
        if checked and workspace and workspace.get("checker") and checked != workspace["checker"]:
            findings.append(f"{role} {path}: checked_by {checked} is not {workspace['checker']}")
    return findings


def check(
    root: Path,
    *,
    require_pdf: bool = False,
    workspaces: dict[str, dict[str, Any]] | None = None,
) -> dict[str, Any]:
    """Validate the folder, its manifest, its hashes and the artefact rules."""
    root = Path(root)
    findings: list[str] = []
    for directory in DIRECTORIES:
        if not (root / directory).is_dir():
            findings.append(f"{directory}/ is missing")
    for name in ("README.md", "assumptions.md", "verification.md", "manifest.toml"):
        if not (root / name).is_file():
            findings.append(f"{name} is missing")
    try:
        manifest = _manifest(root)
    except (FileNotFoundError, tomllib.TOMLDecodeError) as error:
        return {"ok": False, "findings": [*findings, str(error)], "summary": {}}
    if manifest.get("schema") != SCHEMA:
        findings.append(f"manifest schema is {manifest.get('schema')!r}, not {SCHEMA}")
    if not any(row.get("role") == "report" for row in manifest.get("document", [])):
        findings.append("manifest: no report document")
    if not manifest.get("drawing"):
        findings.append("manifest: no drawing")
    if not manifest.get("calculation"):
        findings.append("manifest: no calculation sheet")
    findings += _check_revision(manifest)
    findings += _check_drawings(root, manifest, require_pdf=require_pdf)
    findings += _check_calculations(root, manifest)
    findings += _check_risks(root)
    findings += _check_economics(root)
    findings += _check_workspaces(manifest, workspaces)
    findings += workspace_registry.check_signoffs(manifest)
    findings += _unlisted(root, manifest)
    for row in manifest.get("document", []):
        path = root / str(row.get("path", ""))
        if not path.is_file():
            findings.append(f"{row.get('path')}: missing")
        elif row.get("sha256") and sha256(path) != row["sha256"]:
            findings.append(f"{row.get('path')}: hash does not match")
    return {
        "ok": not findings,
        "findings": findings,
        "summary": {
            "documents": len(manifest.get("document", [])),
            "calculations": len(manifest.get("calculation", [])),
            "drawings": len(manifest.get("drawing", [])),
        },
        "manifest_sha256": sha256(root / "manifest.toml"),
    }


def seal(
    root: Path,
    *,
    require_pdf: bool = False,
    zip_path: Path | None = None,
    workspaces: dict[str, dict[str, Any]] | None = None,
) -> dict[str, Any]:
    """Check, write every hash into the manifest, then SHA256SUMS and the zip."""
    root = Path(root)
    result = check(root, require_pdf=require_pdf, workspaces=workspaces)
    if not result["ok"]:
        return result
    manifest = _manifest(root)
    for section in ("document", "calculation", "drawing"):
        for row in manifest.get(section, []):
            path = row.get("path") or row.get("sheet")
            if path and (root / str(path)).is_file():
                row["sha256"] = sha256(root / str(path))
    manifest["status"] = "issued"
    (root / "manifest.toml").write_text(toml_writer.dumps(manifest), encoding="utf-8")
    listed = sorted(_listed_paths(manifest))
    lines = [f"{sha256(root / path)}  {path}" for path in listed if (root / path).is_file()]
    (root / "SHA256SUMS").write_text("\n".join(lines) + "\n", encoding="utf-8")
    if zip_path is not None:
        with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as archive:
            for path in listed:
                full = root / path
                if full.is_file():
                    archive.write(full, path)
            archive.write(root / "manifest.toml", "manifest.toml")
            archive.write(root / "SHA256SUMS", "SHA256SUMS")
    return {**result, "sealed": True, "manifest_sha256": sha256(root / "manifest.toml")}
