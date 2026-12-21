"""JSON bridge for the DeepSeek Harness plugin.

    python -m azoth.pnid.design.bridge --action ACTION --args-json JSON|-

It writes one ``azoth.pid/1`` envelope on stdout. The action is one of
``rules``, ``symbol``, ``check``, ``elaborate``, ``expand``, ``project``,
``lists``, ``seed``, ``review``, ``signoff``, ``gold`` or ``version``. Inputs
are the same document and paths the command line takes; the plugin validates
the argument shape before spawning.
"""

from __future__ import annotations

import argparse
import json
import sys
import tomllib
from pathlib import Path
from typing import Any

SCHEMA = "azoth.pid/1"


class BridgeError(Exception):
    def __init__(self, kind: str, message: str):
        super().__init__(message)
        self.kind = kind


def _load(path: str, profile_name: str | None = None):
    from pydantic import ValidationError

    from . import templates
    from .model import load
    from .profile import Profile

    try:
        model = load(path)
    except (ValidationError, templates.TemplateError, FileNotFoundError) as error:
        raise BridgeError("ModelInvalid", f"model does not validate: {error}") from error
    profile = Profile.load(profile_name or model.profile)
    return model, profile


def _findings(findings) -> list[dict[str, str]]:
    return [
        {
            "rule": finding.rule,
            "severity": finding.severity,
            "where": finding.where,
            "message": finding.message,
        }
        for finding in findings
    ]


def action_rules(args: dict[str, Any]) -> dict[str, Any]:
    from . import cli
    from .data import path, practice_index

    index = practice_index()
    if args.get("list") or not (args.get("rule_id") or args.get("topic")):
        topics = [
            {
                "file": topic["file"],
                "title": topic["title"],
                "rules": list(topic["rules"]),
            }
            for topic in index["topic"]
        ]
        return {"kind": "rules", "topics": topics}
    if args.get("topic"):
        topic_name = str(args["topic"])
        rule_ids = [rule["id"] for rule in index["rule"] if rule["topic"] == topic_name]
        if not rule_ids:
            raise BridgeError("RuleNotFound", f"no practice topic {topic_name!r}; use list")
        text = path(f"practices/{topic_name}").read_text(encoding="utf-8")
        blocks = []
        for rule_id in rule_ids:
            found = cli._rule_block(text, rule_id)
            if found:
                blocks.append(found[1])
        return {
            "kind": "rules",
            "topic": topic_name,
            "rules": rule_ids,
            "text": "\n\n".join(blocks),
        }
    rule_id = str(args["rule_id"]).upper()
    row = next((rule for rule in index["rule"] if rule["id"] == rule_id), None)
    if row is None:
        raise BridgeError("RuleNotFound", f"no rule {rule_id!r}; use list")
    text = path(f"practices/{row['topic']}").read_text(encoding="utf-8")
    found = cli._rule_block(text, rule_id)
    if found is None:
        raise BridgeError(
            "RuleNotFound", f"rule {rule_id} is in the index but has no text in {row['topic']}"
        )
    return {"kind": "rules", "rule_id": rule_id, "topic": row["topic"], "text": found[1]}


def action_symbol(args: dict[str, Any]) -> dict[str, Any]:
    from pydantic import ValidationError

    from .model import Item
    from .symbol_map import UnmappedItem, all_symbol_ids, symbol_for

    if args.get("list") or not args.get("kind"):
        return {"kind": "symbol", "symbols": sorted(all_symbol_ids())}
    try:
        item = Item(kind=args["kind"], type=args.get("type"), role=args.get("role"))
        symbol = symbol_for(item)
    except (ValidationError, UnmappedItem) as error:
        raise BridgeError("SymbolUnmapped", str(error)) from error
    return {
        "kind": "symbol",
        "kind_of_item": args["kind"],
        "type": args.get("type"),
        "role": args.get("role"),
        "symbol": " ".join(part for part in symbol if part),
    }


