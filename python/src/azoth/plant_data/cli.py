"""Plant-data command line: historian mass balance and boiler audit.

    python -m azoth.plant_data doctor
    python -m azoth.plant_data streams  --kg <graph.toml | kg dir>
    python -m azoth.plant_data draft    --kg KG --tags tags.csv --data history.csv --out model.toml
    python -m azoth.plant_data check    --model model.toml
    python -m azoth.plant_data run      --model model.toml --out results [--open]
    python -m azoth.plant_data note     --results results "text"
    python -m azoth.plant_data boiler   <historian.csv> --config config.toml --out DIR

The canonical balance model and results are TOML; CSV, XLSX, charts and HTML
are derived.
"""

from __future__ import annotations

import argparse
import contextlib
from pathlib import Path


def _doctor(_args) -> int:
    ok = True
    for module in ("numpy", "pandas", "matplotlib", "openpyxl"):
        try:
            __import__(module)
            print(f"  ok   {module}")
        except ImportError:
            ok = False
            print(f"  MISSING {module}: pip install 'azoth-engine[plant-data]'")
    for module in ("pyarrow", "networkx"):
        try:
            __import__(module)
            print(f"  ok   {module} (optional)")
        except ImportError:
            print(f"  optional {module}: not installed")
    print("ready" if ok else "install the missing packages first")
    return 0 if ok else 1


def _streams(args: argparse.Namespace) -> int:
    from .balance.kg import extract_streams, level_instruments, load_graph

    graph = load_graph(args.kg)
    print(f"{graph.plant}")
    for stream in extract_streams(graph):
        flag = "UTILITY " if stream.utility else ""
        print(f"  {stream.id}  {flag}{stream.describe()}")
        if stream.instruments:
            print(f"        instruments: {', '.join(stream.instruments)}")
        if stream.control_valves:
            print(f"        valves: {', '.join(stream.control_valves)}")
        if stream.machines:
            print(f"        via: {', '.join(stream.machines)}")
    for equipment, instruments in level_instruments(graph).items():
        print(f"  level on {equipment}: {', '.join(instruments)}")
    return 0


def _data_tags(path: str) -> set[str]:
    import pandas as pd

    source = Path(path)
    if source.suffix.lower() == ".parquet":
        import pyarrow.parquet as pq

        names = pq.read_schema(source).names
        low = [name.lower() for name in names]
        if "tag" in low:
            column = names[low.index("tag")]
            return set(pd.read_parquet(source, columns=[column])[column].astype(str).unique())
        return {name for name in names if name.lower() not in ("timestamp", "time", "datetime")}
    frame = (
        pd.read_csv(source, nrows=200000)
        if source.suffix.lower() == ".csv"
        else pd.read_excel(source)
    )
    low = [column.lower() for column in frame.columns]
    if "tag" in low:
        return set(frame[frame.columns[low.index("tag")]].astype(str).unique())
    return {
        column
        for column in frame.columns
        if column.lower() not in ("timestamp", "time", "datetime")
    }


def _draft(args: argparse.Namespace) -> int:
    from .balance.data import load_tags
    from .balance.kg import load_graph
    from .balance.model import check_model, draft_model, save_model

    out = Path(args.out).resolve()
    base = out.parent

    def rel(value: str) -> str:
        try:
            return str(Path(value).resolve().relative_to(base)).replace("\\", "/")
        except ValueError:
            return str(Path(value).resolve())

    graph = load_graph(args.kg)
    tags = load_tags(args.tags)
    data_tags = _data_tags(args.data)
    model = draft_model(graph, tags, data_tags, rel(args.data), rel(args.tags), rel(args.kg))
    save_model(model, out)
    todo = [problem for problem in check_model(model, data_tags) if "TODO" in problem]
    print(f"draft written to {out}")
    utilities = sum(1 for stream in model["streams"] if stream["utility"])
    print(
        f"{len(model['streams'])} streams ({utilities} look like utilities), "
        f"{len(model['inventories'])} inventories, components: "
        f"{', '.join(model['components']) or 'none'}"
    )
    print(f"{len(todo)} items to complete:")
    for item in todo:
        print("  " + item)
    return 0


