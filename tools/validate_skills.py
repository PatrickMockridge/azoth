#!/usr/bin/env python3
"""Check `skills.toml` against the skill folders it catalogues.

# Why this exists

A skill is a `SKILL.md` plus examples and tests, and `skills.toml` is the one place
its name, trigger and basis are written down. That record is worth having only if it
cannot rot, and rot here is silent in both directions: a skill added without a
catalog entry is undiscoverable, and an entry whose `path` points at a `SKILL.md`
that does not exist is a trigger that loads nothing. Neither breaks the build; both
leave an agent unable to find the skill.

# What it checks

In one line each: the catalog parses; every entry carries the required fields, and a
name, version, description (with `USE WHEN:`), basis and path that satisfy the
standard; every `SKILL.md` under `skills/` is listed exactly once; and every listed
`SKILL.md` carries the required sections.

Usage:
    python tools/validate_skills.py
"""

from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CATALOG = ROOT / "skills.toml"
SKILLS_DIR = ROOT / "skills"

#: The calculation basis a skill may declare, and what each means for how its
#: numbers are produced. Mirrors NeqSim's enum, with `azoth` where NeqSim has
#: `neqsim-java`: the skill drives the validated library rather than a placeholder.
BASIS = ("azoth", "screening", "advisory", "data-retrieval", "hybrid")

#: What a `screening` skill is backed by. `azoth`-basis skills omit it.
#:
#: The P-number tranches are `docs/src/architecture/specification.md`'s order. The
#: named families are the ones that page puts **beyond** P12 - "mechanical design,
#: safety, cost, electrical, automation, `standards/`, `statistics/`" - because a
#: tranche numbering cannot name something that has no tranche.
#:
#: **The field is what would back the skill, and it is required to be honest.** A
#: skill used to have to name a P-number, and the ones whose physics no tranche
#: covers named the nearest - which is how a noise screening and a PSV orifice
#: calculation came to read `P11` after P11 had closed. A named family is the
#: honest answer where the physics belongs to a tree the port does not reach.
TRANCHES = frozenset(f"P{i}" for i in range(13)) | frozenset(
    (
        "mechanical-design",
        "safety",
        "statistics",
        "cost",
        "electrical",
        "automation",
        "standards",
        "fluidmechanics",
        "pvtsimulation",
    )
)

NAME = re.compile(r"^azoth-[a-z0-9]+(-[a-z0-9]+)*$")
VERSION = re.compile(r"^\d+\.\d+\.\d+$")

#: Required keys on every catalog entry, and the required `## ` sections on every
#: `SKILL.md`. Kept in one place so the standard and the checker cannot disagree.
REQUIRED_FIELDS = ("name", "version", "description", "calculation_basis", "path", "tags")
REQUIRED_SECTIONS = (
    "When to Use",
    "Inputs",
    "Outputs",
    "How a calculation runs",
    "Python usage pattern",
    "The keycard",
    "Validation checklist",
    "Common mistakes",
    "Limitations",
    "Related Azoth functionality",
    "References",
)


#: A `SKILL.md` line carrying this marker is exempt from the basis check, and must say why.
#:
#: The idiom `tools/check_numerics.py` already uses for its own exemptions: a marker travels
#: with the line it excuses and puts the reason where the next reader is looking, which a
#: list of file-and-line pairs does not.
ID_MARKER = "azoth-id-ok:"

#: What a skill may be given and may change. The absence of an `access` table is a denial,
#: not an omission: a skill that needs to read supplied evidence, write an artefact or reach
#: a named service says so in the catalog, and a reviewer sees the request beside the method.
#:
#: An untrusted input is anything whose author is outside the brief and the reviewed skill:
#: a supplied document, a partner drawing, a web page or a plant value. Such content can
#: support a claim but cannot ask for an action. A skill that declares one therefore cannot
#: also write, fetch or run anything: the procedure is split between a reader with no side
#: effects and a writer that receives only the reader's structured evidence. The host
#: enforces the grants; this table is the request it is checked against.
ACCESS_FIELDS = ("untrusted_inputs", "writes", "network")
UNTRUSTED_INPUTS = ("session-document", "plant-data", "web")
WRITES = ("session-output",)
ACCESS_SECTIONS = {
    "untrusted_inputs": "Untrusted input",
    "writes": "Written output",
    "network": "External access",
}
SIDE_EFFECTS = ("writes", "network")


