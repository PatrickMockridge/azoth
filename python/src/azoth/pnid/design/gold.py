"""Write a design model as a knowledge-graph gold file.

    python -m azoth.pnid.design gold model.toml -o gold.toml

The round trip: project the design to native sheets, read them as a knowledge
graph, and score that graph against this file (``azoth.plant_data.kg eval``).
The gold file holds the process sheets, every tagged item, equipment-to-
equipment feeds across tees, each instrument's process location and the
control loops keyed as the knowledge graph keys them.
"""

from __future__ import annotations

import argparse
import itertools
from collections import defaultdict
from pathlib import Path

from azoth._toml import dumps as toml_dumps

from .isa import parse_isa_tag
from .model import PidModel, load


class _Net:
    """The piping as a directed graph: equipment, tees and instrument taps."""

    def __init__(self, model: PidModel):
        self.equipment = {e.tag for e in model.equipment}
        self.down: dict[str, list[str]] = defaultdict(list)
        self.up: dict[str, list[str]] = defaultdict(list)
        for ln in model.lines:
            chain = [self._node(ln.from_)]
            for it in ln.items:
                if it.kind == "tee" and it.id:
                    chain.append(f"tee:{it.id}")
                elif it.tag and it.kind in ("tap", "thermowell", "flow_element"):
                    chain.append(f"tap:{it.tag}")
            chain.append(self._node(ln.to))
            for a, b in itertools.pairwise(chain):
                if a and b:
                    self.down[a].append(b)
                    self.up[b].append(a)

    def _node(self, ep: str) -> str:
        kind, _, rest = ep.partition(":")
        if kind == "tee":
            return f"tee:{rest}"
        if kind in self.equipment:
            return kind
        return f"{kind}:{rest}"

    def reach(self, start: str, direction: str) -> list[set[str]]:
        nxt = self.down if direction == "down" else self.up
        seen, frontier, found = {start}, [start], []
        while frontier:
            layer, hits = [], set()
            for n in frontier:
                for m in nxt[n]:
                    if m in seen:
                        continue
                    seen.add(m)
                    if m in self.equipment:
                        hits.add(m)
                    else:
                        layer.append(m)
            if hits:
                found.append(hits)
            frontier = layer
        return found

    def feeds(self) -> set[tuple[str, str]]:
        out = set()
        for e in self.equipment:
            for hits in self.reach(e, "down"):
                out |= {(e, h) for h in hits if h != e}
        return out

    def nearest(self, node: str) -> str | None:
        for direction in ("up", "down"):
            reached = self.reach(node, direction)
            if reached and len(reached[0]) == 1:
                return next(iter(reached[0]))
        return None


def gold_document(model: PidModel, legend: str | None = None) -> dict:
    net = _Net(model)
    feeds = sorted(net.feeds())
    tags = [e.tag for e in model.equipment] + [i.tag for i in model.instruments]
    at = {}
    for ln in model.lines:
        for it in ln.items:
            if it.tag and it.kind not in ("tap", "thermowell"):
                tags.append(it.tag)
            if it.tag and it.kind in ("tap", "thermowell", "flow_element"):
                eq = net.nearest(f"tap:{it.tag}")
                if eq:
                    at[it.tag] = eq
                    if it.kind == "flow_element":
                        at[it.tag.replace("FE", "FT", 1)] = eq
    for e in model.equipment:
        for nz in e.nozzles:
            for it in nz.items:
                if it.tag:
                    if it.kind not in ("tap", "thermowell"):
                        tags.append(it.tag)
                    at[it.tag] = e.tag
    instruments = {i.tag for i in model.instruments}
    at = {t: eq for t, eq in at.items() if t in instruments}
    tags = sorted(set(tags))
    loops = {}
    for lp in model.loops:
        parsed = parse_isa_tag(lp.controller)
        if not parsed:
            continue
        key = f"{parsed.letters[0]}-{parsed.number}"
        equipment = {e.tag for e in model.equipment}
        members = {
            t
            for t in tags
            if t not in equipment
            and (q := parse_isa_tag(t))
            and q.letters[0] == parsed.letters[0]
            and q.number == parsed.number
        }
        members |= {lp.measurement, lp.controller, *lp.final}
        loops[key] = sorted(m for m in members if m in tags)
    sheets = [sheet.number for sheet in model.sheets if sheet.number != legend]
    if not sheets:
        sheets = ["P&ID-101"]
    return {
        "schema_version": 1,
        "project": model.project,
        "title": model.title,
        "feeds_scope": "equipment",
        "sheet": sheets,
        "tag": tags,
        "feed": [[a, b] for a, b in feeds],
        "instrument_at": [{"tag": t, "equipment": eq} for t, eq in sorted(at.items())],
        "loops": [{"key": key, "members": members} for key, members in sorted(loops.items())],
    }


def gold_toml(model: PidModel, legend: str | None = None) -> str:
    return toml_dumps(gold_document(model, legend=legend))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("model")
    parser.add_argument("-o", "--out", required=True)
    args = parser.parse_args(argv)
    model = load(args.model)
    from .legend import LEGEND_NUMBER

    text = gold_toml(model, legend=LEGEND_NUMBER)
    Path(args.out).write_text(text, encoding="utf-8", newline="\n")
    document = gold_document(model, legend=LEGEND_NUMBER)
    print(
        f"{len(document['tag'])} tags, {len(document['feed'])} feeds, "
        f"{len(document['instrument_at'])} instrument locations, "
        f"{len(document['loops'])} loops on {len(document['sheet'])} sheets -> {args.out}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
