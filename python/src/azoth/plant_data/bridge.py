"""JSON bridge for the plant-data tools used by the DeepSeek Harness plugin.

    python -m azoth.plant_data.bridge --action ACTION --args-json JSON|-

One ``azoth.plant/1`` envelope on stdout. Actions cover the mass balance
(``streams``, ``draft``, ``check``, ``run``, ``note``), the boiler audit
(``boiler``) and the P&ID knowledge graph (``kg-build``, ``kg-native``,
``kg-query``, ``kg-eval``). Canonical data stays TOML; the envelope is only
the tool answer.
"""

from __future__ import annotations

import argparse
import contextlib
import io
import json
import sys
import tomllib
from pathlib import Path
from typing import Any

SCHEMA = "azoth.plant/1"


class BridgeError(Exception):
    def __init__(self, kind: str, message: str):
        super().__init__(message)
        self.kind = kind


def _need(args: dict[str, Any], *names: str) -> list[str]:
    values = []
    missing = []
    for name in names:
        value = args.get(name)
        if not value:
            missing.append(name)
        else:
            values.append(str(value))
    if missing:
        raise BridgeError("UsageError", f"missing argument(s): {', '.join(missing)}")
    return values


def action_streams(args: dict[str, Any]) -> dict[str, Any]:
    from .balance.kg import extract_streams, level_instruments, load_graph

    (kg_path,) = _need(args, "kg")
    graph = load_graph(kg_path)
    streams = [
        {
            "id": stream.id,
            "from": stream.src,
            "to": stream.dst,
            "description": stream.describe(),
            "service": stream.service,
            "utility": stream.utility,
            "instruments": stream.instruments,
            "control_valves": stream.control_valves,
            "machines": stream.machines,
        }
        for stream in extract_streams(graph)
    ]
    return {
        "kind": "streams",
        "ok": True,
        "plant": graph.plant,
        "streams": streams,
        "levels": level_instruments(graph),
    }


def action_draft(args: dict[str, Any]) -> dict[str, Any]:
    from azoth._toml import dumps as toml_dumps

    from .balance.data import load_tags
    from .balance.kg import load_graph
    from .balance.model import check_model, draft_model, save_model
    from .cli import _data_tags

    kg_path, tags_path, data_path = _need(args, "kg", "tags", "data")
    out_path = args.get("out")
    graph = load_graph(kg_path)
    tags = load_tags(tags_path)
    data_tags = _data_tags(data_path)
    model = draft_model(graph, tags, data_tags, data_path, tags_path, kg_path)
    todo = [problem for problem in check_model(model, data_tags) if "TODO" in problem]
    wrote = None
    if out_path:
        out = Path(str(out_path))
        save_model(model, out)
        wrote = str(out)
    return {
        "kind": "draft",
        "ok": True,
        "streams": len(model["streams"]),
        "inventories": len(model["inventories"]),
        "components": model["components"],
        "todo": todo,
        "model": model,
        "toml": toml_dumps(model),
        "wrote": wrote,
    }


def action_check(args: dict[str, Any]) -> dict[str, Any]:
    from .balance.model import check_model, load_model
    from .cli import _data_tags

    (model_path,) = _need(args, "model")
    path = Path(model_path).resolve()
    model = load_model(path)
    data = Path(model["data"]["history"])
    data = data if data.is_absolute() else path.parent / data
    problems = check_model(model, _data_tags(str(data)))
    return {"kind": "check", "ok": not problems, "problems": problems}


def action_run(args: dict[str, Any]) -> dict[str, Any]:
    from .balance.model import load_model
    from .balance.pipeline import run
    from .balance.report import write_report

    model_path, out_path = _need(args, "model", "out")
    path = Path(model_path).resolve()
    model = load_model(path)
    out = Path(out_path).resolve()
    result = run(model, out, base_dir=path.parent, model_path=path)
    md, html = write_report(result, out)
    summary = result["summary"]
    return {
        "kind": "run",
        "ok": True,
        "incidents": len(summary.get("incidents", [])),
        "findings": summary.get("summary", {}),
        "takeaways": summary.get("takeaways", []),
        "actions": summary.get("actions", []),
        "report": str(html),
        "markdown": str(md),
        "results": str(out / "supporting_files" / "results.toml"),
        "summary": summary,
        "provenance": summary.get("provenance"),
    }


def action_note(args: dict[str, Any]) -> dict[str, Any]:
    from .balance.report import render
    from .balance.result import read, write

    (results_path,) = _need(args, "results")
    out = Path(results_path).resolve()
    result = read(out)
    if args.get("clear"):
        result["engineer_notes"] = []
    text = args.get("text")
    if text:
        result["engineer_notes"] = [*result.get("engineer_notes", []), str(text).strip()]
    write(result, out)
    md, html = render(out)
    return {
        "kind": "note",
        "ok": True,
        "notes": result.get("engineer_notes", []),
        "report": str(html),
        "markdown": str(md),
    }


