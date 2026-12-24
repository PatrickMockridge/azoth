#!/usr/bin/env python3
"""Check the explicit azoth extension register and bounds.

An explicit extension is not a NeqSim port and not a registered azoth
calculation. It is allowed only when a record under ``specs/extensions/`` names
its status, methods, implementation surfaces, evidence and limits, and when its
implementation carries that provenance and does not open a silent parallel
numeric path. This check refuses:

* an extension record missing its schema, status, methods, limits or evidence;
* a registered calculation named by a record that has no spec;
* an implementation or evidence path that does not exist;
* a provenance carrier that does not mark the extension;
* a public EOS extension surface not declared by a record;
* a Python extension implementation that imports private reference kernels
  outside the record's declared reference route.

    python tools/check_extensions.py
"""

from __future__ import annotations

import ast
import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXTENSION_DIR = ROOT / "specs" / "extensions"
SCHEMA = "azoth.extension/1"
REQUIRED = (
    "schema",
    "id",
    "name",
    "kind",
    "status",
    "port_status",
    "summary",
    "method_references",
    "registered_calculations",
    "implementation_paths",
    "evidence",
    "limits",
    "provenance_rust",
    "provenance_python",
)
PORT_STATUS_PREFIX = "not a NeqSim port; not a registered azoth calculation"
PRIVATE_PREFIXES = ("azoth.eos.reference", "azoth.reactions.reference", "azoth._core")


def _documents(root: pathlib.Path = ROOT) -> list[tuple[pathlib.Path, dict[str, object]]]:
    out: list[tuple[pathlib.Path, dict[str, object]]] = []
    directory = root / "specs" / "extensions"
    if not directory.is_dir():
        return out
    for path in sorted(directory.glob("*.toml")):
        out.append((path, tomllib.loads(path.read_text(encoding="utf-8"))))
    return out


def _registered_ids(root: pathlib.Path) -> set[str]:
    ids: set[str] = set()
    for tree in ("calcs", "models"):
        directory = root / "specs" / tree
        if not directory.is_dir():
            continue
        for path in directory.rglob("*.toml"):
            try:
                doc = tomllib.loads(path.read_text(encoding="utf-8"))
            except tomllib.TOMLDecodeError:
                continue
            value = doc.get("id")
            if isinstance(value, str):
                ids.add(value)
    return ids


