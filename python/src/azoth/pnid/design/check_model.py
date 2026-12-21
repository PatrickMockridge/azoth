"""Check a P&ID model against the engineering practices, before anything is drawn.

    python -m azoth.pnid.design.check_model model.toml [--profile NAME_OR_PATH] [--basis]

Prints one line per finding: severity, rule ID, where, and what is wrong. The
rule ID points at the rule text in ``references/practices/``. The exit code is
the number of errors (capped at 125); warnings don't count. ``--basis`` also prints the
assumptions register: every judgment recorded in the model as a basis.
"""

from __future__ import annotations

import argparse
import sys

from pydantic import ValidationError

from .model import PidModel, load
from .profile import Profile
from .rules import Finding, run
from .templates import TemplateError


def check(model: PidModel, profile: Profile | None = None) -> list[Finding]:
    return run(model, profile)


def basis_register(model: PidModel) -> list[tuple[str, str, str]]:
    """(where, rule, reason) for every basis recorded in the model, and every change elaborate made."""
    if not model.expanded:
        from .templates import expand

        model = expand(model)
    out = []

    def add(where, obj):
        for b in getattr(obj, "basis", None) or ():
            out.append((where, b.rule or "-", b.reason))
        origin = getattr(obj, "origin", None) or ""
        if origin.startswith("elaborate:"):
            out.append(
                (
                    where,
                    origin.split(":", 1)[1].split()[0],
                    "Added or changed by elaborate: an assumption to confirm",
                )
            )

    for e in model.equipment:
        add(e.tag, e)
        for n in e.nozzles:
            if n.origin:
                add(f"{e.tag}:{n.id}", n)
            for it in n.items:
                add(f"{e.tag}:{n.id} {it.tag or it.kind}", it)
    for ln in model.lines:
        add(f"line {ln.seq}", ln)
        for it in ln.items:
            add(f"line {ln.seq} {it.tag or it.kind}", it)
    for i in model.instruments:
        add(i.tag, i)
    for lp in model.loops:
        add(f"loop {lp.id}", lp)
    return out


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("model")
    ap.add_argument("--profile", help="profile name or path; defaults to the model's own")
    ap.add_argument("--basis", action="store_true", help="also print the assumptions register")
    a = ap.parse_args(argv)
    try:
        model = load(a.model)
    except (ValidationError, TemplateError) as e:
        print(f"model does not validate:\n{e}")
        return 1
    profile = Profile.load(a.profile or model.profile)
    findings = check(model, profile)
    for f in findings:
        print(f)
    errors = sum(f.severity == "error" for f in findings)
    print(
        f"\n{errors} errors, {len(findings) - errors} warnings "
        f"({len(model.equipment)} equipment, {len(model.lines)} lines, {len(model.instruments)} instruments)"
    )
    if a.basis:
        reg = basis_register(model)
        print(f"\nAssumptions register ({len(reg)}):")
        for where, r, reason in reg:
            print(f"  {r:7s} {where}: {reason}")
    return min(errors, 125)  # exit codes above 125 are reserved by shells


if __name__ == "__main__":
    sys.exit(main())
