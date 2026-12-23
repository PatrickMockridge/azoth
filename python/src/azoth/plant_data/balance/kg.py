"""Read a process knowledge graph and turn it into balance topology.

The native input is the ``graph.toml`` written by ``azoth.plant_data.kg``.
Two other forms are accepted:

* a GraphML file (any tool that writes the same node ``type`` and edge
  ``type`` attributes);
* a hand-written ``topology.toml`` (schema in ``docs/src/architecture/plant-data.md``), for
  plants without a drawing.

What comes out is a list of **streams**: material paths from one terminal
(equipment or boundary) to another, with the instruments that sit on them, the
control valves on them, and the level instruments on each vessel. Pumps and other
pass-through machines are folded into the stream they move.
"""

from __future__ import annotations

import contextlib
import itertools
import re
import tomllib
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path

__all__ = [
    "UTILITY_WORDS",
    "Graph",
    "Stream",
    "extract_streams",
    "level_instruments",
    "load_graph",
    "load_topology",
    "loop_members",
]

PASS_THROUGH = {
    "pump",
    "centrifugal_pump",
    "positive_displacement_pump",
    "metering_pump",
    "slurry_pump",
    "sump_pump",
    "compressor",
    "blower",
    "fan",
    "strainer_unit",
    "static_mixer",
    "feeder",
}
TERMINAL_TYPES = {"Equipment", "Boundary", "OffPageConnector"}

#: Words that mark a stream as a utility rather than process material. Matched on
#: boundary names and line services. The user confirms the classification.
UTILITY_WORDS = (
    "steam",
    "boiler",
    "cooling water",
    "cw supply",
    "cw return",
    " cw",
    "cws",
    "cwr",
    "nitrogen",
    "n2 ",
    "instrument air",
    "plant air",
    "utility air",
    "hot oil",
    "glycol",
    "refrigerant",
    "chilled water",
    "bfw",
    "boiler feed",
    "tempered water",
    "thermal oil",
)
#: Phrases that override a utility match: they are process streams.
PROCESS_OVERRIDES = ("process condensate", "process water")


@dataclass
class Graph:
    plant: str
    nodes: dict[str, dict]
    edges: list[dict]

    def of_type(self, t: str) -> list[dict]:
        return [n for n in self.nodes.values() if n.get("type") == t]

    def out_edges(self, nid: str, etype: str) -> list[dict]:
        return [e for e in self.edges if e["source"] == nid and e["type"] == etype]

    def in_edges(self, nid: str, etype: str) -> list[dict]:
        return [e for e in self.edges if e["target"] == nid and e["type"] == etype]


@dataclass
class Stream:
    id: str
    src: str
    dst: str
    src_label: str
    dst_label: str
    items: list[str] = field(default_factory=list)  # in-line items in flow order
    segments: list[str] = field(default_factory=list)
    service: str = ""
    instruments: list[str] = field(default_factory=list)  # sensors on the stream
    readouts: dict[str, list[str]] = field(default_factory=dict)  # sensor -> DCS tags it feeds
    control_valves: list[str] = field(default_factory=list)
    utility: bool = False
    machines: list[str] = field(default_factory=list)  # pumps folded into the stream

    def describe(self) -> str:
        return f"{self.src_label} -> {self.dst_label}"


def load_graph(path: str | Path) -> Graph:
    path = Path(path)
    if path.is_dir():
        for name in ("graph.toml", "kg/graph.toml"):
            if (path / name).exists():
                path = path / name
                break
    if path.suffix.lower() == ".graphml":
        return _load_graphml(path)
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    if "streams" in data and "nodes" not in data:
        return load_topology(path)
    nodes = {n["id"]: n for n in data.get("nodes", data.get("node", []))}
    edges = data.get("edges", data.get("edge", []))
    plant = (data.get("plant") or {}).get("name", path.stem)
    return Graph(plant=plant, nodes=nodes, edges=edges)


def _load_graphml(path: Path) -> Graph:
    import json

    import networkx as nx

    g = nx.read_graphml(path)
    nodes = {}
    for nid, attrs in g.nodes(data=True):
        a = dict(attrs)
        a["id"] = nid
        for k in ("attributes",):
            if isinstance(a.get(k), str):
                with contextlib.suppress(json.JSONDecodeError):
                    a[k] = json.loads(a[k])
        nodes[nid] = a
    edges = []
    for s, t, attrs in g.edges(data=True):
        e = dict(attrs)
        e.update(source=s, target=t)
        e.setdefault("type", e.get("label", ""))
        edges.append(e)
    return Graph(plant=path.stem, nodes=nodes, edges=edges)


