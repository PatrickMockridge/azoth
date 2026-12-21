"""Command-line door for the P&ID design engine.

python -m azoth.pnid.design check model.toml [--profile NAME_OR_PATH] [--basis]
python -m azoth.pnid.design elaborate model.toml [-o model.toml]
python -m azoth.pnid.design expand model.toml [-o expanded.toml]
python -m azoth.pnid.design rules [--list | --topic FILE | RULE_ID]
python -m azoth.pnid.design symbol ...
python -m azoth.pnid.design project model.toml -o sheet.pnid.toml [--sheet NUMBER]
python -m azoth.pnid.design seed flowsheet.toml -o model.design.toml
python -m azoth.pnid.design review --svgs DIR [--set set.toml] [--model model.toml] -o OUT
python -m azoth.pnid.design signoff OUT
python -m azoth.pnid.design gold model.toml -o gold.toml
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from pathlib import Path

from pydantic import ValidationError

from azoth._toml import dumps as toml_dumps

from . import elaborate as elaborate_mod
from . import templates
from .check_model import basis_register, check
from .lists import build_lists, lists_document, write_csv
from .model import load, load_raw, to_toml
from .profile import Profile
from .project import project_model, project_set
from .seed import seed_model
from .symbol_map import UnmappedItem, all_symbol_ids, symbol_for


def _model(path: str, profile_name: str | None = None):
    profile = Profile.load(profile_name) if profile_name else None
    return load(path, profile)


def check_command(args: argparse.Namespace) -> int:
    try:
        model = _model(args.model, args.profile)
    except (ValidationError, templates.TemplateError, FileNotFoundError) as error:
        print(f"model does not validate:\n{error}")
        return 1
    findings = check(model, Profile.load(args.profile or model.profile))
    for finding in findings:
        print(finding)
    errors = sum(finding.severity == "error" for finding in findings)
    print(
        f"\n{errors} errors, {len(findings) - errors} warnings "
        f"({len(model.equipment)} equipment, {len(model.lines)} lines, "
        f"{len(model.instruments)} instruments)"
    )
    if args.basis:
        register = basis_register(model)
        print(f"\nAssumptions register ({len(register)}):")
        for where, rule, reason in register:
            print(f"  {rule:7s} {where}: {reason}")
    return min(errors, 125)


def elaborate_command(args: argparse.Namespace) -> int:
    try:
        model = load_raw(args.model)
        profile = Profile.load(args.profile or model.profile)
        changes, left = elaborate_mod.elaborate(model, profile)
    except (ValidationError, templates.TemplateError, FileNotFoundError) as error:
        print(f"model does not validate:\n{error}")
        return 1
    print(f"{len(changes)} changes (each is an assumption to confirm):")
    for change in changes:
        print(f"  {change}")
    print(f"\n{len(left)} findings need judgment (decide, then fix the model or record a basis):")
    for finding in left:
        print(f"  {finding}")
    if args.out:
        with Path(args.out).open("w", encoding="utf-8", newline="\n") as handle:
            handle.write(to_toml(model))
        print(f"\nwrote {args.out}")
    return min(sum(finding.severity == "error" for finding in left), 125)


def expand_command(args: argparse.Namespace) -> int:
    try:
        model = templates.expand(load_raw(args.model))
    except (ValidationError, templates.TemplateError, FileNotFoundError) as error:
        print(f"model does not validate:\n{error}")
        return 1
    text = to_toml(model)
    if args.out:
        with Path(args.out).open("w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
    else:
        print(text, end="")
    return 0


_RULE_HEAD = re.compile(r"^### ([A-Z]{2,4}-\d{2}) ", re.M)


def _rule_block(text: str, wanted: str) -> tuple[str, str] | None:
    heads = list(_RULE_HEAD.finditer(text))
    for head, nxt in zip(heads, [*heads[1:], None], strict=False):
        if head.group(1) == wanted:
            return head.group(0), text[head.start() : nxt.start() if nxt else len(text)].strip()
    return None


def rules_command(args: argparse.Namespace) -> int:
    from .data import path, practice_index

    index = practice_index()
    if args.list or not (args.rule_id or args.topic):
        for topic in index["topic"]:
            rules = ", ".join(topic["rules"])
            print(f"{topic['file']:<22} {topic['title']}  ({rules})")
        return 0
    if args.topic:
        rule_ids = [rule["id"] for rule in index["rule"] if rule["topic"] == args.topic]
        if not rule_ids:
            print(f"no practice topic {args.topic!r}; use --list", file=sys.stderr)
            return 1
        text = path(f"practices/{args.topic}").read_text(encoding="utf-8")
        for rule_id in rule_ids:
            found = _rule_block(text, rule_id)
            if found:
                print(found[1])
                print()
        return 0
    rule_id = args.rule_id.upper()
    row = next((rule for rule in index["rule"] if rule["id"] == rule_id), None)
    if row is None:
        print(f"no rule {args.rule_id!r}; use `rules --list`", file=sys.stderr)
        return 1
    text = path(f"practices/{row['topic']}").read_text(encoding="utf-8")
    found = _rule_block(text, rule_id)
    if found is None:
        print(f"rule {rule_id} is in the index but has no text in {row['topic']}", file=sys.stderr)
        return 1
    print(found[1])
    return 0


def symbol_command(args: argparse.Namespace) -> int:
    if args.list or not args.kind:
        for symbol in sorted(all_symbol_ids()):
            print(symbol)
        return 0
    from .model import Item

    try:
        item = Item(kind=args.kind, type=args.type, role=args.role)
        symbol = symbol_for(item)
    except (ValidationError, UnmappedItem) as error:
        print(error, file=sys.stderr)
        return 1
    print(" ".join(part for part in symbol if part))
    return 0


def _write_set(model, args: argparse.Namespace) -> int:
    if not args.out:
        print("projection of a multi-sheet set needs -o OUTDIR", file=sys.stderr)
        return 1
    try:
        projected = project_set(model, Profile.load(args.profile or model.profile))
    except (ValueError, FileNotFoundError) as error:
        print(f"cannot project: {error}", file=sys.stderr)
        return 1
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    for number, text in projected.documents.items():
        stem = "".join(ch if ch.isalnum() or ch in "._-" else "" for ch in number) or "sheet"
        (out / f"{stem}.pnid.toml").write_text(text, encoding="utf-8", newline="\n")
    (out / "set.toml").write_text(projected.set_toml, encoding="utf-8", newline="\n")
    tables = build_lists(model, Profile.load(args.profile or model.profile), projected.views)
    (out / "lists.toml").write_text(
        toml_dumps(lists_document(model, tables)), encoding="utf-8", newline="\n"
    )
    write_csv(tables, out / "lists")
    print(f"wrote {len(projected.documents)} sheets, set.toml, lists.toml and lists/ in {out}")
    return 0


def project_command(args: argparse.Namespace) -> int:
    try:
        model = _model(args.model, args.profile)
    except (ValidationError, templates.TemplateError, FileNotFoundError) as error:
        print(f"model does not validate:\n{error}")
        return 1
    if args.set:
        return _write_set(model, args)
    if args.sheet and len(model.sheets) > 1:
        try:
            projected = project_set(model, Profile.load(args.profile or model.profile))
        except (ValueError, FileNotFoundError) as error:
            print(f"cannot project: {error}", file=sys.stderr)
            return 1
        if args.sheet not in projected.documents:
            print(f"sheet {args.sheet!r} is not in the design", file=sys.stderr)
            return 1
        text = projected.documents[args.sheet]
        if args.out:
            Path(args.out).write_text(text, encoding="utf-8", newline="\n")
            print(f"wrote {args.out}")
        else:
            print(text, end="")
        return 0
    try:
        text = project_model(model, sheet=args.sheet)
    except (ValueError, FileNotFoundError) as error:
        print(f"cannot project: {error}", file=sys.stderr)
        if "multi-sheet" in str(error) or "project_set" in str(error):
            print("use `project --set -o OUTDIR` for a multi-sheet design", file=sys.stderr)
        return 1
    if args.out:
        with Path(args.out).open("w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        print(f"wrote {args.out}")
    else:
        print(text, end="")
    return 0


def lists_command(args: argparse.Namespace) -> int:
    try:
        model = _model(args.model, args.profile)
    except (ValidationError, templates.TemplateError, FileNotFoundError) as error:
        print(f"model does not validate:\n{error}")
        return 1
    profile = Profile.load(args.profile or model.profile)
    tables = build_lists(model, profile)
    document = lists_document(model, tables)
    text = toml_dumps(document)
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {args.out}")
    else:
        print(text, end="")
    if args.csv:
        written = write_csv(tables, Path(args.csv))
        print(f"wrote {len(written)} CSV files in {args.csv}")
    return 0


def seed_command(args: argparse.Namespace) -> int:
    try:
        model, report = seed_model(
            args.flowsheet,
            Profile.load(args.profile) if args.profile else None,
            args.sheet,
        )
    except (ValueError, FileNotFoundError, tomllib.TOMLDecodeError) as error:
        print(f"cannot seed: {error}", file=sys.stderr)
        return 1
    text = to_toml(model)
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {args.out}")
    else:
        print(text, end="")
    print(
        f"seeded {report.equipment} equipment, {report.lines} lines, "
        f"{report.junctions} junctions (all marked derived)"
    )
    for note in report.notes:
        print(f"  note: {note}")
    if report.skipped_instruments or report.skipped_signals:
        print(
            f"  skipped {len(report.skipped_instruments)} flowsheet instruments and "
            f"{report.skipped_signals} signals: add the control philosophy explicitly"
        )
    for unit in report.unmapped_units:
        print(f"  unmapped unit: {unit}")
    return 0


def review_command(args: argparse.Namespace) -> int:
    from .review import review

    try:
        cols, rows = (int(part) for part in args.grid.lower().split("x", 1))
        if cols < 1 or rows < 1:
            raise ValueError
    except ValueError:
        print(f"bad --grid {args.grid!r}; use COLUMNSxROWS", file=sys.stderr)
        return 1
    try:
        document = review(
            args.svgs,
            args.out,
            model_path=args.model,
            set_path=args.set,
            azoth=args.azoth,
            grid=(cols, rows),
        )
    except (ValueError, FileNotFoundError, tomllib.TOMLDecodeError) as error:
        print(f"cannot review: {error}", file=sys.stderr)
        return 1
    errors = [finding for finding in document["finding"] if finding["severity"] == "error"]
    signoff = tomllib.loads((Path(args.out) / "visual-review.toml").read_text(encoding="utf-8"))
    pending = [row for row in signoff.get("crop", []) if row.get("verdict") != "clean"]
    print(
        f"{len(document['crop'])} close-ups from {len(document['sheet'])} sheet(s); "
        f"{len(errors)} blocking finding(s), {len(pending)} close-up(s) pending sign-off"
    )
    print(f"renderer: {document['rendering']['note']}")
    print(f"wrote {Path(args.out) / 'review.toml'} and {Path(args.out) / 'visual-review.toml'}")
    return 0


def signoff_command(args: argparse.Namespace) -> int:
    from .review import refresh_summary, signoff_problems

    refresh_summary(args.out)
    problems = signoff_problems(args.out)
    if problems:
        print(f"NOT DELIVERABLE: {len(problems)} open item(s)")
        for problem in problems:
            print(f"- {problem}")
        return 1
    print("signed off: no blocking findings, every close-up reviewed and clean")
    return 0


def gold_command(args: argparse.Namespace) -> int:
    from .gold import main as gold_main

    return int(gold_main([args.model, "-o", args.out]))


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="azoth.pnid.design", description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)

    p = sub.add_parser("seed", help="seed a design model from an azoth flowsheet TOML")
    p.add_argument("flowsheet")
    p.add_argument("-o", "--out", help="write the seeded design TOML here")
    p.add_argument("--profile", help="drawing-standard profile name or path")
    p.add_argument("--sheet", help="drawing number for the seeded sheet")
    p.set_defaults(func=seed_command)

    p = sub.add_parser("check", help="check a design model against the practice rules")
    p.add_argument("model")
    p.add_argument("--profile", help="profile name or path; defaults to the model's own")
    p.add_argument("--basis", action="store_true", help="also print the assumptions register")
    p.set_defaults(func=check_command)

    p = sub.add_parser("elaborate", help="apply the mechanical practice fixes")
    p.add_argument("model")
    p.add_argument("-o", "--out", help="write the elaborated model here")
    p.add_argument("--profile")
    p.set_defaults(func=elaborate_command)

    p = sub.add_parser("expand", help="expand template calls")
    p.add_argument("model")
    p.add_argument("-o", "--out", help="write the expanded model here")
    p.set_defaults(func=expand_command)

    p = sub.add_parser("rules", help="show the rulebook or one rule")
    p.add_argument("rule_id", nargs="?")
    p.add_argument("--list", action="store_true", help="list the topics and rule IDs")
    p.add_argument("--topic", help="print every rule in one topic file")
    p.set_defaults(func=rules_command)

    p = sub.add_parser("symbol", help="look up the semantic symbol for an item")
    p.add_argument("--list", action="store_true", help="list every symbol id")
    p.add_argument("--kind")
    p.add_argument("--type")
    p.add_argument("--role")
    p.set_defaults(func=symbol_command)

    p = sub.add_parser("project", help="project a design model to native P&ID sheets")
    p.add_argument("model")
    p.add_argument("-o", "--out", help="write the native .pnid.toml or set directory here")
    p.add_argument("--profile")
    p.add_argument("--sheet", help="sheet number for a multi-sheet design")
    p.add_argument(
        "--set",
        action="store_true",
        help="project every sheet into a set directory with set.toml, legend and lists",
    )
    p.set_defaults(func=project_command)

    p = sub.add_parser(
        "lists", help="write the equipment, line, instrument, valve and connector lists"
    )
    p.add_argument("model")
    p.add_argument("-o", "--out", help="write the canonical lists TOML here")
    p.add_argument("--csv", help="also write the CSV tables in this directory")
    p.add_argument("--profile")
    p.set_defaults(func=lists_command)

    p = sub.add_parser(
        "review", help="cut native SVG close-ups and write the review summary/sign-off"
    )
    p.add_argument("--svgs", required=True, help="directory of native SVG sheets")
    p.add_argument("--set", help="set.toml manifest for a multi-sheet set")
    p.add_argument("--model", help="design model TOML for the rule checks")
    p.add_argument("-o", "--out", required=True, help="output folder for the review")
    p.add_argument("--azoth", help="path to the azoth CLI for native checks")
    p.add_argument("--grid", default="3x2", help="close-up grid COLUMNSxROWS")
    p.set_defaults(func=review_command)

    p = sub.add_parser(
        "signoff", help="pass only when no blocking finding and every close-up is clean"
    )
    p.add_argument("out", help="the folder written by review")
    p.set_defaults(func=signoff_command)

    p = sub.add_parser("gold", help="write the design as a knowledge-graph gold TOML")
    p.add_argument("model")
    p.add_argument("-o", "--out", required=True)
    p.set_defaults(func=gold_command)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
