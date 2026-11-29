#!/usr/bin/env python3
"""Launch DeepSeek Harness with azoth's skills, tools and HAZOP team.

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
import getpass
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
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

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
    found = _which("dsh")
    if found:
        return Command((str(found),))
    sdk = _sdk_binary()
    if sdk:
        return Command((str(sdk),))
    if args.no_npx:
        return None
    npx = _which("npx")
    if npx:
        version = str(config["harness"]["dsh_version"])
        return Command((str(npx), "--yes", f"@deepseek-ai/dsh@{version}"), kind="npx")
    return None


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
    args: argparse.Namespace,
    root: Path,
    *,
    dsh_home: Path | None = None,
    session_key: tuple[str, str] | None = None,
) -> dict[str, str]:
    env = os.environ.copy()
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    source = str(root / "python" / "src")
    parts = [source, env.get("PYTHONPATH", "")]
    env["PYTHONPATH"] = os.pathsep.join(part for part in parts if part)
    env["DSH_PERMISSION_MODE"] = args.permission_mode or "read-only"
    if dsh_home is not None:
        env["DSH_HOME"] = str(dsh_home)
    if session_key is not None:
        env[session_key[0]] = session_key[1]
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


@dataclass(frozen=True)
class KeyStatus:
    """Whether one provider's key is exported and/or stored in DSH."""

    exported: bool = False
    stored: bool = False

    @property
    def available(self) -> bool:
        return self.exported or self.stored


def key_status(config: dict[str, Any], home: Path | None = None) -> dict[str, KeyStatus]:
    """Provider slug -> where its `api_key_env` is set, in `harness.toml` order."""
    providers = config.get("providers", {})
    if not isinstance(providers, dict):
        return {}
    stored = stored_key_refs(home) if home is not None else set()
    statuses: dict[str, KeyStatus] = {}
    for slug, meta in providers.items():
        if not isinstance(meta, dict):
            continue
        key_env = str(meta.get("api_key_env", ""))
        statuses[str(slug)] = KeyStatus(
            exported=bool(key_env and os.environ.get(key_env)),
            stored=bool(key_env and key_env in stored),
        )
    return statuses


def key_present(env_name: str, home: Path | None = None) -> bool:
    """True when `env_name` is exported or one of the stored credential refs."""
    if env_name and os.environ.get(env_name):
        return True
    return bool(home is not None and env_name in stored_key_refs(home))


def available_providers(config: dict[str, Any], home: Path | None = None) -> list[str]:
    """Provider slugs whose key is exported or stored, in `harness.toml` order."""
    return [slug for slug, status in key_status(config, home).items() if status.available]


def provider_key_env(args: argparse.Namespace, config: dict[str, Any]) -> str:
    """The key variable the selected route reads; the gateway has its own."""
    if args.base_url:
        return args.api_key_env or "AZOTH_DSH_API_KEY"
    if args.api_key_env:
        return str(args.api_key_env)
    meta = config.get("providers", {}).get(args.provider)
    return str(meta["api_key_env"]) if isinstance(meta, dict) else "DEEPSEEK_API_KEY"


def route_key_env(args: argparse.Namespace, slug: str, meta: dict[str, Any]) -> str:
    """One route's key variable; `--api-key-env` applies only to the selected slug."""
    if args.provider == slug and args.api_key_env:
        return str(args.api_key_env)
    return str(meta["api_key_env"])


def gateway_model_provider(config: dict[str, Any], home: Path | None = None) -> str:
    """The first keyed provider, used only for a `--base-url` model-id fallback."""
    available = available_providers(config, home)
    return available[0] if available else "deepseek"


def is_inspection(args: argparse.Namespace) -> bool:
    """`--check`, `--dry-run` and `--print-config` never read stdin."""
    return args.mode == "check" or args.print_config or args.dry_run


def interactive_web(args: argparse.Namespace) -> bool:
    """A prompt is owed only by a web launch attached to a terminal."""
    return args.mode == "web" and sys.stdin.isatty() and sys.stderr.isatty()


def _key_status_text(status: KeyStatus) -> str:
    if status.exported and status.stored:
        return "key exported and stored"
    if status.exported:
        return "key exported"
    if status.stored:
        return "key stored in DSH"
    return "no key"


