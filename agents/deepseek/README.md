# Azoth agent app

The engineering entry point for azoth: a launcher, a calculation plugin, a planning guard,
a welcome card, the skill catalog, a default planning hierarchy, a solo or paired engineer
and two studies, HAZOP and intake. The product is **Azoth**; it runs on DeepSeek Harness
(`dsh`), a developer preview from DeepSeek AI built on Cordis, and this directory holds the
Azoth side of it.

The normative contract — terminology, the one-app invariants, ownership, the plugin
manifest, modes and teams, providers, the browser entry, the checks and the change
checklist — is the [integration contract](../../docs/src/agentic/harness.md). This page is
the setup and orientation view; where they differ, the chapter wins. The task-oriented
manual is [Running the Azoth app](../../docs/src/using/deepseek-harness.md). The
machine-readable half is [`plugins.toml`](plugins.toml). The complete calculation index is
[`agents/index.toml`](../index.toml), and the situation map is
[Choosing a calculation](../../docs/src/agentic/choosing-a-calculation.md); the roster and
the index are generated from the same tree, so a lead sees the same groups the index names.

The browser entry adds a **Project** tab: the agent tree, a Gantt of contract phases, the
producer/checker matrix and a challenge composer, with a typed delegation form. It is a
session `conversation.view`, so it appears in a started session's header after the first
turn; `--verify-ui` boots the harness and asserts it renders. The
deliverable workspaces are one registry, [`workspaces.toml`](workspaces.toml), enforced by
the guard at contract and write time and by `azoth.feed package`; the direct commands are
[`plugin/delegate.js`](plugin/delegate.js) (`/azoth-delegate`, `/azoth-study`). The brand is
Azoth; DeepSeek Harness is the runtime.

## Run it

```bash
python tools/launch_dsh.py --check
python tools/launch_dsh.py web --permission-mode read-only
python tools/launch_dsh.py web --permission-mode read-only --max-agents 8
python tools/launch_dsh.py web --permission-mode read-only --no-team
# choose Engineer — paired in the DSH preset chip; the session panel explains each mode
python tools/launch_dsh.py web --permission-mode read-only --provider openai --model gpt-5.5
python tools/launch_dsh.py headless --permission-mode read-only "Size a pump for 100 m³/h"
python tools/launch_dsh.py web --permission-mode read-only --study hazop --flowsheet F
```

`--check` is read-only. It probes the Python bridge, the `azoth` CLI and the flowsheet MCP
handshake, the Node plugin and browser entry, the exported skill hashes, the DSH workspace,
the one preset roster and its modes, the selected provider, which provider keys are set, and
the contract: every emitted row declared, one browser entry and registry, one provider
source, browser copy covering every session root, the pinned runtime and no DOM selector.
`--print-config` prints the
generated overlay; `--dry-run` adds the exact argv. A real launch exports the skills to
`.dsh/skills/` and `$DSH_HOME/skills`, writes the overlay to
`.dsh/patches/azoth-<mode>.yml`, registers the checkout (or `--workspace PATH`, created
when absent) without reordering the store, and starts the shipped `web` or `headless`
profile with `--patch`.

Defaults: no model on a web launch. On first run azoth's provider modal offers the
providers declared in `[providers]`; the endpoint comes from the provider's DSH catalog,
and later profile or model edits live in Settings → Models. The selector offers only routes whose key
resolves, and once a key resolves that provider's default model is selected automatically. `--provider` names the headless route and its default, and
`--model` needs it; headless launches require that provider's key. Other defaults are
`DSH_HOME=<root>/.dsh-home`, the demo flowsheet `specs/flowsheets/demo.toml`, and
`--persona engineer`. A web launch with no key still starts so Settings → Models can
collect one; the key goes to the DSH credential store, never to stdout or the log.
`--persona software` leaves DSH's coding preset in place.
`--no-flowsheet` starts without a case. `--permission-mode` is required for a launch:
`read-only` keeps calculations and in-memory flowsheet edits available while refusing
file writes; `workspace-write` permits them. `--dsh`/`AZOTH_DSH` names an installed
runtime; the Python SDK's bundled runtime is the fallback; `npx` is the last resort and
the only path that needs Node.

