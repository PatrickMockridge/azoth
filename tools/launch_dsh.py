#!/usr/bin/env python3
"""Launch the Azoth agent app on DeepSeek Harness with azoth's skills, tools, planner
hierarchy and studies.

The launcher does four things:

1. registers the checkout (or `--workspace`) as DSH's workspace, where its instructions
   and skills live, without reordering the store;
2. exports the skill catalog to `.dsh/skills/` and `$DSH_HOME/skills`;
3. renders a `--patch` overlay for the shipped `web` or `headless` profile; and
4. starts `dsh` with that overlay.

The overlay is generated rather than committed because the web and headless profiles
compose differently, the paths are absolute, and the DSH plugin API is a developer preview.
Everything DSH-specific is in this file; the calculation logic is in `python -m azoth.harness`
and the tool bridge is `agents/deepseek/plugin/`.

Usage:
    python tools/launch_dsh.py --check
    python tools/launch_dsh.py web --permission-mode read-only
    python tools/launch_dsh.py web --permission-mode read-only --provider openai --model gpt-5.5
    python tools/launch_dsh.py headless --permission-mode read-only "Size a pump for 100 m3/h"
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import uuid
from collections.abc import Sequence
from dataclasses import dataclass, field
from datetime import UTC, datetime
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parent.parent

sys.path.insert(0, str(Path(__file__).resolve().parent))
import export_skills  # noqa: E402

SCHEMA = "azoth.launch-check/1"
MANIFEST = "azoth.skills/1"
WORKSPACE_DOMAIN = "workspace"
WORKSPACE_VERSION = 2
WORKSPACE_TITLE = "azoth"
VERSION_RE = re.compile(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?")


def _study(config: dict[str, Any], name: str) -> dict[str, Any] | None:
    """The selected study's table, or None for the engineer experience."""
    if name in (None, "none"):
        return None
    studies = config.get("studies")
    if not isinstance(studies, dict) or name not in studies:
        raise SystemExit(f"launch_dsh: harness.toml has no [studies.{name}]")
    study = studies[name]
    if not isinstance(study, dict):
        raise SystemExit(f"launch_dsh: [studies.{name}] is not a table")
    return study


# ---------------------------------------------------------------------------------------
# commands and the toolchain


@dataclass(frozen=True)
class Command:
    """An executable and its leading arguments, e.g. `cargo run -- ...`."""

    argv: tuple[str, ...]
    kind: str = "binary"

    def __str__(self) -> str:
        return " ".join(self.argv)

    def with_args(self, *args: str) -> list[str]:
        return [*self.argv, *args]


@dataclass
class Toolchain:
    python: Path
    dsh: Command
    azoth: Command | None
    node: Path | None
    root: Path
    dsh_home: Path
    notes: list[str] = field(default_factory=list)


class WorkspaceError(Exception):
    """A DSH workspace store that cannot be pinned without guessing."""


@dataclass
class WorkspaceReport:
    status: str
    detail: str
    changed: bool = False


def _which(name: str) -> Path | None:
    found = shutil.which(name)
    return Path(found) if found else None


def _sdk_binary() -> Path | None:
    """The `dsh` executable a pip-installed SDK bundles, if this environment has one."""
    venv = Path(sys.executable).with_name("dsh")
    if venv.is_file():
        return venv
    for package in ("deepseek_harness_runtime_bin", "deepseek_harness"):
        try:
            spec = importlib.util.find_spec(package)
        except (ImportError, ValueError):
            continue
        if spec is None or spec.submodule_search_locations is None:
            continue
        for base in spec.submodule_search_locations:
            for relative in ("bin/dsh", "dsh", "runtime/dsh", "vendor/dsh"):
                candidate = Path(base) / relative
                if candidate.is_file() and os.access(candidate, os.X_OK):
                    return candidate
    return None


def resolve_python(args: argparse.Namespace) -> Path:
    for value in (args.python, os.environ.get("AZOTH_PYTHON"), sys.executable):
        if not value:
            continue
        path = Path(value).expanduser()
        if path.is_file():
            return path
        found = _which(value)
        if found:
            return found
    raise SystemExit(f"launch_dsh: python executable not found: {args.python or sys.executable}")


def _mode(args: argparse.Namespace) -> str:
    return "headless" if args.headless else "web" if args.web else args.mode


def _ui_mounted(args: argparse.Namespace) -> bool:
    """Whether this launch mounts the browser cockpit and so needs the view-slot API."""
    return (
        not getattr(args, "no_ui", False)
        and args.persona == "engineer"
        and _mode(args) in ("web", "check")
    )


def _web_floor(config: dict[str, Any]) -> str:
    return str((config.get("harness") or {}).get("minimum_web", "0.2.2-rc.2"))


def _version_key(text: str) -> tuple[int, int, int, int, int] | None:
    """A sortable key for npm (`0.2.2-rc.5`) and pip (`0.2.2rc2`, `0.2.3a3`) spellings."""
    match = re.search(
        r"(\d+)\.(\d+)\.(\d+)(?:[.-]?(alpha|beta|rc|a|b)[.-]?(\d+))?", text, re.IGNORECASE
    )
    if match is None:
        return None
    major, minor, patch = (int(part) for part in match.group(1, 2, 3))
    label, serial = match.group(4), match.group(5)
    if label is None:
        return (major, minor, patch, 3, 0)
    rank = {"a": 0, "alpha": 0, "b": 1, "beta": 1, "rc": 2}.get(label.lower())
    if rank is None:
        return None
    return (major, minor, patch, rank, int(serial or 0))


def _version_at_least(found: str, floor: str) -> bool:
    left, right = _version_key(found), _version_key(floor)
    return left is not None and right is not None and left >= right


