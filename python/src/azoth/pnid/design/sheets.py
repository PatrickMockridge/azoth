"""Split a design into sheets and pair the off-page connectors between them.

Adapted from ``pidgen/sheets.py`` (MIT, Scott Duncan, AI-PID-Generator at
commit 758c26caaf34462b3e79640b3771fe61bd506e89).

A model names a sheet for each equipment item. Everything else follows:

- A line goes on the sheet of its ends. When its ends are on two sheets, the
  line is split at ``sheet_break``, by default after its last item. Each half
  ends at an off-page connector and the two connectors are a pair. Both halves
  keep the line's number.
- An instrument goes on the sheet of its process tap, or on
  ``Instrument.sheet``. An instrument with neither goes on its measurement's
  sheet.
- A signal between two sheets gets a pair of signal connectors.

Connectors are made by code, never written by hand, so every connector has
exactly one partner. The native drawing's set check confirms the pairing.
"""

from __future__ import annotations

import os
from dataclasses import dataclass, field

from .model import Interlock, Item, Line, Loop, PidModel, Sheet
from .profile import Profile


class SheetError(ValueError):
    pass


@dataclass
class Connector:
    """One end of an off-page connector pair, as drawn on ``sheet``."""

    id: str
    kind: str
    sheet: str
    which: str
    partner_sheet: str
    remote: str
    line_number: str | None = None
    local: str | None = None
    at: tuple | None = None
    zone: str | None = None
    partner_zone: str | None = None
    number: str | None = None
    partner_number: str | None = None

    @property
    def key(self) -> str:
        return f"{self.id}:{self.which}"


@dataclass
class SheetView:
    number: str
    sheet: Sheet | None = None
    model: PidModel | None = None
    connectors: list[Connector] = field(default_factory=list)
    index: int = 1
    total: int = 1

    def connector(self, cid: str, which: str) -> Connector | None:
        return next((c for c in self.connectors if c.id == cid and c.which == which), None)


def _kind(ep: str) -> str:
    return ep.split(":", 1)[0] if ":" in ep else ""


FREE = ("bl", "utility", "open", "offpage")