A web launch leaves the shipped base adapters mounted: `llm-pi-ai` dormant and
`llm-deepseek` with the runtime catalog. The launcher injects the `[providers]` table into
the browser entry for the first-run picker but does not configure the adapter rows in its
overlay, because that would shadow later settings writes. A headless launch configures exactly the
`--provider` route. Provider ids, routes, key variables, defaults and model lists are
declared in `[providers]` in [`harness.toml`](harness.toml); endpoints are the DSH
adapters' own defaults.

A route whose `apiKeyEnv` does not resolve advertises no models: the adapter returns an
empty catalog and DSH drops the empty provider from the selector. A web launch has no
default; the composer asks for a model instead of choosing one. `--provider` is the
headless route and default; `--model` overrides its declared id and needs it. The DeepSeek
account route is disabled so only API-key routes supply models. `--base-url` replaces the
native routes with an OpenAI-compatible gateway, vLLM/SGLang endpoint or any model the
catalog does not list.

The first web session shows a compact card: azoth is a chemical-engineering calculation
library, FEED means Front-End Engineering Design (not a browser front end), the demo
flowsheet is loaded, and results are screening values. Three compact buttons fill the
composer with a pump sizing, the demo separator, and relief and fire questions, and the
session panel names the current mode and offers the planner, engineer pair, HAZOP and
intake roots. When no key is configured, the card points to Settings → Models and the
composer stays frozen. Once a key
resolves, that provider's default model is selected and the composer opens; the model can
be changed in the composer's model menu.

## The tool surfaces

- **`azoth_help`, `azoth_catalogue`, `azoth_spec`, `azoth_intake`, `azoth_calc`** — the
  plugin in [`plugin/`](plugin/index.js). `azoth_help` defines FEED, model, catalogue,
  namespace, group, keycard, verification, dossier, hard gap and soft gap, and gives the
  selection procedure; `azoth_catalogue` searches by plant word, `namespace` or `group` and
  returns each item's purpose summary, verification status, owning group and covering
  skills; `azoth_spec` returns the same fields with the units, range and assumptions;
  `azoth_intake` checks a dossier before a calculation; the others call
  `python -m azoth.harness`, which runs the library's calculations and models by id.
  Inputs are numbers in the unit `azoth_spec` declares, or `{value, unit}`; a dossier
  replaces `inputs` and adds a sibling `intake` block. The result is the library's
  `to_dict()` with warnings and the provenance block, rendered with what its verification
  means.
- **`azoth_feed`** — the FEED deliverable tool: calculation sheets, risk register,
  economics and package check/seal over `python -m azoth.feed`.
- **`azoth_pid`** — the P&ID design tool over
  `python -m azoth.pnid.design.bridge`: `rules`, `symbol`, `check`, `elaborate`, `expand`,
  `project` (single sheet or `set: true` for a legend, set manifest, paired off-page
  connectors and lists), `lists`, `seed`, `review`, `signoff` and `gold` against a TOML
  design model or flowsheet. The projected sheets and combined DEXPI package are checked
  and rendered by `azoth pnid set ...`; opening a projected sheet in the Drawing window is
  a one-way snapshot.
- **`azoth_plant`** — the plant-data tool over `python -m azoth.plant_data.bridge`:
  mass balance (`streams`, `draft`, `check`, `run`, `note`), boiler audit (`boiler`) and
  the P&ID knowledge graph (`kg-build`, `kg-native`, `kg-query`, `kg-eval`). Canonical
  outputs are TOML; SQLite, CSV, XLSX, charts and HTML are derived.