def action_check(args: dict[str, Any]) -> dict[str, Any]:
    from .check_model import basis_register, check

    path = args.get("model")
    if not path:
        raise BridgeError("UsageError", "check needs `model`")
    model, profile = _load(str(path), args.get("profile"))
    findings = check(model, profile)
    errors = sum(finding.severity == "error" for finding in findings)
    warnings = len(findings) - errors
    basis = []
    if args.get("basis", True):
        basis = [
            {"where": where, "rule": rule, "reason": reason}
            for where, rule, reason in basis_register(model)
        ]
    return {
        "kind": "check",
        "ok": errors == 0,
        "errors": errors,
        "warnings": warnings,
        "findings": _findings(findings),
        "basis": basis,
        "counts": {
            "equipment": len(model.equipment),
            "lines": len(model.lines),
            "instruments": len(model.instruments),
            "sheets": len(model.sheets),
        },
    }


def action_elaborate(args: dict[str, Any]) -> dict[str, Any]:
    from pydantic import ValidationError

    from . import elaborate as elaborate_mod
    from . import templates
    from .model import load_raw, to_toml
    from .profile import Profile

    path = args.get("model")
    if not path:
        raise BridgeError("UsageError", "elaborate needs `model`")
    try:
        model = load_raw(str(path))
        profile = Profile.load(args.get("profile") or model.profile)
        changes, left = elaborate_mod.elaborate(model, profile)
    except (ValidationError, templates.TemplateError, FileNotFoundError) as error:
        raise BridgeError("ModelInvalid", f"model does not validate: {error}") from error
    wrote = None
    if args.get("out"):
        out = Path(str(args["out"]))
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(to_toml(model), encoding="utf-8", newline="\n")
        wrote = str(out)
    errors = sum(finding.severity == "error" for finding in left)
    return {
        "kind": "elaborate",
        "ok": errors == 0,
        "changes": [str(change) for change in changes],
        "left": _findings(left),
        "errors": errors,
        "wrote": wrote,
    }


def action_expand(args: dict[str, Any]) -> dict[str, Any]:
    from pydantic import ValidationError

    from . import templates
    from .model import load_raw, to_toml

    path = args.get("model")
    if not path:
        raise BridgeError("UsageError", "expand needs `model`")
    try:
        model = templates.expand(load_raw(str(path)))
    except (ValidationError, templates.TemplateError, FileNotFoundError) as error:
        raise BridgeError("ModelInvalid", f"model does not validate: {error}") from error
    text = to_toml(model)
    wrote = None
    if args.get("out"):
        out = Path(str(args["out"]))
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(text, encoding="utf-8", newline="\n")
        wrote = str(out)
    return {"kind": "expand", "ok": True, "toml": text, "wrote": wrote}


def action_project(args: dict[str, Any]) -> dict[str, Any]:
    from azoth._toml import dumps as toml_dumps

    from .lists import build_lists, lists_document, write_csv
    from .project import _safe_stem, project_model, project_set

    path = args.get("model")
    if not path:
        raise BridgeError("UsageError", "project needs `model`")
    model, profile = _load(str(path), args.get("profile"))
    if args.get("set"):
        projected = project_set(model, profile)
        out = Path(str(args["out"])) if args.get("out") else None
        files: list[str] = []
        if out is not None:
            out.mkdir(parents=True, exist_ok=True)
            for number, text in projected.documents.items():
                target = out / f"{_safe_stem(number)}.pnid.toml"
                target.write_text(text, encoding="utf-8", newline="\n")
                files.append(str(target))
            (out / "set.toml").write_text(projected.set_toml, encoding="utf-8", newline="\n")
            files.append(str(out / "set.toml"))
            tables = build_lists(model, profile, projected.views)
            (out / "lists.toml").write_text(
                toml_dumps(lists_document(model, tables)), encoding="utf-8", newline="\n"
            )
            files.append(str(out / "lists.toml"))
            files.extend(str(p) for p in write_csv(tables, out / "lists"))
        return {
            "kind": "project",
            "ok": True,
            "set": True,
            "sheets": [
                {
                    "number": row["number"],
                    "title": row["title"],
                    "file": row["file"],
                    "kind": row["kind"],
                }
                for row in tomllib.loads(projected.set_toml)["sheet"]
            ],
            "set_toml": projected.set_toml,
            "documents": projected.documents,
            "written": files,
        }
    try:
        text = project_model(model, sheet=args.get("sheet"))
    except ValueError as error:
        raise BridgeError("ProjectRefused", f"cannot project: {error}") from error
    wrote = None
    if args.get("out"):
        out = Path(str(args["out"]))
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(text, encoding="utf-8", newline="\n")
        wrote = str(out)
    return {
        "kind": "project",
        "ok": True,
        "set": False,
        "sheet": args.get("sheet"),
        "toml": text,
        "wrote": wrote,
    }