class _Split:
    def __init__(self, model: PidModel, profile: Profile):
        if not model.expanded:
            raise SheetError("expand the model's templates before splitting it into sheets")
        self.m, self.p = model, profile
        self.sheets = (
            list(model.sheets) if model.sheets else [Sheet(number="PID-101", title=model.title)]
        )
        self.numbers = [s.number for s in self.sheets]
        self.first = self.numbers[0]
        self.eq_sheet = {e.tag: e.sheet or self.first for e in model.equipment}
        self.lines = {ln.seq: ln for ln in model.lines}
        self.tee_line = {
            it.id: ln
            for ln in model.lines
            for it in ln.items
            if isinstance(it, Item) and it.kind == "tee" and it.id
        }
        self._ends: dict[str, tuple[str, str]] = {}
        self.item_sheet: dict[str, str] = {}
        self.parts: dict[str, list[tuple[str, Line]]] = {}

    def end_sheet(self, ep: str, depth: int = 0) -> str | None:
        k = _kind(ep)
        if k in FREE:
            return None
        if k == "tee":
            parent = self.tee_line.get(ep[4:])
            if parent is None or depth > 30:
                return None
            return self.sheet_of_item(parent, ep[4:], depth + 1)
        tag = ep.rpartition(":")[0]
        return self.eq_sheet.get(tag)

    def line_sheets(self, ln: Line, depth: int = 0) -> tuple[str, str]:
        if ln.seq in self._ends:
            return self._ends[ln.seq]
        a, b = self.end_sheet(ln.from_, depth), self.end_sheet(ln.to, depth)
        a = a or ln.sheet or b or self.first
        b = b or ln.sheet or a
        self._ends[ln.seq] = (a, b)
        return a, b

    def break_index(self, ln: Line) -> int:
        """Items ``[0, k)`` are on the 'from' sheet."""
        sb = ln.sheet_break
        if sb is None or sb == "end":
            return len(ln.items)
        if sb == "start":
            return 0
        for i, it in enumerate(ln.items):
            if isinstance(it, Item) and (it.id == sb or it.tag == sb):
                return i + 1
        raise SheetError(f"line {ln.seq}: sheet_break '{sb}' names no item on the line")

    def sheet_of_item(self, ln: Line, ident: str, depth: int = 0) -> str:
        a, b = self.line_sheets(ln, depth)
        if a == b:
            return a
        k = self.break_index(ln)
        idx = next(
            (
                i
                for i, it in enumerate(ln.items)
                if isinstance(it, Item) and (it.id == ident or it.tag == ident)
            ),
            0,
        )
        return a if idx < k else b

    def remote_text(self, ep: str, other: str | None = None) -> str:
        k = _kind(ep)
        if k in FREE:
            return ep.split(":", 1)[1].strip()
        if k == "tee":
            parent = self.tee_line.get(ep[4:])
            if not parent:
                return ep
            text = f"line {self.p.line_number(parent)}"
            if other and _kind(other) not in FREE and _kind(other) != "tee":
                tag, _, nid = other.rpartition(":")
                e = next((x for x in self.m.equipment if x.tag == tag), None)
                nz = next((n for n in e.nozzles if n.id == nid), None) if e else None
                if nz is not None and nz.name:
                    text = f"{nz.name} from {text}"
            return text
        tag, _, nid = ep.rpartition(":")
        e = next((x for x in self.m.equipment if x.tag == tag), None)
        if e is None:
            return tag
        nz = next((n for n in e.nozzles if n.id == nid), None)
        if nz is not None and nz.name:
            return f"{tag} {e.name}, {nz.name}"
        if (e.origin or "").startswith("pump_set:"):
            tags = e.origin.split(":", 1)[1].split("/")
            stem = os.path.commonprefix(tags)
            name = e.name.replace(" (spare)", "")
            return (
                f"{stem}{'/'.join(t[len(stem) :] for t in tags)} {name}s"
                if len(tags) > 1
                else f"{tag} {name}"
            )
        return f"{tag} {e.name}"

    def split_lines(self) -> list[Connector]:
        conns = []
        for ln in self.m.lines:
            a, b = self.line_sheets(ln)
            if a == b:
                self.parts.setdefault(a, []).append((a, ln.model_copy(update={"sheet": a})))
                for it in ln.items:
                    if isinstance(it, Item) and it.tag:
                        self.item_sheet[it.tag] = a
                continue
            k = self.break_index(ln)
            number = self.p.line_number(ln)
            first = ln.model_copy(
                update={
                    "sheet": a,
                    "to": f"offpage:{ln.seq}",
                    "items": ln.items[:k],
                }
            )
            second = ln.model_copy(
                update={
                    "sheet": b,
                    "from_": f"offpage:{ln.seq}",
                    "items": ln.items[k:],
                    "layout": ln.continued,
                }
            )
            self.parts.setdefault(a, []).append((a, first))
            self.parts.setdefault(b, []).append((b, second))
            for it in ln.items[:k]:
                if isinstance(it, Item) and it.tag:
                    self.item_sheet[it.tag] = a
            for it in ln.items[k:]:
                if isinstance(it, Item) and it.tag:
                    self.item_sheet[it.tag] = b
            conns.append(
                Connector(ln.seq, "line", a, "to", b, self.remote_text(ln.to, ln.from_), number)
            )
            conns.append(
                Connector(ln.seq, "line", b, "from", a, self.remote_text(ln.from_, ln.to), number)
            )
        return conns

    def instrument_sheets(self) -> dict[str, str]:
        out: dict[str, str] = {}
        for ln_sheet, ln in (p for parts in self.parts.values() for p in parts):
            for it in ln.items:
                if isinstance(it, Item) and it.kind in ("tap", "thermowell") and it.tag:
                    out.setdefault(it.tag, ln_sheet)
        for e in self.m.equipment:
            for n in e.nozzles:
                for it in n.items:
                    if it.kind in ("tap", "thermowell") and it.tag:
                        out.setdefault(it.tag, self.eq_sheet[e.tag])
        for inst in self.m.instruments:
            if inst.sheet:
                out.setdefault(inst.tag, inst.sheet)
        for _ in range(5):
            for lp in self.m.loops:
                if lp.controller not in out:
                    s = out.get(lp.measurement) or self.item_sheet.get(lp.measurement)
                    if s is None:
                        s = next(
                            (
                                out.get(f) or self.item_sheet.get(f)
                                for f in lp.final
                                if out.get(f) or self.item_sheet.get(f)
                            ),
                            None,
                        )
                    if s:
                        out[lp.controller] = s
        for inst in self.m.instruments:
            out.setdefault(inst.tag, self.first)
        return out

    def where(self, tag: str, inst_sheet: dict) -> str:
        return (
            inst_sheet.get(tag) or self.item_sheet.get(tag) or self.eq_sheet.get(tag) or self.first
        )


