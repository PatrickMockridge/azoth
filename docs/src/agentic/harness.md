# The DeepSeek Harness integration contract

DeepSeek Harness (`dsh`) is the runtime the agentic layer executes on: a plugin-first
agent harness from DeepSeek AI, MIT-licensed and a `0.2` developer preview. The product is
**Azoth**; DSH is the runtime. azoth supplies the launcher, the engineering persona, the
browser UI, the skills, the calculation tools, the planning guard and the HAZOP, intake and
deliverable-expert role definitions.

This page is the normative contract for that integration. It governs the launcher, the
host plugins, the browser entry, the presets, the skills, the providers, the guard, the
MCP server, the tests and the development surface. A numbered clause is normative;
ordinary prose in a README is orientation. The precedence order is: this page, then
`agents/deepseek/README.md`, then code comments. `--check` reports current conformance;
a `contract` warning names a deviation this contract closes. The task-oriented manual is
[Running the DeepSeek Harness](../using/deepseek-harness.md).

## Terminology

- **Integration** — everything azoth adds to DSH: the launcher, the host and browser
  plugins, the presets, the prompts, the skills export, the guard and the MCP row.
- **Launcher** — `tools/launch_dsh.py`, the only process that composes and starts DSH.
- **Overlay / patch** — the YAML row list the launcher renders and passes as `--patch`.
- **Host plane** — plugins and rows mounted once per DSH process.
- **Preset plane** — plugins and rows mounted by one agent preset, per session.
- **Preset** — a named child-plugin list (`@deepseek-ai/dsh-agent-preset`) that composes
  one session's tools, prompts and skills.
- **Mode** — a preset a user can choose for a session. A mode is a preset; the two words
  do not name different things.
- **Role** — a preset used as a teammate by another preset (a lead, a specialist, a
  checker, an expert, a study role).
- **Team** — the subagent tree rooted at one session plus DSH's shared task board. A team
  is not a separate roster object.
- **Roster** — the list of presets the registry exposes. It is large because it holds one
  preset per catalog skill.
- **Session** — one DSH conversation with its own composition, record and projections.
- **Surface** — one user-facing place: the conversation, the composer, the hero, a
  settings section, a sidebar tab.
- **Capability** — a tool, prompt section, settings namespace, slot, skill root, provider
  route or MCP server.
- **Owner** — the one plane and component responsible for a capability.

DSH is the product name; "DHS" is not a name used by this contract.

## The one-app invariants

1. **One integration line.** `origin/main` is the integration line and MUST contain the
   integration. Work lands through short-lived branches. No long-lived DSH feature branch
   is the home of the app.
2. **One launcher and one server.** `tools/launch_dsh.py` is the only entry point. A web
   launch MUST mount one roster containing every mode; a mode is a session choice, never a
   second server.
3. **One browser entry.** `agents/deepseek/ui/` is one client plugin. Every surface — the
   key gate, the provider sign-in, the welcome/studio, the Project cockpit — is a module of
   that entry. The first-run provider choice is the azoth welcome frame's modal; DSH's own
   credential onboarding is turned off in the web overlay, and later edits are DSH's
   Settings → Models. No second browser row, no second UI app.
4. **One preset registry and one roster.** Every mode is a preset in one registry.
   `--study` selects a default and a requirement; it MUST NOT replace the roster.
5. **One provider source.** `[providers]` in `harness.toml` is the launcher's declaration
   of provider ids, routes, key variables, defaults and model lists. The launcher injects
   that table into the page as `__AZOTH_PROVIDERS__` for the sign-in slot; endpoints come
   from the DSH adapter directory (`llm/listConfigurableProviders`), and the entry carries
   no provider literal.
6. **One skill catalog source.** `skills.toml` and the `SKILL.md` bodies are the only
   source. The global and per-preset scoped roots are generated; no hand-made skill
   directory is read.
7. **One owner per capability.** Every tool, prompt section, settings namespace, slot,
   skill root, provider route and MCP server has exactly one owner. No tool id is
   registered twice.
8. **One data path.** The launcher writes the overlay and the generated skill roots. The
   browser reads DSH remote APIs and session projections. The browser MUST NOT read
   repository files, intercept DOM text, or write outside DSH settings, credentials and
   browser storage.
9. **One runtime.** One pinned DSH release, one install location and one `DSH_HOME` per
   deployment. `--check` asserts the pin and the paths.
10. **One contract document.** This page is authoritative. READMEs and other docs link to
    it and MUST NOT restate its counts, provider table or roster.
11. **One verification gate.** A contract check plus the launcher, plugin and browser
    tests runs on every change to the integration.
12. **One change process.** A new plugin, mode, provider, skill root, slot or setting MUST
    add a manifest entry, a clause here, and a test. If it is not in the manifest,
    `--check` fails.

## The launcher

```bash
python tools/launch_dsh.py --check
python tools/launch_dsh.py web --permission-mode read-only
python tools/launch_dsh.py headless --permission-mode read-only "Size a pump for 100 m³/h"
```

| mode | what starts |
|---|---|
| `web` | `dsh --profile web --patch ...`, the browser UI on loopback |
| `headless` | `dsh --profile headless --patch ... TASK`; a task of `-` reads stdin |
| `check` | the read-only probe, also reached with `--check` |

A real launch exports the skills, writes the overlay to `.dsh/patches/azoth-<mode>.yml`,
pins the checkout as a DSH workspace and starts DSH with `DSH_HOME` set to
`<root>/.dsh-home` unless `--dsh-home` or the environment names another. `--print-config`
prints the overlay and `--dry-run` adds the exact argv; neither writes, and neither exports
the skills.