def action_lists(args: dict[str, Any]) -> dict[str, Any]:
    from azoth._toml import dumps as toml_dumps

    from .lists import build_lists, lists_document, write_csv

    path = args.get("model")
    if not path:
        raise BridgeError("UsageError", "lists needs `model`")
    model, profile = _load(str(path), args.get("profile"))
    tables = build_lists(model, profile)
    text = toml_dumps(lists_document(model, tables))
    wrote = None
    csv_files: list[str] = []
    if args.get("out"):
        out = Path(str(args["out"]))
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(text, encoding="utf-8", newline="\n")
        wrote = str(out)
    if args.get("csv"):
        csv_files = [str(p) for p in write_csv(tables, Path(str(args["csv"])))]
    return {
        "kind": "lists",
        "ok": True,
        "lists": tables,
        "toml": text,
        "wrote": wrote,
        "csv": csv_files,
    }


def action_seed(args: dict[str, Any]) -> dict[str, Any]:
    from .model import to_toml
    from .profile import Profile
    from .seed import seed_model

    path = args.get("flowsheet")
    if not path:
        raise BridgeError("UsageError", "seed needs `flowsheet`")
    try:
        model, report = seed_model(
            str(path),
            Profile.load(args.get("profile")) if args.get("profile") else None,
            args.get("sheet"),
        )
    except (ValueError, FileNotFoundError, tomllib.TOMLDecodeError) as error:
        raise BridgeError("ModelInvalid", f"cannot seed: {error}") from error
    text = to_toml(model)
    wrote = None
    if args.get("out"):
        out = Path(str(args["out"]))
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(text, encoding="utf-8", newline="\n")
        wrote = str(out)
    return {
        "kind": "seed",
        "ok": True,
        "toml": text,
        "wrote": wrote,
        "equipment": report.equipment,
        "lines": report.lines,
        "junctions": report.junctions,
        "skipped_instruments": report.skipped_instruments,
        "skipped_signals": report.skipped_signals,
        "unmapped_units": report.unmapped_units,
        "notes": report.notes,
    }


def action_review(args: dict[str, Any]) -> dict[str, Any]:
    from .review import review

    svgs = args.get("svgs")
    out = args.get("out")
    if not svgs or not out:
        raise BridgeError("UsageError", "review needs `svgs` and `out`")
    grid = str(args.get("grid", "3x2")).lower()
    try:
        cols, rows = (int(part) for part in grid.split("x", 1))
        if cols < 1 or rows < 1:
            raise ValueError
    except ValueError as error:
        raise BridgeError("UsageError", f"bad grid {grid!r}; use COLUMNSxROWS") from error
    try:
        document = review(
            str(svgs),
            str(out),
            model_path=args.get("model"),
            set_path=args.get("set"),
            azoth=args.get("azoth"),
            grid=(cols, rows),
        )
    except (ValueError, FileNotFoundError, tomllib.TOMLDecodeError) as error:
        raise BridgeError("ModelInvalid", f"cannot review: {error}") from error
    signoff = tomllib.loads((Path(str(out)) / "visual-review.toml").read_text(encoding="utf-8"))
    errors = [finding for finding in document["finding"] if finding["severity"] == "error"]
    pending = [row for row in signoff.get("crop", []) if row.get("verdict") != "clean"]
    return {
        "kind": "review",
        "ok": not errors,
        "crops": len(document["crop"]),
        "sheets": len(document["sheet"]),
        "blocking": len(errors),
        "pending": len(pending),
        "findings": document["finding"],
        "rendering": document["rendering"],
        "review": str(Path(str(out)) / "review.toml"),
        "signoff": str(Path(str(out)) / "visual-review.toml"),
        "summary": str(Path(str(out)) / "summary.md"),
    }