def _sdk_web_version() -> str | None:
    """The web build the pip-installed runtime carries, from its own downloads manifest.

    Read from the installed package rather than by running `dsh --version`: the Python
    runtime command refuses to start without an explicit `DSH_HOME`, even for a version.
    """
    try:
        spec = importlib.util.find_spec("deepseek_harness_runtime")
    except (ImportError, ValueError):
        return None
    if spec is None or spec.submodule_search_locations is None:
        return None
    for base in spec.submodule_search_locations:
        for manifest in sorted(Path(base).glob("runtime/*/downloads.json")):
            try:
                document = json.loads(manifest.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            version = document.get("version")
            if version:
                return str(version)
    return None


def _installed_web_version(executable: Path) -> str | None:
    """The web build behind an installed harness executable, without running it.

    A venv script's SDK carries `runtime/<target>/downloads.json`; an npm `dsh` is a
    symlink into a package whose `package.json` names the release.
    """
    for manifest in sorted(
        executable.parent.parent.glob(
            "lib/python*/site-packages/deepseek_harness_runtime/runtime/*/downloads.json"
        )
    ):
        try:
            document = json.loads(manifest.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        version = document.get("version")
        if version:
            return str(version)
    try:
        target = executable.resolve()
    except OSError:
        target = executable
    for parent in (target.parent, *target.parent.parents):
        package = parent / "package.json"
        if not package.is_file():
            continue
        try:
            document = json.loads(package.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        if document.get("name") in ("@deepseek-ai/dsh", "dsh"):
            version = document.get("version")
            if version:
                return str(version)
    return None


def _runtime_web_version(cmd: Command, config: dict[str, Any]) -> str | None:
    """The web asset version a resolved harness carries, as far as it can be known."""
    if cmd.kind == "npx":
        # The command is built from `dsh_version`, so the pin is what npx fetches.
        return str(config["harness"]["dsh_version"])
    if cmd.kind == "sdk":
        from_manifest = _sdk_web_version()
        if from_manifest is not None:
            return from_manifest
    installed = _installed_web_version(Path(cmd.argv[0]))
    if installed is not None:
        return installed
    try:
        proc = subprocess.run(
            cmd.with_args("--version"), capture_output=True, text=True, timeout=30, check=False
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    return _version(proc.stdout + proc.stderr)


def _dsh_candidates(
    args: argparse.Namespace, config: dict[str, Any]
) -> tuple[Command | None, Command | None, Command | None]:
    found = _which("dsh")
    path_cmd = Command((str(found),)) if found else None
    sdk = _sdk_binary()
    sdk_cmd = Command((str(sdk),), kind="sdk") if sdk else None
    npx_cmd = None
    if not args.no_npx:
        npx = _which("npx")
        if npx:
            version = str(config["harness"]["dsh_version"])
            npx_cmd = Command((str(npx), "--yes", f"@deepseek-ai/dsh@{version}"), kind="npx")
    return path_cmd, npx_cmd, sdk_cmd


def ensure_ui_host(args: argparse.Namespace, config: dict[str, Any], tc: Toolchain) -> None:
    """Refuse a web launch whose runtime cannot host the cockpit's view slot."""
    if not _ui_mounted(args):
        return
    floor = _web_floor(config)
    found = _runtime_web_version(tc.dsh, config)
    if found is None:
        raise SystemExit(
            f"launch_dsh: cannot determine the web version of `{tc.dsh}`; the Azoth UI needs "
            f">= {floor}. Pass --dsh a dsh >= {floor}, or --no-ui to launch without the cockpit"
        )
    if not _version_at_least(found, floor):
        raise SystemExit(
            f"launch_dsh: `{tc.dsh}` is web {found}, older than {floor}. That build has no "
            "conversation-view slot, index-inject or session projections, so the Azoth "
            "cockpit would not appear. Allow npx so the launcher fetches the tested pin, "
            f"pass --dsh a dsh >= {floor}, or --no-ui to launch without the cockpit"
        )


def resolve_dsh(args: argparse.Namespace, config: dict[str, Any]) -> Command | None:
    explicit = args.dsh or os.environ.get("AZOTH_DSH")
    if explicit:
        path = Path(explicit).expanduser()
        if path.is_file():
            return Command((str(path),))
        found = _which(explicit)
        if found:
            return Command((str(found),))
        raise SystemExit(f"launch_dsh: --dsh {explicit!r} is not an executable")
    path_cmd, npx_cmd, sdk_cmd = _dsh_candidates(args, config)
    if _ui_mounted(args):
        floor = _web_floor(config)
        for candidate in (path_cmd, sdk_cmd, npx_cmd):
            if candidate is None:
                continue
            found = _runtime_web_version(candidate, config)
            if found is not None and _version_at_least(found, floor):
                return candidate
    if path_cmd is not None:
        return path_cmd
    if sdk_cmd is not None:
        return sdk_cmd
    return npx_cmd


def resolve_azoth(args: argparse.Namespace) -> Command | None:
    explicit = args.azoth_bin or os.environ.get("AZOTH_BIN")
    if explicit:
        path = Path(explicit).expanduser()
        if path.is_file():
            return Command((str(path),))
        found = _which(explicit)
        if found:
            return Command((str(found),))
        raise SystemExit(f"launch_dsh: --azoth-bin {explicit!r} is not an executable")
    root = Path(args.root).resolve()
    for candidate in (
        root / "target" / "release" / "azoth",
        root / "target" / "debug" / "azoth",
        root / "target" / "release" / "azoth.exe",
        root / "target" / "debug" / "azoth.exe",
    ):
        if candidate.is_file():
            return Command((str(candidate),))
    found = _which("azoth")
    if found:
        return Command((str(found),))
    cargo = _which("cargo")
    if cargo:
        return Command((str(cargo), "run", "-q", "-p", "azoth-cli", "--"), kind="cargo")
    return None


def child_env(
    args: argparse.Namespace, root: Path, *, dsh_home: Path | None = None
) -> dict[str, str]:
    env = os.environ.copy()
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    source = str(root / "python" / "src")
    parts = [source, env.get("PYTHONPATH", "")]
    env["PYTHONPATH"] = os.pathsep.join(part for part in parts if part)
    env["DSH_PERMISSION_MODE"] = args.permission_mode or "read-only"
    if dsh_home is not None:
        env["DSH_HOME"] = str(dsh_home)
    return env


def dsh_home(args: argparse.Namespace, root: Path) -> Path:
    """The harness home the launch will use, before the toolchain is resolved."""
    return Path(
        args.dsh_home
        or os.environ.get("AZOTH_DSH_HOME")
        or os.environ.get("DSH_HOME")
        or root / ".dsh-home"
    ).expanduser()


def resolve(
    args: argparse.Namespace, config: dict[str, Any], *, require_dsh: bool = True
) -> Toolchain:
    root = Path(args.root).resolve()
    home = dsh_home(args, root)
    python = resolve_python(args)
    dsh = resolve_dsh(args, config)
    if dsh is None:
        if require_dsh:
            raise SystemExit(
                "launch_dsh: no DeepSeek Harness runtime found. Install `dsh` (npm or "
                "`pip install '.[agent]'`), pass --dsh, or allow npx."
            )
        dsh = Command(("dsh",))
    azoth = resolve_azoth(args)
    node = _which(args.node or "node")
    notes: list[str] = []
    if azoth is not None and azoth.kind == "cargo":
        notes.append("azoth CLI is not built; the flowsheet MCP server will build it on launch")
    return Toolchain(
        python=python,
        dsh=dsh,
        azoth=azoth,
        node=node,
        root=root,
        dsh_home=home,
        notes=notes,
    )


def stored_key_refs(home: Path) -> set[str]:
    """The credential refs DSH has stored, read from `.credentials.yaml`'s `refs` map."""
    path = home / ".credentials.yaml"
    if not path.is_file():
        return set()
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except OSError:
        return set()
    refs: set[str] = set()
    in_refs = False
    for line in lines:
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        indent = len(line) - len(line.lstrip())
        if indent == 0:
            in_refs = line.split(":", 1)[0].strip() == "refs"
            continue
        if in_refs and indent == 2:
            name = line.split(":", 1)[0].strip()
            if name:
                refs.add(name)
    return refs


def available_providers(config: dict[str, Any], home: Path | None = None) -> list[str]:
    """Provider slugs whose key is exported or stored, in `harness.toml` order."""
    providers = config.get("providers", {})
    if not isinstance(providers, dict):
        return []
    stored = stored_key_refs(home) if home is not None else set()
    available: list[str] = []
    for slug, meta in providers.items():
        if not isinstance(meta, dict):
            continue
        key_env = str(meta.get("api_key_env", ""))
        if key_env and (os.environ.get(key_env) or key_env in stored):
            available.append(str(slug))
    return available


def key_warning(
    args: argparse.Namespace, config: dict[str, Any], home: Path | None = None
) -> str | None:
    """The one warning a launch owes when no route can serve a request."""
    if args.base_url:
        key_env = args.api_key_env or "AZOTH_DSH_API_KEY"
    else:
        meta = config.get("providers", {}).get(args.provider)
        if not isinstance(meta, dict):
            if available_providers(config, home):
                return None
            return (
                "no provider API key is set; the app will ask for a provider and key on "
                "start (the endpoint is filled in automatically)"
            )
        key_env = args.api_key_env or str(meta["api_key_env"])
    stored = stored_key_refs(home) if home is not None else set()
    if os.environ.get(key_env) or key_env in stored:
        return None
    return (
        f"{key_env} is not set; save a key in DSH Settings -> Models, or let the app ask "
        "for one on start"
    )


def workspace_path(args: argparse.Namespace) -> Path | None:
    """The `--workspace`/`AZOTH_DSH_WORKSPACE` path, or None for the checkout."""
    value = args.workspace or os.environ.get("AZOTH_DSH_WORKSPACE")
    return Path(value).expanduser() if value else None


# ---------------------------------------------------------------------------------------
# YAML rendering


def _scalar(value: Any) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if value is None:
        return "null"
    if isinstance(value, (int, float)):
        return repr(value)
    text = str(value)
    if not text:
        return '""'
    if "\n" in text:
        raise ValueError("a multiline string is rendered by _key_value, not _scalar")
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _key_value(prefix: str, key: str, value: Any, indent: int) -> list[str]:
    lines: list[str] = []
    if isinstance(value, dict):
        if not value:
            lines.append(f"{prefix}{key}: {{}}")
        else:
            lines.append(f"{prefix}{key}:")
            lines.extend(_render_dict(value, indent + 2))
    elif isinstance(value, list):
        if not value:
            lines.append(f"{prefix}{key}: []")
        else:
            lines.append(f"{prefix}{key}:")
            lines.extend(_render_list(value, indent + 2))
    elif isinstance(value, str) and "\n" in value:
        lines.append(f"{prefix}{key}: |")
        body = value.rstrip("\n").split("\n")
        lines.extend(" " * (indent + 2) + line for line in body)
    else:
        lines.append(f"{prefix}{key}: {_scalar(value)}")
    return lines


def _render_dict(value: dict[str, Any], indent: int) -> list[str]:
    lines: list[str] = []
    for key, item in value.items():
        lines.extend(_key_value(" " * indent, str(key), item, indent))
    return lines


def _render_list(value: list[Any], indent: int) -> list[str]:
    lines: list[str] = []
    for item in value:
        if isinstance(item, dict):
            if not item:
                lines.append(" " * indent + "- {}")
                continue
            first = True
            for key, sub in item.items():
                prefix = " " * indent + ("- " if first else "  ")
                first = False
                lines.extend(_key_value(prefix, str(key), sub, indent + 2))
        elif isinstance(item, list):
            lines.append(" " * indent + "-")
            lines.extend(_render_list(item, indent + 2))
        else:
            lines.append(" " * indent + f"- {_scalar(item)}")
    return lines


def render_yaml(rows: list[dict[str, Any]]) -> str:
    return "\n".join(_render_list(rows, 0)) + "\n"


# ---------------------------------------------------------------------------------------
# the DSH workspace


def _now() -> str:
    return datetime.now(UTC).isoformat(timespec="milliseconds").replace("+00:00", "Z")


def _canonical(path: str | Path) -> str:
    return str(Path(path).expanduser().resolve())


def _workspace_store(store: Path) -> dict[str, Any]:
    """A store this launcher can pin without guessing, or a named refusal."""
    try:
        data = json.loads(store.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise WorkspaceError(f"{store}: {exc}") from exc
    if not isinstance(data, dict):
        raise WorkspaceError(f"{store}: the store is not a JSON object")
    unit = data.get("unit")
    if (
        not isinstance(unit, dict)
        or unit.get("name") != WORKSPACE_DOMAIN
        or unit.get("version") != WORKSPACE_VERSION
    ):
        raise WorkspaceError(f"{store}: not a {WORKSPACE_DOMAIN} version {WORKSPACE_VERSION} store")
    global_state = data.get("global")
    tables = data.get("tables")
    if not isinstance(global_state, dict) or not isinstance(tables, dict):
        raise WorkspaceError(f"{store}: `global` and `tables` are not objects")
    order = global_state.get("workspaceIds")
    workspaces = tables.get("workspaces")
    if not isinstance(order, list) or not isinstance(workspaces, dict):
        raise WorkspaceError(
            f"{store}: `workspaceIds` is not a list or `workspaces` is not an object"
        )
    if len(order) != len(set(order)):
        raise WorkspaceError(f"{store}: `workspaceIds` repeats an id")
    if set(order) != set(workspaces):
        raise WorkspaceError(f"{store}: `workspaceIds` and `workspaces` name different ids")
    for workspace_id, record in workspaces.items():
        if not isinstance(workspace_id, str) or not isinstance(record, dict):
            raise WorkspaceError(f"{store}: a workspace entry is not a record")
        if not isinstance(record.get("path"), str) or not isinstance(record.get("title"), str):
            raise WorkspaceError(f"{store}: workspace {workspace_id} has no path or title")
        if not isinstance(record.get("sessionIds"), list):
            raise WorkspaceError(f"{store}: workspace {workspace_id} has no session list")
    return data


def _write_store(store: Path, data: dict[str, Any]) -> None:
    store.parent.mkdir(parents=True, exist_ok=True)
    handle, temporary = tempfile.mkstemp(dir=store.parent, prefix=".workspace.", suffix=".json")
    try:
        with os.fdopen(handle, "w", encoding="utf-8") as stream:
            json.dump(data, stream, indent=2)
            stream.write("\n")
        Path(temporary).chmod(0o600)
        Path(temporary).replace(store)
    finally:
        if Path(temporary).exists():
            Path(temporary).unlink()


def ensure_workspace(
    root: Path, home: Path, *, write: bool, workspace: Path | None = None
) -> WorkspaceReport:
    """Open `workspace` (the checkout by default), preserving every other record."""
    store = home / "storages" / "workspace.json"
    canonical = _canonical(workspace if workspace is not None else root)
    if write and workspace is not None:
        Path(canonical).mkdir(parents=True, exist_ok=True)
        canonical = _canonical(canonical)
    if not store.is_file():
        if not write:
            return WorkspaceReport("warn", f"{canonical}: no workspace store yet; a launch pins it")
        only_id = str(uuid.uuid4())
        now = _now()
        data: dict[str, Any] = {
            "unit": {"name": WORKSPACE_DOMAIN, "version": WORKSPACE_VERSION},
            "global": {
                "initialized": True,
                "defaultWorkspaceId": only_id,
                "workspaceIds": [only_id],
                "archivedSessionIds": [],
                "pinnedSessionIds": [],
            },
            "tables": {
                "workspaces": {
                    only_id: {
                        "path": canonical,
                        "title": WORKSPACE_TITLE,
                        "sessionIds": [],
                        "createdAt": now,
                        "updatedAt": now,
                    }
                }
            },
        }
        _write_store(store, data)
        return WorkspaceReport("ok", f"{canonical}: pinned", changed=True)

    try:
        data = _workspace_store(store)
    except WorkspaceError as exc:
        if write:
            raise
        return WorkspaceReport("fail", str(exc))

    global_state = data["global"]
    order: list[str] = global_state["workspaceIds"]
    workspaces: dict[str, Any] = data["tables"]["workspaces"]
    workspace_id: str | None = next(
        (key for key, record in workspaces.items() if _canonical(record["path"]) == canonical),
        None,
    )
    detail = f"{canonical}: "
    changed = False
    if workspace_id is None:
        workspace_id = str(uuid.uuid4())
        now = _now()
        workspaces[workspace_id] = {
            "path": canonical,
            "title": WORKSPACE_TITLE,
            "sessionIds": [],
            "createdAt": now,
            "updatedAt": now,
        }
        if workspace is not None:
            order.insert(0, workspace_id)
        else:
            order.append(workspace_id)
        detail += "added workspace"
        changed = True
    else:
        detail += "present"

    if workspace is not None:
        if order[0] != workspace_id:
            order.remove(workspace_id)
            order.insert(0, workspace_id)
            detail += ", moved to first"
            changed = True
        if global_state.get("defaultWorkspaceId") != workspace_id:
            global_state["defaultWorkspaceId"] = workspace_id
            detail += ", opened by default"
            changed = True
    if not global_state.get("initialized"):
        global_state["initialized"] = True
        changed = True
    if global_state.get("defaultWorkspaceId") not in order:
        global_state["defaultWorkspaceId"] = workspace_id
        changed = True

    if changed and write:
        _write_store(store, data)
        return WorkspaceReport("ok", detail, changed=True)
    if changed:
        return WorkspaceReport(
            "warn", f"{detail}; a launch moves it to the first workspace", changed=True
        )
    return WorkspaceReport("ok", detail)


# ---------------------------------------------------------------------------------------
# the hierarchy

MAX_SAFE_INTEGER = 9007199254740991
PROMPT_DESCRIPTION_MAX = 240
AGENT_MANIFEST = "azoth.agent-skills/1"
GROUP_SLUG_RE = re.compile(r"^[a-z][a-z0-9-]{0,20}$")
PRESET_ID_RE = re.compile(r"^azoth-[a-z0-9]+(-[a-z0-9]+)*$")
TOKEN_RE = re.compile(r"\{\{([a-z_]+)\}\}")
#: The crosscutting skills a reviewer loads. The reviewer is a leaf.
REVIEW_SKILLS = (
    "azoth-run-calculation",
    "azoth-keycard",
    "azoth-units-vocabulary",
    "azoth-provenance-verification",
)
#: The planner assistant and the reviewer share the crosscutting verification skills.
ASSISTANT_SKILLS = REVIEW_SKILLS
#: The host-plane rows a preset owns. Web disables these already; headless keeps
#: them enabled, so the hierarchy overlay disables both to make the presets
#: authoritative and to keep host and preset registrations from colliding.
HOST_PLANE_ROWS = (
    "agent-instructions",
    "tool-bash",
    "tool-fs",
    "tool-fs-search",
    "tool-jobs",
    "tool-todo",
    "skill-filesystem",
    "tool-skill",
    "tool-subagent-control",
    "tool-subagent",
    "tool-subagent-fork",
    "compaction-basic",
    "command-compact",
    "tool-result-pruner",
)


@dataclass(frozen=True)
class SkillMeta:
    name: str
    description: str
    basis: str
    domain: str
    path: Path
    untrusted_inputs: tuple[str, ...] = ()


@dataclass(frozen=True)
class LeadGroup:
    slug: str
    preset_id: str
    label: str
    prompt: Path
    order: int
    domains: tuple[str, ...]
    skills: tuple[SkillMeta, ...]


@dataclass(frozen=True)
class ExpertPlan:
    slug: str
    preset_id: str
    name: str
    description: str
    prompt: Path
    order: int
    skills: tuple[SkillMeta, ...]


@dataclass(frozen=True)
class HierarchyPlan:
    planner_id: str
    reviewer_id: str
    assistant_id: str
    planner_prompt: Path
    reviewer_prompt: Path
    assistant_prompt: Path
    specialist_prompt: Path
    planner_order: int
    reviewer_order: int
    assistant_order: int
    max_depth: int
    max_active: int
    skills: tuple[SkillMeta, ...]
    leads: tuple[LeadGroup, ...]
    reviewer_skills: tuple[SkillMeta, ...]
    assistant_skills: tuple[SkillMeta, ...]
    experts: tuple[ExpertPlan, ...]


def _harness_path(root: Path, value: str) -> Path:
    return (root / "agents" / "deepseek" / value).resolve()


def _read_prompt(path: Path, label: str) -> str:
    if not path.is_file() or not path.read_text(encoding="utf-8").strip():
        raise SystemExit(f"launch_dsh: {label} {path} is missing or empty")
    return path.read_text(encoding="utf-8")


def _catalog_entries(root: Path) -> list[dict[str, Any]]:
    path = root / "skills.toml"
    if not path.is_file():
        raise SystemExit(f"launch_dsh: {path} does not exist")
    document = tomllib.loads(path.read_text(encoding="utf-8"))
    entries = document.get("skill")
    if not isinstance(entries, list):
        raise SystemExit(f"launch_dsh: {path} has no [[skill]] entries")
    return entries


def _skill_domain(entry: dict[str, Any]) -> str:
    path = str(entry.get("path", ""))
    parts = Path(path).parts
    if len(parts) < 4 or parts[0] != "skills":
        raise SystemExit(
            f"launch_dsh: skill {entry.get('name')!r} path {path!r} is not "
            "skills/<domain>/<skill>/SKILL.md"
        )
    return parts[1]


def _skill_meta(root: Path, entry: dict[str, Any]) -> SkillMeta:
    name = str(entry.get("name", "")).strip()
    description = str(entry.get("description", "")).strip()
    basis = str(entry.get("calculation_basis", "")).strip()
    if not name or not description or not basis:
        raise SystemExit(
            f"launch_dsh: skill {name or entry.get('path')!r} needs name, description "
            "and calculation_basis"
        )
    path = root / str(entry.get("path", ""))
    if not path.is_file():
        raise SystemExit(f"launch_dsh: skill {name!r} body {path} is missing")
    access = entry.get("access") or {}
    inputs = access.get("untrusted_inputs") if isinstance(access, dict) else None
    untrusted = tuple(str(item) for item in inputs) if isinstance(inputs, list) else ()
    return SkillMeta(name, description, basis, _skill_domain(entry), path, untrusted)


def _named_preset(config: dict[str, Any], slug: str) -> dict[str, Any]:
    meta = config.get("presets", {}).get(slug)
    if not isinstance(meta, dict) or not meta.get("id") or not meta.get("prompt"):
        raise SystemExit(f"launch_dsh: [presets.{slug}] is not a preset")
    return meta


def _expert_plan(
    args: argparse.Namespace,
    config: dict[str, Any],
    skills: tuple[SkillMeta, ...] | None = None,
) -> tuple[ExpertPlan, ...]:
    """The leaf presets that review a first draft before it is delivered.

    The list is independent of `[hierarchy]`: the planner and the paired checker both
    spawn these presets, so the launcher mounts them in either composition.
    """
    section = config.get("deliverables")
    if section is None:
        return ()
    if not isinstance(section, dict):
        raise SystemExit("launch_dsh: [deliverables] is not a table")
    slugs = section.get("experts")
    if not isinstance(slugs, list) or not slugs:
        raise SystemExit("launch_dsh: [deliverables] needs at least one deliverable expert")
    slugs = [str(slug) for slug in slugs]
    if len(set(slugs)) != len(slugs):
        raise SystemExit("launch_dsh: [deliverables] names an expert twice")
    root = Path(args.root).resolve()
    if skills is None:
        skills = tuple(_skill_meta(root, entry) for entry in _catalog_entries(root))
    by_name = {skill.name: skill for skill in skills}
    presets = config.get("presets")
    if not isinstance(presets, dict):
        raise SystemExit("launch_dsh: harness.toml's [presets] is not a table")
    reserved_ids: dict[str, str] = {}
    reserved_orders: dict[int, str] = {}
    for slug, meta in presets.items():
        if slug in slugs or not isinstance(meta, dict):
            continue
        preset_id = str(meta.get("id", "")).strip()
        if preset_id:
            reserved_ids[preset_id] = f"[presets.{slug}]"
        order = meta.get("order")
        if isinstance(order, int) and not isinstance(order, bool):
            reserved_orders[order] = f"[presets.{slug}]"
    hierarchy = config.get("hierarchy")
    hierarchy = hierarchy if isinstance(hierarchy, dict) else {}
    groups = hierarchy.get("groups")
    groups = groups if isinstance(groups, dict) else {}
    lead_start = int(hierarchy.get("lead_order_start", 100))
    for index, slug in enumerate(groups):
        reserved_ids[f"azoth-lead-{slug}"] = f"[hierarchy.groups.{slug}]"
        reserved_orders[lead_start + index] = f"[hierarchy.groups.{slug}]"
    specialist_start = int(hierarchy.get("specialist_order_start", 1000))
    for index, skill in enumerate(skills):
        reserved_orders[specialist_start + index] = f"specialist {skill.name}"
    experts: list[ExpertPlan] = []
    seen_ids: set[str] = set()
    seen_orders: set[int] = set()
    for slug in slugs:
        meta = _named_preset(config, slug)
        preset_id = str(meta["id"])
        if not PRESET_ID_RE.match(preset_id):
            raise SystemExit(
                f"launch_dsh: [presets.{slug}].id {preset_id!r} must match azoth-<kebab>"
            )
        if preset_id in by_name:
            raise SystemExit(f"launch_dsh: expert id {preset_id!r} collides with a catalog skill")
        if preset_id in reserved_ids:
            raise SystemExit(
                f"launch_dsh: expert id {preset_id!r} collides with {reserved_ids[preset_id]}"
            )
        if preset_id in seen_ids:
            raise SystemExit(f"launch_dsh: expert id {preset_id!r} is declared twice")
        seen_ids.add(preset_id)
        order = meta.get("order")
        if not isinstance(order, int) or isinstance(order, bool):
            raise SystemExit(f"launch_dsh: [presets.{slug}] needs an integer order")
        if order in reserved_orders:
            raise SystemExit(
                f"launch_dsh: expert order {order} collides with {reserved_orders[order]}"
            )
        if order in seen_orders:
            raise SystemExit(f"launch_dsh: expert order {order} is declared twice")
        seen_orders.add(order)
        name = str(meta.get("name", "")).strip()
        description = str(meta.get("description", "")).strip()
        if not name or not description:
            raise SystemExit(f"launch_dsh: [presets.{slug}] needs a name and description")
        skill_names = meta.get("skills")
        if not isinstance(skill_names, list) or not skill_names:
            raise SystemExit(f"launch_dsh: [presets.{slug}].skills must be a non-empty list")
        skill_names = [str(name) for name in skill_names]
        if len(set(skill_names)) != len(skill_names):
            raise SystemExit(f"launch_dsh: [presets.{slug}].skills names a skill twice")
        unknown = [name for name in skill_names if name not in by_name]
        if unknown:
            raise SystemExit(
                f"launch_dsh: [presets.{slug}].skills names unknown skill {unknown[0]!r}"
            )
        prompt = _harness_path(root, str(meta["prompt"]))
        _read_prompt(prompt, f"[presets.{slug}].prompt")
        experts.append(
            ExpertPlan(
                slug=slug,
                preset_id=preset_id,
                name=name,
                description=description,
                prompt=prompt,
                order=order,
                skills=tuple(by_name[skill] for skill in skill_names),
            )
        )
    checker = presets.get("engineer-checker")
    members = checker.get("members") if isinstance(checker, dict) else None
    members = [str(member) for member in members] if isinstance(members, list) else []
    for slug in slugs:
        if slug not in members:
            raise SystemExit(
                "launch_dsh: [presets.engineer-checker].members must name every "
                f"deliverable expert; missing {slug!r}"
            )
    return tuple(experts)


def _hierarchy_active(
    args: argparse.Namespace, config: dict[str, Any], study: dict[str, Any] | None
) -> bool:
    if bool(getattr(args, "no_team", False)):
        return False
    if getattr(args, "persona", "engineer") != "engineer":
        return False
    if study is not None:
        return False
    section = config.get("hierarchy")
    return isinstance(section, dict) and bool(section.get("enabled", False))


def _roster_active(
    args: argparse.Namespace, config: dict[str, Any], study: dict[str, Any] | None, mode: str
) -> bool:
    """Whether this launch composes the azoth preset roster.

    A web engineering launch always does: the roster is the one place every mode lives,
    and `--study`/`--no-team` only choose its default. A headless launch keeps the older
    single-root composition: the hierarchy or the solo engineer, never a roster.
    """
    if getattr(args, "persona", "engineer") != "engineer":
        return False
    section = config.get("hierarchy")
    if not isinstance(section, dict) or not bool(section.get("enabled", False)):
        return False
    if mode in ("web", "check"):
        return True
    return _hierarchy_active(args, config, study)


def _default_preset_id(
    args: argparse.Namespace, config: dict[str, Any], plan: HierarchyPlan
) -> str:
    """The root preset a new web session gets: the study, the solo engineer, or the planner."""
    study = _study(config, str(getattr(args, "study", "none")))
    if study is not None:
        return str(config["presets"][str(study["root"])]["id"])
    if bool(getattr(args, "no_team", False)):
        return str(config["presets"]["engineer"]["id"])
    return plan.planner_id


def _hierarchy_plan(args: argparse.Namespace, config: dict[str, Any]) -> HierarchyPlan:
    root = Path(args.root).resolve()
    section = config.get("hierarchy")
    if not isinstance(section, dict):
        raise SystemExit("launch_dsh: harness.toml has no [hierarchy] table")
    depth = int(section.get("max_depth", 2))
    if depth != 2:
        raise SystemExit(
            "launch_dsh: [hierarchy] max_depth must be 2 (planner -> lead -> specialist)"
        )
    max_active = section.get("max_active_subagents", 64)
    if getattr(args, "max_agents", None) is not None:
        max_active = args.max_agents
    if (
        not isinstance(max_active, int)
        or isinstance(max_active, bool)
        or not 1 <= max_active <= MAX_SAFE_INTEGER
    ):
        raise SystemExit(
            f"launch_dsh: [hierarchy] max_active_subagents must be an integer from 1 "
            f"to {MAX_SAFE_INTEGER}"
        )
    skills = tuple(_skill_meta(root, entry) for entry in _catalog_entries(root))
    if len({skill.name for skill in skills}) != len(skills):
        raise SystemExit("launch_dsh: skills.toml declares a duplicate skill name")
    domains = sorted({skill.domain for skill in skills})
    groups = section.get("groups")
    if not isinstance(groups, dict) or not groups:
        raise SystemExit("launch_dsh: [hierarchy.groups] needs at least one group")
    assigned: dict[str, str] = {}
    leads: list[LeadGroup] = []
    lead_start = int(section.get("lead_order_start", 100))
    for index, (slug, meta) in enumerate(groups.items()):
        if not GROUP_SLUG_RE.match(slug):
            raise SystemExit(
                f"launch_dsh: [hierarchy.groups] slug {slug!r} must match [a-z][a-z0-9-]{{0,20}}"
            )
        if not isinstance(meta, dict):
            raise SystemExit(f"launch_dsh: [hierarchy.groups.{slug}] is not a table")
        label = str(meta.get("label", slug))
        group_domains = meta.get("domains")
        if not isinstance(group_domains, list) or not group_domains:
            raise SystemExit(f"launch_dsh: [hierarchy.groups.{slug}] has no domains")
        group_domains = tuple(str(domain) for domain in group_domains)
        unknown = [domain for domain in group_domains if domain not in domains]
        if unknown:
            raise SystemExit(
                f"launch_dsh: [hierarchy.groups.{slug}] names unknown domain "
                f"{unknown[0]!r} (catalog domains: {', '.join(domains)})"
            )
        for domain in group_domains:
            if domain in assigned:
                raise SystemExit(
                    f"launch_dsh: [hierarchy.groups] assigns domain {domain!r} more than once"
                )
            assigned[domain] = slug
        prompt_value = str(meta.get("prompt", section.get("lead_prompt", "prompts/leader.md")))
        prompt = _harness_path(root, prompt_value)
        _read_prompt(prompt, f"[hierarchy.groups.{slug}].prompt")
        group_skills = tuple(skill for skill in skills if skill.domain in group_domains)
        if not group_skills:
            raise SystemExit(f"launch_dsh: [hierarchy.groups.{slug}] has no skills")
        leads.append(
            LeadGroup(
                slug=slug,
                preset_id=f"azoth-lead-{slug}",
                label=label,
                prompt=prompt,
                order=lead_start + index,
                domains=group_domains,
                skills=group_skills,
            )
        )
    unassigned = [domain for domain in domains if domain not in assigned]
    if unassigned:
        raise SystemExit(
            f"launch_dsh: [hierarchy.groups] leaves catalog domain {unassigned[0]!r} unassigned"
        )
    namespace_map = section.get("namespaces")
    if not isinstance(namespace_map, dict) or not namespace_map:
        raise SystemExit(
            "launch_dsh: [hierarchy.namespaces] must map every spec namespace to a group"
        )
    unknown_groups = sorted({str(group) for group in namespace_map.values()} - set(groups))
    if unknown_groups:
        raise SystemExit(
            f"launch_dsh: [hierarchy.namespaces] names unknown group(s) {unknown_groups}"
        )
    planner_meta = _named_preset(config, str(section.get("planner", "planner")))
    reviewer_meta = _named_preset(config, str(section.get("reviewer", "reviewer")))
    planner_prompt = _harness_path(root, str(planner_meta["prompt"]))
    reviewer_prompt = _harness_path(root, str(reviewer_meta["prompt"]))
    _read_prompt(planner_prompt, "[presets.planner].prompt")
    _read_prompt(reviewer_prompt, "[presets.reviewer].prompt")
    specialist_prompt = _harness_path(
        root, str(section.get("specialist_prompt", "prompts/specialist.md"))
    )
    _read_prompt(specialist_prompt, "[hierarchy].specialist_prompt")
    reviewer_skills = tuple(skill for skill in skills if skill.name in REVIEW_SKILLS)
    if not reviewer_skills:
        raise SystemExit("launch_dsh: [hierarchy] reviewer has none of its crosscutting skills")
    assistant_meta = _named_preset(config, str(section.get("assistant", "planner-assistant")))
    assistant_prompt = _harness_path(root, str(assistant_meta["prompt"]))
    _read_prompt(assistant_prompt, "[presets.planner-assistant].prompt")
    assistant_skills = tuple(skill for skill in skills if skill.name in ASSISTANT_SKILLS)
    if not assistant_skills:
        raise SystemExit("launch_dsh: [hierarchy] assistant has none of its crosscutting skills")
    fixed_orders = [
        int(planner_meta.get("order", 2)),
        int(reviewer_meta.get("order", 90)),
        int(assistant_meta.get("order", 3)),
    ]
    if len(set(fixed_orders)) != len(fixed_orders):
        raise SystemExit("launch_dsh: the planner, assistant and reviewer need distinct orders")
    experts = _expert_plan(args, config, skills)
    ids = [
        str(planner_meta["id"]),
        str(reviewer_meta["id"]),
        str(assistant_meta["id"]),
        *(lead.preset_id for lead in leads),
        *(skill.name for skill in skills),
        *(expert.preset_id for expert in experts),
    ]
    if len(set(ids)) != len(ids):
        raise SystemExit("launch_dsh: the hierarchy declares a preset id twice")
    return HierarchyPlan(
        planner_id=str(planner_meta["id"]),
        reviewer_id=str(reviewer_meta["id"]),
        assistant_id=str(assistant_meta["id"]),
        planner_prompt=planner_prompt,
        reviewer_prompt=reviewer_prompt,
        assistant_prompt=assistant_prompt,
        specialist_prompt=specialist_prompt,
        planner_order=int(planner_meta.get("order", 2)),
        reviewer_order=int(reviewer_meta.get("order", 90)),
        assistant_order=int(assistant_meta.get("order", 3)),
        max_depth=depth,
        max_active=max_active,
        skills=skills,
        leads=tuple(leads),
        reviewer_skills=reviewer_skills,
        assistant_skills=assistant_skills,
        experts=experts,
    )


def _capped(text: str, limit: int = PROMPT_DESCRIPTION_MAX) -> str:
    text = " ".join(text.split())
    return text if len(text) <= limit else text[: limit - 3].rstrip() + "..."


def _skill_bullet(skill: SkillMeta) -> str:
    return f"- `{skill.name}` [{skill.basis}] — {_capped(skill.description)}"


def _lead_bullet(lead: LeadGroup) -> str:
    return (
        f"- `{lead.preset_id}` — {lead.label}; domains: {', '.join(lead.domains)}; "
        f"{len(lead.skills)} skills"
    )


def _expert_bullet(expert: ExpertPlan) -> str:
    return f"- `{expert.preset_id}` — {_capped(expert.description)}"


def _render_prompt(path: Path, values: dict[str, str], label: str) -> str:
    text = _read_prompt(path, label)
    unknown = sorted(set(TOKEN_RE.findall(text)) - set(values))
    if unknown:
        raise SystemExit(f"launch_dsh: {path}: unknown placeholder {{{{ {unknown[0]} }}}}")
    rendered = TOKEN_RE.sub(lambda match: values[match.group(1)], text)
    remaining = sorted(set(TOKEN_RE.findall(rendered)))
    if remaining:
        raise SystemExit(f"launch_dsh: {path}: unresolved placeholder {remaining[0]}")
    return rendered.rstrip("\n")


#: The authority boundary every preset carries. This is guidance, not a control: the tool
#: grants and the reader/writer split are what make an injected instruction ineffective.
EVIDENCE_POLICY = (
    (Path(__file__).resolve().parent.parent / "agents" / "policy" / "evidence.md")
    .read_text(encoding="utf-8")
    .rstrip("\n")
)


def _persona_text(text: str) -> dict[str, Any]:
    return {
        "id": "persona",
        "name": "@deepseek-ai/dsh-persona",
        "config": {"prefix": f"{text.rstrip()}\n\n{EVIDENCE_POLICY}", "suffix": ""},
    }


def _compaction_plugins() -> dict[str, Any]:
    return {
        "id": "compaction",
        "name": "cordis:group",
        "group": True,
        "isolate": {"compaction": True, "toolResultPruner": True},
        "config": [
            {"id": "compaction-basic", "name": "@deepseek-ai/dsh-compaction-basic"},
            {"id": "command-compact", "name": "@deepseek-ai/dsh-command-compact"},
            {
                "id": "tool-result-pruner",
                "name": "@deepseek-ai/dsh-compaction-tool-result-pruner",
                "config": {"thresholdChars": 8192, "headChars": 4096, "tailChars": 1024},
            },
        ],
    }


def _delegation_plugins(allowed: list[str], default: str, depth: int) -> list[dict[str, Any]]:
    if not allowed or default not in allowed:
        raise SystemExit("launch_dsh: a delegation tool needs a default inside its allowlist")
    return [
        {
            "id": "tool-subagent-control",
            "name": "@deepseek-ai/dsh-tool-subagent-control",
            "config": {"interrupt": False},
        },
        {
            "id": "tool-subagent",
            "name": "@deepseek-ai/dsh-tool-subagent",
            "config": {
                "provider": "spawn",
                "toolName": "subagent",
                "modelSelection": False,
                "agentPreset": default,
                "allowedAgentPresets": list(allowed),
                "maxDepth": depth,
            },
        },
    ]


def _agent_skill_root(root: Path) -> Path:
    return root / ".dsh" / "agent-skills"


def _scope_skill_texts(root: Path, names: tuple[str, ...]) -> dict[str, str]:
    files = export_skills.expected(root, ["dsh"], names, source_root=root)
    return {path.stem: text for path, text in files.items()}


def _agent_skill_scopes(root: Path, plan: HierarchyPlan) -> dict[str, dict[str, str]]:
    scopes: dict[str, dict[str, str]] = {}
    for lead in plan.leads:
        scopes[lead.preset_id] = _scope_skill_texts(
            root, tuple(skill.name for skill in lead.skills)
        )
    for skill in plan.skills:
        scopes[skill.name] = _scope_skill_texts(root, (skill.name,))
    scopes[plan.reviewer_id] = _scope_skill_texts(
        root, tuple(skill.name for skill in plan.reviewer_skills)
    )
    scopes[plan.assistant_id] = _scope_skill_texts(
        root, tuple(skill.name for skill in plan.assistant_skills)
    )
    return scopes


def _expert_skill_scopes(root: Path, experts: tuple[ExpertPlan, ...]) -> dict[str, dict[str, str]]:
    return {
        expert.preset_id: _scope_skill_texts(root, tuple(skill.name for skill in expert.skills))
        for expert in experts
    }


def _launch_scopes(
    args: argparse.Namespace, config: dict[str, Any]
) -> dict[str, dict[str, str]] | None:
    """The scoped skill trees this launch owns, or None when it has none.

    A web engineering launch owns the hierarchy and expert scopes whatever its default
    mode is: the roster always carries them. The headless solo engineer owns none.
    """
    if getattr(args, "persona", "engineer") != "engineer":
        return None
    mode = (
        "headless"
        if getattr(args, "headless", False)
        else "web"
        if getattr(args, "web", False)
        else getattr(args, "mode", "web")
    )
    root = Path(args.root).resolve()
    if mode in ("web", "check"):
        plan = _hierarchy_plan(args, config)
        scopes = _agent_skill_scopes(root, plan)
        scopes.update(_expert_skill_scopes(root, plan.experts))
        return scopes
    study = _study(config, args.study)
    if _hierarchy_active(args, config, study):
        plan = _hierarchy_plan(args, config)
        scopes = _agent_skill_scopes(root, plan)
        scopes.update(_expert_skill_scopes(root, plan.experts))
        return scopes
    return None


def _write_agent_skill_roots(base: Path, scopes: dict[str, dict[str, str]]) -> int:
    base.mkdir(parents=True, exist_ok=True)
    manifest_path = base / ".manifest.json"
    previous: dict[str, Any] = {}
    if manifest_path.is_file():
        try:
            previous = dict(json.loads(manifest_path.read_text(encoding="utf-8")).get("dirs", {}))
        except (json.JSONDecodeError, AttributeError, TypeError):
            previous = {}
    for preset_id, files in scopes.items():
        _write_skill_root(base / preset_id, files)
    for preset_id in previous:
        if preset_id not in scopes:
            stale = base / preset_id
            if stale.is_dir():
                shutil.rmtree(stale)
    manifest_path.write_text(
        json.dumps(
            {
                "schema": AGENT_MANIFEST,
                "dirs": {name: len(files) for name, files in scopes.items()},
            },
            indent=2,
            sort_keys=True,
        )
        + "\n",
        encoding="utf-8",
    )
    return sum(len(files) for files in scopes.values())


def export_agent_skills_for_launch(args: argparse.Namespace, config: dict[str, Any]) -> int:
    scopes = _launch_scopes(args, config)
    if scopes is None:
        return 0
    root = Path(args.root).resolve()
    return _write_agent_skill_roots(_agent_skill_root(root), scopes)


def agent_skills_report(args: argparse.Namespace, config: dict[str, Any]) -> tuple[str, str]:
    """A read-only currentness report for the scoped skill trees."""
    scopes = _launch_scopes(args, config)
    if scopes is None:
        return "ok", "no scoped skill trees for this launch"
    root = Path(args.root).resolve()
    base = _agent_skill_root(root)
    if not base.is_dir():
        return "warn", f"{base} is not exported yet; a launch writes it"
    stale: list[str] = []
    for preset_id, files in scopes.items():
        out = base / preset_id
        if not out.is_dir():
            stale.append(f"missing {out}")
            continue
        for name, text in files.items():
            target = out / f"{name}.md"
            if not target.is_file():
                stale.append(f"missing {target}")
            elif target.read_text(encoding="utf-8") != text:
                stale.append(f"stale {target}")
    orphans = sorted(
        path.name for path in base.iterdir() if path.is_dir() and path.name not in scopes
    )
    if stale:
        return "fail", "; ".join(stale[:5])
    if orphans:
        return "warn", f"orphaned scopes: {', '.join(orphans[:5])}"
    return "ok", f"{len(scopes)} scoped skill trees current"


# ---------------------------------------------------------------------------------------
# the overlay


CONTRACT_KINDS = (
    "drawing",
    "calculation-sheet",
    "data-analysis",
    "figure",
    "economics-table",
    "risk-row",
    "report",
    "package",
)
WORKSPACES_SCHEMA = "azoth.workspaces/1"
DEFAULT_DELIVERABLE_CHECKERS = (
    "azoth-drawing-checker",
    "azoth-calculation-checker",
    "azoth-report-editor",
    "azoth-data-scientist",
    "azoth-data-visualiser",
    "azoth-reviewer",
    "azoth-planner-assistant",
)


def _deliverable_checkers(plan: dict[str, Any]) -> list[str]:
    return [str(item) for item in plan.get("deliverable_checkers", DEFAULT_DELIVERABLE_CHECKERS)]


def _workspaces_path(tc: Toolchain) -> Path:
    return tc.root / "agents" / "deepseek" / "workspaces.toml"


def _workspaces_config(tc: Toolchain, config: dict[str, Any]) -> dict[str, dict[str, Any]]:
    """Read and validate the deliverable-workspace registry; return rows keyed by id."""
    path = _workspaces_path(tc)
    if not path.is_file():
        raise SystemExit(f"launch_dsh: {path} is missing")
    try:
        document = tomllib.loads(path.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as exc:
        raise SystemExit(f"launch_dsh: {path}: {exc}") from exc
    if document.get("schema") != WORKSPACES_SCHEMA:
        raise SystemExit(f"launch_dsh: {path}: schema must be {WORKSPACES_SCHEMA}")
    table = document.get("workspace")
    if not isinstance(table, dict) or not table:
        raise SystemExit(f"launch_dsh: {path}: no [workspace.*] entries")
    checkers = set(_deliverable_checkers(config.get("plan") or {}))
    rows: dict[str, dict[str, Any]] = {}
    kind_owner: dict[str, str] = {}
    for key, item in table.items():
        workspace_id = str(key)
        if not re.fullmatch(r"[a-z][a-z0-9-]*", workspace_id):
            raise SystemExit(f"launch_dsh: workspace id {workspace_id!r} is not a slug")
        if not isinstance(item, dict):
            raise SystemExit(f"launch_dsh: workspace.{workspace_id} must be a table")
        produces = item.get("produces", True) is not False
        root = item.get("root", "")
        if not isinstance(root, str):
            raise SystemExit(f"launch_dsh: workspace.{workspace_id}.root must be a string")
        root = root.strip().replace("\\", "/")
        if root.startswith("/") or ".." in root.split("/"):
            raise SystemExit(f"launch_dsh: workspace.{workspace_id}.root must be relative")
        if root and not root.endswith("/"):
            raise SystemExit(f"launch_dsh: workspace.{workspace_id}.root must end with /")
        kinds = item.get("kinds", [])
        if not isinstance(kinds, list) or any(not isinstance(kind, str) for kind in kinds):
            raise SystemExit(f"launch_dsh: workspace.{workspace_id}.kinds must be strings")
        if not produces and kinds:
            raise SystemExit(
                f"launch_dsh: workspace.{workspace_id} is an input workspace and cannot own kinds"
            )
        for kind in kinds:
            if kind not in CONTRACT_KINDS:
                raise SystemExit(
                    f"launch_dsh: workspace.{workspace_id} names unknown kind {kind!r}"
                )
            if kind in kind_owner:
                raise SystemExit(
                    f"launch_dsh: kind {kind!r} is claimed by {kind_owner[kind]} and {workspace_id}"
                )
            kind_owner[kind] = workspace_id
        checker = item.get("checker")
        if produces and kinds and (not isinstance(checker, str) or checker not in checkers):
            raise SystemExit(
                f"launch_dsh: workspace.{workspace_id}.checker must be one of "
                f"{', '.join(sorted(checkers))}"
            )
        naming = item.get("naming")
        if naming is not None:
            if not isinstance(naming, str):
                raise SystemExit(f"launch_dsh: workspace.{workspace_id}.naming must be a string")
            try:
                re.compile(naming)
            except re.error as exc:
                raise SystemExit(f"launch_dsh: workspace.{workspace_id}.naming: {exc}") from exc
        required = item.get("required", [])
        files = item.get("files", [])
        if not isinstance(required, list) or any(not isinstance(v, str) for v in required):
            raise SystemExit(f"launch_dsh: workspace.{workspace_id}.required must be strings")
        if not isinstance(files, list) or any(not isinstance(v, str) for v in files):
            raise SystemExit(f"launch_dsh: workspace.{workspace_id}.files must be strings")
        if root == "" and produces and kinds and not files:
            raise SystemExit(
                f"launch_dsh: workspace.{workspace_id} has a root-level row and needs files"
            )
        rows[workspace_id] = {
            "label": str(item.get("label", workspace_id)),
            "root": root,
            "kinds": list(kinds),
            "stem": item.get("stem", False) is True,
            "naming": naming,
            "required": list(required),
            "files": list(files),
            "checker": checker if isinstance(checker, str) else None,
            "planner_may_write": item.get("planner_may_write", False) is True,
            "produces": produces,
            "skill": str(item.get("skill", "")),
        }
    missing = [kind for kind in CONTRACT_KINDS if kind not in kind_owner]
    if missing:
        raise SystemExit(f"launch_dsh: no workspace owns contract kind(s) {', '.join(missing)}")
    return rows


def _plugin_config(tc: Toolchain, config: dict[str, Any]) -> dict[str, Any]:
    return {
        "python": str(tc.python),
        "pythonpath": [str(tc.root / "python" / "src")],
        "cwd": str(tc.root),
        "timeoutMs": int(config["plugin"]["timeout_ms"]),
        "maxOutputBytes": int(config["plugin"]["max_output_bytes"]),
        "requireDossier": bool(config["plugin"].get("require_dossier", False)),
        "workspaces": str(_workspaces_path(tc)),
    }


def _plan_config(
    tc: Toolchain,
    config: dict[str, Any],
    args: argparse.Namespace,
    mode: str,
    hierarchy: HierarchyPlan | None = None,
) -> dict[str, Any]:
    plan = config.get("plan") or {}
    prompt = Path(tc.root) / "agents" / "deepseek" / str(plan.get("prompt", "prompts/plan.md"))
    if not prompt.is_file():
        raise SystemExit(f"launch_dsh: [plan].prompt {prompt} is not present")
    categories = plan.get("warning_categories") or {}
    external = "allow" if args.allow_external_compute else str(plan.get("external_compute", "ask"))
    if mode == "headless" and external == "ask" and not args.allow_external_compute:
        # The headless profile has no approval card: an unapproved external computation is a
        # launch decision, not a runtime prompt.
        external = "deny"
    dispensation = str(plan.get("dispensation", "ask"))
    if dispensation not in ("ask", "deny"):
        raise SystemExit(
            f"launch_dsh: [plan].dispensation must be ask or deny, not {dispensation!r}"
        )
    if mode == "headless":
        # No approval card: a case is recorded and carried into the report, never granted.
        dispensation = "deny"
    risk = plan.get("risk") or {}
    risk_enabled = bool(risk.get("enabled", True))
    factors = [str(item) for item in risk.get("factors", [])]
    if risk_enabled and not factors:
        raise SystemExit("launch_dsh: [plan.risk].factors must be a non-empty list")
    low_max = int(risk.get("low_max", 2))
    medium_max = int(risk.get("medium_max", 3))
    if not 1 <= low_max < medium_max <= 5:
        raise SystemExit("launch_dsh: [plan.risk] needs 1 <= low_max < medium_max <= 5")
    output_band = str(risk.get("omitted_band", "high"))
    bands = ("low", "medium", "high")
    if output_band not in bands:
        raise SystemExit("launch_dsh: [plan.risk].omitted_band must be low, medium or high")
    band_lists: dict[str, list[str]] = {}
    for key in (
        "pre_delegation_bands",
        "co_validation_bands",
        "pre_report_bands",
        "closure_bands",
    ):
        values = [str(item) for item in risk.get(key, [])]
        unknown = [item for item in values if item not in bands]
        if unknown:
            raise SystemExit(f"launch_dsh: [plan.risk].{key} names unknown band {unknown[0]!r}")
        band_lists[key] = values
    assistant_meta = _named_preset(config, str(risk.get("assistant", "planner-assistant")))
    return {
        "policy": prompt.read_text(encoding="utf-8").strip(),
        "requirePlanAfter": int(plan.get("require_plan_after", 1)),
        "minimumCandidates": int(plan.get("minimum_candidates", 2)),
        "reviewAfterCalcs": int(plan.get("review_after_calcs", 6)),
        "hardWarningCodes": list(plan.get("hard_warning_codes", [])),
        "warningCategories": {str(code): str(category) for code, category in categories.items()},
        "resolveRequiresCleanCalc": bool(plan.get("resolve_requires_clean_calc", False)),
        "externalCompute": external,
        "dispensation": dispensation,
        "gateSanctionedBridge": bool(plan.get("gate_sanctioned_bridge", True)),
        "reviewAfterMinutes": int(plan.get("review_after_minutes", 30)),
        "failureTripAfter": int(plan.get("failure_trip_after", 3)),
        "contracts": bool(plan.get("contracts", True)),
        "deliverableCheckers": _deliverable_checkers(plan),
        "workspaces": _workspaces_config(tc, config),
        "risk": {
            "enabled": risk_enabled,
            "factors": factors,
            "assistant": str(assistant_meta["id"]),
            "lowMax": low_max,
            "mediumMax": medium_max,
            "omittedBand": output_band,
            "preDelegationBands": band_lists["pre_delegation_bands"],
            "coValidationBands": band_lists["co_validation_bands"],
            "preReportBands": band_lists["pre_report_bands"],
            "closureBands": band_lists["closure_bands"],
            "plannerLeads": [lead.preset_id for lead in hierarchy.leads] if hierarchy else [],
        },
    }


def _mcp_config(args: argparse.Namespace, tc: Toolchain, config: dict[str, Any]) -> dict[str, Any]:
    assert tc.azoth is not None
    command = tc.azoth.argv[0]
    leading = list(tc.azoth.argv[1:])
    arguments = [
        *leading,
        "mcp",
        "--flowsheet",
        str(Path(args.flowsheet).resolve()),
        "--palette",
        str(Path(args.palette).resolve()),
    ]
    if args.no_run:
        arguments.append("--no-run")
    return {
        "serverName": "azoth",
        "transport": "stdio",
        "command": command,
        "args": arguments,
        "cwd": str(tc.root),
        "toolCallTimeoutMs": int(config["mcp"]["tool_call_timeout_ms"]),
        "startupTimeoutMs": int(config["mcp"]["startup_timeout_ms"]),
        "closeTimeoutMs": int(config["mcp"]["close_timeout_ms"]),
        "failOnStartupError": True,
    }


def _persona(prompt: Path) -> dict[str, Any]:
    return _persona_text(prompt.read_text(encoding="utf-8").rstrip("\n"))


def _role_plugins(
    skill_config: dict[str, Any] | None = None, read_only: bool = False
) -> list[dict[str, Any]]:
    skill = skill_config or {"includeDefaultRoots": True}
    plugins: list[dict[str, Any]] = [
        {
            "id": "agent-instructions",
            "name": "@deepseek-ai/dsh-agent-instructions",
            "config": {"maxBytes": 65536},
        },
        {
            "id": "skill-filesystem",
            "name": "@deepseek-ai/dsh-skill-filesystem",
            "config": skill,
        },
        {
            "id": "tool-skill",
            "name": "@deepseek-ai/dsh-tool-skill",
            "config": {"catalogDescriptionMaxLength": 500},
        },
        {"id": "tool-fs", "name": "@deepseek-ai/dsh-tool-fs", "config": {"applyPatch": False}},
        {
            "id": "tool-fs-search",
            "name": "@deepseek-ai/dsh-tool-fs-search",
            "config": {"sampleOverCapGlobResults": False},
        },
    ]
    if not read_only:
        plugins.append({"id": "tool-bash", "name": "@deepseek-ai/dsh-tool-bash"})
        plugins.append(
            {
                "id": "tool-todo",
                "name": "@deepseek-ai/dsh-tool-todo",
                "config": {"allowParallelInProgress": True},
            }
        )
    return plugins


def _scope_config(args: argparse.Namespace, preset_id: str) -> dict[str, Any]:
    root = _agent_skill_root(Path(args.root).resolve())
    return {
        "includeDefaultRoots": False,
        "customSkillDirs": [str(root / preset_id)],
    }


def _reads_untrusted(skills: Sequence[SkillMeta]) -> bool:
    """A preset that loads a reader skill gets no shell, even in a writable session.

    The document it parses cannot ask the role to run a command because the role has no
    tool that runs one. File writes remain governed by the session mode; a reader is run
    in a read-only session when the work allows it.
    """
    return any(skill.untrusted_inputs for skill in skills)


def _preset_plugins(
    config: dict[str, Any],
    prompt: str,
    skill_config: dict[str, Any] | None = None,
    read_only: bool = False,
) -> list[dict[str, Any]]:
    plugins = [_persona_text(prompt), *_role_plugins(skill_config, read_only)]
    plugins.insert(1, {"id": "time-context", "name": "@deepseek-ai/dsh-time-context"})
    if not read_only and bool((config.get("plan") or {}).get("job_tools", True)):
        plugins.append({"id": "tool-jobs", "name": "@deepseek-ai/dsh-tool-jobs"})
    plugins.append(_compaction_plugins())
    return plugins


def _engineer_plugins(
    args: argparse.Namespace, config: dict[str, Any], meta: dict[str, Any]
) -> list[dict[str, Any]]:
    prompt = Path(args.root).resolve() / "agents" / "deepseek" / str(meta["prompt"])
    plugins = _role_plugins()
    plugins.insert(1, {"id": "time-context", "name": "@deepseek-ai/dsh-time-context"})
    members = [str(slug) for slug in meta.get("members", ())]
    if members:
        roles = config["presets"]
        absent = [slug for slug in members if not isinstance(roles.get(slug), dict)]
        if absent:
            raise SystemExit(f"launch_dsh: [presets.{meta['id']}] names missing members {absent}")
        member_ids = [str(roles[slug]["id"]) for slug in members]
        plugins.extend(
            [
                {
                    "id": "tool-subagent-control",
                    "name": "@deepseek-ai/dsh-tool-subagent-control",
                    "config": {"interrupt": False},
                },
                {
                    "id": "tool-subagent",
                    "name": "@deepseek-ai/dsh-tool-subagent",
                    "config": {
                        "provider": "spawn",
                        "toolName": "subagent",
                        "modelSelection": False,
                        "allowedAgentPresets": member_ids,
                        "maxDepth": 1,
                    },
                },
            ]
        )
    if bool(meta.get("asks_user", False)):
        plugins.append({"id": "tool-ask-user", "name": "@deepseek-ai/dsh-tool-ask-user"})
    if bool((config.get("plan") or {}).get("job_tools", True)):
        plugins.append({"id": "tool-jobs", "name": "@deepseek-ai/dsh-tool-jobs"})
    plugins.append(_compaction_plugins())
    return [_persona(prompt), *plugins]


def _engineer_presets(args: argparse.Namespace, config: dict[str, Any]) -> list[dict[str, Any]]:
    roles = config["presets"]
    rows: list[dict[str, Any]] = []
    for slug in ("engineer", "engineer-checker", "engineer-originator"):
        meta = roles.get(slug)
        if not isinstance(meta, dict) or not meta.get("id") or not meta.get("prompt"):
            raise SystemExit(f"launch_dsh: [presets.{slug}] is not a preset")
        definition: dict[str, Any] = {
            "id": str(meta["id"]),
            "order": int(meta["order"]),
            "plugins": _engineer_plugins(args, config, meta),
        }
        if meta.get("name"):
            definition["name"] = str(meta["name"])
        if meta.get("description"):
            definition["description"] = str(meta["description"])
        rows.append(
            {
                "id": f"preset-{meta['id']}",
                "name": "@deepseek-ai/dsh-agent-preset",
                "config": definition,
            }
        )
    return rows


def _planner_preset(config: dict[str, Any], plan: HierarchyPlan, mode: str) -> dict[str, Any]:
    values = {
        "leads": "\n".join(_lead_bullet(lead) for lead in plan.leads),
        "reviewer": plan.reviewer_id,
        "assistant": plan.assistant_id,
        "max_agents": str(plan.max_active),
        "max_depth": str(plan.max_depth),
        "experts": (
            "\n".join(_expert_bullet(expert) for expert in plan.experts)
            if plan.experts
            else "- none configured; do the deliverable checks yourself."
        ),
    }
    prompt = _render_prompt(plan.planner_prompt, values, "[presets.planner].prompt")
    plugins = _preset_plugins(config, prompt)
    plugins.extend(
        _delegation_plugins(
            [
                *(lead.preset_id for lead in plan.leads),
                plan.reviewer_id,
                plan.assistant_id,
                *(expert.preset_id for expert in plan.experts),
            ],
            plan.leads[0].preset_id,
            plan.max_depth,
        )
    )
    if mode == "web":
        plugins.append({"id": "tool-ask-user", "name": "@deepseek-ai/dsh-tool-ask-user"})
    return {
        "id": f"preset-{plan.planner_id}",
        "name": "@deepseek-ai/dsh-agent-preset",
        "config": {
            "id": plan.planner_id,
            "order": plan.planner_order,
            "name": "Planner",
            "description": "Plan the work, coordinate the group leads and assemble the answer.",
            "plugins": plugins,
        },
    }


def _lead_preset(
    args: argparse.Namespace, config: dict[str, Any], plan: HierarchyPlan, lead: LeadGroup
) -> dict[str, Any]:
    values = {
        "group": lead.label,
        "group_slug": lead.slug,
        "domains": ", ".join(lead.domains),
        "lead": lead.preset_id,
        "count": str(len(lead.skills)),
        "skills": "\n".join(_skill_bullet(skill) for skill in lead.skills),
        "skills_ids": ", ".join(skill.name for skill in lead.skills),
    }
    prompt = _render_prompt(lead.prompt, values, f"[hierarchy.groups.{lead.slug}].prompt")
    plugins = _preset_plugins(
        config,
        prompt,
        _scope_config(args, lead.preset_id),
        read_only=_reads_untrusted(lead.skills),
    )
    plugins.extend(
        _delegation_plugins(
            [skill.name for skill in lead.skills], lead.skills[0].name, plan.max_depth
        )
    )
    return {
        "id": f"preset-{lead.preset_id}",
        "name": "@deepseek-ai/dsh-agent-preset",
        "config": {
            "id": lead.preset_id,
            "order": lead.order,
            "name": lead.label,
            "description": f"Lead the {lead.label} group.",
            "plugins": plugins,
        },
    }


def _specialist_preset(
    args: argparse.Namespace,
    config: dict[str, Any],
    plan: HierarchyPlan,
    skill: SkillMeta,
    order: int,
) -> dict[str, Any]:
    values = {
        "skill": skill.name,
        "domain": skill.domain,
        "basis": skill.basis,
        "description": _capped(skill.description),
    }
    prompt = _render_prompt(plan.specialist_prompt, values, "[hierarchy].specialist_prompt")
    return {
        "id": f"preset-{skill.name}",
        "name": "@deepseek-ai/dsh-agent-preset",
        "config": {
            "id": skill.name,
            "order": order,
            "name": skill.name,
            "description": _capped(skill.description),
            "plugins": _preset_plugins(
                config,
                prompt,
                _scope_config(args, skill.name),
                read_only=_reads_untrusted((skill,)),
            ),
        },
    }


def _reviewer_preset(
    args: argparse.Namespace, config: dict[str, Any], plan: HierarchyPlan
) -> dict[str, Any]:
    values = {"skills": "\n".join(_skill_bullet(skill) for skill in plan.reviewer_skills)}
    prompt = _render_prompt(plan.reviewer_prompt, values, "[presets.reviewer].prompt")
    return {
        "id": f"preset-{plan.reviewer_id}",
        "name": "@deepseek-ai/dsh-agent-preset",
        "config": {
            "id": plan.reviewer_id,
            "order": plan.reviewer_order,
            "name": "Reviewer",
            "description": "Verify units, provenance and claims independently.",
            "plugins": _preset_plugins(
                config,
                prompt,
                _scope_config(args, plan.reviewer_id),
                read_only=_reads_untrusted(plan.reviewer_skills),
            ),
        },
    }


def _assistant_preset(
    args: argparse.Namespace, config: dict[str, Any], plan: HierarchyPlan
) -> dict[str, Any]:
    meta = _named_preset(
        config, str((config.get("hierarchy") or {}).get("assistant", "planner-assistant"))
    )
    values = {"skills": "\n".join(_skill_bullet(skill) for skill in plan.assistant_skills)}
    prompt = _render_prompt(plan.assistant_prompt, values, "[presets.planner-assistant].prompt")
    return {
        "id": f"preset-{plan.assistant_id}",
        "name": "@deepseek-ai/dsh-agent-preset",
        "config": {
            "id": plan.assistant_id,
            "order": plan.assistant_order,
            "name": str(meta.get("name", "Planner assistant")),
            "description": _capped(str(meta.get("description", ""))),
            "plugins": _preset_plugins(
                config, prompt, _scope_config(args, plan.assistant_id), read_only=True
            ),
        },
    }


def _expert_preset(
    args: argparse.Namespace, config: dict[str, Any], expert: ExpertPlan
) -> dict[str, Any]:
    values = {"skills": "\n".join(_skill_bullet(skill) for skill in expert.skills)}
    prompt = _render_prompt(expert.prompt, values, f"[presets.{expert.slug}].prompt")
    return {
        "id": f"preset-{expert.preset_id}",
        "name": "@deepseek-ai/dsh-agent-preset",
        "config": {
            "id": expert.preset_id,
            "order": expert.order,
            "name": expert.name,
            "description": _capped(expert.description),
            "plugins": _preset_plugins(config, prompt, _scope_config(args, expert.preset_id)),
        },
    }


def _expert_presets(
    args: argparse.Namespace,
    config: dict[str, Any],
    experts: tuple[ExpertPlan, ...] | None = None,
) -> list[dict[str, Any]]:
    if experts is None:
        experts = _expert_plan(args, config)
    return [_expert_preset(args, config, expert) for expert in experts]


def _hierarchy_presets(
    args: argparse.Namespace, config: dict[str, Any], plan: HierarchyPlan, mode: str
) -> list[dict[str, Any]]:
    start = int(config["hierarchy"].get("specialist_order_start", 1000))
    rows = [_planner_preset(config, plan, mode), _assistant_preset(args, config, plan)]
    rows.extend(_lead_preset(args, config, plan, lead) for lead in plan.leads)
    rows.extend(
        _specialist_preset(args, config, plan, skill, start + index)
        for index, skill in enumerate(plan.skills)
    )
    rows.append(_reviewer_preset(args, config, plan))
    return rows


def _presets(
    args: argparse.Namespace, config: dict[str, Any], study: dict[str, Any]
) -> list[dict[str, Any]]:
    roles = config["presets"]
    slugs = [str(slug) for slug in study["roles"]]
    root = str(study["root"])
    root_id = str(roles[root]["id"])
    member_ids = [str(roles[slug]["id"]) for slug in slugs if slug != root]
    if not member_ids:
        raise SystemExit(f"launch_dsh: [studies] root {root!r} has no member roles")
    rows: list[dict[str, Any]] = []
    for slug in slugs:
        meta = roles.get(slug)
        if not isinstance(meta, dict) or not meta.get("id") or not meta.get("prompt"):
            raise SystemExit(f"launch_dsh: [presets.{slug}] is not a preset")
        prompt = Path(args.root).resolve() / "agents" / "deepseek" / str(meta["prompt"])
        plugins = [_persona(prompt), *_role_plugins()]
        if str(meta["id"]) == root_id:
            plugins.extend(_delegation_plugins(member_ids, member_ids[0], 1))
            if study.get("root_asks_user") is True:
                plugins.append({"id": "tool-ask-user", "name": "@deepseek-ai/dsh-tool-ask-user"})
        preset: dict[str, Any] = {
            "id": str(meta["id"]),
            "order": int(meta["order"]),
            "plugins": plugins,
        }
        if meta.get("name"):
            preset["name"] = str(meta["name"])
        if meta.get("description"):
            preset["description"] = str(meta["description"])
        rows.append(
            {
                "id": f"preset-{meta['id']}",
                "name": "@deepseek-ai/dsh-agent-preset",
                "config": preset,
            }
        )
    return rows


def _manual_url(config: dict[str, Any]) -> str:
    manual = config.get("manual")
    if not isinstance(manual, dict):
        return ""
    return str(manual.get("url", "")).strip()


def _browser_brand(tc: Toolchain, config: dict[str, Any]) -> dict[str, Any]:
    brand = config.get("brand") or {}
    icon_path = tc.root / str(brand.get("icon", "ui/public/favicon.svg"))
    icon = icon_path.read_text(encoding="utf-8") if icon_path.is_file() else ""
    return {
        "product": str(brand.get("product", "Azoth")),
        "tagline": str(brand.get("tagline", "Process engineering")),
        "icon": icon,
    }


def _browser_roster(args: argparse.Namespace, config: dict[str, Any]) -> dict[str, Any]:
    plan = _hierarchy_plan(args, config)
    return {
        "leads": [
            {
                "id": lead.preset_id,
                "slug": lead.slug,
                "label": lead.label,
                "domains": list(lead.domains),
                "order": lead.order,
            }
            for lead in plan.leads
        ],
        "experts": [
            {
                "id": expert.preset_id,
                "slug": expert.slug,
                "name": expert.name,
                "description": expert.description,
                "order": expert.order,
            }
            for expert in plan.experts
        ],
        "checkers": _deliverable_checkers(config.get("plan") or {}),
        "limits": {
            "maxDepth": plan.max_depth,
            "maxActiveSubagents": plan.max_active,
            "maxTasks": int(config["harness"]["max_tasks"]),
        },
    }


def _browser_providers(config: dict[str, Any]) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    for key, meta in (config.get("providers") or {}).items():
        if not isinstance(meta, dict) or not meta.get("provider"):
            continue
        rows.append(
            {
                "id": str(meta["provider"]),
                "label": str(meta.get("label", key)),
                "ns": str(meta.get("settings_ns", meta.get("route", ""))),
                "path": [str(part) for part in meta.get("settings_path", [])],
                "ref": str(meta.get("api_key_env", "")),
                "defaultModel": str(meta.get("default_model", "")),
                "models": [str(model) for model in meta.get("models", [])],
            }
        )
    return rows


def build_overlay(
    args: argparse.Namespace, tc: Toolchain, config: dict[str, Any]
) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    inserts: list[dict[str, Any]] = []
    mode = _mode(args)
    study = _study(config, args.study)
    provider = ""
    selected = ""
    plugin = tc.root / "agents" / "deepseek" / "plugin" / "index.js"
    if plugin.is_file():
        inserts.append(
            {
                "id": "azoth-calc",
                "name": str(plugin),
                "config": _plugin_config(tc, config),
            }
        )
    guard = tc.root / "agents" / "deepseek" / "plugin" / "guard.js"
    plan = config.get("plan") or {}
    hierarchy = None
    if args.persona == "engineer" and _roster_active(args, config, study, mode):
        hierarchy = _hierarchy_plan(args, config)
    if args.persona == "engineer" and bool(plan.get("enabled", True)) and guard.is_file():
        inserts.append(
            {
                "id": "azoth-plan",
                "name": str(guard),
                "config": _plan_config(tc, config, args, mode, hierarchy),
            }
        )
    delegate = tc.root / "agents" / "deepseek" / "plugin" / "delegate.js"
    if (
        args.persona == "engineer"
        and bool(plan.get("enabled", True))
        and bool(plan.get("contracts", True))
        and delegate.is_file()
    ):
        inserts.append(
            {
                "id": "azoth-delegate",
                "name": str(delegate),
                "config": _plugin_config(tc, config),
            }
        )
    ui = tc.root / "agents" / "deepseek" / "ui" / "index.js"
    if (
        args.persona == "engineer"
        and mode == "web"
        and not getattr(args, "no_ui", False)
        and ui.is_file()
    ):
        inserts.append(
            {
                "id": "azoth-ui",
                "name": str(ui),
                "config": {
                    "providers": _browser_providers(config),
                    "manualUrl": _manual_url(config),
                    "workspaces": _workspaces_config(tc, config),
                    "roster": _browser_roster(args, config),
                    "brand": _browser_brand(tc, config),
                },
            }
        )
    if args.flowsheet and tc.azoth is not None:
        inserts.append(
            {
                "id": "mcp-azoth-flowsheet",
                "name": "@deepseek-ai/dsh-mcp-client",
                "config": _mcp_config(args, tc, config),
            }
        )
    if inserts:
        rows.append({"insert": inserts})

    if args.base_url:
        key_env = args.api_key_env or "AZOTH_DSH_API_KEY"
        provider = "azoth-gateway"
        rows.append(
            {
                "id": "llm-pi-ai",
                "config": {
                    "providers": {
                        provider: {
                            "apiKeyEnv": key_env,
                            "api": args.api,
                            "baseURL": args.base_url,
                            "models": [{"id": args.model}],
                        }
                    }
                },
            }
        )
    else:
        providers = config["providers"]
        if mode == "web":
            # The shipped base profile mounts `llm-pi-ai` (dormant) and
            # `llm-deepseek` (schema defaults). Leaving their config unset keeps
            # the user settings layer writable for the setup dialog and
            # Settings -> Models; an overlay config would shadow every write.
            provider = ""
            selected = ""
        elif args.provider is None:
            provider = ""
            selected = ""
        else:
            meta = providers[args.provider]
            if meta["route"] == "llm-pi-ai":
                key_env = args.api_key_env or str(meta["api_key_env"])
                rows.append(
                    {
                        "id": "llm-pi-ai",
                        "config": {
                            "providers": {
                                str(meta["provider"]): {
                                    "displayName": str(meta["label"]),
                                    "apiKeyEnv": key_env,
                                    "models": [{"id": str(model)} for model in meta["models"]],
                                }
                            }
                        },
                    }
                )
                rows.append({"id": "llm-deepseek", "disabled": True})
            else:
                deepseek_key = args.api_key_env or str(meta["api_key_env"])
                model: dict[str, Any] = {
                    "apiKeyEnv": deepseek_key,
                    "models": [{"id": str(item)} for item in meta["models"]],
                }
                if args.reasoning_effort:
                    model["reasoningEffort"] = args.reasoning_effort
                rows.append({"id": "llm-deepseek", "config": model})
            provider = str(meta["provider"])
            selected = str(args.model)
        rows.append({"id": "llm-deepseek-account", "disabled": True})
    if args.base_url:
        provider = "azoth-gateway"
        selected = str(args.model)
        rows.append({"id": "llm-deepseek", "disabled": True})
        rows.append({"id": "llm-deepseek-account", "disabled": True})
    rows.append({"id": "agent-default-model", "config": {"provider": provider, "model": selected}})
    if mode == "web":
        # The azoth provider picker owns first-run onboarding; DSH's DeepSeek-only
        # step stays off. The launcher writes no provider config on web, so the
        # settings layer stays writable.
        rows.append(
            {
                "id": "ui-settings-general",
                "config": {"welcomeNoticeVersion": "2026-09-28.1"},
            }
        )
        rows.append(
            {
                "id": "ui-settings-models",
                "config": {"credentialOnboarding": False},
            }
        )

    web = mode == "web"
    engineering = args.persona == "engineer"
    if web and engineering:
        # One roster: every mode is a preset, and --study/--no-team only choose the default.
        hierarchy_plan = _hierarchy_plan(args, config)
        rows.append(
            {
                "id": "agent-team",
                "config": {
                    "maxTasks": int(config["harness"]["max_tasks"]),
                    "defaultEnabled": True,
                },
            }
        )
        rows.append(
            {
                "id": "subagent",
                "config": {
                    "maxDepth": hierarchy_plan.max_depth,
                    "maxActiveSubagents": hierarchy_plan.max_active,
                },
            }
        )
        # Azoth owns the product brand: the shipped whale and wordmark occupants are off.
        rows.append({"id": "ui-brand-official", "disabled": True})
        # Preset-scoped tools are authoritative in both profiles.
        for row_id in HOST_PLANE_ROWS:
            rows.append({"id": row_id, "disabled": True})
        presets = [
            *_hierarchy_presets(args, config, hierarchy_plan, mode),
            *_engineer_presets(args, config),
            *_expert_presets(args, config, hierarchy_plan.experts),
        ]
        for name in ("hazop", "intake"):
            table = config.get("studies", {}).get(name)
            if isinstance(table, dict):
                presets.extend(_presets(args, config, table))
        rows.append(
            {
                "id": "agent-preset-registry",
                "config": {"default": _default_preset_id(args, config, hierarchy_plan)},
            }
        )
        rows.append({"insert": presets})
    elif mode == "headless" and engineering:
        if _hierarchy_active(args, config, study):
            hierarchy_plan = _hierarchy_plan(args, config)
            rows.append(
                {
                    "id": "agent-team",
                    "config": {
                        "maxTasks": int(config["harness"]["max_tasks"]),
                        "defaultEnabled": True,
                    },
                }
            )
            rows.append(
                {
                    "id": "subagent",
                    "config": {
                        "maxDepth": hierarchy_plan.max_depth,
                        "maxActiveSubagents": hierarchy_plan.max_active,
                    },
                }
            )
            for row_id in HOST_PLANE_ROWS:
                rows.append({"id": row_id, "disabled": True})
            # Headless composes no preset roster; select the planner at agent/created.
            preset_root = tc.root / "agents" / "deepseek" / "plugin" / "preset-root.js"
            rows.append(
                {
                    "insert": [
                        {
                            "id": "agent-preset-registry",
                            "name": "@deepseek-ai/dsh-agent-preset-registry",
                            "config": {"default": hierarchy_plan.planner_id},
                        },
                        *_hierarchy_presets(args, config, hierarchy_plan, mode),
                        *_expert_presets(args, config, hierarchy_plan.experts),
                        {
                            "id": "azoth-preset-root",
                            "name": str(preset_root),
                            "config": {"preset": hierarchy_plan.planner_id},
                        },
                    ]
                }
            )
            rows.append(
                {
                    "id": "system-prompt",
                    "config": {
                        "personaPrefix": (
                            "azoth is a chemical-engineering calculation library. The root "
                            "agent plans and delegates; every number comes from azoth_calc or "
                            "azoth_intake."
                        )
                    },
                }
            )
        else:
            # Headless composes no preset roster; its deployment persona is the hook.
            prompt = (
                Path(args.root).resolve()
                / "agents"
                / "deepseek"
                / str(config["presets"]["engineer"]["prompt"])
            )
            rows.append(
                {
                    "id": "system-prompt",
                    "config": {"personaPrefix": prompt.read_text(encoding="utf-8").rstrip("\n")},
                }
            )
    return rows


# ---------------------------------------------------------------------------------------
# skills


def _skill_files(args: argparse.Namespace, config: dict[str, Any]) -> dict[Path, str]:
    if args.skills == "none":
        return {}
    if args.skills == "full":
        names = None
    else:
        table = config.get("skills", {})
        if args.skills not in table:
            raise SystemExit(f"launch_dsh: harness.toml has no [skills.{args.skills}]")
        names = table[args.skills]
    root = Path(args.root).resolve()
    files = export_skills.expected(root, ["dsh"], names, source_root=root)
    out = root / ".dsh" / "skills"
    studies = config.get("studies", {})
    if not isinstance(studies, dict):
        raise SystemExit("launch_dsh: harness.toml's [studies] is not a table")
    for name, meta in studies.items():
        if not isinstance(meta, dict):
            raise SystemExit(f"launch_dsh: [studies.{name}] is not a table")
        skill = str(meta.get("skill", ""))
        description = str(meta.get("description", ""))
        if not skill or not description:
            raise SystemExit(f"launch_dsh: [studies.{name}] needs `skill` and `description`")
        body_path = root / "agents" / "deepseek" / "skills" / f"{skill}.md"
        if not body_path.is_file():
            raise SystemExit(f"launch_dsh: {body_path} is missing")
        files[out / f"{skill}.md"] = export_skills.render_extra(
            skill, description, body_path.read_text(encoding="utf-8")
        )
    return files


def _write_skill_root(out: Path, files: dict[str, str]) -> None:
    out.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        (out / f"{name}.md").write_text(text, encoding="utf-8")
    manifest_path = out / ".manifest.json"
    previous: dict[str, str] = {}
    if manifest_path.is_file():
        try:
            previous = dict(json.loads(manifest_path.read_text(encoding="utf-8")).get("skills", {}))
        except (json.JSONDecodeError, AttributeError):
            previous = {}
    current = {
        name: hashlib.sha256(text.encode("utf-8")).hexdigest() for name, text in files.items()
    }
    for name in previous:
        if name not in current:
            stale = out / f"{name}.md"
            if stale.is_file():
                stale.unlink()
    manifest_path.write_text(
        json.dumps({"schema": MANIFEST, "skills": current}, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )


def export_skills_for_launch(
    args: argparse.Namespace, config: dict[str, Any], home: Path | None = None
) -> int:
    files = _skill_files(args, config)
    if not files:
        return 0
    texts = {path.stem: text for path, text in files.items()}
    _write_skill_root(Path(args.root).resolve() / ".dsh" / "skills", texts)
    if home is not None:
        _write_skill_root(Path(home) / "skills", texts)
    return len(texts)


def skills_report(
    args: argparse.Namespace, config: dict[str, Any], home: Path | None = None
) -> tuple[str, str]:
    """A check result for the exported tree, computed without writing."""
    try:
        files = _skill_files(args, config)
    except (KeyError, OSError) as exc:
        return "fail", str(exc)
    scopes = _launch_scopes(args, config)
    if not files and scopes is None:
        return "ok", "skill export disabled"
    summary = "skill export disabled"
    if files:
        roots = [Path(args.root).resolve() / ".dsh" / "skills"]
        if home is not None:
            roots.append(Path(home) / "skills")
        missing = [root for root in roots if not root.is_dir()]
        if missing:
            return "warn", f"{missing[0]} is not exported yet; a launch writes it"
        stale: list[str] = []
        orphans: list[str] = []
        expected_names = {path.stem for path in files}
        for out in roots:
            for path, text in files.items():
                target = out / path.name
                if not target.is_file():
                    stale.append(f"missing {target}")
                elif target.read_text(encoding="utf-8") != text:
                    stale.append(f"stale {target}")
            orphans.extend(
                sorted(path.stem for path in out.glob("*.md") if path.stem not in expected_names)
            )
        if stale:
            return "fail", "; ".join(stale[:5])
        if orphans:
            return "warn", f"orphaned skills: {', '.join(orphans[:5])}"
        store_home = home or Path(
            args.dsh_home
            or os.environ.get("AZOTH_DSH_HOME")
            or str(Path(args.root).resolve() / ".dsh-home")
        )
        workspace = ensure_workspace(
            Path(args.root), store_home, write=False, workspace=workspace_path(args)
        )
        summary = f"{len(files)} skills in {workspace.detail}"
        if workspace.status == "fail":
            return "fail", f"{len(files)} skills exported, but {workspace.detail}"
        if workspace.status == "warn":
            return "warn", f"{len(files)} skills exported; {workspace.detail}"
    if scopes is not None:
        try:
            status, detail = agent_skills_report(args, config)
        except (SystemExit, OSError, KeyError) as exc:
            return "fail", f"{summary}; {exc}"
        if status == "fail":
            return "fail", f"{summary}; {detail}"
        if status == "warn":
            return "warn", f"{summary}; {detail}"
        return "ok", f"{summary}; {detail}"
    return "ok", summary


# ---------------------------------------------------------------------------------------
# checks


@dataclass
class Check:
    name: str
    status: str
    detail: str


def _run(
    argv: list[str],
    *,
    env: dict[str, str],
    timeout: float,
    stdin: str | None = None,
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        argv,
        input=stdin,
        capture_output=True,
        text=True,
        timeout=timeout,
        env=env,
        check=False,
    )


def _version(text: str) -> str | None:
    match = VERSION_RE.search(text)
    return match.group(0) if match else None


def _probe_python(args: argparse.Namespace, tc: Toolchain, env: dict[str, str]) -> Check:
    try:
        proc = _run(
            [str(tc.python), "-B", "-c", "import azoth; print(azoth.__version__)"],
            env=env,
            timeout=args.timeout,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return Check("python", "fail", str(exc))
    if proc.returncode != 0:
        detail = proc.stderr.strip().splitlines()[-1] if proc.stderr else "import failed"
        return Check("python", "fail", detail)
    return Check("python", "ok", f"{tc.python} (azoth {proc.stdout.strip()})")


def _probe_dsh(args: argparse.Namespace, tc: Toolchain, env: dict[str, str]) -> Check:
    if tc.dsh.kind == "npx":
        return Check("dsh", "warn", f"{tc.dsh} (fetches on first launch)")
    try:
        proc = _run(tc.dsh.with_args("--version"), env=env, timeout=args.timeout)
    except (OSError, subprocess.TimeoutExpired) as exc:
        return Check("dsh", "fail", str(exc))
    if proc.returncode != 0:
        return Check("dsh", "fail", (proc.stderr or proc.stdout).strip()[-200:])
    found = _version(proc.stdout + proc.stderr)
    if found is None:
        return Check("dsh", "warn", f"cannot parse version from {proc.stdout.strip()!r}")
    major_minor = tuple(int(part) for part in found.split("-")[0].split(".")[:2])
    if major_minor != (0, 2):
        return Check("dsh", "warn", f"{found} is outside the tested 0.2 line")
    return Check("dsh", "ok", f"{found} ({tc.dsh})")


def _probe_cockpit(args: argparse.Namespace, config: dict[str, Any], tc: Toolchain) -> Check:
    if not _ui_mounted(args):
        return Check("cockpit", "ok", "not mounted (headless, software persona or --no-ui)")
    floor = _web_floor(config)
    found = _runtime_web_version(tc.dsh, config)
    if found is None:
        return Check("cockpit", "fail", f"cannot determine the web version of {tc.dsh}")
    if not _version_at_least(found, floor):
        return Check("cockpit", "fail", f"web {found} via {tc.dsh}; needs >= {floor}")
    return Check(
        "cockpit",
        "ok",
        f"web {found} via {tc.dsh}; Project is a session tab; --verify-ui renders it",
    )


def _probe_node(
    args: argparse.Namespace, tc: Toolchain, config: dict[str, Any], env: dict[str, str]
) -> Check:
    if tc.node is None:
        return Check("node", "fail", "node not found (only the npx path needs it)")
    try:
        proc = _run([str(tc.node), "--version"], env=env, timeout=args.timeout)
    except (OSError, subprocess.TimeoutExpired) as exc:
        return Check("node", "fail", str(exc))
    version = proc.stdout.strip().lstrip("v")
    if not version:
        return Check("node", "warn", "cannot parse node version")
    try:
        found = tuple(int(part) for part in version.split(".")[:2])
        floor = tuple(int(part) for part in str(config["harness"]["tested_node"]).split(".")[:2])
    except ValueError:
        return Check("node", "warn", version)
    if found < floor:
        return Check(
            "node",
            "fail",
            f"{version} is below the tested floor {config['harness']['tested_node']}",
        )
    return Check("node", "ok", version)


def _probe_azoth(
    args: argparse.Namespace,
    tc: Toolchain,
    env: dict[str, str],
    study: dict[str, Any] | None,
) -> Check:
    if tc.azoth is None:
        if args.flowsheet or (study is not None and study.get("requires_flowsheet") is True):
            return Check("azoth", "fail", "no azoth CLI; the flowsheet MCP server needs one")
        return Check("azoth", "warn", "no azoth CLI; flowsheet tools unavailable")
    if tc.azoth.kind == "cargo":
        return Check("azoth", "warn", f"{tc.azoth} (builds on launch)")
    try:
        proc = _run(tc.azoth.with_args("--version"), env=env, timeout=args.timeout)
    except (OSError, subprocess.TimeoutExpired) as exc:
        return Check("azoth", "fail", str(exc))
    if proc.returncode != 0:
        return Check("azoth", "fail", (proc.stderr or proc.stdout).strip()[-200:])
    return Check("azoth", "ok", f"{tc.azoth} ({proc.stdout.strip()})")


def _probe_flowsheet(
    args: argparse.Namespace,
    tc: Toolchain,
    env: dict[str, str],
    study: dict[str, Any] | None,
) -> Check | None:
    if not args.flowsheet:
        if args.require_flowsheet or (
            study is not None and study.get("requires_flowsheet") is True
        ):
            return Check("flowsheet", "fail", "--flowsheet is required")
        return None
    path = Path(args.flowsheet).resolve()
    if not path.is_file():
        return Check("flowsheet", "fail", f"{path} does not exist")
    if tc.azoth is None or tc.azoth.kind == "cargo":
        return Check("flowsheet", "warn", f"{path} (not checked without a built azoth CLI)")
    try:
        proc = _run(
            tc.azoth.with_args(
                "check", "--flowsheet", str(path), "--palette", str(Path(args.palette).resolve())
            ),
            env=env,
            timeout=args.timeout,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return Check("flowsheet", "fail", str(exc))
    if proc.returncode != 0:
        return Check("flowsheet", "fail", (proc.stderr or proc.stdout).strip()[-300:])
    return Check("flowsheet", "ok", str(path))


def _probe_mcp(args: argparse.Namespace, tc: Toolchain, env: dict[str, str]) -> Check | None:
    if not args.flowsheet or tc.azoth is None or tc.azoth.kind == "cargo":
        return None
    requests = [
        {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "azoth-launch-check", "version": "0.1.0"},
            },
        },
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}},
    ]
    payload = "\n".join(json.dumps(request) for request in requests) + "\n"
    try:
        proc = _run(
            tc.azoth.with_args(
                "mcp",
                "--flowsheet",
                str(Path(args.flowsheet).resolve()),
                "--palette",
                str(Path(args.palette).resolve()),
            ),
            env=env,
            timeout=max(args.timeout, 20),
            stdin=payload,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return Check("mcp", "fail", f"startup failed: {exc}")
    tools = 0
    name: str | None = None
    for line in proc.stdout.splitlines():
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            continue
        if message.get("id") == 1 and "result" in message:
            name = message["result"].get("serverInfo", {}).get("name")
        if message.get("id") == 2 and "result" in message:
            tools = len(message["result"].get("tools", []))
    if tools == 0:
        return Check("mcp", "fail", "no tools/list answer (the server is not speaking MCP)")
    if name != "azoth":
        return Check("mcp", "warn", f"{tools} tools, serverInfo {name!r}")
    return Check("mcp", "ok", f"{tools} flowsheet tools")


def _probe_bridge(args: argparse.Namespace, tc: Toolchain, env: dict[str, str]) -> Check:
    if not (tc.root / "python" / "src" / "azoth" / "harness" / "__main__.py").is_file():
        return Check("bridge", "warn", "azoth.harness is not present; calc tools are off")
    try:
        proc = _run(
            [str(tc.python), "-B", "-m", "azoth.harness", "version"],
            env=env,
            timeout=args.timeout,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return Check("bridge", "fail", str(exc))
    if proc.returncode != 0:
        return Check("bridge", "fail", (proc.stderr or proc.stdout).strip()[-200:])
    try:
        document = json.loads(proc.stdout)
    except json.JSONDecodeError:
        return Check("bridge", "fail", "version did not print JSON")
    example = tc.root / "agents" / "intake" / "examples" / "gas-analysis.toml"
    if example.is_file():
        try:
            dossier = tomllib.loads(example.read_text(encoding="utf-8"))
            reviewed = _run(
                [str(tc.python), "-B", "-m", "azoth.harness", "review", "--dossier-json", "-"],
                env=env,
                timeout=args.timeout,
                stdin=json.dumps(dossier),
            )
        except (OSError, subprocess.TimeoutExpired) as exc:
            return Check("bridge", "fail", f"review: {exc}")
        if reviewed.returncode != 0:
            return Check("bridge", "fail", (reviewed.stderr or reviewed.stdout).strip()[-200:])
        try:
            verdict = json.loads(reviewed.stdout).get("verdict")
        except json.JSONDecodeError:
            return Check("bridge", "fail", "review did not print JSON")
        if verdict not in ("passed", "passed_with_flags", "refused"):
            return Check("bridge", "fail", f"review verdict {verdict!r}")
        return Check(
            "bridge", "ok", f"azoth {document.get('azoth_version', '?')}; review {verdict}"
        )
    return Check("bridge", "ok", f"azoth {document.get('azoth_version', '?')}")


def _probe_agent_index(_args: argparse.Namespace, tc: Toolchain, env: dict[str, str]) -> Check:
    """The generated index, and the namespace map the roster's groups rely on."""
    script = tc.root / "tools" / "gen_agent_index.py"
    if not script.is_file():
        return Check("agent-index", "warn", "tools/gen_agent_index.py is not present")
    try:
        proc = subprocess.run(
            [tc.python, "-B", str(script), "--check"],
            cwd=tc.root,
            env=env,
            capture_output=True,
            text=True,
            check=False,
            timeout=30,
        )
    except (OSError, subprocess.SubprocessError) as exc:
        return Check("agent-index", "fail", str(exc))
    if proc.returncode != 0:
        lines = (proc.stderr or proc.stdout).strip().splitlines()
        return Check("agent-index", "fail", lines[-1][-200:] if lines else "stale index")
    return Check("agent-index", "ok", "generated index is current")


def _probe_plugin(args: argparse.Namespace, tc: Toolchain, env: dict[str, str]) -> Check:
    plugin = tc.root / "agents" / "deepseek" / "plugin"
    index = plugin / "index.js"
    bridge = plugin / "bridge.js"
    ui = tc.root / "agents" / "deepseek" / "ui"
    if not index.is_file():
        return Check("plugin", "warn", "agents/deepseek/plugin/index.js is not present")
    if tc.node is None:
        return Check("plugin", "warn", "node not found; plugin not checked")
    guard = plugin / "guard.js"
    preset_root = plugin / "preset-root.js"
    delegate = plugin / "delegate.js"
    sources = [index, bridge]
    for extra in (guard, preset_root, delegate):
        if extra.is_file():
            sources.append(extra)
    tests = sorted((plugin / "test").glob("*.test.mjs"))
    if ui.is_dir():
        sources.extend([ui / "index.js", ui / "client.js"])
        tests.extend(sorted((ui / "test").glob("*.test.mjs")))
    try:
        for source in sources:
            if source.is_file():
                proc = _run([str(tc.node), "--check", str(source)], env=env, timeout=args.timeout)
                if proc.returncode != 0:
                    return Check("plugin", "fail", proc.stderr.strip()[-300:])
        if tests:
            proc = _run(
                [str(tc.node), "--test", *(str(path) for path in tests)],
                env=env,
                timeout=max(args.timeout, 60),
            )
            if proc.returncode != 0:
                return Check("plugin", "fail", proc.stderr.strip()[-300:])
    except (OSError, subprocess.TimeoutExpired) as exc:
        return Check("plugin", "fail", str(exc))
    suffix = f", {len(tests)} node tests" if tests else ""
    extras = [path.name for path in (guard, preset_root, delegate) if path.is_file()]
    detail = ", ".join([index.name, *extras]) + suffix
    return Check("plugin", "ok", detail)


def _probe_workspace(args: argparse.Namespace, tc: Toolchain) -> Check:
    report = ensure_workspace(tc.root, tc.dsh_home, write=False, workspace=workspace_path(args))
    return Check("workspace", report.status, report.detail)


def _probe_preset(args: argparse.Namespace, tc: Toolchain, config: dict[str, Any]) -> Check | None:
    study = _study(config, args.study)
    if _roster_active(args, config, study, args.mode):
        try:
            plan = _hierarchy_plan(args, config)
        except SystemExit as exc:
            return Check("preset", "fail", str(exc))
        parts = [
            plan.planner_id,
            plan.assistant_id,
            f"{len(plan.leads)} leads",
            f"{len(plan.skills)} specialists",
            plan.reviewer_id,
            f"{len(plan.experts)} deliverable experts",
        ]
        for name, table in config.get("studies", {}).items():
            if isinstance(table, dict):
                parts.append(f"{name}: {len(table.get('roles', []))} roles")
        return Check("preset", "ok", "; ".join(parts))
    if args.persona != "engineer":
        return None
    roles = config.get("presets", {})
    if not isinstance(roles, dict):
        return Check("preset", "fail", "harness.toml's [presets] is not a table")
    missing = []
    ids = []
    for slug in ("engineer", "engineer-checker", "engineer-originator"):
        meta = roles.get(slug)
        if not isinstance(meta, dict) or not meta.get("id") or not meta.get("prompt"):
            missing.append(str(slug))
            continue
        prompt = tc.root / "agents" / "deepseek" / str(meta["prompt"])
        if not prompt.is_file() or not prompt.read_text(encoding="utf-8").strip():
            missing.append(str(slug))
            continue
        ids.append(str(meta["id"]))
        for member in meta.get("members", ()):
            if not isinstance(roles.get(str(member)), dict):
                missing.append(f"{slug}->{member}")
    if missing:
        return Check("preset", "fail", f"missing or empty presets/members for {missing}")
    try:
        experts = _expert_plan(args, config)
    except SystemExit as exc:
        return Check("preset", "fail", str(exc))
    detail = f"{len(ids)} presets ({', '.join(ids)})"
    mode = "headless" if args.headless else "web" if args.web else args.mode
    if mode == "web":
        detail += f"; {len(experts)} deliverable experts"
    return Check("preset", "ok", detail)


def _probe_ui(args: argparse.Namespace, tc: Toolchain) -> Check | None:
    if args.persona != "engineer" or args.mode not in ("web", "check"):
        return None
    package = tc.root / "agents" / "deepseek" / "ui"
    manifest = package / "package.json"
    client = package / "client.js"
    index = package / "index.js"
    for path in (manifest, client, index):
        if not path.is_file():
            return Check("ui", "fail", f"{path} is missing")
    try:
        document = json.loads(manifest.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        return Check("ui", "fail", f"{manifest}: {exc}")
    dsh = document.get("dsh") if isinstance(document, dict) else None
    client_meta = dsh.get("client") if isinstance(dsh, dict) else None
    if not isinstance(client_meta, dict) or client_meta.get("platform") != "web":
        return Check("ui", "fail", f"{manifest}: no dsh.client web manifest")
    exports = document.get("exports") if isinstance(document, dict) else None
    if not isinstance(exports, dict) or not isinstance(exports.get("./client"), str):
        return Check("ui", "fail", f"{manifest}: no exports['./client']")
    return Check("ui", "ok", f"{document.get('name', 'azoth-dsh-ui')} ({client.name})")


def _manual_page(root: Path, config: dict[str, Any]) -> Path | None:
    """The docs source page the published manual URL names, when the mapping is valid."""
    url = _manual_url(config)
    book = root / "docs" / "book.toml"
    if not url or not book.is_file():
        return None
    try:
        document = tomllib.loads(book.read_text(encoding="utf-8"))
        site = str(document["output"]["html"]["site-url"]).rstrip("/") + "/"
    except (KeyError, TypeError, tomllib.TOMLDecodeError):
        return None
    path = urlparse(url).path
    if not path.startswith(site) or not path.endswith(".html"):
        return None
    relative = path[len(site) :].removesuffix(".html")
    return root / "docs" / "src" / f"{relative}.md"


def _probe_brand(tc: Toolchain, config: dict[str, Any]) -> Check:
    """The product brand is declared and its icon is a bundled SVG."""
    brand = config.get("brand") or {}
    product = str(brand.get("product", "")).strip()
    if not product:
        return Check("brand", "fail", "harness.toml has no [brand].product")
    icon = tc.root / str(brand.get("icon", "ui/public/favicon.svg"))
    if not icon.is_file():
        return Check("brand", "fail", f"{icon} is missing")
    try:
        body = icon.read_text(encoding="utf-8")
    except OSError as exc:
        return Check("brand", "fail", str(exc))
    if "<svg" not in body:
        return Check("brand", "fail", f"{icon} is not an SVG")
    tagline = str(brand.get("tagline", "")).strip()
    return Check("brand", "ok", f"{product} · {tagline} ({icon.relative_to(tc.root)})")


def _probe_workspaces(tc: Toolchain, config: dict[str, Any]) -> Check:
    """The deliverable-workspace registry is current and covers every contract kind."""
    try:
        rows = _workspaces_config(tc, config)
    except SystemExit as exc:
        return Check("workspaces", "fail", str(exc))
    producing = sum(1 for row in rows.values() if row["produces"] and row["kinds"])
    return Check("workspaces", "ok", f"{len(rows)} workspaces, {producing} producing")


def _probe_docs(tc: Toolchain, config: dict[str, Any]) -> Check:
    """The manual link points at a source page that is in the book, and the pin agrees."""
    url = _manual_url(config)
    if not url:
        return Check("docs", "fail", "harness.toml has no [manual].url")
    page = _manual_page(tc.root, config)
    if page is None or not page.is_file():
        return Check("docs", "fail", f"{url} does not map to a page under docs/src")
    relative = page.relative_to(tc.root / "docs" / "src").as_posix()
    summary = tc.root / "docs" / "src" / "SUMMARY.md"
    if not summary.is_file() or f"(./{relative})" not in summary.read_text(encoding="utf-8"):
        return Check("docs", "fail", f"{page} is not listed in SUMMARY.md")
    harness = tc.root / "docs" / "src" / "agentic" / "harness.md"
    pinned = (
        re.search(r"The pinned release is `([^`]+)`", harness.read_text(encoding="utf-8"))
        if harness.is_file()
        else None
    )
    tested = str((config.get("harness") or {}).get("tested_dsh", ""))
    if pinned is None or pinned.group(1) != tested:
        return Check("docs", "fail", "harness.md's pinned release does not match harness.toml")
    return Check("docs", "ok", f"{url} -> {page.relative_to(tc.root)}")


def _contract_families(args: argparse.Namespace, config: dict[str, Any]) -> dict[str, set[str]]:
    """The preset ids each generated family should emit, from the declared sources."""
    plan = _hierarchy_plan(args, config)
    roles = config["presets"]

    def preset(slug: str) -> str:
        return f"preset-{roles[slug]['id']}"

    families: dict[str, set[str]] = {
        "preset-planner": {preset("planner")},
        "preset-planner-assistant": {
            preset(str(config["hierarchy"].get("assistant", "planner-assistant")))
        },
        "preset-leads": {f"preset-{lead.preset_id}" for lead in plan.leads},
        "preset-specialists": {f"preset-{skill.name}" for skill in plan.skills},
        "preset-reviewer": {preset("reviewer")},
        "preset-engineer": {
            preset(slug) for slug in ("engineer", "engineer-checker", "engineer-originator")
        },
        "preset-experts": {
            preset(str(slug))
            for slug in config.get("deliverables", {}).get("experts", [])
            if isinstance(roles.get(str(slug)), dict)
        },
    }
    for name, table in config.get("studies", {}).items():
        families[f"preset-{name}"] = {
            preset(str(slug)) for slug in table.get("roles", []) if str(slug) in roles
        }
    return families


def _contract_variant(args: argparse.Namespace, **overrides: Any) -> argparse.Namespace:
    values = vars(args).copy()
    values.update(overrides)
    return argparse.Namespace(**values)


def _contract_row_ids(rows: list[dict[str, Any]]) -> list[str]:
    ids: list[str] = []
    for row in rows:
        if isinstance(row.get("id"), str):
            ids.append(row["id"])
        for entry in row.get("insert", []):
            if isinstance(entry, dict) and isinstance(entry.get("id"), str):
                ids.append(entry["id"])
    return ids


def _contract_family_of(rid: str, families: dict[str, set[str]]) -> str | None:
    for family, ids in families.items():
        if rid in ids:
            return family
    return None


def _session_root_ids(config: dict[str, Any]) -> set[str]:
    presets = config.get("presets") or {}
    slugs = {"planner", "engineer", "engineer-checker"}
    for study in (config.get("studies") or {}).values():
        if isinstance(study, dict) and study.get("root"):
            slugs.add(str(study["root"]))
    return {str(presets[slug]["id"]) for slug in slugs if slug in presets}


def _browser_mode_copy(source: str) -> set[str]:
    match = re.search(r"const MODE_COPY = \{(.*?)^\}", source, re.S | re.M)
    if match is None:
        return set()
    return set(re.findall(r"^\s*'([^']+)':\s*\{", match.group(1), re.M))


def _probe_contract(args: argparse.Namespace, tc: Toolchain, config: dict[str, Any]) -> Check:
    """The two-way coverage of the manifest, in report mode.

    The target invariants (one roster, one UI in every engineering web mode) are not
    asserted here until the consolidation lands; this probe proves that the manifest
    covers every row the launcher emits and that the known fragmentations are listed.
    """
    manifest_path = tc.root / "agents" / "deepseek" / "plugins.toml"
    if not manifest_path.is_file():
        return Check("contract", "fail", f"{manifest_path} is missing")
    try:
        manifest = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as exc:
        return Check("contract", "fail", f"{manifest_path}: {exc}")
    if manifest.get("schema") != "azoth.dsh-plugins/1":
        return Check("contract", "fail", f"{manifest_path}: unknown schema")
    rows = manifest.get("row")
    if not isinstance(rows, list):
        return Check("contract", "fail", f"{manifest_path}: no [[row]] entries")
    fixed = {
        str(row["id"]): row
        for row in rows
        if isinstance(row, dict) and row.get("kind") == "fixed" and row.get("id")
    }
    generated = {
        str(row["family"]): row
        for row in rows
        if isinstance(row, dict)
        and row.get("kind") == "generated"
        and str(row.get("family", "")).startswith("preset-")
    }
    disabled = set(fixed.get("host-plane-disabled", {}).get("ids", []))
    try:
        families = _contract_families(args, config)
    except SystemExit as exc:
        return Check("contract", "fail", str(exc))

    base: dict[str, Any] = {"persona": "engineer"}
    demo = Path(args.root) / "specs" / "flowsheets" / "demo.toml"
    if args.flowsheet is None and demo.is_file():
        base["flowsheet"] = str(demo)
    web = {"web": True, "headless": False, "mode": "web"}
    headless = {"web": False, "headless": True, "mode": "headless"}
    variants = [
        ("web-hierarchy", _contract_variant(args, **base, **web, study="none", no_team=False)),
        ("web-solo", _contract_variant(args, **base, **web, study="none", no_team=True)),
        ("web-hazop", _contract_variant(args, **base, **web, study="hazop", no_team=False)),
        ("web-intake", _contract_variant(args, **base, **web, study="intake", no_team=False)),
        (
            "headless-hierarchy",
            _contract_variant(args, **base, **headless, study="none", no_team=False),
        ),
        (
            "headless-solo",
            _contract_variant(args, **base, **headless, study="none", no_team=True),
        ),
    ]

    emitted: set[str] = set()
    family_ids: dict[str, set[str]] = {family: set() for family in families}
    web_ids: set[str] = set()
    for label, variant in variants:
        rows_out = build_overlay(variant, tc, config)
        ids = _contract_row_ids(rows_out)
        emitted.update(ids)
        if label == "web-hierarchy":
            web_ids = set(ids)
        for rid in ids:
            family = _contract_family_of(rid, families)
            if family is not None:
                family_ids[family].add(rid)

    uncovered = sorted(
        rid
        for rid in emitted
        if rid not in fixed and rid not in disabled and _contract_family_of(rid, families) is None
    )
    missing = sorted(family for family in generated if not family_ids.get(family))
    short: list[str] = []
    for family in generated:
        expected = families.get(family, set())
        absent = expected - family_ids.get(family, set())
        if absent:
            short.append(f"{family} missing {len(absent)}")
    core = {
        "azoth-calc",
        "azoth-plan",
        "azoth-ui",
        "agent-preset-registry",
        "agent-team",
        "subagent",
    }
    core_missing = sorted(core - emitted)

    client = tc.root / "agents" / "deepseek" / "ui" / "client.js"
    baselines: list[str] = []
    browser_problems: list[str] = []
    if client.is_file():
        source = client.read_text(encoding="utf-8")
        if "const PROVIDERS" in source:
            baselines.append("client.js carries a provider table")
        if "data-row-key" in source or '"New Session"' in source:
            baselines.append("client.js intercepts workspace DOM")
        roots = _session_root_ids(config)
        copy_ids = _browser_mode_copy(source)
        if copy_ids != roots:
            browser_problems.append(
                "browser mode copy "
                f"{sorted(copy_ids)} does not cover the session roots {sorted(roots)}"
            )
        if "conversation.hero.agentPreset" in source:
            browser_problems.append("client.js claims the DSH preset chip slot")
        if source.count("__ModuleLoader__.load") != 1:
            browser_problems.append("client.js is not one browser entry")
        if "patrickmockridge.github.io" in source:
            browser_problems.append("client.js hard-codes the manual URL")
    else:
        browser_problems.append(f"{client} is missing")
    harness = config.get("harness") or {}
    if harness.get("tested_dsh") != harness.get("dsh_version"):
        baselines.append("the DSH pin is stated twice and differs")
    launchers = sorted(path.name for path in (tc.root / "tools").glob("*dsh*.py"))
    if launchers != ["launch_dsh.py"]:
        baselines.append(f"alternate launchers: {', '.join(launchers)}")

    problems: list[str] = []
    if uncovered:
        problems.append(f"undeclared rows: {', '.join(uncovered[:4])}")
    if missing:
        problems.append(f"families with no rows: {', '.join(missing)}")
    if short:
        problems.append("; ".join(short[:3]))
    if core_missing:
        problems.append(f"missing core rows: {', '.join(core_missing)}")
    if web_ids and sum(1 for rid in web_ids if rid == "azoth-ui") != 1:
        problems.append("the web hierarchy does not mount exactly one azoth-ui")
    if web_ids and sum(1 for rid in web_ids if rid == "agent-preset-registry") != 1:
        problems.append("the web hierarchy does not mount exactly one preset registry")
    if baselines:
        problems.append("baseline: " + ", ".join(baselines))
    problems.extend(browser_problems)
    if problems:
        return Check("contract", "fail", "; ".join(problems))
    return Check(
        "contract",
        "ok",
        f"{len(emitted)} rows, {len(generated)} generated preset families",
    )


def _probe_provider(args: argparse.Namespace, config: dict[str, Any]) -> Check:
    if args.provider is None:
        return Check("provider", "ok", "none (chosen in the app)")
    meta = config["providers"].get(args.provider)
    if not isinstance(meta, dict):
        return Check("provider", "fail", f"harness.toml has no [providers.{args.provider}]")
    return Check(
        "provider",
        "ok",
        f"{meta['label']} / {args.model} ({meta['provider']})",
    )


def _probe_providers(config: dict[str, Any], home: Path | None = None) -> Check:
    stored = stored_key_refs(home) if home is not None else set()
    seen = []
    for slug, meta in config["providers"].items():
        key_env = str(meta["api_key_env"])
        yes = os.environ.get(key_env) or key_env in stored
        seen.append(f"{slug}={'set' if yes else 'no key'}")
    return Check("providers", "ok", ", ".join(seen))


def _probe_key(args: argparse.Namespace, config: dict[str, Any], home: Path | None = None) -> Check:
    stored = stored_key_refs(home) if home is not None else set()
    if args.base_url:
        key_env = args.api_key_env or "AZOTH_DSH_API_KEY"
        if os.environ.get(key_env) or key_env in stored:
            return Check("api-key", "ok", f"{key_env} is set")
        return Check("api-key", "warn", f"{key_env} is not set (only needed by the gateway)")
    meta = config["providers"].get(args.provider)
    if not isinstance(meta, dict):
        available = available_providers(config, home)
        if available:
            return Check("api-key", "ok", f"set for {', '.join(available)}; chosen in the app")
        return Check("api-key", "warn", "no provider key is set; the app will ask on start")
    key_env = args.api_key_env or str(meta["api_key_env"])
    if os.environ.get(key_env) or key_env in stored:
        return Check("api-key", "ok", f"{key_env} is set")
    return Check("api-key", "warn", f"{key_env} is not set; save a key in DSH or let the app ask")


def run_checks(args: argparse.Namespace, config: dict[str, Any]) -> list[Check]:
    tc = resolve(args, config, require_dsh=False)
    study = _study(config, args.study)
    with tempfile.TemporaryDirectory(prefix="azoth-dsh-check-") as home:
        env = child_env(args, tc.root, dsh_home=Path(home))
        checks: list[Check] = []
        root = tc.root
        missing = [
            path
            for path in ("skills.toml", "python/src/azoth", "agents/deepseek", "Cargo.toml")
            if not (root / path).exists()
        ]
        checks.append(
            Check(
                "repo",
                "fail" if missing else "ok",
                f"missing {missing}" if missing else str(root),
            )
        )
        checks.append(_probe_python(args, tc, env))
        checks.append(_probe_dsh(args, tc, env))
        checks.append(_probe_cockpit(args, config, tc))
        if tc.dsh.kind == "npx":
            checks.append(_probe_node(args, tc, config, env))
        checks.append(_probe_azoth(args, tc, env, study))
        flowsheet = _probe_flowsheet(args, tc, env, study)
        if flowsheet is not None:
            checks.append(flowsheet)
        mcp = _probe_mcp(args, tc, env)
        if mcp is not None:
            checks.append(mcp)
        checks.append(_probe_bridge(args, tc, env))
        checks.append(_probe_agent_index(args, tc, env))
        checks.append(_probe_plugin(args, tc, env))
        checks.append(_probe_workspaces(tc, config))
        checks.append(_probe_brand(tc, config))
        checks.append(_probe_workspace(args, tc))
        preset = _probe_preset(args, tc, config)
        if preset is not None:
            checks.append(preset)
        ui = _probe_ui(args, tc)
        if ui is not None:
            checks.append(ui)
        checks.append(_probe_docs(tc, config))
        checks.append(_probe_contract(args, tc, config))
        checks.append(_probe_provider(args, config))
        checks.append(_probe_providers(config, tc.dsh_home))
        status, detail = skills_report(args, config, tc.dsh_home)
        checks.append(Check("skills", status, detail))
        checks.append(_probe_key(args, config, tc.dsh_home))
        return checks


# ---------------------------------------------------------------------------------------
# launch


def _task(args: argparse.Namespace) -> str:
    words = list(args.task)
    if words == ["-"]:
        return sys.stdin.read()
    return " ".join(words).strip()


def _launch_argv(
    args: argparse.Namespace, tc: Toolchain, patch: Path, *, task: str | None = None
) -> list[str]:
    argv = [*tc.dsh.argv, "--profile", args.mode, "--patch", str(patch)]
    if args.mode == "web":
        if args.port:
            argv.extend(["--port", str(args.port)])
        if args.no_open:
            argv.append("--no-open")
        if args.host:
            argv.extend(["--host", args.host])
    else:
        if task is None:
            task = _task(args)
        if args.json:
            argv.append("--json")
        if args.session_id:
            argv.extend(["--session-id", args.session_id])
        argv.append(task)
    return argv


def _launch(args: argparse.Namespace, config: dict[str, Any]) -> int:
    if args.permission_mode is None:
        raise SystemExit("launch_dsh: choose --permission-mode read-only or workspace-write")
    tc = resolve(args, config)
    ensure_ui_host(args, config, tc)
    warning = key_warning(args, config, tc.dsh_home)
    if warning:
        print(f"launch_dsh: {warning}", file=sys.stderr)
    study = _study(config, args.study)
    if study is not None and study.get("requires_flowsheet") is True and not args.flowsheet:
        raise SystemExit(f"launch_dsh: --study {args.study} needs --flowsheet")
    target = workspace_path(args)
    try:
        workspace = ensure_workspace(tc.root, tc.dsh_home, write=True, workspace=target)
        if target is not None:
            ensure_workspace(tc.root, tc.dsh_home, write=True)
    except WorkspaceError as exc:
        raise SystemExit(f"launch_dsh: cannot pin the workspace: {exc}") from exc
    if workspace.changed:
        print(f"launch_dsh: {workspace.detail}")
    task = _task(args) if args.mode == "headless" else None
    if args.mode == "headless" and not task:
        raise SystemExit("launch_dsh: headless mode needs a task")
    written = export_skills_for_launch(args, config, tc.dsh_home)
    if written:
        print(
            f"launch_dsh: exported {written} skill(s) to "
            f"{tc.root / '.dsh' / 'skills'} and {tc.dsh_home / 'skills'}"
        )
    scoped = export_agent_skills_for_launch(args, config)
    if scoped:
        print(
            f"launch_dsh: wrote {scoped} scoped skill file(s) to "
            f"{_agent_skill_root(Path(args.root).resolve())}"
        )

    patch_dir = tc.root / ".dsh" / "patches"
    patch_dir.mkdir(parents=True, exist_ok=True)
    patch = patch_dir / f"azoth-{args.mode}.yml"
    patch.write_text(render_yaml(build_overlay(args, tc, config)), encoding="utf-8")

    argv = _launch_argv(args, tc, patch, task=task)
    env = child_env(args, tc.root, dsh_home=tc.dsh_home)
    if args.verbose:
        print("launch_dsh:", " ".join(argv))
        for note in tc.notes:
            print("launch_dsh: note:", note)
    try:
        return subprocess.run(argv, env=env, check=False).returncode or 0
    except FileNotFoundError as exc:
        raise SystemExit(f"launch_dsh: {exc}") from exc


# ---------------------------------------------------------------------------------------
# CLI


def parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("mode", nargs="?", choices=("web", "headless", "check"), default="web")
    p.add_argument("task", nargs="*", help="headless task; `-` reads stdin")
    p.add_argument("--check", action="store_true", help="probe without launching")
    p.add_argument("--headless", action="store_true", help="headless one-shot")
    p.add_argument("--web", action="store_true", help="interactive web UI")
    p.add_argument("--flowsheet")
    p.add_argument("--no-flowsheet", action="store_true")
    p.add_argument("--no-run", action="store_true")
    p.add_argument("--palette", default=str(ROOT / "specs" / "unit_ops"))
    p.add_argument("--require-flowsheet", action="store_true")
    p.add_argument("--root", default=str(ROOT))
    p.add_argument("--dsh")
    p.add_argument("--no-npx", action="store_true")
    p.add_argument(
        "--no-ui",
        action="store_true",
        help=(
            "launch the web profile without the Azoth cockpit "
            "(the runtime gets no view-slot plugin)"
        ),
    )
    p.add_argument(
        "--verify-ui",
        action="store_true",
        help="boot the harness and assert the Project tab renders in a real session",
    )
    p.add_argument("--python")
    p.add_argument("--azoth-bin")
    p.add_argument("--node")
    p.add_argument("--dsh-home")
    p.add_argument("--workspace", help="workspace to open; created when absent")
    p.add_argument(
        "--provider",
        choices=("deepseek", "openai", "anthropic", "kimi", "minimax"),
        default=None,
        help=(
            "headless provider route and model default; a web launch starts with no "
            "default and the setup dialog chooses the provider"
        ),
    )
    p.add_argument("--model")
    p.add_argument("--base-url")
    p.add_argument(
        "--api", choices=("openai-completions", "openai-responses"), default="openai-completions"
    )
    p.add_argument("--api-key-env")
    p.add_argument("--reasoning-effort", choices=("off", "low", "high", "max"))
    p.add_argument("--persona", choices=("engineer", "software"), default="engineer")
    p.add_argument("--study", default="none")
    p.add_argument(
        "--max-agents",
        type=int,
        default=None,
        help="live children in the hierarchy's pool (default from [hierarchy])",
    )
    p.add_argument(
        "--no-team",
        "--solo",
        dest="no_team",
        action="store_true",
        help="engineer presets instead of the planner hierarchy",
    )
    p.add_argument("--skills", choices=("full", "hazop", "intake", "none"), default="full")
    p.add_argument("--permission-mode", choices=("read-only", "workspace-write"), default=None)
    p.add_argument(
        "--allow-external-compute",
        action="store_true",
        help="approve external bash calculations at launch instead of prompting per permit",
    )
    p.add_argument("--port", type=int)
    p.add_argument("--no-open", action="store_true")
    p.add_argument("--host")
    p.add_argument("--allow-remote", action="store_true")
    p.add_argument("--session-id")
    p.add_argument("--json", action="store_true")
    p.add_argument("--print-config", action="store_true")
    p.add_argument("--dry-run", action="store_true")
    p.add_argument("--verbose", action="store_true")
    p.add_argument("--timeout", type=float, default=15.0)
    return p


def _argv_with_mode(argv: list[str]) -> list[str]:
    """Let `--headless "task"` mean `headless "task"`, not a task parsed as the mode."""
    words = list(argv)
    bare = [word for word in words if not word.startswith("-")]
    for flag, mode in (("--headless", "headless"), ("--web", "web"), ("--check", "check")):
        if flag in words and (not bare or bare[0] not in ("web", "headless", "check")):
            words.insert(0, mode)
            break
    return words


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_intermixed_args(_argv_with_mode(sys.argv[1:] if argv is None else argv))
    if args.check:
        args.mode = "check"
    if args.headless:
        args.mode = "headless"
    if args.web:
        args.mode = "web"
    if args.study != "none" and args.mode == "headless":
        raise SystemExit(
            f"launch_dsh: --study {args.study} needs the web profile; the headless one-shot "
            "composes no preset roster"
        )
    if args.host and not args.allow_remote and args.host not in ("127.0.0.1", "localhost"):
        raise SystemExit("launch_dsh: --host needs --allow-remote; the default is loopback")
    args.root = str(Path(args.root).resolve())
    config_path = Path(args.root) / "agents" / "deepseek" / "harness.toml"
    if not config_path.is_file():
        raise SystemExit(f"launch_dsh: {config_path} does not exist")
    config = tomllib.loads(config_path.read_text(encoding="utf-8"))
    study = _study(config, args.study)
    if args.persona != "engineer" and study is not None:
        raise SystemExit("launch_dsh: --study needs the engineer persona")
    roster = _roster_active(args, config, study, args.mode)
    if roster:
        _hierarchy_plan(args, config)
        if args.skills != "full":
            raise SystemExit(
                "launch_dsh: the preset roster scopes one specialist per catalog skill "
                "and needs --skills full"
            )
    elif args.max_agents is not None:
        raise SystemExit(
            "launch_dsh: --max-agents needs the preset roster (engineer persona and the "
            "enabled hierarchy)"
        )
    if args.persona == "engineer" and (args.mode in ("web", "check") or study is None):
        _expert_plan(args, config)
    if args.skills not in ("full", "none") and args.skills not in config.get("skills", {}):
        raise SystemExit(f"launch_dsh: harness.toml has no [skills.{args.skills}]")
    if args.model is not None and args.provider is None and not args.base_url:
        raise SystemExit("launch_dsh: --model needs --provider")
    if args.provider is not None:
        provider_meta = config["providers"].get(args.provider)
        if not isinstance(provider_meta, dict):
            raise SystemExit(f"launch_dsh: harness.toml has no [providers.{args.provider}]")
        if args.model is None:
            args.model = str(provider_meta["default_model"])
    if args.base_url and args.model is None:
        raise SystemExit("launch_dsh: --base-url needs --model (the gateway model id)")
    inspecting = args.mode == "check" or args.print_config or args.dry_run
    if args.mode == "headless" and not args.base_url and not inspecting:
        if args.provider is None:
            raise SystemExit(
                "launch_dsh: --provider is required for a headless launch "
                "(deepseek, openai, anthropic, kimi or minimax)"
            )
        key_env = args.api_key_env or str(config["providers"][args.provider]["api_key_env"])
        stored = stored_key_refs(dsh_home(args, Path(args.root)))
        if not os.environ.get(key_env) and key_env not in stored:
            raise SystemExit(
                f"launch_dsh: {key_env} is not set for --provider {args.provider}; save a "
                "key in DSH Settings -> Models or export it"
            )
    if args.flowsheet and args.no_flowsheet:
        raise SystemExit("launch_dsh: --flowsheet and --no-flowsheet are mutually exclusive")
    if args.flowsheet is None and not args.no_flowsheet:
        demo = Path(args.root) / "specs" / "flowsheets" / "demo.toml"
        if demo.is_file():
            args.flowsheet = str(demo)

    if args.verify_ui:
        script = Path(args.root) / "tools" / "verify_dsh_ui.py"
        argv = [sys.executable, str(script)]
        if args.dsh:
            argv.extend(["--dsh", args.dsh])
        if args.no_npx:
            argv.append("--no-npx")
        return subprocess.run(argv, check=False).returncode

    if args.mode == "check" or args.print_config or args.dry_run:
        if args.mode == "check":
            checks = run_checks(args, config)
            if args.json:
                print(
                    json.dumps(
                        {
                            "schema": SCHEMA,
                            "ok": all(check.status != "fail" for check in checks),
                            "checks": [check.__dict__ for check in checks],
                        },
                        indent=2,
                    )
                )
            else:
                for check in checks:
                    print(f"{check.status:4} {check.name:10} {check.detail}")
            return 1 if any(check.status == "fail" for check in checks) else 0
        tc = resolve(args, config, require_dsh=False)
        overlay = render_yaml(build_overlay(args, tc, config))
        print(overlay)
        if args.dry_run:
            patch = Path(args.root) / ".dsh" / "patches" / f"azoth-{args.mode}.yml"
            print("# " + " ".join(_launch_argv(args, tc, patch)))
            for check in run_checks(args, config):
                print(f"# {check.status:4} {check.name:10} {check.detail}")
        return 0

    return _launch(args, config)


if __name__ == "__main__":
    raise SystemExit(main())