| flags | effect |
|---|---|
| `--persona engineer\|software` | the azoth experience (default) or the shipped coding preset |
| `--flowsheet F` | mount the flowsheet MCP server on `F`; defaults to `specs/flowsheets/demo.toml` |
| `--no-flowsheet` | do not mount a flowsheet server |
| `--palette P`, `--no-run` | passed to `azoth mcp`; the palette defaults to `specs/unit_ops` |
| `--study hazop\|intake` | web only; set the study's root as the default and require its case; it does not replace the roster |
| `--max-agents N` | live children in the hierarchy pool; defaults to `[hierarchy] max_active_subagents` |
| `--no-team`, `--solo` | restore the engineer presets as the default and drop the hierarchy |
| `--skills full\|hazop\|intake\|none` | export the full catalog, a curated subset, or none; the hierarchy requires `full` |
| `--permission-mode read-only\|workspace-write` | required for a launch; no default |
| `--workspace PATH` | open (and create) this workspace instead of the checkout |
| `--provider NAME` | the headless route and default: `deepseek`, `openai`, `anthropic`, `kimi` or `minimax`; a web launch has no default and Settings → Models chooses |
| `--model ID` | the model id; needs `--provider` and defaults to that provider's declared default |
| `--base-url URL`, `--api`, `--api-key-env` | use an OpenAI-compatible gateway instead of the native routes |
| `--reasoning-effort` | `off`, `low`, `high` or `max`; the hosted DeepSeek route only |
| `--port`, `--no-open`, `--host`, `--allow-remote` | the web UI's binding; a non-loopback host needs `--allow-remote` |
| `--session-id` | name a headless session |
| `--dsh`, `--python`, `--azoth-bin`, `--node`, `--dsh-home` | name the toolchain |
| `--no-npx` | refuse the `npx` fallback |
| `--json` | a check report as JSON, or headless output as JSON |
| `--verbose`, `--timeout` | print the argv and notes; the per-probe timeout in seconds |

Resolution order for the runtime is `--dsh`, `AZOTH_DSH`, `dsh` on `PATH`, the Python SDK's
bundled runtime, then `npx --yes @deepseek-ai/dsh@<pinned>` unless `--no-npx`. The `azoth`
CLI is `--azoth-bin`, `AZOTH_BIN`, `target/release`, `target/debug`, `PATH`, then
`cargo run -q -p azoth-cli --`; without one the flowsheet MCP row is omitted and the check
warns, unless `--require-flowsheet` makes that a failure.

## The workspace and session model

DSH scans the skills and instruction files of the **session workspace**, not the process's
working directory. The launcher writes the checkout into `$DSH_HOME/storages/workspace.json`
(v2), adding a record when it is absent and preserving every other workspace, its order and
its sessions. It does not reorder the store on a later launch.

`--workspace PATH` (or `AZOTH_DSH_WORKSPACE`) opens and creates a different workspace and
makes it the default; the checkout is still added so the picker lists it. The skill catalog
is exported to `<checkout>/.dsh/skills`, `$DSH_HOME/skills` and the per-preset scoped
roots, so switching workspace does not lose the catalog. Concurrent launches in one
checkout share the generated `.dsh` paths; the launcher MUST treat them as reproducible
outputs and MUST NOT rely on them as durable state. The session stores are durable and are
not touched by the launcher.

A session's composition is fixed by its preset when it is created. It MAY be switched only
while the session is blank; after the first turn DSH refuses the switch. Model, reasoning
effort, permission and Agent Teams are live per-session settings. The session log is the
authority; the browser's projections (`agentPreset`, `agentTeam`, `subagentCatalog`,
`permission`, `model`) are views, not a second source.

## Modes, presets and the roster

A mode is a preset. The launcher generates every preset row from `harness.toml` and the
prompts; no hand-written preset YAML is accepted outside the launcher. The web roster MUST
contain, in one registry:

- the planning hierarchy: `azoth-planner`, `azoth-planner-assistant`, one `azoth-lead-*`
  per `[hierarchy.groups]`, one preset per catalog skill, `azoth-reviewer`;
- the engineer trio: `azoth-engineer`, `azoth-engineer-checker`,
  `azoth-engineer-originator`;
- the deliverable experts named by `[deliverables]`: `azoth-report-editor`,
  `azoth-data-scientist`, `azoth-data-visualiser`, `azoth-drawing-checker` and
  `azoth-calculation-checker`;
- the HAZOP quartet and the intake quartet, as `[studies.*]` declare them;
- the team seam reserved by the custom-team clause below.

`--study X` sets the study's root as the registry default and imposes its case requirement.
It MUST NOT replace the roster. `--no-team` sets the engineer presets as the default and
may drop the hierarchy; it is an explicit reduced roster, not a second app. `--persona
software` leaves DSH's shipped preset in place.

The default-root precedence is: `--study X` selects X; else `--no-team` selects
`azoth-engineer`; else the planner. Headless composes one root and refuses `--study`.

The roster is large by design: one preset per catalog skill is how a lead delegates a
single skill to a focused agent. The stock DSH picker is not curated; curating it is a
browser-UI concern, not a reason to split the registry. The launcher MUST validate the
union: unique preset ids, unique orders, and no id colliding with a catalog skill.

The deliverable experts are leaves: they review a report, data table or notebook first
draft and return numbered findings. `[deliverables]` names them; the planner and the paired
checker may spawn them. Their scoped trees are written in every engineering web mode.

## Teams and delegation

A team is the subagent tree rooted at one session plus DSH's shared task board. There is no
separate roster object, mailbox or membership record. `allowedAgentPresets` on a
`tool-subagent` row is the only delegation authority; the model cannot name a preset outside
that list. Depth and the live-child cap are configuration, not model choice.

Each role is a preset. The planner delegates to its leads, the reviewer and the planner
assistant; a lead delegates to its group's skills; a specialist, the reviewer, the planner
assistant and an expert mount no delegation tool; the paired checker delegates to the
originator and the experts; a study root delegates to its members. A child is a full session
with its own guard state. The assistant is a scoped leaf like the reviewer: it reads the
plan snapshot and the named artefacts, returns a verdict, and cannot calculate, edit or
delegate.

The custom-team seam is reserved: a `azoth-team-lead` preset plus a generic
`azoth-specialist` leaf, where a role is a name, 1..N skills and instructions, and the lead
spawns one specialist per role. It is not part of the current launcher. It MUST use the
same preset/`allowedAgentPresets`/task-board mechanism; it MUST NOT introduce a parallel
roster or a second delegation path.

### Delegation contracts and the workspace registry

A delegation is a typed contract recorded with `azoth_plan contract` before the task or the
lead spawn: subject, lead, question, inputs with units and sources, artefacts, acceptance,
checker, blocked-by, stop conditions and budget. `azoth_plan deliverable` records the
returned artefact paths and the independent check. The contract state is project-rooted:
the planner's session is the root, and a lead's write is checked against the root's
contracts.

