"""Derived SQLite query index and graph traversal for a knowledge graph.

``graph.toml`` is the canonical graph. ``graph.sqlite`` is derived from it for
SQL queries; the Python :class:`Graph` holds the same nodes and edges for
traversal.
"""

from __future__ import annotations

import json
import sqlite3
from collections import defaultdict, deque
from pathlib import Path
from typing import Any

from .models import KnowledgeGraph

SCHEMA_SQL = """
CREATE TABLE plant (
    id TEXT PRIMARY KEY, name TEXT, source_file TEXT,
    generated_at TEXT, generator TEXT, schema_version TEXT, stats TEXT
);
CREATE TABLE nodes (
    id TEXT PRIMARY KEY, type TEXT NOT NULL, label TEXT, tag TEXT,
    kind TEXT, name TEXT, status TEXT, dexpi_class TEXT,
    sheets TEXT, confidence REAL, attributes TEXT, provenance TEXT
);
CREATE TABLE edges (
    id TEXT PRIMARY KEY, source TEXT NOT NULL, target TEXT NOT NULL,
    type TEXT NOT NULL, confidence REAL, derived INTEGER, sheet TEXT,
    attributes TEXT
);
CREATE TABLE issues (
    severity TEXT, code TEXT, message TEXT, node TEXT, sheet TEXT, page INTEGER
);
"""

VIEWS_SQL = """
CREATE VIEW flow_edges AS
SELECT source, target, sheet, attributes FROM edges
WHERE type = 'FLOWS_TO';

CREATE VIEW equipment AS
SELECT id, tag, kind, name, status, sheets, confidence FROM nodes WHERE type = 'Equipment';

CREATE VIEW equipment_flow AS
SELECT e.source AS from_id, s.label AS from_label, e.target AS to_id, t.label AS to_label,
       json_extract(e.attributes, '$.via_lines') AS via_lines,
       json_extract(e.attributes, '$.via_items') AS via_items
FROM edges e JOIN nodes s ON s.id = e.source JOIN nodes t ON t.id = e.target
WHERE e.type = 'FEEDS';

CREATE VIEW instruments AS
SELECT n.id, n.tag, json_extract(n.attributes, '$.variable') AS variable,
       json_extract(n.attributes, '$.role') AS role,
       json_extract(n.attributes, '$.location') AS location, n.name,
       m.target AS measures_id, mt.label AS measures_label, mt.type AS measures_type,
       l.target AS loop_id, n.sheets, n.confidence
FROM nodes n
LEFT JOIN edges m ON m.source = n.id AND m.type = 'MEASURES'
LEFT JOIN nodes mt ON mt.id = m.target
LEFT JOIN edges l ON l.source = n.id AND l.type = 'MEMBER_OF'
WHERE n.type = 'Instrument';

CREATE VIEW loops AS
SELECT id, label AS loop, kind AS loop_type,
       json_extract(attributes, '$.variable') AS variable,
       json_extract(attributes, '$.sensors') AS sensors,
       json_extract(attributes, '$.controllers') AS controllers,
       json_extract(attributes, '$.final_elements') AS final_elements,
       json_extract(attributes, '$.description') AS description, sheets
FROM nodes WHERE type = 'ControlLoop';

CREATE VIEW signals AS
SELECT e.source, e.target, json_extract(e.attributes, '$.signal_type') AS signal_type,
       json_extract(e.attributes, '$.purpose') AS purpose, e.sheet
FROM edges e WHERE e.type = 'SIGNAL_TO';
"""


def write_sqlite(kg: KnowledgeGraph, path: Path) -> None:
    """Write the derived SQLite index. No dependency beyond the standard library."""
    path = Path(path)
    if path.exists():
        path.unlink()
    con = sqlite3.connect(str(path))
    try:
        con.executescript(SCHEMA_SQL)
        con.execute(
            "INSERT INTO plant VALUES (?, ?, ?, ?, ?, ?, ?)",
            [
                kg.plant.id,
                kg.plant.name,
                kg.plant.source_file,
                kg.generated_at,
                kg.generator,
                kg.schema_version,
                json.dumps(kg.stats),
            ],
        )
        con.executemany(
            "INSERT INTO nodes VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                [
                    n.id,
                    n.type,
                    n.label,
                    n.tag,
                    n.kind,
                    n.name,
                    n.status,
                    n.dexpi_class,
                    json.dumps(n.sheets),
                    n.confidence,
                    json.dumps(n.attributes, default=str),
                    json.dumps(
                        [p.model_dump(exclude_none=True) for p in n.provenance], default=str
                    ),
                ]
                for n in kg.nodes
            ],
        )
        con.executemany(
            "INSERT INTO edges VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            [
                [
                    e.id,
                    e.source,
                    e.target,
                    e.type,
                    e.confidence,
                    1 if e.derived else 0,
                    e.sheet,
                    json.dumps(e.attributes, default=str),
                ]
                for e in kg.edges
            ],
        )
        if kg.issues:
            con.executemany(
                "INSERT INTO issues VALUES (?, ?, ?, ?, ?, ?)",
                [
                    [
                        i.get("severity"),
                        i.get("code"),
                        i.get("message"),
                        i.get("node"),
                        i.get("sheet"),
                        i.get("page"),
                    ]
                    for i in kg.issues
                ],
            )
        con.executescript(VIEWS_SQL)
        con.commit()
    finally:
        con.close()