- **`azoth_plan`** — the planning guard in [`plugin/guard.js`](plugin/guard.js). It records
  a decision tree: `open` requires at least two candidate paths, each with a cost, an
  estimate, a fallback and assumptions; `choose` fixes the path; `add` attaches a
  subordinate decision; `step` records ordered work with a kind, a time box and a success
  test. An assumption names a category — numerical, validity, evidence, applicability,
  consistency, feasibility, requirement, budget or judgment — and, where a result can
  decide it, a falsifier bound to a calculation id, `"*"` or `intake`. A study maps each
  question to a fidelity and an answer; `basis` records the consistency checks; a solver
  step needs a feasibility record. `fail` logs a failure, and three with one signature
  trip the path; `target` and `compare` record a supplied validation value and its spread
  across at least two models. `azoth_calc`, `azoth_intake`, `azoth_plant` and `azoth_pid` results are checked
  automatically for the numerical, validity and evidence signals and for extension
  provenance; `trip` records any other reason. A trip holds the calculation until `reopen` returns to the decision or `resolve`
  records evidence that the assumption survived. `permit` records an external bash
  calculation — command, scope, purpose and verification — and a matching command is
  refused until the user approves it. `risk` scores the five-factor scope risk and `signoff`
  records the planner assistant's verdict for the pre-delegation or pre-report stage; the
  guard holds lead delegation, `close` and a final `report/` write until the stage's passing
  sign-off. `dispense` records the minimum departure from the
  requested method or scope when no available calculation resolves a gap — an input from a
  named source, another route, a narrower question or an omitted quantity — and holds
  calculations until the user grants or declines it; a grant is bannered on every result it
  covers and close returns a `dispensations.toml` register for the report. The case names the
  class of the block — `requirement`, `evidence`, `judgment`, `numerical`, `validity`,
  `applicability`, `consistency`, `feasibility` or `budget` — and the class gates the
  admissible levels; the [harness chapter](../../docs/src/agentic/harness.md#the-planning-guard)
  carries the table. `review` is the periodic checkpoint; `job` records a background job;
  `status` returns the record. The thresholds and the warning-category map are `[plan]` in
  [`harness.toml`](harness.toml).
- **`mcp__azoth__*`** — the existing `azoth mcp --flowsheet F` server, mounted through
  `@deepseek-ai/dsh-mcp-client`. It exposes the flowsheet edit commands and the
  `azoth://document`, `azoth://diagnostics`, `azoth://report` and `azoth://catalogue`
  resources. The server holds the document in memory and never writes it.

The plugins import nothing from `@deepseek-ai/*`: DeepSeek Harness accepts a plain tool
definition, so they mount by absolute path without a package install. `plugin/bridge.js`
is pure Node and is tested with `node --test`; the engineering logic is Python.

### The bridge

The plugin is a shell around `python -m azoth.harness`:

```bash
python -m azoth.harness catalogue --query darcy
python -m azoth.harness spec hydraulics.darcy_weisbach
python -m azoth.harness run hydraulics.reynolds_number \
  --inputs-json '{"rho":998,"v":1.5,"D":0.1,"mu":0.001002}'
python -m azoth.harness review --dossier-file agents/intake/examples/gas-analysis.toml
python -m azoth.harness run eos.pt_flash --dossier-file agents/intake/examples/gas-analysis.toml
python -m azoth.harness version
```

It writes one JSON envelope on stdout, schema `azoth.harness/1`, with `kind` of
`catalogue`, `spec`, `review`, `result` or `error`; a result is the library's `to_dict()`,
the provenance block included, with an `intake` sibling when a dossier was supplied. The
exit status is `0` for success, `2` for an unknown id, `3` for an invalid input or a
malformed dossier, `4` for a calculation error and `5` for an internal failure. Inputs cap
at 1 MB and the CLI's output at 8 MB. [The harness
chapter](../../docs/src/agentic/harness.md) states the full contract.

## Skills, the hierarchy, the pair and the two teams

`tools/export_skills.py` writes the catalog skills plus the two harness-only procedures to
`.dsh/skills/` and `$DSH_HOME/skills`. `--skills hazop` or `--skills intake` exports the
curated subset in [`harness.toml`](harness.toml) instead; the roster requires `full`.
[`agents/deepseek/skills/azoth-hazop.md`](skills/azoth-hazop.md) and
[`agents/deepseek/skills/azoth-intake.md`](skills/azoth-intake.md) are harness-only procedures, not catalog
skills: they are what `/azoth-hazop` and `/intake` load.

The web launch composes one roster: the planning hierarchy (`azoth-planner`,
`azoth-planner-assistant`, the
`azoth-lead-*` presets, one preset per catalog skill, `azoth-reviewer`), the
deliverable experts, the engineer presets, and the HAZOP and intake quartets. The
planner sees the full catalog and routes each question to a lead; a lead sees its domains'
skills and either answers a one-skill task itself or spawns one specialist per skill. A
specialist sees only its own skill and mounts no delegation tool, so the tree is two levels
deep. The live pool is `[hierarchy] max_active_subagents` (64), overridden by
`--max-agents`; DSH queues nothing at the cap, so the planner works in waves. The launcher
writes each scoped catalog to `.dsh/agent-skills/<preset-id>/`. `--no-team` chooses the
solo engineer as the default; it does not drop the other modes. In headless,
`plugin/preset-root.js` selects the planner at `agent/created`; a headless hierarchy session
cannot be resumed. The group table is `[hierarchy.groups]`; every catalog domain must be
assigned exactly once.