def _assign_connector_numbers(views: list[SheetView]) -> None:
    """Number each connector end and point it at its partner's number."""
    next_number = 1
    by_key: dict[tuple[str, str, str], Connector] = {}
    for view in views:
        for connector in view.connectors:
            connector.number = str(next_number)
            next_number += 1
            conflict = by_key.get((connector.id, connector.kind, connector.sheet))
            if conflict is not None:
                raise SheetError(
                    f"two {connector.kind} connectors {connector.id!r} on {connector.sheet}"
                )
            by_key[(connector.id, connector.kind, connector.sheet)] = connector
    for view in views:
        for connector in view.connectors:
            other_which = "from" if connector.which == "to" else "to"
            partner = next(
                (
                    c
                    for c in views
                    if c.number == connector.partner_sheet
                    for c in c.connectors
                    if c.id == connector.id and c.kind == connector.kind and c.which == other_which
                ),
                None,
            )
            if partner is None:
                raise SheetError(
                    f"{connector.kind} connector {connector.id} on {connector.sheet} "
                    f"has no partner on {connector.partner_sheet}"
                )
            connector.partner_number = partner.number


def split(model: PidModel, profile: Profile | None = None) -> list[SheetView]:
    """One view per sheet in model order, with every off-page connector pair."""
    profile = profile or Profile.load(model.profile)
    sp = _Split(model, profile)
    for _sheet in sp.sheets:
        for e in model.equipment:
            if e.sheet and e.sheet not in sp.numbers:
                raise SheetError(f"{e.tag}: sheet '{e.sheet}' is not in sheets")
    for inst in model.instruments:
        if inst.sheet and inst.sheet not in sp.numbers:
            raise SheetError(f"{inst.tag}: sheet '{inst.sheet}' is not in sheets")
    conns = sp.split_lines()
    inst_sheet = sp.instrument_sheets()

    views = {n: SheetView(n) for n in sp.numbers}
    sheet_by_number = {s.number: s for s in sp.sheets}
    for index, n in enumerate(sp.numbers, 1):
        views[n].sheet = sheet_by_number[n]
        views[n].index = index
        views[n].total = len(sp.numbers)
    loops: dict[str, list[Loop]] = {n: [] for n in sp.numbers}
    interlocks: dict[str, list[Interlock]] = {n: [] for n in sp.numbers}

    def _hint(hints, cid, which, local):
        return hints.get(f"{cid}:{which}", hints.get(local))

    def signal(a, b, hints, make):
        sa, sb = sp.where(a, inst_sheet), sp.where(b, inst_sheet)
        if sa == sb:
            return [(sa, make(a, b))]
        cid = f"{a}>{b}"
        ca = Connector(cid, "signal", sa, "to", sb, b, local=a, at=_hint(hints, cid, "to", a))
        cb = Connector(cid, "signal", sb, "from", sa, a, local=b, at=_hint(hints, cid, "from", b))
        conns.extend([ca, cb])
        return [(sa, make(a, f"SIG:{ca.key}")), (sb, make(f"SIG:{cb.key}", b))]

    drawn = set()
    for lp in model.loops:

        def mk(x, y, lp=lp):
            return Loop(id=lp.id, kind=lp.kind, measurement=x, controller=y, final=[])

        for a, b in [(lp.measurement, lp.controller)] + [(lp.controller, f) for f in lp.final]:
            if (a, b) in drawn:
                continue
            drawn.add((a, b))
            for s, obj in signal(a, b, {**lp.offpage}, mk):
                loops[s].append(obj)

    for il in model.interlocks:
        home = il.sheet or (sp.where(il.causes[0], inst_sheet) if il.causes else sp.first)
        causes, effects = [], []
        for c in il.causes:
            if sp.where(c, inst_sheet) == home:
                causes.append(c)
            else:
                cid = f"{c}>{il.id}"
                conns.append(
                    Connector(
                        cid,
                        "signal",
                        sp.where(c, inst_sheet),
                        "to",
                        home,
                        il.id,
                        local=c,
                        at=_hint(il.offpage, cid, "to", c),
                    )
                )
                conns.append(
                    Connector(
                        cid,
                        "signal",
                        home,
                        "from",
                        sp.where(c, inst_sheet),
                        c,
                        local=il.id,
                        at=_hint(il.offpage, cid, "from", il.id),
                    )
                )
                causes.append(f"SIG:{cid}:from")
                loops[sp.where(c, inst_sheet)].append(
                    Loop(
                        id=il.id,
                        measurement=c,
                        controller=f"SIG:{cid}:to",
                        final=[],
                    )
                )
        for e in il.effects:
            if sp.where(e, inst_sheet) == home:
                effects.append(e)
            else:
                cid = f"{il.id}>{e}"
                conns.append(
                    Connector(
                        cid,
                        "signal",
                        home,
                        "to",
                        sp.where(e, inst_sheet),
                        e,
                        local=il.id,
                        at=_hint(il.offpage, cid, "to", il.id),
                    )
                )
                conns.append(
                    Connector(
                        cid,
                        "signal",
                        sp.where(e, inst_sheet),
                        "from",
                        home,
                        il.id,
                        local=e,
                        at=_hint(il.offpage, cid, "from", e),
                    )
                )
                effects.append(f"SIG:{cid}:to")
                loops[sp.where(e, inst_sheet)].append(
                    Loop(
                        id=il.id,
                        measurement=f"SIG:{cid}:from",
                        controller=e,
                        final=[],
                    )
                )
        interlocks[home].append(
            il.model_copy(update={"causes": causes, "effects": effects, "sheet": home})
        )

    for n in sp.numbers:
        eq = [
            e.model_copy(update={"sheet": sp.eq_sheet[e.tag]})
            for e in model.equipment
            if sp.eq_sheet[e.tag] == n
        ]
        lines = [ln for _, ln in sp.parts.get(n, [])]
        insts = [
            i.model_copy(update={"sheet": n})
            for i in model.instruments
            if inst_sheet.get(i.tag) == n
        ]
        views[n].model = model.model_copy(
            update={
                "equipment": eq,
                "lines": lines,
                "instruments": insts,
                "loops": loops[n],
                "interlocks": interlocks[n],
                "sheets": [sheet_by_number[n]],
            }
        )
        views[n].connectors = [c for c in conns if c.sheet == n]
    ordered = [views[n] for n in sp.numbers]
    _assign_connector_numbers(ordered)
    return ordered


def fill_zones(views: list[SheetView], positions: dict[tuple[str, str, str], str]) -> None:
    """Give every connector its own zone and its partner's."""
    for v in views:
        for c in v.connectors:
            c.zone = positions.get((c.sheet, c.id, c.which))
            other = "from" if c.which == "to" else "to"
            c.partner_zone = positions.get((c.partner_sheet, c.id, other))