`agents/deepseek/workspaces.toml` is the one deliverable-workspace registry. It binds each
contract kind to a study-folder root, a naming rule, the files a stem stands for, and the
independent checker. The launcher validates it (every kind owned exactly once, checkers in
`[plan].deliverable_checkers`, roots relative); the guard enforces it at contract time and
at write time; `azoth.feed package` validates the manifest against it; the browser renders
the same rows. A contract artefact is a stem (`drawings/AZ-FEED-10-PFD-001`) or a single
file; a deliverable passes only with its required file set.

The hard write gate is part of the guard: the root planner may write only the workspaces
marked `planner_may_write` (`report/`, the package files); a lead or specialist may write
only a path its ancestor's started contract names, including the required suffixes of a
stem. A producer path outside the study root is refused. Input workspaces (`model/`,
`hazop/`, `materials/`) are not gated; paths outside every workspace are scratch. Legacy
contracts without a workspace keep the older permissive behaviour so a resumed session is
not bricked.

`/azoth-delegate` is the direct command: it records the contract through the guard service,
creates the Team task, and spawns the chosen lead with the contract rendered as its brief.
It requires an open study plan; the browser routes the first delegation to the planner with
an `azoth-delegate:` JSON block, which the planner records verbatim. Both paths share one
schema and one guard validator. `/azoth-study` validates a study folder and scaffolds the
FEED package when empty; the browser creates the folder through the directory-picker
remote, adopts the workspace, and starts the planner.

## Providers, models and credentials

`[providers]` in `harness.toml` is the launcher's provider declaration: label, DSH adapter
route, provider id, API-key variable, default model and model list. It does not carry
endpoints: the `llm-pi-ai` adapters own their provider `defaultBaseURL` values and the
native DeepSeek adapter owns its public endpoint. The browser MUST NOT carry a provider
table; its model setup is DSH's Settings → Models.

A web launch leaves the shipped base adapters mounted and writes no provider config into the
overlay, so Settings → Models owns the user settings layer. A headless launch configures
exactly the `--provider` route. A route whose named credential is missing advertises no
models; the selector drops it and the composer stays frozen until a key resolves.

Settings → Models writes an endpoint override (when the user chooses one) and the key
reference to DSH settings, and the key value to the DSH credential store. The key is never
written to settings, stdout or a log. The DeepSeek account route is disabled; only API-key
routes supply models.

The table's route field is the DSH adapter id (`llm-deepseek` for the native DeepSeek
route, `llm-pi-ai` for the catalog routes), not the provider id. Its provider field is the
id (`deepseek-official`, `openai`, `anthropic`, `moonshotai`, `minimax`).

## The model's tool surface

The calculation plugin registers eight tools. Five are calls to the bridge, one of which
reviews the supplied evidence; one is the orientation the model reads when the user
asks what azoth can do; `azoth_feed`, `azoth_pid` and `azoth_plant` call their own Python
modules. The planning guard adds a ninth:

| tool | arguments | bridge command |
|---|---|---|
| `azoth_help` | none | none; returns the glossary, example questions and selection procedure |
| `azoth_catalogue` | `query`, `kind`, `namespace`, `group`, `limit`, `offset` | `catalogue` |
| `azoth_spec` | `id`, `full` | `spec` |
| `azoth_intake` | `dossier` or `dossier_path`, optional `id` | `review` |
| `azoth_calc` | `id`, `inputs` or `dossier`/`dossier_path`, `keycard`, `backend` | `run` |
| `azoth_feed` | `action` = `sheet`, `risk`, `economics` or `package`, with its arguments | `azoth.feed` (a second Python module) |
| `azoth_pid` | `action` = `rules`, `symbol`, `check`, `elaborate`, `expand`, `project`, `lists`, `seed`, `review`, `signoff` or `gold`, with its arguments | `azoth.pnid.design.bridge` (a third Python module) |
| `azoth_plant` | `action` = `streams`, `draft`, `check`, `run`, `note`, `boiler`, `kg-build`, `kg-native`, `kg-query` or `kg-eval`, with its arguments | `azoth.plant_data.bridge` (a fourth Python module) |
| `azoth_plan` | `action` and its arguments; see the planning guard | none; records the decision tree |

`azoth_feed` is the delivery surface: it renders calculation sheets from harness records,
builds and checks the risk register, bands the economics, and scaffolds, checks or seals the
FEED package. `azoth_pid` is the P&ID design surface: it reads the TOML design model,
resolves the practice rulebook and semantic symbol map, runs `check`, `elaborate` and
`expand`, projects one sheet or a whole set (`set: true`) into native drawing documents
with legend, set manifest, paired off-page connectors and lists, writes the five set
lists, seeds a design model from a flowsheet (`seed`), cuts and records the visual review
and sign-off (`review`, `signoff`) and writes a knowledge-graph gold TOML (`gold`).
`azoth_plant` is the plant-data surface over `azoth.plant_data.bridge`: historian mass
balance (`streams`, `draft`, `check`, `run`, `note`), boiler audit (`boiler`) and P&ID
knowledge graph (`kg-build`, `kg-native`, `kg-query`, `kg-eval`), with canonical TOML data
and derived SQLite, CSV, XLSX, charts and HTML. The native `azoth pnid` and `azoth dexpi`
commands the draughting skills call still check, render and validate the projected sheets
and the combined DEXPI package; the FEED package check is what refuses an unvalidated
DEXPI file, an unlisted artefact, a point-value headline or a blocking open risk.

Each `catalogue` item carries a purpose `summary`, its `summary_source` (`spec` or `name`),
its `verification` status, the `group` and `lead` that own it, and the `skills` that cover
it; `spec` returns the same fields beside the declaration. `namespace` is the spec tree
(`eos`, `hydraulics`, `thermal`, `reactions`, `process`, `pvt`, `characterization`,
`standards`) and `group` is the DSH lead slug; an unknown value is refused with the
accepted set. The complete index is `agents/index.toml`, generated by
`tools/gen_agent_index.py`, and the runtime reads its projection
`_agent_index_gen.py` so an installed wheel needs no repository file.