def _imports(path: pathlib.Path) -> set[str]:
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    names: set[str] = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            names.update(alias.name for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module:
            names.add(node.module)
    return names


def _surface_problems(root: pathlib.Path, surface: object) -> list[str]:
    if not isinstance(surface, str) or "::" not in surface:
        return [f"extension_surfaces entry {surface!r} must be PATH::symbol"]
    relative, symbol = surface.split("::", 1)
    path = root / relative
    if not path.is_file():
        return [f"extension surface path {relative} does not exist"]
    text = path.read_text(encoding="utf-8")
    prefix = r"pub\s+fn" if path.suffix == ".rs" else r"def"
    pattern = rf"\b{prefix}\s+{re.escape(symbol)}\b"
    if not re.search(pattern, text):
        return [f"extension surface {surface} names no public function"]
    return []


def check(root: pathlib.Path = ROOT) -> list[str]:
    problems: list[str] = []
    documents = _documents(root)
    if not documents:
        return ["specs/extensions has no extension records"]
    registered = _registered_ids(root)
    declared_surfaces: set[str] = set()
    declared_reference_routes: set[pathlib.Path] = set()

    for path, doc in documents:
        where = path.relative_to(root)
        for field in REQUIRED:
            if field not in doc:
                problems.append(f"{where}: missing `{field}`")
        if doc.get("schema") != SCHEMA:
            problems.append(f"{where}: `schema` must be `{SCHEMA}`")
        if doc.get("kind") != "explicit-extension":
            problems.append(f"{where}: `kind` must be `explicit-extension`")
        status = doc.get("port_status")
        if not isinstance(status, str) or not status.startswith(PORT_STATUS_PREFIX):
            problems.append(f"{where}: `port_status` must start with `{PORT_STATUS_PREFIX}`")
        for field in ("method_references", "limits", "evidence", "implementation_paths"):
            value = doc.get(field)
            if not isinstance(value, list) or not value:
                problems.append(f"{where}: `{field}` must be a non-empty list")
        for field in ("implementation_paths", "evidence"):
            value = doc.get(field)
            if isinstance(value, list):
                for item in value:
                    if not isinstance(item, str) or not (root / item).exists():
                        problems.append(f"{where}: `{field}` path {item!r} does not exist")
        registered_used = doc.get("registered_calculations")
        if isinstance(registered_used, list):
            for calc_id in registered_used:
                if not isinstance(calc_id, str) or calc_id not in registered:
                    problems.append(f"{where}: registered calculation {calc_id!r} has no spec")
        else:
            problems.append(f"{where}: `registered_calculations` must be a list")

        provenance_rust = root / str(doc.get("provenance_rust", ""))
        provenance_python = root / str(doc.get("provenance_python", ""))
        for carrier in (provenance_rust, provenance_python):
            if not carrier.is_file():
                relative = carrier.relative_to(root)
                problems.append(f"{where}: provenance carrier {relative} is missing")
                continue
            text = carrier.read_text(encoding="utf-8")
            for needle in ("application-extension", PORT_STATUS_PREFIX):
                if needle not in text:
                    problems.append(
                        f"{where}: provenance carrier {carrier.relative_to(root)} lacks {needle!r}"
                    )

        surfaces = doc.get("extension_surfaces", [])
        if isinstance(surfaces, list):
            for surface in surfaces:
                problems.extend(f"{where}: {item}" for item in _surface_problems(root, surface))
                if isinstance(surface, str):
                    declared_surfaces.add(surface)
        elif surfaces:
            problems.append(f"{where}: `extension_surfaces` must be a list")

        route = doc.get("reference_route_python")
        if route:
            route_path = root / str(route)
            if not route_path.is_file():
                problems.append(f"{where}: reference route {route} does not exist")
            else:
                declared_reference_routes.add(route_path.resolve())
                allowed = doc.get("allowed_reference_imports", [])
                if not isinstance(allowed, list) or not allowed:
                    problems.append(
                        f"{where}: a reference route must declare `allowed_reference_imports`"
                    )
                else:
                    used = _imports(route_path)
                    for name in sorted(used):
                        private = any(
                            name == p or name.startswith(p + ".") for p in PRIVATE_PREFIXES
                        )
                        if private and not any(
                            name == a or name.startswith(a + ".") for a in allowed
                        ):
                            problems.append(
                                f"{where}: reference route imports undeclared "
                                f"private module {name!r}"
                            )

        route = doc.get("reference_route_python")
        implementation_paths = doc.get("implementation_paths", [])
        if isinstance(implementation_paths, list):
            for item in implementation_paths:
                if not isinstance(item, str):
                    continue
                module_path = root / item
                if not module_path.is_file() or module_path.suffix != ".py":
                    continue
                if module_path.resolve() in declared_reference_routes:
                    continue
                for name in sorted(_imports(module_path)):
                    if any(name == p or name.startswith(p + ".") for p in PRIVATE_PREFIXES):
                        problems.append(
                            f"{module_path.relative_to(root)} imports private kernel {name!r}; "
                            "use the extension's declared reference route"
                        )
                if route:
                    route_module = pathlib.Path(str(route)).stem
                    if route_module not in module_path.read_text(encoding="utf-8"):
                        relative = module_path.relative_to(root)
                        problems.append(
                            f"{relative} does not use its declared reference route {route}"
                        )

    # Any public EOS extension surface must be declared by a record.
    eos_dir = root / "crates" / "azoth-eos" / "src"
    if eos_dir.is_dir():
        for source in sorted(eos_dir.rglob("*.rs")):
            text = source.read_text(encoding="utf-8")
            for match in re.finditer(r"\bpub\s+fn\s+([A-Za-z_][A-Za-z0-9_]*)\b", text):
                symbol = match.group(1)
                if symbol == "furst_electrolyte_full_state":
                    surface = f"{source.relative_to(root).as_posix()}::{symbol}"
                    if surface not in declared_surfaces:
                        problems.append(
                            f"{surface} is a public extension surface not declared "
                            "in specs/extensions"
                        )

    # The closure and electrolyte implementations must not bypass their extension records.
    for surface in sorted(declared_surfaces):
        relative, symbol = surface.split("::", 1)
        if relative.endswith(".rs"):
            text = (root / relative).read_text(encoding="utf-8")
            lowered = text.lower()
            if "explicit extension" not in lowered and "explicit azoth extension" not in lowered:
                problems.append(
                    f"{relative}: public extension surface `{symbol}` is not "
                    "documented as an explicit extension"
                )

    return problems


def main() -> int:
    problems = check(ROOT)
    if problems:
        print("check_extensions:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    count = len(_documents(ROOT))
    print(f"check_extensions: OK ({count} extension record(s))")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