#: Kept as an alias for callers reading the earlier name.
write_index = write_sqlite


def has_pid_sheets(kg: KnowledgeGraph) -> bool:
    sheets = [n for n in kg.nodes if n.type == "Sheet"]
    return any(n.attributes.get("drawing_type", "pid") != "pfd" for n in sheets) and any(
        n.attributes.get("drawing_type") == "pfd" for n in sheets
    )


class Graph:
    """In-memory view of a knowledge graph for traversal queries."""

    def __init__(self, kg: KnowledgeGraph, include_pfd: bool = False):
        """``include_pfd``: when a plant has P&IDs, PFD-sheet flow is skipped in
        traversals by default because the P&IDs show the same flow in detail."""
        self.kg = kg
        self.nodes = {n.id: n for n in kg.nodes}
        self.out: dict[str, list] = defaultdict(list)
        self.inn: dict[str, list] = defaultdict(list)
        skip_pfd = not include_pfd and has_pid_sheets(kg)
        for e in kg.edges:
            if skip_pfd and e.attributes.get("drawing_type") == "pfd":
                continue
            if skip_pfd and e.type == "FEEDS" and e.attributes.get("view") == "pfd":
                continue
            self.out[e.source].append(e)
            self.inn[e.target].append(e)
        self._by_tag = {}
        for n in kg.nodes:
            for key in {n.id, n.tag, n.label}:
                if key:
                    self._by_tag.setdefault(key.upper(), n.id)

    @classmethod
    def load(cls, path: Path, include_pfd: bool = False) -> Graph:
        path = Path(path)
        if path.is_dir():
            path = path / "graph.toml"
        elif path.suffix != ".toml":
            candidate = path.with_name("graph.toml")
            if candidate.is_file():
                path = candidate
        return cls(KnowledgeGraph.from_toml_file(path), include_pfd)

    def find(self, ref: str) -> str | None:
        from .isa import normalize_tag

        if ref in self.nodes:
            return ref
        for key in (ref.upper(), normalize_tag(ref)):
            if key and key in self._by_tag:
                return self._by_tag[key]
        r = ref.upper()
        hits = [n.id for n in self.kg.nodes if n.id.upper().endswith("." + r)]
        if len(hits) != 1:
            hits = [n.id for n in self.kg.nodes if n.name and n.name.upper() == r]
        return hits[0] if len(hits) == 1 else None

    def walk(
        self,
        start: str,
        direction: str = "down",
        edge_types=("FLOWS_TO",),
        max_depth: int | None = None,
    ) -> list[tuple[str, int]]:
        """Breadth-first traversal returning (node id, hops) in visiting order."""
        adj = self.out if direction == "down" else self.inn
        seen = {start: 0}
        order: list[tuple[str, int]] = []
        q = deque([start])
        while q:
            cur = q.popleft()
            d = seen[cur]
            if max_depth is not None and d >= max_depth:
                continue
            for e in adj[cur]:
                if e.type not in edge_types:
                    continue
                nxt = e.target if direction == "down" else e.source
                if nxt not in seen:
                    seen[nxt] = d + 1
                    order.append((nxt, d + 1))
                    q.append(nxt)
        return order

    def path(self, a: str, b: str, edge_types=("FLOWS_TO",)) -> list[str] | None:
        prev: dict[str, str | None] = {a: None}
        q = deque([a])
        while q:
            cur = q.popleft()
            if cur == b:
                out = []
                while cur is not None:
                    out.append(cur)
                    cur = prev[cur]
                return out[::-1]
            for e in self.out[cur]:
                if e.type in edge_types and e.target not in prev:
                    prev[e.target] = cur
                    q.append(e.target)
        return None

    def neighbors(self, nid: str) -> dict[str, list[dict[str, Any]]]:
        rel: dict[str, list[dict[str, Any]]] = defaultdict(list)
        for e in self.out[nid]:
            rel[f"{e.type} ->"].append(
                {
                    "id": e.target,
                    "label": self.nodes[e.target].label,
                    **({"attributes": e.attributes} if e.attributes else {}),
                }
            )
        for e in self.inn[nid]:
            rel[f"<- {e.type}"].append(
                {
                    "id": e.source,
                    "label": self.nodes[e.source].label,
                    **({"attributes": e.attributes} if e.attributes else {}),
                }
            )
        return dict(rel)