A dimensioned input is a number in the unit `azoth_spec` declares, or a `{value, unit}`
pair, which is converted to that unit. Vectors and matrices are lists; a `record_list` is
a list of objects with its declared fields; enums, strings and booleans have their JSON
kinds; `components` and the name-list kinds are arrays of names. An unknown key, a missing
required input, a wrong dimension and a non-finite number are each refused by name.
`keycard` and `dossier_path` are paths under the working directory. `backend` is `auto`,
`python` or `rust`, and `auto` selects the compiled kernel when it is loaded.

A dossier replaces `inputs`: its bound values are the call's arguments, and supplying both
is refused. The result envelope gains a sibling `intake` block — the verdict, the origins,
the ranked register of hard and soft gaps, and the data requests — while `result` is the
library's own document unchanged. A hard gap refuses the target; a soft gap runs and is
flagged. The `require_dossier` setting in `harness.toml` is **false** in this tranche: the
review is advisory, and a refused target whose required values are present still runs with
the block saying so. A target with an absent required value has no call to make, and the
error names the input.

The flowsheet MCP server is the existing `azoth mcp --flowsheet F`, mounted through
`@deepseek-ai/dsh-mcp-client` as server `azoth`. Its edit commands appear as
`mcp__azoth__*`, covering instances and connections, parameters, boundary feeds and
products, recycles, instruments and signals, positions and names. Its four resources are
`azoth://document`, `azoth://diagnostics`, `azoth://report` and `azoth://catalogue`; every
tool call also returns the whole updated document, so a read is the answer to the call
that changed it. The server holds one document in memory and never writes it. One MCP
server per launch means the case is server scope; a session that needs a different case
needs a new launch until a switch seam exists.

### The planning guard

The guard registers `azoth_plan` and holds every calculation — `azoth_calc` and an
external bash command — while a decision is tripped, a step is over its time box, or a
review is due. It is a host plugin with per-session state. The contract's rule is: it is
mounted for every engineering session, including the study roles; a study role that never
calls `azoth_calc` is unaffected. `[plan].enabled = false` is the only way to run without
it. A single lookup is free; a plan is required from the second calculation.

The guard also carries the scope-risk gate. `open` — and `risk` on a revision — records five
factors, each 1-5: `closed_balances`, `cross_domain_coupling`, `unverified_models`,
`contractual_traceability`, `basis_feasibility`. The band is the **highest** factor (1-2 low,
3 medium, 4-5 high), never an average; an unscored plan is fail-safe high. `signoff` records
the planner assistant's verdict for a stage, `pre-delegation` or `pre-report`. The guard
holds `team_task_create`, a lead `subagent`, `close` and a final `report/` write until that
stage's passing sign-off is recorded; `force: true` on close records the bypass. At high risk
a `headline: true` assumption cannot use a manual falsifier, and a `consistency` basis pass is
required before delegation. The score, band, verdicts and findings are in `status`, in the
close register and in the report's Risk and assurance table.

`open` records the problem, the criteria and at least two candidate paths. Each candidate
carries a cost, an estimate (`minutes`, `compute`, `risk`), a fallback and its fidelities;
each assumption carries a category (`numerical`, `validity`, `evidence`, `applicability`,
`consistency`, `feasibility`, `requirement`, `budget`, `judgment`) and, where a result can
decide it, a falsifier bound to a calculation id, `"*"` or `intake`. `choose` fixes the
path; `add` attaches a subordinate decision; `step` records ordered work with a kind, a
time box and a success test.

A study — a plan with questions — maps each question to the cheapest fidelity (`thermo`,
`steady`, `transient`, `field`, `olga`) and the candidate that answers it; `choose` refuses
an unmapped primary question. `basis` records the consistency checks before a transport or
solver step — flow, diameter, pressure drop, composition and consistency for transport;
composition and consistency for thermodynamics — and a failed check trips the path. A
solver step also names the question it answers and carries a feasibility record: `dt_s`,
`cost_per_step_ms`, the inversion conditioning, the singular closures (`dP -> 0`,
`beta -> 0/1`), `estimated_minutes`, the fallback and the success test. An estimate over
the step's time box is refused unless `accept_overrun` records it.

Every `azoth_calc`, `azoth_intake`, `azoth_plant` and `azoth_pid` result is checked. An
error, a non-finite value, `converged: false`, or
`SOLVER_NOT_CONVERGED`/`TRIVIAL_SOLUTION`/`FALLBACK_TO_INPUT` trips the chosen path;
`OUT_OF_VALID_RANGE`/`RANGE_CHECK_SKIPPED`/`TRANSITIONAL_FLOW` trip a bound `any_warning` or
`out_of_range` assumption; a refused intake or a hard gap is an evidence trip;
`azoth_plant` application-extension provenance and `azoth_pid` check errors are surfaced as
evidence notices and can falsify an `any_warning` assumption. Anything else is an explicit `trip` with one of the nine categories. A
trip holds the calculation and returns to the owning decision: `reopen` clears the choice
and marks its descendants and dependent steps stale; `resolve` records evidence that the
assumption survived. A root trip returns the whole plan to concept selection.

A step over its `time_box_minutes` holds the next calculation until `review` extends it
(`extend_minutes`) or records `fallback_started`. After `review_after_calcs` calculations
or `review_after_minutes`, `review` is due; it records `at_risk`, `remaining_minutes` and
the verdict, and `confirm` resets the checkpoint. `fail` records a failure with its
symptom, evidence and diagnosis; three failures with the same signature on a step or
candidate add a `failure_streak` trip. `target` and `compare` record a supplied validation
value and at least two model comparisons, one agreeing and one disagreeing; `review
confirm` and `close` refuse while the spread is incomplete. `job` records a background job
by id; every engineering preset with `[plan].job_tools = true` also gets the
`job_output`, `job_list` and `job_kill` tools.

The state is per session, in the plugin's process; every plan result and every trip,
overrun or checkpoint banner carries a bounded `plan-record` line, which also restores the
plan on resume.

A bash command that runs an interpreter is a calculation outside azoth. It is refused
unless `azoth_plan permit` has recorded the command, its scope (`once`, `step` or
`session`), its purpose and how the result will be verified, and the user has approved it.
The approval is the web UI's Allow once / Reject card; the plugin remembers a `step` or
`session` permit so a solver iteration does not prompt every time. `external_compute` in
`[plan]` is `ask` by default, `deny` for a headless launch, or `allow` with
`--allow-external-compute`. Every external result is bannered `EXTERNAL` and written to the
plan's register. Read-only commands pass; the `azoth` CLI and `python -m azoth.harness` are
azoth and pass the same holds as `azoth_calc`.