A deliverable that is a report, or carries a chart, data table, notebook, drawing or
calculation sheet, goes through five leaf experts: `azoth-report-editor` (prose, structure,
evidence tables, captions and carried limits), `azoth-data-scientist` (data handling,
statistics and notebook reproducibility), `azoth-data-visualiser` (chart choice, axes,
palette, labels and export), `azoth-drawing-checker` (DEXPI, title block, tags, lines,
register and revision) and `azoth-calculation-checker` (inputs, units, re-execution,
provenance, range and gate). The planner spawns them after assembly; the paired checker
spawns them before it signs. They return numbered findings, the drafting agent applies the blocking ones and
re-sends once, and the deliverable is not issued with an unapplied finding. The list is
`[deliverables] experts`; each preset's `skills` key scopes its catalog tree, written even
under `--no-team` web.

The engineer runs solo or paired. The launcher registers `azoth-engineer` (the solo
default under `--no-team`), `azoth-engineer-checker` and `azoth-engineer-originator`; DSH's
new-session agent-preset chip selects the mode per session and locks it after the first
turn. The checker owns the brief's numbered scope, spawns the originator and the five
deliverable experts, and signs; the originator owns the plan and the calculations. The
`azoth-plan` guard is per session and applies to both. The headless one-shot has no preset
roster and runs solo. The definition is
[`agents/engineer/README.md`](../../agents/engineer/README.md).

`--study hazop` (web only) sets the root preset to `azoth-hazop-chair`; the input flow is
the same one roster. The chair creates one Team task per node × guideword, spawns the
`azoth-process`, `azoth-safety` and `azoth-scribe` presets through the `subagent` tool, and
the scribe renders the worksheet. `--study intake` sets the root to `azoth-intake-clerk`
and spawns `azoth-intake-reader`, `azoth-intake-assessor` and `azoth-intake-auditor`; the
clerk calls `azoth_intake` for a verdict and runs no refused target. The headless one-shot
composes no preset roster, so it refuses either study. The formal statement of a team as a
composition of role-processes is
[`docs/src/agentic/orchestration.md`](../../docs/src/agentic/orchestration.md); this is its
execution mapping, not a proof.

A complete worked output is
[`case-studies/azoth-feed-08`](../../case-studies/azoth-feed-08/README.md), the notebook-08 FEED
study and HAZOP close-out; the second is
[`case-studies/azoth-feed-09`](../../case-studies/azoth-feed-09/README.md), the notebook-09 blue
hydrogen FEED study and 10-node HAZOP.

## Security and limits

- A launch requires `--permission-mode read-only` or `workspace-write`; there is no
  default. The launcher sets `DSH_PERMISSION_MODE` from it and never mounts `sdk-minimal`,
  whose `danger-full-access` pin is the wrong default here. A non-loopback `--host`
  requires `--allow-remote`.
- `azoth_calc` and `azoth_intake` accept registry ids and a dossier only; there is no
  `eval`, no shell and no import by a model-supplied string. A keycard path and a dossier
  path must be under the working directory.
- The bridge caps inputs at 1 MB and outputs at 8 MB; the plugin times a call out at 120 s.
- The planning guard gates `azoth_calc` and every bash command that runs an interpreter.
  Read-only commands pass; `python -m azoth.harness` and `azoth` are azoth and pass the
  plan holds; any other interpreter is an external calculation that needs an
  `azoth_plan permit` and the user's approval, or `--allow-external-compute` at launch.
  Every external run is bannered and logged. The guard is per session, so a spawned
  subagent opens its own plan.
- The catalog's models are `unverified` or `partially_verified`. A result is evidence for a
  finding, not a design deliverable; the provenance block says which.

## Licence

DeepSeek Harness is MIT. azoth, this directory's launcher and the plugin are
AGPL-3.0-or-later. No DeepSeek Harness source is vendored, and no third-party AGPL DSH
plugin is used. The hosted DeepSeek API has its own terms; a local open-weight deployment
has the model's.

The plugin and overlay target the `0.2` line. The pinned release and its Node floor are
declared once in [`harness.toml`](harness.toml), and [the harness
chapter](../../docs/src/agentic/harness.md#versioning-branching-and-the-change-checklist)
states the compatibility line. The API is a preview, so `--check` reports what is installed
rather than assuming it.