def action_signoff(args: dict[str, Any]) -> dict[str, Any]:
    from .review import refresh_summary, signoff_problems

    out = args.get("out")
    if not out:
        raise BridgeError("UsageError", "signoff needs `out`")
    try:
        refresh_summary(str(out))
        problems = signoff_problems(str(out))
    except (ValueError, FileNotFoundError, tomllib.TOMLDecodeError) as error:
        raise BridgeError("ModelInvalid", f"cannot sign off: {error}") from error
    return {"kind": "signoff", "ok": not problems, "problems": problems}


def action_gold(args: dict[str, Any]) -> dict[str, Any]:
    from .gold import gold_document, gold_toml
    from .legend import LEGEND_NUMBER

    path = args.get("model")
    if not path:
        raise BridgeError("UsageError", "gold needs `model`")
    model, _profile = _load(str(path), args.get("profile"))
    document = gold_document(model, legend=LEGEND_NUMBER)
    text = gold_toml(model, legend=LEGEND_NUMBER)
    wrote = None
    if args.get("out"):
        out = Path(str(args["out"]))
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(text, encoding="utf-8", newline="\n")
        wrote = str(out)
    return {
        "kind": "gold",
        "ok": True,
        "document": document,
        "toml": text,
        "wrote": wrote,
    }


ACTIONS = {
    "rules": action_rules,
    "symbol": action_symbol,
    "check": action_check,
    "elaborate": action_elaborate,
    "expand": action_expand,
    "project": action_project,
    "lists": action_lists,
    "seed": action_seed,
    "review": action_review,
    "signoff": action_signoff,
    "gold": action_gold,
    "version": lambda _args: {
        "kind": "version",
        "schema": SCHEMA,
        "version": "0.1.0",
    },
}


def run(action: str, args: dict[str, Any]) -> dict[str, Any]:
    handler = ACTIONS.get(action)
    if handler is None:
        return {
            "schema": SCHEMA,
            "kind": "error",
            "error": {
                "type": "UsageError",
                "message": f"unknown action {action!r}; use {', '.join(sorted(ACTIONS))}",
            },
        }
    try:
        result = handler(args)
    except BridgeError as error:
        return {
            "schema": SCHEMA,
            "kind": "error",
            "error": {"type": error.kind, "message": str(error)},
        }
    except ModuleNotFoundError as error:
        if error.name == "pydantic":
            return {
                "schema": SCHEMA,
                "kind": "error",
                "error": {
                    "type": "MissingExtra",
                    "message": (
                        "azoth.pnid.design needs the optional P&ID design extra: "
                        "install it with `pip install 'azoth-engine[pid-design]'`"
                    ),
                },
            }
        raise
    return {"schema": SCHEMA, **result}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="azoth.pnid.design.bridge")
    parser.add_argument("--action", required=True)
    parser.add_argument("--args-json", default="{}")
    parsed = parser.parse_args(argv)
    raw = parsed.args_json
    try:
        if raw == "-":
            raw = sys.stdin.read()
        args = json.loads(raw or "{}")
    except json.JSONDecodeError as error:
        print(
            json.dumps(
                {
                    "schema": SCHEMA,
                    "kind": "error",
                    "error": {"type": "UsageError", "message": f"args are not JSON: {error}"},
                }
            )
        )
        return 2
    if not isinstance(args, dict):
        print(
            json.dumps(
                {
                    "schema": SCHEMA,
                    "kind": "error",
                    "error": {"type": "UsageError", "message": "args must be a JSON object"},
                }
            )
        )
        return 2
    envelope = run(parsed.action, args)
    print(json.dumps(envelope))
    if envelope.get("kind") == "error":
        error_type = envelope["error"]["type"]
        return 2 if error_type in ("UsageError", "RuleNotFound", "SymbolUnmapped") else 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
