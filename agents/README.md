# Agents

The orchestration layer: skills combined into agents, and agents composed into teams.

## What this is

- A **skill** is a self-contained specialism an agent loads when a task matches. Each
  is one `SKILL.md` — the same convention Claude Code and OpenCode use — plus runnable
  examples and tests. They live under [`skills/`](../skills/README.md); machine metadata
  lives in `skills.toml`, validated by `tools/validate_skills.py`.
- An **agent** is an orchestrator that chains skills and carries no engineering method
  of its own; the method lives in a skill.
- A **team** is a composition of role-processes over message channels. The formal
  statement is [`docs/src/agentic/orchestration.md`](../docs/src/agentic/orchestration.md):
  a role is a named process, a team its parallel composition.

Four compositions run today. The default is a **planning hierarchy** — a planner root,
eight group leads, one specialist per catalog skill and a reviewer — whose definition is
[`agents/hierarchy/README.md`](hierarchy/README.md). **HAZOP** — four roles, chair,
process, safety and scribe — runs over the pipeline
`guideword → deviation → cause → consequence → safeguard`; its definition is
[`agents/hazop/README.md`](hazop/README.md). **Intake** — four roles, clerk, reader,
assessor and auditor — runs over `source → claim → binding → verdict → request`, checking
the supplied evidence before a calculation; its definition is
[`agents/intake/README.md`](intake/README.md). **Engineer** — a paired originator and
checker over `brief → scope → plan → calculate → challenge → sign`; the checker owns the
brief's numbered scope and the second signature, and its definition is
[`agents/engineer/README.md`](engineer/README.md).

A report, or a deliverable that carries a chart, data table or notebook, passes through
three leaf experts before it is issued: `azoth-report-editor`, `azoth-data-scientist` and
`azoth-data-visualiser`. The planner hierarchy and the paired engineer composition both
spawn them; they return numbered findings and the drafting agent applies them. The list is
`[deliverables] experts` in
[`agents/deepseek/harness.toml`](deepseek/harness.toml).

Skills also declare what they may read and change in `skills.toml`; no declaration means
no write or network access. A skill that reads supplied documents returns structured
evidence and cannot also write, while a writing skill acts on that structure rather than the
raw input. The host grants the narrower of the request and the session mode. The shared
authority rule is [`policy/evidence.md`](policy/evidence.md); the full rule is in
[Skills](../docs/src/agentic/skills.md).

## Use the skills

The skills are plain `SKILL.md` files, so Claude Code or OpenCode can load them
directly — point the tool at `skills/`, or copy the ones you want. No export is needed
for that path.

The join from a skill to the calculations it covers is generated:
[`agents/index.toml`](index.toml) lists every id with its purpose, verification status,
owning group and covering skills, and
[`docs/src/agentic/choosing-a-calculation.md`](../docs/src/agentic/choosing-a-calculation.md)
maps broad situations to families. `python tools/gen_agent_index.py --check` keeps both
current.

## Set up the team runtime (DeepSeek Harness)

1. **Prerequisites** — Python 3.12, the checkout, and DeepSeek Harness. `dsh` on
   `PATH` is enough; `pip install '.[agent]'` supplies the SDK and its bundled runtime
   when npm is not the route.
2. **Check the environment** — `python tools/launch_dsh.py --check` probes the Python
   bridge, the azoth CLI and its flowsheet MCP handshake, the Node plugin and welcome UI,
   the exported skills, the DSH workspace, the planner hierarchy, and the model key.
3. **Launch** — `python tools/launch_dsh.py web --permission-mode read-only` starts the
   engineering experience; the launcher exports the skills to `.dsh/skills/`, pins the
   checkout as the workspace, loads the demo flowsheet and writes the overlay itself.

## Run the planning hierarchy

```bash
python tools/launch_dsh.py web --permission-mode read-only
```

This is the default. The planner maps each question to a group lead; a lead answers a
one-skill task itself or spawns one specialist per skill. The live pool is
`--max-agents` (default 64), delegation is two deep, and each specialist sees only its
own skill. `--no-team` chooses the solo engineer as the web default; the roster keeps every
mode. The headless
one-shot mounts the same hierarchy: `preset-root.js` selects the planner at
`agent/created`, and such a session cannot be resumed. The definition is
[`agents/hierarchy/README.md`](hierarchy/README.md).

## Run the HAZOP team

```bash
python tools/launch_dsh.py web --permission-mode read-only --study hazop --flowsheet F
```

`--study hazop` (web profile) enables Agent Teams and the four role presets in
[`agents/deepseek/`](deepseek/README.md); the `azoth-hazop` skill carries the procedure.
The headless one-shot composes no preset roster and refuses the study.
The agent definition is [`agents/hazop/README.md`](hazop/README.md); the formal spec is
[`docs/src/agentic/orchestration.md`](../docs/src/agentic/orchestration.md).

## Run the intake team

```bash
python tools/launch_dsh.py web --permission-mode read-only --study intake
```

`--study intake` enables Agent Teams with the clerk as the root preset and the reader,
assessor and auditor as subagents; `azoth-intake` carries the procedure. It does not need
a flowsheet. The definition is [`agents/intake/README.md`](intake/README.md).

## Run the engineer pair

```bash
python tools/launch_dsh.py web --permission-mode read-only
```

The web app registers the solo `azoth-engineer`, the paired
`azoth-engineer-checker` and its `azoth-engineer-originator` member. The new-session
agent-preset chip selects solo or paired per session; the choice locks after the first
turn, and solo is the default. The headless one-shot composes no preset roster and runs
solo only. The checker owns the brief's numbered scope and signs the deliverable; the
originator owns the plan and the calculations. The `azoth-plan` guard is mounted for both,
and its state is per session. The definition is
[`agents/engineer/README.md`](engineer/README.md).

## Caveats

- DeepSeek Harness is a `0.2` developer preview: compatibility-breaking changes are
  promised. The version is declared in [`deepseek/harness.toml`](deepseek/harness.toml),
  and all DSH-specific configuration is generated by `tools/launch_dsh.py`.
- DeepSeek Harness is MIT; azoth and its launcher/plugin are AGPL-3.0-or-later.
- The team's formal logic is the rho-calculus
  ([`docs/src/calculus/rho.md`](../docs/src/calculus/rho.md)). Barbed *congruence* — the
  context closure of barbed bisimulation — is stated in
  [`docs/src/calculus/barbs.md`](../docs/src/calculus/barbs.md) and not yet proved.
