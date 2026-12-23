#!/usr/bin/env python3
"""Refuse a closure-critical spec that does not declare its closure.

An implicit calculation with more than one unknown can look closed while a direction is
free. The closure contract in ``docs/src/calculus/closure.md`` requires a declaration of
the variables, equations, declared free dimension and directions, and a certificate with
every result. A spec that marks itself ``closure_critical = true`` without that
declaration is refused before any number is produced.

    python tools/check_closure.py
"""

from __future__ import annotations

import pathlib
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
REQUIRED_FIELDS = (
    "schema",
    "variables",
    "equations",
    "declared_dof",
    "directions",
    "certificate",
)
SCHEMA = "azoth.closure/1"


def _specs(root: pathlib.Path) -> list[pathlib.Path]:
    directory = root / "specs"
    if not directory.is_dir():
        return []
    return sorted(directory.rglob("*.toml"))


def check_root(root: pathlib.Path) -> tuple[int, list[str]]:
    """Return the number of specs read and the closure problems they contain."""
    problems: list[str] = []
    checked = 0
    for path in _specs(root):
        relative = path.relative_to(root)
        try:
            document = tomllib.loads(path.read_text(encoding="utf-8"))
        except tomllib.TOMLDecodeError as error:
            problems.append(f"{relative}: not valid TOML ({error})")
            continue
        critical = document.get("closure_critical")
        closure = document.get("closure")
        if critical is not None and not isinstance(critical, bool):
            problems.append(f"{relative}: `closure_critical` must be a boolean")
            continue
        if closure is not None and critical is not True:
            problems.append(
                f"{relative}: has a `[closure]` block but does not declare "
                "`closure_critical = true`"
            )
            continue
        if critical is not True:
            continue
        checked += 1
        if not isinstance(closure, dict):
            problems.append(f"{relative}: `closure_critical = true` requires a `[closure]` table")
            continue
        for field in REQUIRED_FIELDS:
            if field not in closure:
                problems.append(f"{relative}: `[closure]` is missing `{field}`")
        if closure.get("schema") != SCHEMA:
            problems.append(f"{relative}: `closure.schema` must be `{SCHEMA}`")
        for field in ("variables", "equations", "directions"):
            value = closure.get(field)
            if not isinstance(value, list) or not value:
                problems.append(f"{relative}: `closure.{field}` must be a non-empty list")
            elif not all(isinstance(item, str) and item.strip() for item in value):
                problems.append(
                    f"{relative}: every `closure.{field}` entry must be a non-empty string"
                )
        dof = closure.get("declared_dof")
        if isinstance(dof, bool) or not isinstance(dof, int) or dof < 0:
            problems.append(f"{relative}: `closure.declared_dof` must be a non-negative integer")
        if closure.get("certificate") != "required":
            problems.append(f"{relative}: `closure.certificate` must be `required`")
    return checked, problems


def main() -> int:
    checked, problems = check_root(ROOT)
    if problems:
        for problem in problems:
            print(problem, file=sys.stderr)
        print(f"{len(problems)} closure problem(s); not passing", file=sys.stderr)
        return 1
    print(f"{checked} closure-critical spec(s) checked; every one declares its closure")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