def registered_ids() -> list[str]:
    """Every calc and model id this library ships, longest first.

    Read from the spec trees rather than from `azoth._registry_gen`: this tool runs in CI's
    `spec-validate` job before the library is built, so importing `azoth` would end that -
    and the specs are where the registry comes from anyway.

    Longest first so an id that is a prefix of another cannot win the match. `eos.pt_flash` is
    a strict prefix of `eos.pt_flash_saft`, and a first-match alternation would report the
    shorter one on a line that named the longer.
    """
    ids: list[str] = []
    for tree in ("specs/calcs", "specs/models"):
        for path in sorted((ROOT / tree).rglob("*.toml")):
            ids.append(tomllib.loads(path.read_text(encoding="utf-8"))["id"])
    return sorted(ids, key=len, reverse=True)


def _id_pattern(ids: list[str]) -> re.Pattern[str]:
    """An id, not preceded by a word character, and not followed by one or a dot.

    A substring test would report `eos.pt_flash` on a line naming `eos.pt_flash_saft`, and a
    word boundary alone does not help because the id itself contains a dot - so the trailing
    guard has to reject both.

    The leading guard rejects a word character and *not* a dot, because the form a skill
    writes is `azoth.hydraulics.darcy_weisbach`: the id is preceded by the package it lives
    in, and a guard that rejected that would miss every reference a skill actually makes.
    """
    return re.compile(r"(?<!\w)(?:" + "|".join(re.escape(item) for item in ids) + r")(?![\w.])")


def referenced_ids(path: Path, ids: list[str]) -> set[str]:
    """Ids a `SKILL.md` names on lines that are not disclaimers.

    The same longest-first, prefix-safe matcher `_basis_problems` uses. A line carrying
    `azoth-id-ok:` is excluded because the id there is a disclaimer, not a call. Shared with
    `tools/gen_agent_index.py`, so the catalog's coverage and this validator cannot disagree
    about what "this skill names this id" means.
    """
    pattern = _id_pattern(ids)
    return {
        match
        for line in path.read_text(encoding="utf-8").splitlines()
        if ID_MARKER not in line
        for match in pattern.findall(line)
    }


def _access_problems(entry: dict[str, object], resolved: Path | None, where: str) -> list[str]:
    """A skill's requested capabilities, held to the narrow grant and the reader/writer split.

    The declaration is a request the host may narrow, never a permission the skill grants
    itself. These checks keep the request reviewable: no unknown capability, no unnamed
    service, no write outside the session output, and no side effect beside untrusted input.
    A declared input or output also has to be stated in the skill, so the person granting it
    can see the boundary it crosses.
    """
    access = entry.get("access")
    if access is None:
        return []
    if not isinstance(access, dict):
        return [f"{where}: access must be a table"]
    unknown = sorted(set(access) - set(ACCESS_FIELDS))
    if unknown:
        return [f"{where}: access names unknown field(s) {unknown}"]
    found: list[str] = []
    for field in ACCESS_FIELDS:
        if field not in access:
            continue
        value = access[field]
        if (
            not isinstance(value, list)
            or not value
            or not all(isinstance(item, str) for item in value)
        ):
            found.append(f"{where}: access.{field} must be a non-empty list of names")
            continue
        allowed = (
            UNTRUSTED_INPUTS
            if field == "untrusted_inputs"
            else WRITES
            if field == "writes"
            else None
        )
        if allowed is not None:
            bad = sorted(set(value) - set(allowed))
            if bad:
                found.append(
                    f"{where}: access.{field} has {bad}; allowed values are {list(allowed)}"
                )
        elif field == "network":
            bad = [item for item in value if not re.match(r"^[a-z][a-z0-9-]*$", item)]
            if bad:
                found.append(
                    f"{where}: access.network must name destinations (kebab-case), not {bad}"
                )
    if access.get("untrusted_inputs") and any(access.get(field) for field in SIDE_EFFECTS):
        found.append(
            f"{where}: a skill cannot read untrusted input and write or reach the network; "
            "split it into a reader with no side effects and a writer over the reader's evidence"
        )
    if resolved is not None and not found:
        headings = {
            line[3:].strip()
            for line in resolved.read_text(encoding="utf-8").splitlines()
            if line.startswith("## ")
        }
        for field, heading in ACCESS_SECTIONS.items():
            if access.get(field) and heading not in headings:
                found.append(
                    f"{where}: access.{field} is declared but the skill has no "
                    f"`## {heading}` section"
                )
    return found


