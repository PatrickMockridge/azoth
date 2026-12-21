"""Elaborate a model: add what the practice rules demand and the model lacks.

    python -m azoth.pnid.design.elaborate model.toml [-o elaborated.toml]

Some findings have one obvious answer: a vessel with no drain needs a valved,
closed drain; an instrument tap with no root valve needs one; a block valve
under a relief valve must be car-sealed open; a drain in LPG service needs two
valves. This pass makes those changes, in
the model as written, so template calls stay template calls.

Other findings need judgment: a control valve's fail position, whether a vessel
needs a relief valve, what a station should look like. Elaborate never guesses
those. It lists them for Claude to decide and record as a ``basis``.

Every change is marked ``origin: "elaborate:<rule>"`` and appears in the
assumptions register, so a reviewer sees each one as an assumption to confirm,
not as a design decision someone made.

The pass repeats until nothing more changes, at most five times. The exit code
is the number of findings left for judgment, capped at 125.
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from pydantic import ValidationError

from .model import (
    Equipment,
    Instrument,
    Item,
    Line,
    Nozzle,
    PidModel,
    load_raw,
    mark_proposed,
    to_toml,
)
from .profile import Profile
from .rules import Context, Finding, is_block, run_detailed
from .templates import TemplateError, _next_nozzle

MAX_PASSES = 5


@dataclass
class Change:
    rule: str
    where: str
    what: str

    def __str__(self) -> str:
        return f"{self.rule:7s} {self.where}: {self.what}"


class _Raw:
    """The model as written, and how to find in it what the checks saw in the expansion."""

    def __init__(self, model: PidModel, profile: Profile):
        self.m = model
        self.p = profile

    def line(self, seq: str) -> Line | None:
        return next((ln for ln in self.m.lines if ln.seq == seq), None)

    def equipment(self, tag: str) -> Equipment | None:
        return next((e for e in self.m.equipment if e.tag == tag), None)

    def owner(self, item: Item) -> tuple[list, int] | None:
        """(the written list holding this item, its index), or None if a template made it."""
        for ln in self.m.lines:
            for i, it in enumerate(ln.items):
                if it is item:
                    return ln.items, i
        for e in self.m.equipment:
            for n in e.nozzles:
                for i, it in enumerate(n.items):
                    if it is item:
                        return n.items, i
        return None

    def small(self, size=0.75) -> str:
        pol = self.p.policy.get("block_valve", {})
        return (
            pol.get("small_bore", "ball")
            if size <= pol.get("small_bore_max_in", 1.5)
            else pol.get("default", "gate")
        )

    def add_instrument(self, tag: str, origin: str):
        if not any(i.tag == tag for i in self.m.instruments):
            self.m.instruments.append(Instrument(tag=tag, location="field", origin=origin))


def _mark(it: Item, rule: str) -> None:
    if not it.origin:
        it.origin = f"elaborate:{rule}"


def _subject(subjects, kind):
    return next((s for s in subjects if isinstance(s, kind)), None)


# ===================================================================== fixers
# Each takes (raw, ctx, finding, subjects) and returns a description of the change, or None.


def _fix_vent_drain(raw: _Raw, _ctx: Context, f: Finding, subj):
    eq = _subject(subj, Equipment)
    e = raw.equipment(eq.tag) if eq else None
    if e is None:
        return None
    service = "vent" if "vent" in f.message else "drain"
    nid = _next_nozzle(e)
    side, pos, size = ("up", 0.9, 1) if service == "vent" else ("down", 0.5, 2)
    o = f"elaborate:{f.rule}"
    e.nozzles.append(
        Nozzle(
            id=nid,
            service=service,
            size=size,
            side=side,
            pos=pos,
            origin=o,
            items=[
                Item(
                    kind="valve",
                    type=raw.small(size),
                    role=service,
                    end=raw.p.policy.get("vent_drain_end", {}).get("equipment", "blind"),
                    origin=o,
                )
            ],
        )
    )
    return f'added {service} nozzle {nid} ({size}") with a valve and blind'


def _fix_discharge_gauge(raw: _Raw, _ctx: Context, f: Finding, subj):
    eq, ln = _subject(subj, Equipment), _subject(subj, Line)
    if eq is None or ln is None:
        return None
    check = next((it for it in ln.items if it.kind == "check_valve"), None)
    own = raw.owner(check) if check else None
    if own is None:
        return None
    items, i = own
    num = eq.tag.split("-", 1)[1] if "-" in eq.tag else eq.tag
    tag = f"PI-{num}"
    o = f"elaborate:{f.rule}"
    items.insert(i, Item(kind="tap", tag=tag, root=raw.small(0.5), origin=o))
    raw.add_instrument(tag, o)
    return f"added {tag} between the pump and its check valve"


def _fix_suction_strainer(raw: _Raw, ctx: Context, f: Finding, subj):
    eq = _subject(subj, Equipment)
    if eq is None:
        return None
    for ln in ctx.lines_at(eq, "suction", "to"):
        path = [it for it in ln.items if it.in_path]
        blocks = [it for it in path if is_block(it)]
        anchor = blocks[-1] if blocks else None
        own = raw.owner(anchor) if anchor else None
        if own is None:
            continue
        items, i = own
        t = "y" if eq.kind == "pump-pd" else "temporary"
        items.insert(i + 1, Item(kind="strainer", type=t, origin=f"elaborate:{f.rule}"))
        return f"added a {t} strainer after the suction block valve"
    return None


def _fix_root(raw: _Raw, _ctx: Context, f: Finding, subj):
    it = _subject(subj, Item)
    if it is None or raw.owner(it) is None:
        return None
    it.root = raw.small(0.75)
    _mark(it, f.rule)
    return f"gave {it.tag} a {it.root} root valve"


def _fix_closure(raw: _Raw, _ctx: Context, f: Finding, subj):
    it = _subject(subj, Item)
    if it is None or raw.owner(it) is None:
        return None
    it.end = "cap"
    _mark(it, f.rule)
    return f"closed the {it.role} valve with a cap"


def _fix_relief_block(raw: _Raw, _ctx: Context, f: Finding, subj):
    it = _subject(subj, Item)
    if it is None or raw.owner(it) is None:
        return None
    it.position = "CSO"
    _mark(it, f.rule)
    return "marked the block valve CSO"


def _fix_suction_reducer(raw: _Raw, _ctx: Context, f: Finding, subj):
    it = _subject(subj, Item)
    if it is None or raw.owner(it) is None:
        return None
    it.type = "eccentric"
    _mark(it, f.rule)
    return "made the suction reducer eccentric (flat side up)"


def _fix_cv_bleed(raw: _Raw, _ctx: Context, f: Finding, subj):
    cv = _subject(subj, Item)
    own = raw.owner(cv) if cv else None
    if own is None:
        return None
    items, i = own
    o = f"elaborate:{f.rule}"
    if "upstream" in f.message:
        items.insert(i, Item(kind="valve", type=raw.small(1), role="bleed", end="cap", origin=o))
        return f"added a bleed between the upstream block and {cv.tag}"
    items.insert(i + 1, Item(kind="valve", type=raw.small(1), role="bleed", end="cap", origin=o))
    return f"added a bleed between {cv.tag} and the downstream block"


def _fix_battery_limit(raw: _Raw, _ctx: Context, f: Finding, subj):
    ln = _subject(subj, Line)
    r = raw.line(ln.seq) if ln else None
    if r is None or ln.origin:
        return None
    o = f"elaborate:{f.rule}"
    at_start = r.from_.startswith("bl:")
    size = ln.size
    if "no block valve" in f.message:
        new = Item(kind="valve", type=raw.small(size), role="block", origin=o)
        what = "a block valve"
    elif "spectacle blind" in f.message:
        new = Item(kind="blind", type="spectacle", origin=o)
        what = "a spectacle blind"
    else:
        new = Item(kind="valve", type=raw.small(1), role="bleed", end="cap", origin=o)
        what = "a bleed"
    # The block valve sits at the limit; the bleed and blind go on the unit side of it.
    seq = r.items if at_start else r.items[::-1]
    first_block = next((k for k, x in enumerate(seq) if isinstance(x, Item) and is_block(x)), None)
    k = 0 if new.role == "block" or first_block is None else first_block + 1
    if at_start:
        r.items.insert(k, new)
    else:
        r.items.insert(len(r.items) - k, new)
    return f"added {what} at the battery limit"


def _fix_light_ends_drain(raw: _Raw, _ctx: Context, f: Finding, subj):
    it = _subject(subj, Item)
    if it is None or raw.owner(it) is None:
        return None
    it.double = True
    _mark(it, f.rule)
    return f"gave the {it.role} two valves in series (light-ends service)"


FIXERS: dict[str, Callable] = {
    "TR-13": _fix_light_ends_drain,
    "VD-01": _fix_vent_drain,
    "PMP-07": _fix_discharge_gauge,
    "PMP-03": _fix_suction_strainer,
    "INS-03": _fix_root,
    "VD-03": _fix_closure,
    "REL-02": _fix_relief_block,
    "PMP-06": _fix_suction_reducer,
    "CV-03": _fix_cv_bleed,
    "ISO-04": _fix_battery_limit,
}


def elaborate(
    model: PidModel, profile: Profile | None = None
) -> tuple[list[Change], list[Finding]]:
    """Apply the mechanical fixes to ``model`` in place. Returns (changes, findings left for judgment)."""
    profile = profile or Profile.load(model.profile)
    raw = _Raw(model, profile)
    changes: list[Change] = []
    for _ in range(MAX_PASSES):
        detailed, ctx = run_detailed(model, profile)
        done = False
        for f, subj in detailed:
            # Fixers find their place by object identity, not by index, so several can run in one pass.
            fixer = FIXERS.get(f.rule)
            what = fixer(raw, ctx, f, subj) if fixer else None
            if what:
                changes.append(Change(f.rule, f.where, what))
                done = True
        if not done:
            mark_proposed(model)
            return changes, [f for f, _ in detailed]
    detailed, _ = run_detailed(model, profile)
    mark_proposed(model)
    return changes, [f for f, _ in detailed]


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("model")
    ap.add_argument(
        "-o",
        "--out",
        help="write the elaborated model here (default: overwrite nothing, print only)",
    )
    ap.add_argument("--profile")
    a = ap.parse_args(argv)
    try:
        model = load_raw(a.model)
        profile = Profile.load(a.profile or model.profile)
        changes, left = elaborate(model, profile)
    except (ValidationError, TemplateError) as e:
        print(f"model does not validate:\n{e}")
        return 1
    print(f"{len(changes)} changes (each is an assumption to confirm):")
    for c in changes:
        print(f"  {c}")
    print(f"\n{len(left)} findings need judgment (decide, then fix the model or record a basis):")
    for f in left:
        print(f"  {f}")
    if a.out:
        text = to_toml(model).rstrip()
        with Path(a.out).open("w", encoding="utf-8", newline="\n") as fh:
            fh.write(text + "\n")
        print(f"\nwrote {a.out}")
    return min(sum(f.severity == "error" for f in left), 125)


if __name__ == "__main__":
    sys.exit(main())