def prompt_provider(
    config: dict[str, Any],
    statuses: dict[str, KeyStatus],
    *,
    reader: Callable[[str], str] = input,
    writer: Callable[[str], None] = sys.stderr.write,
) -> str:
    """Ask which of the five providers this launch should default to."""
    providers = list(config.get("providers", {}).items())
    if not providers:
        raise SystemExit("launch_dsh: harness.toml declares no [providers.*]")
    writer("Choose a model provider:\n")
    for index, (slug, meta) in enumerate(providers, start=1):
        env = str(meta.get("api_key_env", ""))
        writer(
            f"  {index}) {meta.get('label', slug)} [{slug}] "
            f"({env}: {_key_status_text(statuses.get(slug, KeyStatus()))})\n"
        )
    default = "deepseek" if any(slug == "deepseek" for slug, _ in providers) else providers[0][0]
    prompt = (
        f"Provider [1-{len(providers)}] "
        f"(Enter for {config['providers'][default].get('label', default)}): "
    )
    while True:
        try:
            answer = reader(prompt)
        except (EOFError, KeyboardInterrupt):
            raise SystemExit(
                "launch_dsh: no provider chosen; pass --provider deepseek, openai, "
                "anthropic, kimi or minimax"
            ) from None
        answer = answer.strip()
        if not answer:
            return default
        try:
            choice = int(answer)
        except ValueError:
            writer(f"launch_dsh: {answer!r} is not a number\n")
            continue
        if 1 <= choice <= len(providers):
            return providers[choice - 1][0]
        writer(f"launch_dsh: choose 1..{len(providers)}\n")


def select_provider(
    args: argparse.Namespace,
    config: dict[str, Any],
    home: Path | None,
    *,
    interactive: bool,
    reader: Callable[[str], str] = input,
    writer: Callable[[str], None] = sys.stderr.write,
) -> str:
    """Resolve `--provider` without ever letting an ambient key choose it."""
    if args.provider is not None:
        return str(args.provider)
    if is_inspection(args):
        return "deepseek"
    if not interactive:
        raise SystemExit(
            "launch_dsh: --provider is required for a non-interactive launch; choose "
            "deepseek, openai, anthropic, kimi or minimax"
        )
    return prompt_provider(config, key_status(config, home), reader=reader, writer=writer)


def prompt_api_key(
    meta: dict[str, Any],
    env_name: str,
    *,
    ask: Callable[[str], str] = getpass.getpass,
) -> str | None:
    """Ask for one masked key; blank means "save it later in DSH Settings"."""
    label = meta.get("label", "the selected provider")
    try:
        value = ask(
            f"{label} API key ({env_name}); leave blank to set it later in Settings -> Models: "
        )
    except (EOFError, KeyboardInterrupt):
        return None
    value = (value or "").strip()
    return value or None


def ensure_credential(
    args: argparse.Namespace,
    config: dict[str, Any],
    home: Path | None,
    *,
    interactive: bool,
    ask: Callable[[str], str] = getpass.getpass,
) -> tuple[tuple[str, str] | None, str | None]:
    """Return a session-only `(env, key)` and/or the warning a launch owes."""
    if args.base_url:
        return None, key_warning(args, config, home)
    meta = config.get("providers", {}).get(args.provider)
    if not isinstance(meta, dict):
        raise SystemExit(f"launch_dsh: harness.toml has no [providers.{args.provider}]")
    env_name = provider_key_env(args, config)
    if key_present(env_name, home):
        return None, None
    if not interactive:
        raise SystemExit(
            f"launch_dsh: {env_name} is not set for {meta.get('label', args.provider)}; "
            "export it, save it in DSH Settings -> Models, or use an interactive web "
            "launch to enter it"
        )
    value = prompt_api_key(meta, env_name, ask=ask)
    if value is not None:
        return (env_name, value), None
    return None, key_warning(args, config, home)


def key_warning(
    args: argparse.Namespace, config: dict[str, Any], home: Path | None = None
) -> str | None:
    """The one warning a launch owes when its selected route has no credential."""
    key_env = provider_key_env(args, config)
    if key_present(key_env, home):
        return None
    return f"{key_env} is not set; save a key in DSH Settings -> Models or export it"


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
# the overlay


def _plugin_config(tc: Toolchain, config: dict[str, Any]) -> dict[str, Any]:
    return {
        "python": str(tc.python),
        "pythonpath": [str(tc.root / "python" / "src")],
        "cwd": str(tc.root),
        "timeoutMs": int(config["plugin"]["timeout_ms"]),
        "maxOutputBytes": int(config["plugin"]["max_output_bytes"]),
        "requireDossier": bool(config["plugin"].get("require_dossier", False)),
    }