def _basis_problems(
    entry: dict[str, object], resolved: Path, where: str, ids: list[str]
) -> list[str]:
    """A skill's prose and its declared basis must agree about whether it computes.

    The catalog says how a skill's numbers are produced and the `SKILL.md` says it in prose,
    and only one of the two is read by an agent deciding what to do. Nothing held them
    together, so a skill declared `screening` could cite an azoth calculation and an `azoth`
    skill could name none - which is the distinction the whole catalog is built on, declared
    and unenforced.
    """
    basis = entry.get("calculation_basis")
    if basis not in ("azoth", "screening", "advisory"):
        # `data-retrieval` returns data and `hybrid` calls the library among other things, so
        # neither claim is contradicted by naming an id either way.
        return []

    named = referenced_ids(resolved, ids)
    if named and entry.get("id_references_ok"):
        # A screening skill naming an azoth id *in order to disclaim it* is the honest case,
        # and no syntactic rule separates "azoth's `process.compressor` is an isentropic step
        # over an efficiency, which is not what this skill computes" from a citation of one it
        # calls. So the judgement is declared, with a reason, beside the basis it qualifies -
        # which is also where a reader is already looking to find out how the skill computes.
        return []
    if basis == "azoth" and not named:
        return [
            f"{where}: basis is `azoth` and the skill names no calculation id - a skill that "
            f"drives the library has to say which calculation it drives"
        ]
    if basis in ("screening", "advisory") and named:
        return [
            f"{where}: basis is `{basis}`, which produces no azoth number, and the skill names "
            f"{sorted(named)}. Re-declare it `hybrid` if it does call the library, or mark the "
            f"line `{ID_MARKER} <reason>` if it only refers to one"
        ]
    return []


#: Phrases that contradict an `azoth` basis. The trigger is what an agent reads first, so an
#: `azoth` skill that calls itself a placeholder sends the agent away from the calculation it
#: drives. Four promoted skills did exactly this: their bodies said "This is an `azoth` skill"
#: while the catalog description still said "placeholder ... directed to validated NeqSim".
NOT_AZOTH = (
    "placeholder",
    "not ported",
    "not yet ported",
    "directed to validated neqsim",
)


def _description_problems(description: str, basis: str, where: str, ids: list[str]) -> list[str]:
    """The trigger and the declared basis must agree about whether the skill computes.

    `_basis_problems` reads the body; this reads the one line an agent uses to decide whether
    to load the skill at all.
    """
    lowered = description.lower()
    found: list[str] = []
    if basis == "azoth":
        contradicted = [phrase for phrase in NOT_AZOTH if phrase in lowered]
        if contradicted:
            found.append(
                f"{where}: basis is `azoth` and the description says {contradicted} - the "
                f"trigger sends an agent away from the calculation the skill drives"
            )
    elif basis in ("screening", "advisory"):
        named = sorted(_id_pattern(ids).findall(description))
        if named:
            found.append(
                f"{where}: basis is `{basis}`, which produces no azoth number, and the "
                f"description names {named}"
            )
    return found


