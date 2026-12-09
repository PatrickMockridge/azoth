# The agentic layer

azoth is a library, and an agent that uses it has to know how — which units, which
calculation ids, what a result's warnings mean, when to reach for a keycard. That
knowledge is written down as **skills**: self-contained specialisms an agent loads when a
task matches, each a `SKILL.md` with runnable examples and tests. [Skills](./skills.md)
is their shape; [the roadmap](./roadmap.md) maps them to the port tranches.

The layer is native to the repository rather than an external project. Skills live under
[`skills/`](../../../skills/README.md), their machine-readable metadata in
[`skills.toml`](../../../skills.toml), and
[`tools/validate_skills.py`](../../../tools/validate_skills.py) holds every skill to the
shape.

The join from a skill to the calculations it covers is generated too:
[`agents/index.toml`](../../../agents/index.toml) lists every id with its purpose,
verification status, group and covering skills, and
[Choosing a calculation](./choosing-a-calculation.md) maps broad situations to families.
[The calculation index](./calculation-index.md) is the readable form of the join.

**Four compositions run.** The default is a planning hierarchy: a planner root maps
each question to one of the group leads, a lead answers a one-skill task itself or
spawns one specialist per catalog skill, and a reviewer checks the assembly; its
definition is [`agents/hierarchy/README.md`](../../../agents/hierarchy/README.md). HAZOP
is a team of four roles (chair, process, safety, scribe) chained through
`guideword → deviation → cause → consequence → safeguard`; its definition is
[`agents/hazop/README.md`](../../../agents/hazop/README.md). Intake is a team of four roles
(clerk, reader, assessor, auditor) chained through
`source → claim → binding → verdict → request`, and its definition is
[`agents/intake/README.md`](../../../agents/intake/README.md). Engineer is a pair — an
originator who plans and calculates and a checker who owns the brief's numbered scope and
signs — chained through `brief → scope → plan → calculate → challenge → sign`; its
definition is [`agents/engineer/README.md`](../../../agents/engineer/README.md). HAZOP,
intake and the pair are exported to `.claude/agents/` and `.opencode/agents/`; the
hierarchy is composed by the launcher as DSH presets. A report, data table or notebook
also passes through three deliverable experts — `azoth-report-editor`,
`azoth-data-scientist` and `azoth-data-visualiser` — spawned by the planner or the paired
checker. The formal statement of a team as a composition of role-processes is
[Orchestration](./orchestration.md).

## Run it

```bash
python tools/launch_dsh.py --check
python tools/launch_dsh.py web --permission-mode read-only
```

The launcher exports the skills to `.dsh/skills/`, pins the checkout as the DSH workspace,
generates the overlay, and mounts the planning hierarchy, the engineer presets, the welcome
card, the calculation plugin and the demo flowsheet. The new-session agent-preset chip
selects the engineer solo or paired per session, and the choice locks after the first turn.
`--check` is the read-only probe; `--max-agents` sets the live pool, `--no-team` chooses
the solo engineer as the web default, `--study hazop` and `--study intake` (web profile)
select the study's four roles as the default in the same roster, and `--persona software`
uses DSH's coding preset. The provider routes declared in `harness.toml` are mounted
for Settings → Models and the selector; a route with no key advertises no models, and no
configured default. A web start with no key points at Settings → Models, and the composer
stays frozen. Once a key resolves, that provider's default model is selected
automatically. `--provider` is the headless route and default; a web launch always starts
with none, and headless requires that provider's key.
[DeepSeek Harness](./harness.md) is the integration contract — terminology, the one-app
invariants, ownership and the plugin manifest, modes and teams, providers, the browser
entry, the tools the model is handed, the bridge's JSON envelopes and the check report —
and [`agents/deepseek/README.md`](../../../agents/deepseek/README.md) is the setup page.
[Running the DeepSeek Harness](../using/deepseek-harness.md) is the task-oriented manual.

## Worked output

[`case-studies/`](../../../case-studies/README.md) collects complete packages produced through
the harness. The first, [`azoth-feed-08`](../../../case-studies/azoth-feed-08/README.md), is the
notebook-08 FEED follow-on: equipment, materials, manhours, cost, a DEXPI PFD, reports, a project
plan and an independent HAZOP close-out. The second,
[`azoth-feed-09`](../../../case-studies/azoth-feed-09/README.md), is the notebook-09 blue-hydrogen
FEED follow-on with a solved 111.30 MW SMR + CCS basis and an independent 10-node HAZOP.

The distribution name `azoth-engine` is on PyPI; the launcher and the skills are
repository features, because `tools/launch_dsh.py` is a repository tool. The
`agent` extra supplies the SDK's bundled runtime when `dsh` is not on PATH.