def _label(g: Graph, nid: str) -> str:
    n = g.nodes.get(nid, {})
    return n.get("label") or n.get("name") or nid


def _is_utility(text: str) -> bool:
    t = " " + text.lower() + " "
    if any(p in t for p in PROCESS_OVERRIDES):
        return False
    return any(w in t for w in UTILITY_WORDS)


def extract_streams(g: Graph) -> list[Stream]:
    """Material streams between terminals, with their instruments, valves and readouts."""
    flows = defaultdict(list)
    for e in g.edges:
        if e["type"] == "FLOWS_TO":
            flows[e["source"]].append(e["target"])

    def is_terminal(nid):
        n = g.nodes.get(nid, {})
        return n.get("type") in TERMINAL_TYPES

    # raw terminal-to-terminal paths
    raw = []
    for start in [n for n in g.nodes if is_terminal(n)]:
        stack = [(start, [], [])]
        for nxt in flows.get(start, []):
            stack = [(nxt, [], [])]
            while stack:
                cur, items, segs = stack.pop()
                node = g.nodes.get(cur, {})
                if is_terminal(cur):
                    raw.append((start, cur, items, segs))
                    continue
                if node.get("type") == "PipeSegment":
                    segs = [*segs, cur]
                else:
                    items = [*items, cur]
                if len(segs) + len(items) > 200:
                    break
                for nn in flows.get(cur, []):
                    stack.append((nn, items, segs))

    # fold pass-through machines (one in, one out) into a single stream
    def kind(nid):
        return (g.nodes.get(nid, {}).get("kind") or "").lower()

    by_src = defaultdict(list)
    by_dst = defaultdict(list)
    for r in raw:
        by_src[r[0]].append(r)
        by_dst[r[1]].append(r)
    merged = []
    used = set()
    for r in raw:
        if id(r) in used or kind(r[0]) in PASS_THROUGH:
            continue
        src, dst, items, segs = r
        machines = []
        while kind(dst) in PASS_THROUGH and len(by_src[dst]) == 1 and len(by_dst[dst]) == 1:
            nxt = by_src[dst][0]
            used.add(id(nxt))
            machines.append(dst)
            items = items + nxt[2]
            segs = segs + nxt[3]
            dst = nxt[1]
        merged.append((src, dst, items, segs, machines))

    # sensors on each segment / in each path, and the DCS tags they feed
    measures = defaultdict(list)
    for e in g.edges:
        if e["type"] == "MEASURES":
            measures[e["target"]].append(e["source"])
    signals = defaultdict(list)
    for e in g.edges:
        if e["type"] == "SIGNAL_TO":
            signals[e["source"]].append(e["target"])

    streams = []
    for i, (src, dst, items, segs, machines) in enumerate(merged, 1):
        inst = [x for x in items if g.nodes.get(x, {}).get("type") == "Instrument"]
        for s in segs:
            inst += [x for x in measures.get(s, []) if x not in inst]
        for c in items:
            if g.nodes.get(c, {}).get("type") == "Component":
                inst += [x for x in measures.get(c, []) if x not in inst]
        valves = [x for x in items if (g.nodes.get(x, {}).get("kind") == "control_valve")]
        services = {
            (g.nodes[s].get("attributes") or {}).get("service") or "" for s in segs if s in g.nodes
        }
        service = "; ".join(sorted(x for x in services if x))
        readouts = {}
        for x in inst:
            outs = [t for t in signals.get(x, []) if g.nodes.get(t, {}).get("type") == "Instrument"]
            readouts[x] = outs
        text = " ".join([service, _label(g, src), _label(g, dst)])
        streams.append(
            Stream(
                id=f"S{i:02d}",
                src=src,
                dst=dst,
                src_label=_label(g, src),
                dst_label=_label(g, dst),
                items=items,
                segments=segs,
                service=service,
                instruments=inst,
                readouts=readouts,
                control_valves=valves,
                utility=_is_utility(text),
                machines=machines,
            )
        )
    return streams