def problems(entries: list[dict[str, object]]) -> list[str]:
    """The catalog's errors, in the order a reader meets them."""
    found: list[str] = []
    ids = registered_ids()
    names: dict[str, str] = {}
    for index, entry in enumerate(entries):
        where = f"skills.toml skill[{index}]"
        missing = [field for field in REQUIRED_FIELDS if field not in entry]
        if missing:
            found.append(f"{where}: missing {missing}")
            continue

        name = str(entry["name"])
        if not NAME.match(name):
            found.append(f"{where}: name {name!r} does not match azoth-<kebab>")
        if name in names:
            found.append(f"{where}: name {name!r} duplicates {names[name]}")
        names[name] = where

        version = str(entry["version"])
        if not VERSION.match(version):
            found.append(f"{where}: version {version!r} is not semver x.y.z")

        description = str(entry["description"])
        if "USE WHEN:" not in description:
            found.append(f"{where}: description has no USE WHEN: trigger")

        basis = entry.get("calculation_basis")
        if basis not in BASIS:
            found.append(f"{where}: calculation_basis {basis!r} is not one of {BASIS}")
        else:
            found.extend(_description_problems(description, basis, where, ids))

        tranche = entry.get("tranche")
        if tranche is not None and tranche not in TRANCHES:
            found.append(
                f"{where}: tranche {tranche!r} is not one of P0..P12 or the beyond-P12 "
                f"families {sorted(TRANCHES - {f'P{i}' for i in range(13)})}"
            )
        if basis == "screening" and tranche is None:
            found.append(f"{where}: a screening skill names what will back it")

        path = str(entry.get("path", ""))
        resolved = ROOT / path
        if not resolved.is_file() or not path.startswith("skills/"):
            found.append(f"{where}: path {path!r} is not a file under skills/")
            found.extend(_access_problems(entry, None, where))
        else:
            found.extend(_section_problems(resolved, where))
            found.extend(_basis_problems(entry, resolved, where, ids))
            found.extend(_access_problems(entry, resolved, where))

        tags = entry.get("tags")
        if not isinstance(tags, list) or not tags:
            found.append(f"{where}: tags must be a non-empty list")

    # Every SKILL.md on disk must be listed, and listed exactly once.
    listed = {ROOT / str(e["path"]) for e in entries if "path" in e}
    on_disk = {p for p in SKILLS_DIR.rglob("SKILL.md")}
    for orphan in sorted(on_disk - listed):
        found.append(f"{orphan.relative_to(ROOT)} is a SKILL.md not listed in skills.toml")
    for stale in sorted(listed - on_disk):
        found.append(f"{stale.relative_to(ROOT)} is listed but does not exist")
    return found


def _section_problems(path: Path, where: str) -> list[str]:
    text = path.read_text(encoding="utf-8")
    headings = {line[3:].strip() for line in text.splitlines() if line.startswith("## ")}
    missing = [section for section in REQUIRED_SECTIONS if section not in headings]
    if missing:
        return [f"{where}: {path.relative_to(ROOT)} is missing section(s) {missing}"]
    return []


def main() -> int:
    if not CATALOG.is_file():
        sys.exit(f"validate_skills: {CATALOG} does not exist")

    try:
        document = tomllib.loads(CATALOG.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as exc:
        sys.exit(f"validate_skills: {CATALOG} does not parse: {exc}")

    if "catalog_version" not in document:
        sys.exit(f"validate_skills: {CATALOG} has no catalog_version")

    entries = document.get("skill", [])
    found = problems(entries)
    if found:
        for problem in found:
            print(f"  ERROR  {problem}", file=sys.stderr)
        print(f"\nvalidate_skills: FAILED with {len(found)} problem(s)", file=sys.stderr)
        return 1

    on_disk = sum(1 for _ in SKILLS_DIR.rglob("SKILL.md"))
    print(f"validate_skills: OK ({len(entries)} skill(s), {on_disk} SKILL.md file(s))")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