`dispense` is the halt protocol. When a calculation is blocked — a missing capability, an
input azoth cannot construct, a solver that does not converge, a state outside its range, a
branch, a balance, a cost or a budget — the agent records the case instead of inventing a
number: the gap, its class, its evidence, the blocked steps or questions, and 2–4 options
from the ladder. `input` supplies a missing input from a named source or a judgment with a
band and a sensitivity; `route` answers by another azoth calculation, or an external one
under a permit, including a bound; `reduce` answers a narrower or lower-fidelity question;
`omit` does not deliver the quantity. The recommended option is the lowest level that
answers a primary question, and every lower option records why it does not. A proposed case
holds calculations.

The case names the class of the block, and the class gates the response:

| class | what it is | admissible | forbidden shortcut |
|---|---|---|---|
| `requirement` | no id, model or route expresses the calculation | `input`, `route`, `reduce`, `omit` | a kernel edit or a new id under the study |
| `evidence` | data missing, conflicting or unlicensed | `input`, `route`, `reduce`, `omit` | an invented coefficient |
| `judgment` | an engineering choice | `input`, `route`, `reduce`, `omit` | an unstated value |
| `numerical` | non-convergence, non-finite, a residual or iteration limit | `route`, `reduce`, `omit` | loosening a tolerance or adding an input to force convergence |
| `validity` | outside a declared range or model domain | `route`, `reduce`, `omit` | clamping or extrapolating silently |
| `applicability` | the model's basis, regime or branch does not match | `route` naming a branch or bound, `reduce`, `omit` | an unnamed default branch |
| `consistency` | a balance, unit or gauge check does not close | `route`, `reduce`, `omit` | papering over the residual |
| `feasibility` | the solver step cannot run within its cost or conditioning | `route`, `reduce`, `omit` | ignoring `dt` or cost |
| `budget` | points, iterations or the tool box are exhausted | `route`, `reduce`, `omit` | a wall-clock budget in the library, or an unbounded run |

The class is the class of the block, not of the preferred answer, and the case evidence
supports it; misclassifying a block to reach an `input` rescue is a false record. A
numerical seed supplied through the call is a `route`; a genuinely missing input is
`evidence`. More time is `review extend_minutes`/`accept_overrun` or a `requirement` change,
not a `budget` dispensation.

The user grants or declines it: the web Allow / Reject card where DSH offers one, or a typed
"grant X1" / "decline X1" that the guard matches to a user event after the proposal. A grant
is not a red result made green: the agent reopens, chooses a path that names the grant, and
every calculation under it is bannered and logged. The grant's falsifier is checked like an
assumption's and trips the plan if it fires. `close` refuses an undispositioned grant and
returns a `dispensations.toml` register for the report's assumptions table. In a headless
session `[plan].dispensation = "deny"` records a policy decline and grants nothing.

## The bridge contract

`python -m azoth.harness` is the process boundary between DSH and the library:

```text
python -m azoth.harness catalogue [--query TEXT] [--kind calc|model]
                                 [--namespace NAME] [--group SLUG] [--limit N] [--offset N]
python -m azoth.harness spec ID [--full]
python -m azoth.harness review --dossier-json JSON|- | --dossier-file PATH [--id ID]
python -m azoth.harness run ID --inputs-json JSON|- [--keycard PATH] [--backend auto|python|rust]
python -m azoth.harness run ID --dossier-json JSON|- | --dossier-file PATH [--require-dossier]
python -m azoth.harness version
```

It writes JSON on stdout and diagnostics on stderr, in one of four envelopes (contents
elided):

```json
{"schema":"azoth.harness/1","kind":"catalogue","total":619,"offset":0,"limit":100,"items":[…]}
{"schema":"azoth.harness/1","kind":"review","verdict":"refused","targets":[…],
 "register":[…],"requests":[…]}
{"schema":"azoth.harness/1","kind":"result","id":"hydraulics.reynolds_number",
 "backend":"rust","result":{"re":…,"provenance":{…}},"intake":{…}}
{"schema":"azoth.harness/1","kind":"error",
 "error":{"type":"UndefinedInput","field":"rho","message":"…"}}
```

A result is the library's `to_dict()`, so the provenance block, the verification status
and any skipped checks travel with the number. The exit status is `0` for success, `2` for
an unknown id or a usage error, `3` for an invalid input, a malformed dossier or one above
1 MB, `4` for an `AzothError` raised by the calculation, and `5` for an internal failure or
an output above 8 MB. The catalogue pages at most 500 rows.

`python -m azoth.pnid.design.bridge --action ACTION --args-json JSON|-` is the P&ID
design bridge behind `azoth_pid`. It writes one `azoth.pid/1` envelope on stdout: the
action's result object (`kind` = `rules`, `symbol`, `check`, `elaborate`, `expand`,
`project`, `lists`, `seed`, `review`, `signoff`, `gold` or `version`) or
`{"kind":"error","error":{"type":…,"message":…}}`. Exit status `0` is success, `2` a usage
error, unknown rule or symbol, `3` an invalid model or path. The action contract and
argument names are declared in
[`plugin/index.js`](../../../agents/deepseek/plugin/index.js) and exercised by
`python/tests/pnid_design/test_bridge.py`.

`python -m azoth.plant_data.bridge --action ACTION --args-json JSON|-` is the plant-data
bridge behind `azoth_plant`, with one `azoth.plant/1` envelope carrying the same success
and error shapes. Its actions are `streams`, `draft`, `check`, `run`, `note`, `boiler`,
`kg-build`, `kg-native`, `kg-query`, `kg-eval` and `version`; canonical TOML stays in the
workspace and queries may return structured JSON. The tests are
`python/tests/plant_data/test_plant_bridge.py`.

The plugin imports no `@deepseek-ai/*` package: the DSH tool registry accepts a plain tool
definition, so an absolute-path mount needs no `node_modules`. The engineering logic stays
in Python, where it is typed and tested with the library; `plugin/bridge.js` is pure Node
and is tested with `node --test`.

## Skills

