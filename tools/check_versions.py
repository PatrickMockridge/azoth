#!/usr/bin/env python3
"""The version numbers this repository states, held to each other.

Three of them are load-bearing and none sees the others:

* `pyproject.toml`'s `[project] version` is what a wheel is published as, and what
  `tools/provenance.py` stamps into the release record.
* `Cargo.toml`'s `[workspace.package] version` is what every binary reports, and every crate
  takes it by `version.workspace = true`. It reaches a client as `azoth mcp`'s
  `serverInfo.version`, which is `env!("CARGO_PKG_VERSION")`.
* `python/src/azoth/__init__.py`'s `__version__` is what a caller importing the package reads,
  and it is hand-written like the other two.

Every other copy is a consumer's view of that number, and none of them is generated from it:

* `ui/package.json` and `ui/package-lock.json` are the editor's npm package.
* `agents/deepseek/plugin/package.json` and `agents/deepseek/ui/package.json` are the two DSH
  plugins; DSH's Plugins surface displays the version in those manifests.
* `lean/lakefile.toml` is the Lean development's package metadata.
* `Cargo.lock` and `uv.lock` are the resolved dependency records a release is built from.

So a release that bumps one and not the others ships a wheel whose own MCP server, whose own
`azoth.__version__`, or whose Plugins page tells a client a different number from the one on the
index - and nothing in the build notices, because each number is correct for the thing it was
written in. That is what this gate is for.

**Read, not generated.** A version is bumped by hand because a version *is* a hand-written fact -
the generator half of this repository compiles declarations that already exist, and there is no
file a version could be generated *from*. What can be had instead is a check that the hands
agreed, which is this.

    python tools/check_versions.py            # check
"""

from __future__ import annotations

import json
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Package manifests that repeat the product version, with the key paths that carry it.
PACKAGE_MANIFESTS: dict[str, tuple[tuple[str, ...], ...]] = {
    "ui/package.json": (("version",),),
    "ui/package-lock.json": (("version",), ("packages", "", "version")),
    "agents/deepseek/plugin/package.json": (("version",),),
    "agents/deepseek/ui/package.json": (("version",),),
}


def _at(document: object, keys: tuple[str, ...]) -> object | None:
    """The value at a key path, or None when any step is absent."""
    value = document
    for key in keys:
        if not isinstance(value, dict) or key not in value:
            return None
        value = value[key]
    return value


def _package_versions(root: Path, published: str) -> list[str]:
    """Every package manifest that repeats the product version must repeat this one."""
    found: list[str] = []
    for relative, paths in PACKAGE_MANIFESTS.items():
        path = root / relative
        if not path.is_file():
            continue
        try:
            document = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as error:
            found.append(f"{relative} is not valid JSON ({error})")
            continue
        for keys in paths:
            label = (
                'packages[""].version' if keys == ("packages", "", "version") else ".".join(keys)
            )
            stated = _at(document, keys)
            if stated is None:
                found.append(f"{relative} states no `{label}`")
            elif stated != published:
                found.append(f"{relative} states {stated} at `{label}`; the release is {published}")
    return found


def _lock_versions(root: Path, published: str) -> list[str]:
    """The resolved locks a release is built from name the release, not a past one."""
    found: list[str] = []
    cargo_lock = root / "Cargo.lock"
    if cargo_lock.is_file():
        lock = tomllib.loads(cargo_lock.read_text(encoding="utf-8"))
        for package in lock.get("package", []):
            name = package.get("name")
            if isinstance(name, str) and name.startswith("azoth-"):
                version = package.get("version")
                if version != published:
                    found.append(f"Cargo.lock pins {name} at {version}; the release is {published}")
    uv_lock = root / "uv.lock"
    if uv_lock.is_file():
        lock = tomllib.loads(uv_lock.read_text(encoding="utf-8"))
        for package in lock.get("package", []):
            if package.get("name") == "azoth-engine" and package.get("version") != published:
                found.append(
                    f"uv.lock pins azoth-engine at {package.get('version')}; the release is "
                    f"{published}"
                )
    lean = root / "lean" / "lakefile.toml"
    if lean.is_file():
        document = tomllib.loads(lean.read_text(encoding="utf-8"))
        version = document.get("version")
        if version is None:
            found.append("lean/lakefile.toml states no `version`")
        elif version != published:
            found.append(f"lean/lakefile.toml states {version}; the release is {published}")
    return found


def problems(root: Path) -> list[str]:
    """Every disagreement about a version, as sentences.

    A list rather than an exit, so the check can be tested without a repository around it - the
    part that can be *wrong* is the reading, and the exit code is not.
    """
    found: list[str] = []

    cargo = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    workspace = cargo.get("workspace", {}).get("package", {}).get("version")
    if workspace is None:
        found.append("Cargo.toml states no `[workspace.package] version`")
        return found

    pyproject = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))
    published = pyproject.get("project", {}).get("version")
    if published is None:
        found.append("pyproject.toml states no `[project] version`")
        return found

    if workspace != published:
        found.append(
            f"the wheel is published as {published} and every binary reports {workspace}; a "
            f"release would ship a server that names a different version from the index"
        )

    # A crate that states its own version is one the pair above cannot speak for: it would ship a
    # number neither file names, and `version.workspace = true` is what makes the pair exhaustive.
    for manifest in sorted((root / "crates").glob("*/Cargo.toml")):
        package = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package", {})
        version = package.get("version")
        if isinstance(version, dict) and "workspace" in version:
            continue
        found.append(
            f"{manifest.relative_to(root)} states its own version ({version!r}) rather than taking "
            f"the workspace's; use `version.workspace = true`"
        )

    # **And the third hand, which the pair above cannot speak for either.** `azoth.__version__` is
    # hand-written, and nothing compared it: a release bumping the two files above and not this
    # one ships a wheel whose own `azoth.__version__` names a different number from the index -
    # the defect the MCP server's version is already checked for, one import away from it.
    initialiser = root / "python" / "src" / "azoth" / "__init__.py"
    stated = re.search(
        r'^__version__ = "([^"]+)"', initialiser.read_text(encoding="utf-8"), re.MULTILINE
    )
    if stated is None:
        found.append(f"{initialiser.relative_to(root)} states no `__version__`")
    elif stated.group(1) != published:
        found.append(
            f"the wheel is published as {published} and `azoth.__version__` says "
            f"{stated.group(1)}; a release would ship a package that disagrees with the index"
        )

    found.extend(_package_versions(root, published))
    found.extend(_lock_versions(root, published))
    return found


def main() -> None:
    found = problems(ROOT)
    if found:
        for problem in found:
            print(f"check_versions: {problem}", file=sys.stderr)
        raise SystemExit(1)
    cargo = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    version = cargo["workspace"]["package"]["version"]
    print(
        f"check_versions: OK ({version}; crates, package manifests, locks and the Lean "
        f"package take it)"
    )


if __name__ == "__main__":
    main()