def level_instruments(g: Graph) -> dict[str, list[str]]:
    """Equipment id -> level sensors on it, plus the DCS tags they feed."""
    out = defaultdict(list)
    for e in g.edges:
        if e["type"] != "MEASURES":
            continue
        inst = g.nodes.get(e["source"], {})
        eq = g.nodes.get(e["target"], {})
        if eq.get("type") != "Equipment":
            continue
        var = (inst.get("attributes") or {}).get("variable") or ""
        tag = inst.get("tag") or ""
        if var == "level" or re.match(r"^L[TIC]", tag or ""):
            out[eq["id"]].append(inst["id"])
            for s in g.out_edges(inst["id"], "SIGNAL_TO"):
                out[eq["id"]].append(s["target"])
    return dict(out)


def loop_members(g: Graph) -> dict[str, list[str]]:
    """Instrument id -> other instruments in the same loop (from MEMBER_OF edges)."""
    loops = defaultdict(list)
    for e in g.edges:
        if e["type"] == "MEMBER_OF":
            loops[e["target"]].append(e["source"])
    out = defaultdict(list)
    for members in loops.values():
        for m in members:
            out[m] += [x for x in members if x != m]
    return dict(out)


def load_topology(path: str | Path) -> Graph:
    """Build a graph from a hand-written ``topology.toml`` (no drawing available).

    Format::

        {"plant": "Unit 3 blender",
         "equipment": [{"id": "TK-1", "kind": "tank"}, ...],
         "boundaries": [{"id": "FEED", "name": "feed from storage", "direction": "source"}, ...],
         "streams": [{"id": "S1", "from": "FEED", "to": "TK-1", "service": "raw feed",
                      "instruments": ["FT-101", "AT-101"],      # sensors on the line
                      "readouts": {"FT-101": ["FIC-101"]},      # DCS functions they feed
                      "valves": ["FV-101"]}, ...],
         "levels": {"TK-1": ["LT-101", "LIC-101"]}}
    """
    path = Path(path)
    if path.suffix != ".toml" and path.with_suffix(".toml").is_file():
        path = path.with_suffix(".toml")
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    nodes: dict[str, dict] = {}
    edges: list[dict] = []

    def edge(s, t, typ, **attrs):
        edges.append(
            {"id": f"T{len(edges):05d}", "source": s, "target": t, "type": typ, "attributes": attrs}
        )

    for e in data.get("equipment", []):
        nodes[e["id"]] = {
            "id": e["id"],
            "type": "Equipment",
            "tag": e["id"],
            "label": e["id"],
            "kind": e.get("kind", "vessel"),
            "name": e.get("name", ""),
        }
    for b in data.get("boundaries", []):
        nodes[b["id"]] = {
            "id": b["id"],
            "type": "Boundary",
            "label": b.get("name", b["id"]),
            "name": b.get("name", b["id"]),
            "attributes": {"direction": b.get("direction", "source")},
        }
    for s in data["streams"]:
        seg = f"SEG:{s['id']}"
        nodes[seg] = {
            "id": seg,
            "type": "PipeSegment",
            "label": s["id"],
            "attributes": {"line_id": s["id"], "service": s.get("service", "")},
        }
        chain = [s["from"], seg]
        for v in s.get("valves", []):
            nodes.setdefault(
                v, {"id": v, "type": "Component", "tag": v, "label": v, "kind": "control_valve"}
            )
            chain.append(v)
        chain.append(s["to"])
        for a, b in itertools.pairwise(chain):
            edge(a, b, "FLOWS_TO")
        for inst in s.get("instruments", []):
            nodes.setdefault(
                inst,
                {"id": inst, "type": "Instrument", "tag": inst, "label": inst, "attributes": {}},
            )
            edge(inst, seg, "MEASURES")
            for r in s.get("readouts", {}).get(inst, []):
                nodes.setdefault(
                    r, {"id": r, "type": "Instrument", "tag": r, "label": r, "attributes": {}}
                )
                edge(inst, r, "SIGNAL_TO")
    for eq, insts in data.get("levels", {}).items():
        first = insts[0]
        nodes.setdefault(
            first,
            {
                "id": first,
                "type": "Instrument",
                "tag": first,
                "label": first,
                "attributes": {"variable": "level"},
            },
        )
        nodes[first].setdefault("attributes", {})["variable"] = "level"
        edge(first, eq, "MEASURES")
        for r in insts[1:]:
            nodes.setdefault(
                r, {"id": r, "type": "Instrument", "tag": r, "label": r, "attributes": {}}
            )
            edge(first, r, "SIGNAL_TO")
    return Graph(plant=data.get("plant", Path(path).stem), nodes=nodes, edges=edges)