def _plan_config(
    tc: Toolchain, config: dict[str, Any], args: argparse.Namespace, mode: str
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
    return {
        "policy": prompt.read_text(encoding="utf-8").strip(),
        "requirePlanAfter": int(plan.get("require_plan_after", 1)),
        "minimumCandidates": int(plan.get("minimum_candidates", 2)),
        "reviewAfterCalcs": int(plan.get("review_after_calcs", 6)),
        "hardWarningCodes": list(plan.get("hard_warning_codes", [])),
        "warningCategories": {str(code): str(category) for code, category in categories.items()},
        "resolveRequiresCleanCalc": bool(plan.get("resolve_requires_clean_calc", False)),
        "externalCompute": external,
        "gateSanctionedBridge": bool(plan.get("gate_sanctioned_bridge", True)),
        "reviewAfterMinutes": int(plan.get("review_after_minutes", 30)),
        "failureTripAfter": int(plan.get("failure_trip_after", 3)),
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
    return {
        "id": "persona",
        "name": "@deepseek-ai/dsh-persona",
        "config": {"prefix": prompt.read_text(encoding="utf-8").rstrip("\n"), "suffix": ""},
    }


def _role_plugins() -> list[dict[str, Any]]:
    return [
        {
            "id": "agent-instructions",
            "name": "@deepseek-ai/dsh-agent-instructions",
            "config": {"maxBytes": 65536},
        },
        {
            "id": "skill-filesystem",
            "name": "@deepseek-ai/dsh-skill-filesystem",
            "config": {"includeDefaultRoots": True},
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
        {"id": "tool-bash", "name": "@deepseek-ai/dsh-tool-bash"},
        {
            "id": "tool-todo",
            "name": "@deepseek-ai/dsh-tool-todo",
            "config": {"allowParallelInProgress": True},
        },
    ]


def _engineer_plugins(args: argparse.Namespace, config: dict[str, Any]) -> list[dict[str, Any]]:
    meta = config["presets"]["engineer"]
    prompt = Path(args.root).resolve() / "agents" / "deepseek" / str(meta["prompt"])
    plugins = _role_plugins()
    plugins.insert(1, {"id": "time-context", "name": "@deepseek-ai/dsh-time-context"})
    plugins.append({"id": "tool-ask-user", "name": "@deepseek-ai/dsh-tool-ask-user"})
    if bool((config.get("plan") or {}).get("job_tools", True)):
        plugins.append({"id": "tool-jobs", "name": "@deepseek-ai/dsh-tool-jobs"})
    plugins.append(
        {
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
    )
    return [_persona(prompt), *plugins]


def _engineer_preset(args: argparse.Namespace, config: dict[str, Any]) -> dict[str, Any]:
    meta = config["presets"]["engineer"]
    return {
        "id": f"preset-{meta['id']}",
        "name": "@deepseek-ai/dsh-agent-preset",
        "config": {
            "id": str(meta["id"]),
            "order": int(meta["order"]),
            "plugins": _engineer_plugins(args, config),
        },
    }


def _presets(
    args: argparse.Namespace, config: dict[str, Any], study: dict[str, Any]
) -> list[dict[str, Any]]:
    roles = config["presets"]
    slugs = [str(slug) for slug in study["roles"]]
    root = str(study["root"])
    root_id = str(roles[root]["id"])
    member_ids = [str(roles[slug]["id"]) for slug in slugs if slug != root]
    rows: list[dict[str, Any]] = []
    for slug in slugs:
        meta = roles.get(slug)
        if not isinstance(meta, dict) or not meta.get("id") or not meta.get("prompt"):
            raise SystemExit(f"launch_dsh: [presets.{slug}] is not a preset")
        prompt = Path(args.root).resolve() / "agents" / "deepseek" / str(meta["prompt"])
        plugins = [_persona(prompt), *_role_plugins()]
        if str(meta["id"]) == root_id:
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
            if study.get("root_asks_user") is True:
                plugins.append({"id": "tool-ask-user", "name": "@deepseek-ai/dsh-tool-ask-user"})
        rows.append(
            {
                "id": f"preset-{meta['id']}",
                "name": "@deepseek-ai/dsh-agent-preset",
                "config": {
                    "id": str(meta["id"]),
                    "order": int(meta["order"]),
                    "plugins": plugins,
                },
            }
        )
    return rows


def build_overlay(
    args: argparse.Namespace, tc: Toolchain, config: dict[str, Any]
) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    inserts: list[dict[str, Any]] = []
    mode = "headless" if args.headless else "web" if args.web else args.mode
    study = _study(config, args.study)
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
    if (
        args.persona == "engineer"
        and study is None
        and bool(plan.get("enabled", True))
        and guard.is_file()
    ):
        inserts.append(
            {
                "id": "azoth-plan",
                "name": str(guard),
                "config": _plan_config(tc, config, args, mode),
            }
        )
    ui = tc.root / "agents" / "deepseek" / "ui" / "index.js"
    if args.persona == "engineer" and study is None and mode == "web" and ui.is_file():
        inserts.append({"id": "azoth-ui", "name": str(ui), "config": {}})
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
        routes = {
            str(meta["provider"]): {
                "displayName": str(meta["label"]),
                "apiKeyEnv": route_key_env(args, str(slug), meta),
                "models": [{"id": str(model)} for model in meta["models"]],
            }
            for slug, meta in providers.items()
            if meta.get("route") == "llm-pi-ai"
        }
        if routes:
            rows.append({"id": "llm-pi-ai", "config": {"providers": routes}})

        deepseek = providers["deepseek"]
        model: dict[str, Any] = {
            "apiKeyEnv": route_key_env(args, "deepseek", deepseek),
            "models": [{"id": str(item)} for item in deepseek["models"]],
        }
        if args.reasoning_effort:
            model["reasoningEffort"] = args.reasoning_effort
        rows.append({"id": "llm-deepseek", "config": model})
        provider = str(providers[args.provider]["provider"])
    rows.append(
        {"id": "agent-default-model", "config": {"provider": provider, "model": args.model}}
    )

    if args.persona == "engineer" and study is None:
        engineer = str(config["presets"]["engineer"]["id"])
        if mode == "web":
            rows.append({"id": "agent-preset-registry", "config": {"default": engineer}})
            rows.append({"insert": [_engineer_preset(args, config)]})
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

    if study is not None:
        root = str(config["presets"][str(study["root"])]["id"])
        rows.append(
            {
                "id": "agent-team",
                "config": {
                    "maxTasks": int(config["harness"]["max_tasks"]),
                    "defaultEnabled": True,
                },
            }
        )
        presets = _presets(args, config, study)
        if mode == "web":
            rows.append({"id": "agent-preset-registry", "config": {"default": root}})
            rows.append({"insert": presets})
        else:
            rows.append(
                {
                    "insert": [
                        {
                            "id": "agent-preset-registry",
                            "name": "@deepseek-ai/dsh-agent-preset-registry",
                            "config": {"default": root},
                        },
                        *presets,
                    ]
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
    if not files:
        return "ok", "skill export disabled"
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
    if workspace.status == "fail":
        return "fail", f"{len(files)} skills exported, but {workspace.detail}"
    if workspace.status == "warn":
        return "warn", f"{len(files)} skills exported; {workspace.detail}"
    return "ok", f"{len(files)} skills in {workspace.detail}"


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
    sources = [index, bridge]
    if guard.is_file():
        sources.append(guard)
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
    detail = f"{index.name}, guard.js{suffix}" if guard.is_file() else f"{index.name}{suffix}"
    return Check("plugin", "ok", detail)


def _probe_workspace(args: argparse.Namespace, tc: Toolchain) -> Check:
    report = ensure_workspace(tc.root, tc.dsh_home, write=False, workspace=workspace_path(args))
    return Check("workspace", report.status, report.detail)


def _probe_preset(args: argparse.Namespace, tc: Toolchain, config: dict[str, Any]) -> Check | None:
    study = _study(config, args.study)
    if study is not None:
        roles = config.get("presets", {})
        if not isinstance(roles, dict):
            return Check("preset", "fail", "harness.toml's [presets] is not a table")
        missing: list[str] = []
        ids: list[str] = []
        for slug in study.get("roles", ()):
            meta = roles.get(slug)
            if not isinstance(meta, dict) or not meta.get("id") or not meta.get("prompt"):
                missing.append(str(slug))
                continue
            prompt = tc.root / "agents" / "deepseek" / str(meta["prompt"])
            if not prompt.is_file() or not prompt.read_text(encoding="utf-8").strip():
                missing.append(str(slug))
                continue
            ids.append(str(meta["id"]))
        if missing:
            return Check("preset", "fail", f"missing or empty prompts for {missing}")
        return Check("preset", "ok", f"{len(ids)} presets ({', '.join(ids)})")
    if args.persona != "engineer":
        return None
    meta = config["presets"].get("engineer")
    if not isinstance(meta, dict) or not meta.get("id") or not meta.get("prompt"):
        return Check("preset", "fail", "harness.toml has no [presets.engineer]")
    prompt = tc.root / "agents" / "deepseek" / str(meta["prompt"])
    if not prompt.is_file() or not prompt.read_text(encoding="utf-8").strip():
        return Check("preset", "fail", f"{prompt} is missing or empty")
    return Check("preset", "ok", f"{meta['id']} ({prompt.name})")


def _probe_ui(args: argparse.Namespace, tc: Toolchain) -> Check | None:
    if args.persona != "engineer" or args.study != "none" or args.mode not in ("web", "check"):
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


def _probe_provider(args: argparse.Namespace, config: dict[str, Any]) -> Check:
    meta = config["providers"].get(args.provider)
    if not isinstance(meta, dict):
        return Check("provider", "fail", f"harness.toml has no [providers.{args.provider}]")
    return Check(
        "provider",
        "ok",
        f"{meta['label']} / {args.model} ({meta['provider']})",
    )


def _probe_providers(config: dict[str, Any], home: Path | None = None) -> Check:
    statuses = key_status(config, home)
    seen = []
    for slug, meta in config["providers"].items():
        key_env = str(meta["api_key_env"])
        status = statuses.get(str(slug), KeyStatus())
        seen.append(f"{slug}={_key_status_text(status)} ({key_env})")
    return Check("providers", "ok", ", ".join(seen))


def _probe_key(args: argparse.Namespace, config: dict[str, Any], home: Path | None = None) -> Check:
    key_env = provider_key_env(args, config)
    if key_present(key_env, home):
        return Check("api-key", "ok", f"{key_env} is set")
    if args.base_url:
        return Check("api-key", "warn", f"{key_env} is not set (only needed by the gateway)")
    return Check("api-key", "warn", f"{key_env} is not set; save a key in DSH or export it")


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
        checks.append(_probe_plugin(args, tc, env))
        checks.append(_probe_workspace(args, tc))
        preset = _probe_preset(args, tc, config)
        if preset is not None:
            checks.append(preset)
        ui = _probe_ui(args, tc)
        if ui is not None:
            checks.append(ui)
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
    tc = resolve(args, config)
    if args.base_url:
        session_key = None
        warning = key_warning(args, config, tc.dsh_home)
    else:
        session_key, warning = ensure_credential(
            args,
            config,
            tc.dsh_home,
            interactive=interactive_web(args),
        )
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

    patch_dir = tc.root / ".dsh" / "patches"
    patch_dir.mkdir(parents=True, exist_ok=True)
    patch = patch_dir / f"azoth-{args.mode}.yml"
    patch.write_text(render_yaml(build_overlay(args, tc, config)), encoding="utf-8")

    argv = _launch_argv(args, tc, patch, task=task)
    env = child_env(args, tc.root, dsh_home=tc.dsh_home, session_key=session_key)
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
            "default model route; omit on an interactive web launch to be asked "
            "(headless/non-interactive launches require it)"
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
    _study(config, args.study)
    if args.skills not in ("full", "none") and args.skills not in config.get("skills", {}):
        raise SystemExit(f"launch_dsh: harness.toml has no [skills.{args.skills}]")
    if (
        args.mode in ("web", "headless")
        and not is_inspection(args)
        and args.permission_mode is None
    ):
        raise SystemExit("launch_dsh: choose --permission-mode read-only or workspace-write")
    home = dsh_home(args, Path(args.root))
    if args.base_url:
        args.provider = args.provider or gateway_model_provider(config, home)
    else:
        args.provider = select_provider(
            args,
            config,
            home,
            interactive=False if is_inspection(args) else interactive_web(args),
        )
    provider_meta = config["providers"].get(args.provider)
    if not isinstance(provider_meta, dict):
        raise SystemExit(f"launch_dsh: harness.toml has no [providers.{args.provider}]")
    if args.model is None:
        args.model = str(provider_meta["default_model"])
    if args.flowsheet and args.no_flowsheet:
        raise SystemExit("launch_dsh: --flowsheet and --no-flowsheet are mutually exclusive")
    if args.flowsheet is None and not args.no_flowsheet:
        demo = Path(args.root) / "specs" / "flowsheets" / "demo.toml"
        if demo.is_file():
            args.flowsheet = str(demo)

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
