#!/usr/bin/env python3
"""Generate the rule metadata index from the vendored practice pages.

The pages under `databank/pidgen/practices/` remain the readable rulebook. This
script writes `index.toml` with the identity metadata the command surface needs
(rule ID, topic file, title, check mode and the one-line rationale), so the
runtime does not parse prose to find out what rules exist.

    python tools/gen_pidgen_practice_index.py            # write
    python tools/gen_pidgen_practice_index.py --check    # compare
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def _toml_dumps():
    import importlib.util

    path = ROOT / "python" / "src" / "azoth" / "_toml.py"
    spec = importlib.util.spec_from_file_location("_azoth_toml_writer", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module.dumps


dumps = _toml_dumps()

PRACTICES = ROOT / "databank" / "pidgen" / "practices"
INDEX = PRACTICES / "index.toml"

HEAD = re.compile(r"^### ([A-Z]{2,4}-\d{2}) (.+?)\s*$", re.M)
TITLE = re.compile(r"^# (.+?)\s*$", re.M)
CHECK = re.compile(r"\*\*Check:\*\*\s*`?(auto|review)")
WHY = re.compile(r"\*\*Why:\*\*\s*(.+?)(?:\n- \*\*|\n### |\Z)", re.S)


def _why(text: str) -> str:
    match = WHY.search(text)
    if not match:
        return ""
    return " ".join(match.group(1).split())


def build() -> str:
    rules: list[dict[str, object]] = []
    topics: list[dict[str, object]] = []
    for path in sorted(PRACTICES.glob("*.md")):
        if path.name == "README.md":
            continue
        text = path.read_text(encoding="utf-8")
        title_match = TITLE.search(text)
        title = title_match.group(1) if title_match else path.stem
        heads = list(HEAD.finditer(text))
        ids = [head.group(1) for head in heads]
        topics.append({"file": path.name, "title": title, "rules": ids})
        for head, nxt in zip(heads, [*heads[1:], None], strict=False):
            body = text[head.end() : nxt.start() if nxt else len(text)]
            check = CHECK.search(body)
            if check is None:
                raise ValueError(f"{path.name}: {head.group(1)} has no Check line")
            rules.append(
                {
                    "id": head.group(1),
                    "topic": path.name,
                    "title": head.group(2).strip(),
                    "check": check.group(1),
                    "why": _why(body),
                }
            )
    return dumps({"schema_version": 1, "topic": topics, "rule": rules})


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail if the index is stale")
    args = parser.parse_args(argv)
    rendered = build()
    if args.check:
        current = INDEX.read_text(encoding="utf-8") if INDEX.is_file() else ""
        if current != rendered:
            print("gen_pidgen_practice_index: index.toml is stale", file=sys.stderr)
            return 1
        print("gen_pidgen_practice_index: OK")
        return 0
    INDEX.write_text(rendered, encoding="utf-8")
    print(f"gen_pidgen_practice_index: wrote {INDEX.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