`skills.toml` and the `SKILL.md` bodies are the only catalog. The launcher exports the
catalog skills plus the two harness-only procedures (`azoth-hazop`, `azoth-intake`) to
`<checkout>/.dsh/skills` and `$DSH_HOME/skills`, and writes the per-preset scoped trees to
`.dsh/agent-skills/<preset-id>/`. The global roots carry one frontmatter wrapper over the
unchanged bodies; the scoped roots carry only the skills that preset may use.

The planner keeps `includeDefaultRoots`; a lead, a specialist, the reviewer and an expert
mount `skill-filesystem` with `includeDefaultRoots: false` and a `customSkillDirs` entry at
`.dsh/agent-skills/<preset-id>/`. A launch writes both the global catalog and the scoped
trees. `--skills` must be `full` while the hierarchy is active, because every catalog skill
gets a specialist; `--no-team` is the escape to the engineer presets.

Each export writes a manifest with a schema and a hash or count per file or directory;
stale files and directories are removed. The browser reads the DSH skills list remote for
the session's visible catalog, or a launcher-injected table; it MUST NOT read the skill
filesystem.

## The browser UI contract

`agents/deepseek/ui/` is one client plugin (`azoth-dsh-ui`). Its host half
(`agents/deepseek/ui/index.js`) is inert; the browser half
(`agents/deepseek/ui/client.js`) loads through the DSH module loader. The plugin injects
the `slots`, `modelDirectories`, `conversation` and `sessions` services and registers:

| slot | id | scope | surface |
|---|---|---|---|
| `conversation.input.dock` | `azoth-key-gate` | session | the composer freeze until a model is routable |
| `conversation.input.dock` | `azoth-studio` | session | the modes-first session panel and the workspace path |
| `conversation.hero.frame` | `azoth-welcome` | root | the welcome frame and the first-run provider modal |
| `conversation.hero.options` | `azoth-starters` | session | the starter buttons |
| `conversation.view` | `azoth-project` | session | the Project tab: agents, Gantt, deliverable matrix, risks, challenge and delegation |
| `conversation.session.header.actions` | `azoth-project-strip` | session | the compact agents/deliverables/risks strip that opens Project |
| `shell.overlay` | `azoth-new-study` | root | the new study workspace dialog |
| `sidebar.brand.mark` | (single occupant) | root | the Azoth mark |
| `sidebar.brand.name` | (single occupant) | root | the Azoth wordmark |

**The reach path is session-scoped.** DSH hides the conversation chrome on a blank session,
so neither the `conversation.view` bar nor the `conversation.session.header.actions` strip
exists until the session has had its first turn. Once it has, the view bar carries a tab
labelled **Project** beside `Chat`, and the header carries the compact project strip that
opens the same tab. A deployment without a routable model never leaves the blank session,
so the cockpit is reachable only after a provider resolves and a turn is sent. The welcome
screen's `New study workspace` button is the other root-scoped surface and needs no turn.

The provider picker reads the `[providers]` table the launcher injects as
`__AZOTH_PROVIDERS__` through DSH's `webserver/index-inject` event, joins each entry with
DSH's configurable-provider directory for its endpoint, and writes the profile and
credential through DSH's settings and credential remotes. It opens with the welcome frame
while the blank session's model directory is not routable and closes once a provider
resolves. The entry carries no provider literal. Settings → Models remains the surface for
later provider and model edits; the web overlay sets `credentialOnboarding: false` so
DSH's DeepSeek-only step does not compete with it.
The UI MUST be mounted for every engineering web mode, including the studies. The welcome copy is neutral. The starter and studio copy is keyed by preset id in
`client.js`, with a neutral fallback, and MUST cover every session root; `--check` compares
those ids with `harness.toml`.

The session studio reads the roster with `agentPresets.list()` and the current mode from
the `agentPreset` session projection. On a blank session it calls
`agentPresets.select(sessionId, presetId)`; on a started session it reads the mode and
offers `startSession(undefined, { agentPreset })` for a new session. The studio MUST NOT
register `conversation.hero.agentPreset`, keep a second current-mode store, or enumerate a
preset absent from the roster: the DSH preset chip and the studio read one roster and one
projection.

### The Project view and the workspace flow

The Project tab is one `conversation.view` of the same entry, so it appears in the view bar
of a **started** session and not on the welcome screen. It reads the root session's
`azothProject` projection (contracts, deliverables, sign-offs, risk and project root) plus
DSH's `subagentCatalog`, `subagentTiming`, `agentTeam` and the session list
(`parentSessionId`, `depth`, `running`, `updatedAt`, `cwd`, `agentPreset`). It renders the
agent tree, a Gantt of contract phases and live turns, the producer/checker matrix, the
risk-row contracts and sign-offs, a challenge composer for any agent or the planner, and
the typed delegation form. It never parses conversation text or reads repository files.

The form sends the same contract JSON to `/azoth-delegate` when the study plan is open; the
direct command records the contract, creates the Team task and spawns the chosen lead. With
no plan open, the form sends `azoth-delegate: {json}` to the planner, which records it
verbatim. A successful command's contract reaches `azothProject` on the next `azoth_plan`
result; the UI keeps the submitted payload as a pending row and the Team task appears
immediately through `agentTeam`.

The Studio shows the session's workspace title and **absolute path** above the mode cards,
and the Project header shows the workspace path and the study root. The new-study dialog
browses with `remote.directoryPicker.list`, creates the child folder with
`createDirectory`, runs `/azoth-study`, adopts the result with `workspaces.create`, and
starts `azoth-planner` with `startSession(workspaceId, …)` in one explicit state machine.
It MUST NOT use the multi-step shipped workspace picker for a study folder, and it MUST
offer a typed absolute path when the browse capability is absent.

The client injects `uiConversation`, `workspaces`, `remote.commands`, `remote.subagents`,
`remote.directoryPicker` and `remote.workspace` for these surfaces.

### The product brand

Azoth is the product; DeepSeek Harness is the runtime. `[brand]` in `harness.toml` declares
the product, tagline and icon; the launcher injects it as `__AZOTH_BRAND__` and the entry
sets `document.title`, the mobile-web-app title, the favicon links, the `sidebar.brand.mark`
and `sidebar.brand.name` occupants and the home copy. **The runtime's layout rewrites
`document.title` on mount and on every session-title change, with its own hardcoded
product name, after the entry applies** — the entry watches the title element and keeps
the product first (`Azoth — <runtime title>`), leaving a title that already starts with
it alone. The web overlay disables the shipped
`ui-brand-official` row so its whale and wordmark do not render. DSH-owned settings and
account pages keep their own copy because `ctx.locale.register` refuses a duplicate
namespace and the browser MUST NOT intercept DOM text; the static `index.html` title can
flash before the entry applies. Those residuals are stated, not hacked around.

