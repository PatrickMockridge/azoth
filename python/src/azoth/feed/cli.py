"""`python -m azoth.feed`: the delivery tool's command line."""

from __future__ import annotations

import argparse
import json
import sys
import tomllib
from pathlib import Path

from azoth.feed import economics, package, risk
from azoth.feed import toml as toml_writer
from azoth.feed import workspaces as workspace_registry
from azoth.feed.sheets import execute_notebook, write_from_records, write_sheet


def _sheet(args: argparse.Namespace) -> int:
    out = Path(args.out)
    if args.record:
        record = json.loads(Path(args.record).read_text(encoding="utf-8"))
        paths = [write_sheet(record, out, name=args.name)]
    else:
        records = Path(args.records)
        if not records.is_dir():
            print(f"azoth.feed: {records} is not a directory", file=sys.stderr)
            return 2
        paths = write_from_records(records, out)
    executed = False
    for path in paths:
        if not args.json:
            print(path.sheet)
        if args.execute:
            execute_notebook(path.notebook)
            executed = True
    if args.json:
        print(
            json.dumps(
                {
                    "sheets": [
                        {
                            "sheet": str(path.sheet),
                            "notebook": str(path.notebook),
                            "record": str(path.record),
                        }
                        for path in paths
                    ],
                    "executed": executed,
                },
                indent=2,
            )
        )
    return 0


def _economics(args: argparse.Namespace) -> int:
    basis = tomllib.loads(Path(args.basis).read_text(encoding="utf-8"))
    risks: list[dict[str, object]] = []
    if args.risks:
        register = tomllib.loads(Path(args.risks).read_text(encoding="utf-8"))
        risks = list(register.get("risk", []))
    result = economics.compute(basis, risks)
    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.out).write_text(toml_writer.dumps(result), encoding="utf-8")
    print(json.dumps(result, indent=2))
    return 0


def _risk(args: argparse.Namespace) -> int:
    worksheet = json.loads(Path(args.worksheet).read_text(encoding="utf-8"))
    open_items: list[dict[str, object]] = []
    if args.open_items:
        authored = tomllib.loads(Path(args.open_items).read_text(encoding="utf-8"))
        open_items = list(authored.get("item", []))
    register = risk.build(worksheet, open_items)
    findings = risk.validate(register)
    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.out).write_text(toml_writer.dumps(register), encoding="utf-8")
    if args.json:
        print(json.dumps({"register": register, "findings": findings}, indent=2))
    else:
        print(f"register: {args.out}")
        for finding in findings:
            print(f"  {finding}")
    return 0 if not findings else 1


def _package(args: argparse.Namespace) -> int:
    root = Path(args.path)
    if args.command == "init":
        written = package.init(root, case=args.case, revision=args.revision)
        if args.json:
            print(json.dumps({"written": [str(path) for path in written]}, indent=2))
        else:
            for path in written:
                print(path)
        return 0
    rows = workspace_registry.load(Path(args.workspaces)) if args.workspaces else None
    result = (
        package.seal(
            root,
            require_pdf=args.pdf,
            zip_path=Path(args.zip) if args.zip else None,
            workspaces=rows,
        )
        if args.command == "seal"
        else package.check(root, require_pdf=args.pdf, workspaces=rows)
    )
    if args.json:
        print(json.dumps(result, indent=2))
    else:
        print("ok" if result.get("ok") else "findings")
        for finding in result.get("findings", []):
            print(f"  {finding}")
    return 0 if result.get("ok") else 1


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(description="azoth FEED deliverable tools")
    commands = root.add_subparsers(dest="command", required=True)

    sheet = commands.add_parser("sheet", help="render calculation sheets from run records")
    sheet.add_argument("--records", help="a directory of run-record JSON files")
    sheet.add_argument("--record", help="one run-record JSON file")
    sheet.add_argument("--name", help="the sheet's file stem")
    sheet.add_argument("--out", required=True, help="the calculations directory")
    sheet.add_argument("--execute", action="store_true", help="execute each notebook")
    sheet.add_argument("--json", action="store_true")

    econ = commands.add_parser("economics", help="band the economics and apply the risk gate")
    econ.add_argument("--basis", required=True, help="the basis TOML")
    econ.add_argument("--risks", help="the risk register TOML")
    econ.add_argument("--out", required=True, help="the economics.toml to write")

    register = commands.add_parser("risk", help="build and check the risk register")
    register.add_argument("--worksheet", required=True, help="the HAZOP worksheet JSON")
    register.add_argument("--open-items", help="the authored open items TOML")
    register.add_argument("--out", required=True, help="the register TOML to write")
    register.add_argument("--json", action="store_true")

    feed = commands.add_parser("package", help="scaffold, check or seal a FEED package")
    sub = feed.add_subparsers(dest="package_command", required=True)
    init = sub.add_parser("init")
    init.add_argument("path")
    init.add_argument("--case", required=True)
    init.add_argument("--revision", default="A")
    init.add_argument("--json", action="store_true")
    check = sub.add_parser("check")
    check.add_argument("path")
    check.add_argument("--pdf", action="store_true", help="require a PDF for every drawing")
    check.add_argument("--workspaces", help="the deliverable-workspace registry TOML")
    check.add_argument("--json", action="store_true")
    seal = sub.add_parser("seal")
    seal.add_argument("path")
    seal.add_argument("--pdf", action="store_true")
    seal.add_argument("--zip", help="write the package zip here")
    seal.add_argument("--workspaces", help="the deliverable-workspace registry TOML")
    seal.add_argument("--json", action="store_true")

    return root


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_args(argv)
    if args.command == "sheet":
        if bool(args.records) == bool(args.record):
            print("azoth.feed: pass exactly one of --records or --record", file=sys.stderr)
            return 2
        return _sheet(args)
    if args.command == "economics":
        return _economics(args)
    if args.command == "risk":
        return _risk(args)
    if args.command == "package":
        if args.package_command == "init":
            args.command = "init"
        elif args.package_command == "seal":
            args.command = "seal"
        else:
            args.command = "check"
        return _package(args)
    return 2