def action_boiler(args: dict[str, Any]) -> dict[str, Any]:
    from .boiler import cli as boiler_cli

    export_path, config_path, out_path = _need(args, "export", "config", "out")
    out = Path(out_path)
    buffer = io.StringIO()
    with contextlib.redirect_stdout(buffer):
        code = boiler_cli.main(["audit", export_path, "--config", config_path, "--out", out_path])
    output = [line for line in buffer.getvalue().splitlines() if line.strip()]
    record: dict[str, Any] = {}
    record_path = out / "run_record.toml"
    if record_path.is_file():
        record = tomllib.loads(record_path.read_text(encoding="utf-8"))
    return {
        "kind": "boiler",
        "ok": code == 0,
        "report": str(out / "boiler_audit.html"),
        "run_record": str(record_path),
        "headlines": output,
        "summary": record.get("summary", {}),
        "provenance": record.get("provenance"),
    }


def _captured(function, argv: list[str]) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = int(function(argv))
    return code, out.getvalue(), err.getvalue()


def action_kg_build(args: dict[str, Any]) -> dict[str, Any]:
    from .kg import cli as kg_cli

    (work_path,) = _need(args, "work")
    argv = ["build", work_path]
    if args.get("out"):
        argv += ["--out", str(args["out"])]
    if args.get("plant_name"):
        argv += ["--plant-name", str(args["plant_name"])]
    if args.get("plant_id"):
        argv += ["--plant-id", str(args["plant_id"])]
    if args.get("pages"):
        argv += ["--pages", str(args["pages"])]
    code, out, err = _captured(kg_cli.main, argv)
    out_dir = Path(str(args.get("out") or (Path(work_path) / "kg")))
    return {
        "kind": "kg-build",
        "ok": code == 0,
        "exit": code,
        "output": out.strip().splitlines(),
        "stderr": err.strip(),
        "out": str(out_dir),
        "graph": str(out_dir / "graph.toml"),
        "index": str(out_dir / "graph.sqlite"),
        "summary": str(out_dir / "summary.md"),
        "qa_report": str(out_dir / "qa_report.md"),
    }


def action_kg_native(args: dict[str, Any]) -> dict[str, Any]:
    from .kg import cli as kg_cli

    drawing, out_path = _need(args, "drawing", "out")
    argv = ["from-native", drawing, "--out", out_path]
    if args.get("plant_name"):
        argv += ["--plant-name", str(args["plant_name"])]
    if args.get("plant_id"):
        argv += ["--plant-id", str(args["plant_id"])]
    code, out, err = _captured(kg_cli.main, argv)
    out_dir = Path(out_path)
    return {
        "kind": "kg-native",
        "ok": code == 0,
        "exit": code,
        "output": out.strip().splitlines(),
        "stderr": err.strip(),
        "out": str(out_dir),
        "graph": str(out_dir / "graph.toml"),
        "index": str(out_dir / "graph.sqlite"),
        "summary": str(out_dir / "summary.md"),
        "qa_report": str(out_dir / "qa_report.md"),
    }


def action_kg_query(args: dict[str, Any]) -> dict[str, Any]:
    from .kg import cli as kg_cli

    (kg_path,) = _need(args, "kg")
    command = args.get("command")
    if not command:
        raise BridgeError("UsageError", "kg-query needs `command`")
    argv = ["query", kg_path, str(command), *[str(value) for value in args.get("args", [])]]
    for flag in ("equipment", "include-pfd", "json"):
        if args.get(flag.replace("-", "_")):
            argv.append(f"--{flag}")
    for flag in ("depth", "type", "on", "variable"):
        if args.get(flag) is not None:
            argv += [f"--{flag}", str(args[flag])]
    code, out, err = _captured(kg_cli.main, argv)
    if code != 0:
        raise BridgeError("UsageError", (err or out).strip() or "query failed")
    if args.get("json"):
        try:
            payload = json.loads(out)
        except json.JSONDecodeError as error:
            raise BridgeError("PlantError", f"query wrote non-JSON: {error}") from error
        return {"kind": "kg-query", "ok": True, "payload": payload}
    return {"kind": "kg-query", "ok": True, "text": out}


def action_kg_eval(args: dict[str, Any]) -> dict[str, Any]:
    from .kg.cli import evaluate
    from .kg.store import Graph

    kg_path, gold_path = _need(args, "kg", "gold")
    graph = Graph.load(Path(kg_path))
    gold = tomllib.loads(Path(gold_path).read_text(encoding="utf-8"))
    return {"kind": "kg-eval", "ok": True, "result": evaluate(graph, gold)}


ACTIONS = {
    "streams": action_streams,
    "draft": action_draft,
    "check": action_check,
    "run": action_run,
    "note": action_note,
    "boiler": action_boiler,
    "kg-build": action_kg_build,
    "kg-native": action_kg_native,
    "kg-query": action_kg_query,
    "kg-eval": action_kg_eval,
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
        if error.name in {"pydantic", "numpy", "pandas"}:
            return {
                "schema": SCHEMA,
                "kind": "error",
                "error": {
                    "type": "MissingExtra",
                    "message": (
                        "the plant-data tools need the optional plant-data extra: "
                        "install it with `pip install 'azoth-engine[plant-data]'`"
                    ),
                },
            }
        raise
    except (OSError, ValueError, tomllib.TOMLDecodeError) as error:
        return {
            "schema": SCHEMA,
            "kind": "error",
            "error": {"type": "PlantError", "message": str(error)},
        }
    return {"schema": SCHEMA, **result}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="azoth.plant_data.bridge")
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
    print(json.dumps(envelope, default=str))
    if envelope.get("kind") == "error":
        error_type = envelope["error"]["type"]
        return 2 if error_type in ("UsageError", "RuleNotFound", "SymbolUnmapped") else 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