The UI MUST NOT use a user-visible string or a DOM attribute as a selector. A surface that
needs the workspace uses a supported workspace-row action or
`startSession(workspaceId, { agentPreset, prompt })`. The UI MUST NOT read repository
files; all data arrives through a DSH remote, a session projection or a launcher-injected
table.

Copy lives in one module keyed by mode. Colours resolve through DSH theme tokens; a colour
name not defined by the shipped theme is a bug. The shared primitives
(`@deepseek-ai/dsh-client-ui-primitives`) are preferred, with a fallback only so the plugin
still renders when they are absent. Accessibility is a named manual checklist: labels,
focus order, dialog focus trap, keyboard dismissal, contrast and reduced motion; the studio
adds group labels, `aria-pressed`, a polite live announcement of the selected mode and no
motion. The node tests cannot verify these.

The browser entry is the only place a user-facing DSH surface is added. A new surface is a
component of this entry, not a second plugin row.

## Ownership and the plugin manifest

Every capability has one owner. The test is: process-wide state or schema goes to the host
plane; per-session capability goes to the preset plane. The launcher disables the host rows
a preset owns (`HOST_PLANE_ROWS`), so a tool id is registered exactly once. A preset that
mounts a tool the host also mounts MUST add the host row to the disable list, or this
contract MUST say why the tool is host-only.

`agents/deepseek/plugins.toml` is the machine-readable inventory. It declares every row the
launcher can emit, whether fixed or generated, its plane, its source, its owner, the modes
it appears in and the tests that cover it. It is a coverage declaration, not a composer:
the launcher remains the composer, and a stale manifest fails `--check`. A generated family
is declared once by rule (e.g. `preset-<skill>` from `skills.toml`), not enumerated per
row. Every emitted row MUST be covered by exactly one rule, and every rule MUST emit at
least one row.

The capability matrix (capability → owner → mount → consumers) is:

| capability | owner | mount | consumers |
|---|---|---|---|
| `azoth_help`/`catalogue`/`spec`/`intake`/`calc` | `azoth-calc` host plugin | host insert | every preset |
| `azoth_plan` and its gates | `azoth-plan` host plugin | host insert | every engineering session |
| `mcp__azoth__*` | `dsh-mcp-client` row | host insert | every preset |
| preset composition, personas, skill roots, delegation | launcher-generated preset rows | preset registry | sessions |
| skill catalog | `skills.toml` + export | global and scoped roots | presets |
| provider routes | `[providers]` (launcher) and DSH Settings → Models (web) | overlay + native settings | headless launch, sessions |
| Team board | `agent-team` host row | host row | team-enabled sessions |
| browser surfaces | `azoth-dsh-ui` | one client plugin | the web GUI |

## Settings and persistence

The overlay owns composition. The user settings layer owns provider profiles, model
selection, permission defaults and the preset default. The credential store owns key
values. The browser writes settings with revision-fenced mutations; a write that loses the
revision is refused and the draft is preserved. The browser's durable local state is
limited to browser-local UI choices (layout); team or mode definitions that must survive
across browsers require a host settings namespace, not a repository file.

## The check contract

`--check` writes nothing: children run with `-B` and `PYTHONDONTWRITEBYTECODE=1`, and
`DSH_HOME` is a temporary directory. It probes, in order:

| probe | what it proves |
|---|---|
| `repo` | the checkout has `skills.toml`, `python/src/azoth`, `agents/deepseek` and `Cargo.toml` |
| `python` | the interpreter imports azoth and prints its version |
| `dsh` | the runtime answers `--version` and is on the tested line |
| `node` | present and at the tested floor, only when the `npx` path is used |
| `azoth` | the CLI answers `--version`, or will build on launch |
| `flowsheet` | `azoth check` accepts `F` against the palette |
| `mcp` | a stdio `initialize` request and tool listing, under the name `azoth` |
| `bridge` | `python -m azoth.harness version` prints JSON, and `review` checks the worked dossier |
| `plugin` | `node --check` and `node --test` for the calculation plugin, the planning guard, `preset-root.js` and the browser entry |
| `workspace` | the checkout (or `--workspace`) is registered without reordering the store; a missing store is a warning because a launch seeds it |
| `preset` | the hierarchy's group coverage, prompts and counts; the engineer presets and their members; the deliverable experts |
| `ui` | the browser entry's `client.js` and `dsh.client` manifest exist in every engineering web mode |
| `cockpit` | the resolved runtime's web build carries the view-slot API (`>= minimum_web`); the line names the SDK/web version and the session-tab reach path. File existence is not this proof: `--verify-ui` boots the harness and asserts the tab renders |
| `provider` | the selected provider route and model are declared, or `none` when the app will choose |
| `providers` | which provider key variables are set, without reading their values |
| `skills` | the exported skills are present, current and not orphaned in both global roots and every scoped tree |
| `agent-index` | `tools/gen_agent_index.py --check` reports the index and both agent pages current, and `[hierarchy.namespaces]` maps every spec namespace to a declared group |
| `api-key` | the selected provider's key is set, or whether any provider key is set when there is no selection; its value is never read |
| `contract` | the manifest covers every emitted row both ways; one browser entry; one registry; every mode in the web roster; one provider source; the version/path pin; no alternate launcher; no DOM-text interception |

Each probe is `ok`, `warn` or `fail`; one line each, or `--json` for a report of the form
`{"schema":"azoth.launch-check/1","ok":true,"checks":[{"name":"repo","status":"ok","detail":"…"}]}`.
The exit status is `0` when no probe failed and `1` otherwise. The `contract` probe fails
on an undeclared row, a missing family member, a second browser entry or registry, a
second provider table, a version/path drift, an alternate launcher or a DOM selector.

## Failure modes and observability