def _check(args: argparse.Namespace) -> int:
    from .balance.model import check_model, load_model

    path = Path(args.model).resolve()
    model = load_model(path)
    data = Path(model["data"]["history"])
    data = data if data.is_absolute() else path.parent / data
    problems = check_model(model, _data_tags(str(data)))
    if problems:
        print("not ready:")
        for problem in problems:
            print("  " + problem)
        return 1
    print("model complete")
    return 0


def _run(args: argparse.Namespace) -> int:
    from .balance.model import load_model
    from .balance.pipeline import run
    from .balance.report import write_report

    path = Path(args.model).resolve()
    model = load_model(path)
    out = Path(args.out).resolve()
    result = run(model, out, base_dir=path.parent, model_path=path)
    _md, html = write_report(result, out)
    summary = result["summary"]
    print(f"{len(summary.get('incidents', []))} incidents")
    for incident in summary.get("incidents", []):
        print(
            f"  {incident['id']}  {incident['start'][:16]} -> {incident['end'][:16]}  "
            f"{incident['verdict']}  {incident['magnitude_text']}"
        )
    print("\nKey takeaways:")
    for takeaway in summary["takeaways"]:
        print(f"  - {takeaway}")
    print("Actions:")
    for number, action in enumerate(summary["actions"], 1):
        print(f"  {number}. {action}")
    print(f"\nOpen this file: {html}")
    print(f"(supporting files: {out / 'supporting_files'})")
    if args.open:
        import webbrowser

        with contextlib.suppress(Exception):
            webbrowser.open(html.resolve().as_uri())
    return 0


def _note(args: argparse.Namespace) -> int:
    from .balance.report import render
    from .balance.result import read, write

    out = Path(args.results).resolve()
    result = read(out)
    if args.clear:
        result["engineer_notes"] = []
    if args.text:
        result["engineer_notes"] = [*result.get("engineer_notes", []), args.text.strip()]
    write(result, out)
    _, html = render(out)
    print(f"{len(result.get('engineer_notes', []))} engineer's note(s). Open this file: {html}")
    return 0


def _boiler(args: argparse.Namespace) -> int:
    from .boiler.cli import run_audit_command

    return int(run_audit_command(args))


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="azoth.plant_data", description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("doctor").set_defaults(func=_doctor)
    parser_streams = sub.add_parser("streams")
    parser_streams.add_argument("--kg", required=True)
    parser_streams.set_defaults(func=_streams)
    parser_draft = sub.add_parser("draft")
    parser_draft.add_argument("--kg", required=True)
    parser_draft.add_argument("--tags", required=True)
    parser_draft.add_argument("--data", required=True)
    parser_draft.add_argument("--out", default="model.toml")
    parser_draft.set_defaults(func=_draft)
    parser_check = sub.add_parser("check")
    parser_check.add_argument("--model", required=True)
    parser_check.set_defaults(func=_check)
    parser_run = sub.add_parser("run")
    parser_run.add_argument("--model", required=True)
    parser_run.add_argument("--out", default="mass_balance_results")
    parser_run.add_argument("--open", action="store_true")
    parser_run.set_defaults(func=_run)
    parser_note = sub.add_parser("note")
    parser_note.add_argument("--results", required=True)
    parser_note.add_argument("text", nargs="?", default="")
    parser_note.add_argument("--clear", action="store_true")
    parser_note.set_defaults(func=_note)
    parser_boiler = sub.add_parser("boiler")
    parser_boiler.add_argument("export", type=Path)
    parser_boiler.add_argument("--config", type=Path, required=True)
    parser_boiler.add_argument("--out", type=Path, required=True)
    parser_boiler.add_argument("--set", action="store_true")
    parser_boiler.set_defaults(func=_boiler)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
