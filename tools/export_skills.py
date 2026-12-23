#!/usr/bin/env python3
"""Export azoth's skill catalog into the native skill format of agent tools.

Reads `skills.toml` - the single source of truth - and each `SKILL.md` body, and
writes one skill per azoth skill, as YAML frontmatter (`name`, `description`) over
the body, into each target's discovery directory. The frontmatter and body are
identical for every target; only the directory and file layout differ.

Targets:

    dsh      <root>/.dsh/skills/<name>.md           DeepSeek Harness (flat)
    claude   <root>/.claude/skills/<name>/SKILL.md  Claude Code
    opencode <root>/.opencode/skills/<name>/SKILL.md  OpenCode

Usage:
    python tools/export_skills.py --target all
    python tools/export_skills.py --target claude
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
import tomllib
from collections.abc import Iterable, Sequence
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CATALOG = ROOT / "skills.toml"

#: Target -> (output subdirectory under the root, flat-file layout). A flat target
#: writes `<name>.md`; a directory target writes `<name>/SKILL.md`.
TARGETS: dict[str, tuple[str, bool]] = {
    "dsh": (".dsh/skills", True),
    "claude": (".claude/skills", False),
    "opencode": (".opencode/skills", False),
}


def _quote(value: str) -> str:
    """A YAML double-quoted scalar, escaping what YAML escapes."""
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def render(name: str, description: str, body: str) -> str:
    """One skill: `name` and `description` frontmatter over the azoth body."""
    return f"---\nname: {name}\ndescription: {_quote(description)}\n---\n{body}"


def _sha256(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def render_manifest(records: Sequence[dict[str, str]]) -> str:
    """The digest of each exported skill, so an installed copy can be checked against it.

    Regeneration already proves the exports match the checkout. The manifest answers the
    different question a host asks later: whether the file it is about to load is the one
    that was exported, or was edited in the workspace since.
    """
    return json.dumps({"schema": "azoth-skills-1", "skills": list(records)}, indent=2) + "\n"


def verify(root: Path = ROOT, targets: Sequence[str] = tuple(TARGETS)) -> list[str]:
    """Files under an export root that differ from the manifest written beside them."""
    found: list[str] = []
    for target in targets:
        subdir, _ = TARGETS[target]
        out = root / subdir
        manifest = out / "manifest.json"
        if not manifest.is_file():
            found.append(f"{manifest}: no export manifest")
            continue
        try:
            document = json.loads(manifest.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            found.append(f"{manifest}: {exc}")
            continue
        listed = set()
        for record in document.get("skills", []):
            path = out / str(record.get("file", ""))
            listed.add(path)
            if not path.is_file():
                found.append(f"{path}: listed but missing")
            elif _sha256(path.read_text(encoding="utf-8")) != record.get("sha256"):
                found.append(f"{path}: differs from its exported digest")
        for path in sorted(out.glob("*.md") if TARGETS[target][1] else out.glob("*/SKILL.md")):
            if path not in listed:
                found.append(f"{path}: present but not in the manifest")
    return found


def render_extra(
    name: str,
    description: str,
    body: str,
    *,
    user_invocable: bool = True,
    when_to_use: str | None = None,
) -> str:
    """A skill that is not in `skills.toml`: a harness procedure, not a method.

    DeepSeek Harness accepts `user-invocable` and `whenToUse`; the catalog exports do not
    carry them, because a catalog skill is always discoverable and always model-invocable.
    """
    lines = ["---", f"name: {name}", f"description: {_quote(description)}"]
    if user_invocable:
        lines.append("user-invocable: true")
    if when_to_use is not None:
        lines.append(f"whenToUse: {_quote(when_to_use)}")
    lines += ["---", body]
    return "\n".join(lines)


def load_catalog(catalog: Path = CATALOG) -> list[dict[str, object]]:
    """The catalog entries, in `skills.toml` order."""
    document = tomllib.loads(catalog.read_text(encoding="utf-8"))
    return list(document.get("skill", []))


def expected(
    root: Path = ROOT,
    targets: Sequence[str] = tuple(TARGETS),
    names: Iterable[str] | None = None,
    *,
    source_root: Path = ROOT,
) -> dict[Path, str]:
    """Every file an export would write, mapped to its exact content.

    `root` is where the files go; `source_root` is the checkout the catalog and bodies are
    read from. They are the same in a launch, and separate when `--root` is an output
    directory. The rendering is separate from the writing so a launch check can compare the
    tree without touching it.
    """
    selected = None if names is None else set(names)
    files: dict[Path, str] = {}
    source = Path(source_root)
    entries = load_catalog(source / "skills.toml")
    unknown = set() if selected is None else selected - {str(e["name"]) for e in entries}
    if unknown:
        raise KeyError(f"skills not in the catalog: {sorted(unknown)}")
    for target in targets:
        subdir, flat = TARGETS[target]
        out = root / subdir
        for entry in entries:
            name = str(entry["name"])
            if selected is not None and name not in selected:
                continue
            body = source / str(entry["path"])
            if not body.is_file():
                print(f"  skip  {name}: {body} does not exist", file=sys.stderr)
                continue
            path = out / f"{name}.md" if flat else out / name / "SKILL.md"
            files[path] = render(name, str(entry["description"]), body.read_text(encoding="utf-8"))
    return files


def manifest_files(
    root: Path = ROOT,
    targets: Sequence[str] = tuple(TARGETS),
    names: Iterable[str] | None = None,
) -> dict[Path, str]:
    """One digest manifest per target, over the files `expected` would render."""
    files = expected(root, targets, names)
    manifests: dict[Path, str] = {}
    for target in targets:
        subdir, _ = TARGETS[target]
        out = root / subdir
        records = [
            {
                "name": path.parent.name if path.name == "SKILL.md" else path.stem,
                "file": path.relative_to(out).as_posix(),
                "sha256": _sha256(text),
            }
            for path, text in files.items()
            if path.is_relative_to(out)
        ]
        manifests[out / "manifest.json"] = render_manifest(records)
    return manifests


def write_expected(files: dict[Path, str]) -> int:
    """Write rendered skills, and return how many files were written."""
    for path, text in files.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    return len(files)


def export_all(
    root: Path = ROOT,
    targets: Sequence[str] = tuple(TARGETS),
    names: Iterable[str] | None = None,
) -> int:
    """Write the catalog for `targets`, optionally only the named skills."""
    skills = expected(root, targets, names)
    write_expected(skills)
    write_expected(manifest_files(root, targets, names))
    return len(skills)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--target",
        choices=["all", *TARGETS],
        default="all",
        help="which tool to write for (default: all)",
    )
    parser.add_argument(
        "--root", type=Path, default=ROOT, help="output root (default: the repository root)"
    )
    parser.add_argument(
        "--name",
        action="append",
        help="export only this catalog name; repeatable (default: every catalog entry)",
    )
    parser.add_argument(
        "--verify",
        action="store_true",
        help="check an existing export against its manifest without writing",
    )
    args = parser.parse_args()

    if args.verify:
        targets = list(TARGETS) if args.target == "all" else [args.target]
        found = verify(args.root, targets)
        for problem in found:
            print(f"  ERROR  {problem}", file=sys.stderr)
        if found:
            sys.exit(f"export_skills: {len(found)} file(s) differ from the export")
        print(f"export_skills: {args.root} matches its manifests")
        return 0

    if not CATALOG.is_file():
        sys.exit(f"export_skills: {CATALOG} does not exist")

    targets = list(TARGETS) if args.target == "all" else [args.target]
    for target in targets:
        subdir, _ = TARGETS[target]
        written = export_all(args.root, [target], args.name)
        print(f"export_skills: wrote {written} skill file(s) to {args.root / subdir}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