| failure | required behaviour |
|---|---|
| DSH missing or on the wrong line | `--check` fails the `dsh` probe; a launch refuses rather than guessing |
| provider key missing or invalid | the provider advertises no models; Settings → Models stays available; the composer stays frozen |
| MCP startup failure | `failOnStartupError` fails the launch; `--check` reports the handshake |
| corrupt or missing workspace store | the launcher seeds or repairs without reordering; `--check` warns |
| a preset row fails to load | DSH names the row and the preset is marked broken; a session is refused before it starts |
| the browser entry is missing or broken | `--check` fails the `ui`/`plugin` probes; the server still starts only with the shipped UI |
| the runtime predates the view-slot API | `--check` fails `cockpit`; a web launch refuses before writing the overlay and names the required version; `--no-ui` is the explicit opt-out. `--verify-ui` is the render proof |
| a guard refusal | the tool result carries the reason and the plan-record line; the calculation is held, not silently dropped |
| a credential | never written to settings, stdout, the overlay or a log; `--check` reports set/unset only |

`--check` is read-only, including the probe probes that run node or python. A failure names
the capability and the file; it does not print secret values.

## Security and privacy

A launch requires `--permission-mode read-only` or `workspace-write`; there is no default.
Read-only leaves calculations and the in-memory flowsheet edits available while refusing
file writes. The launcher sets `DSH_PERMISSION_MODE` from that choice and never mounts
`sdk-minimal`, whose `danger-full-access` pin is the wrong default. A non-loopback host
requires `--allow-remote`.

The calculation and intake tools accept registry ids and a dossier only — no `eval`, no
shell, no import by a model-supplied string; a keycard path and a dossier path must be
under the working directory. The bridge caps inputs at 1 MB; the plugin caps a result at
4 MiB and times a call out at 120 s; the CLI caps its own output at 8 MB; the flowsheet MCP
client times a tool call at 60 s. The planning guard is per session, so a spawned subagent
opens its own plan. It gates `azoth_calc` and every bash command that runs an interpreter;
`azoth` and `python -m azoth.harness` are azoth and pass the same holds, and any other
interpreter needs a permit and the user's approval, or `--allow-external-compute` at
launch. It is a plugin policy over those tools, not an OS sandbox: an MCP tool or a future
tool could compute.

The trust boundaries are: the browser (authenticated by the DSH connection), the launcher
(local process), the DSH host (component), the MCP stdio child (local), and the model
provider (remote). A remote browser is outside the trust boundary unless the operator
provides TLS and a trusted proxy; `--host` alone is not an authentication story.

Telemetry: DSH ships an anonymous user id and its own analytics; azoth adds none. `--check`
sends nothing. A deployment that must not emit telemetry disables it in the DSH profile and
states that in its runbook.

The hierarchy's pool is `maxActiveSubagents` (64 by default), shared by the whole tree; DSH
queues nothing at the cap and returns `ACTIVATION_LIMIT_REACHED`, so the planner starts work
in waves. Delegation depth is two and a specialist mounts no `subagent` tool. Every child is
a full session with its own planning guard, so the pool is a token-cost ceiling, not a
target. A headless hierarchy session records its preset and cannot be resumed with
`--session-id`.

The library's models are `unverified` or `partially_verified`; a result is evidence for a
finding, not a design deliverable. The provenance block says which.

## Versioning, branching and the change checklist

The pinned release is `0.2.2-rc.5`, tested on Node 22; the `0.2.3` line needs Node 24.22.3
or later. The pin lives in `harness.toml`; the SDK range in `pyproject.toml` and the DSH UI
plugin's `engines.dsh` (`agents/deepseek/ui/package.json`) MUST contain it. The pip `agent`
extra resolves `0.2.2rc2`, whose web build is `0.2.2-rc.2`; that build carries the
view-slot, index-inject and session-projection APIs the cockpit uses, so it is the
`minimum_web` floor and the installed SDK is the preferred launch runtime. An upgrade
changes the pin in one place, runs `--check`, `--verify-ui` and the browser tests, updates
this page's compatibility line, and only then lands.

`origin/main` is the integration line. DSH work lands through short-lived branches; a
long-lived DSH branch is not a home for the app. A PR touching the integration MUST update
`plugins.toml` and this page, or state why no update is needed. The generated
`.claude/agents/` and `.opencode/agents/` mirrors are not a second source: they MUST be
generated from the same prompts or deleted, not hand-triplicated.

The change checklist for a new plugin, mode, provider, skill root, slot or setting:

1. Add the manifest rule in `plugins.toml` and the clause in this page. A browser slot that
   is a module of `azoth-dsh-ui` adds the clause and tests but no new row: the manifest
   records overlay rows, not browser slots.
2. Add or extend the owner's test; add the file to the `dsh-plugin` lane or the
   `agents/deepseek/` claim in `tools/test_scope.py`. A slot or browser surface also runs
   in the `dsh-e2e` lane, which the claim reaches.
3. Run `--check`, `--verify-ui` and the node tests; run the heavy Python lane once at
   close-out. **A UI claim is not done until `--verify-ui` renders it in a started session.**
4. Update the README only with a link and orientation, never a restated count or table.
5. If a user-visible surface is added, it is a module of `azoth-dsh-ui`; if a session
   choice is added, it is a preset; if a provider is added, it is `[providers]`.
6. If the change is a new app, a new launcher, a new runtime or a second provider table,
   stop: it is the fragmentation this contract exists to prevent.

## Worked output

[`case-studies/`](../../../case-studies/README.md) holds complete engineering packages produced
through the harness. The first, [`azoth-feed-08`](../../../case-studies/azoth-feed-08/README.md),
is the notebook-08 offshore-debottlenecking FEED follow-on: equipment, materials, manhours, cost,
a DEXPI PFD, reports, a project plan and an independent HAZOP close-out. Its README records the
prompts, the 23-minute and 7-minute rounds, and the roughly half-hour, roughly 12-million-token
session. The second, [`azoth-feed-09`](../../../case-studies/azoth-feed-09/README.md), is the
notebook-09 blue-hydrogen FEED follow-on: a solved 111.30 MW SMR + CCS basis, equipment, cost,
schedule, drawings, a report and an independent 10-node HAZOP.

## Licence

DeepSeek Harness is MIT. azoth and the launcher/plugin are AGPL-3.0-or-later. No DSH source
is vendored, and no third-party AGPL DSH plugin is used. The hosted DeepSeek API has its
own terms; a local open-weight deployment has the model's.
