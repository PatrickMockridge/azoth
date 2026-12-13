# Running the Azoth app

The Azoth app runs on DeepSeek Harness (`dsh`), the runtime the agentic layer executes on.
The launcher exports the skills, mounts the calculation plugin, the planning guard and the
demo flowsheet, and starts either a browser app or a one-shot session. This page is the
task-oriented manual.
The normative contract — the one-app invariants, ownership, the plugin manifest, providers
and the bridge — is [the DeepSeek Harness chapter](../agentic/harness.md); the setup view is
[`agents/deepseek/README.md`](../../../agents/deepseek/README.md).

## Start it

```bash
python tools/launch_dsh.py --check
python tools/launch_dsh.py web --permission-mode read-only
python tools/launch_dsh.py headless --permission-mode read-only "Size a pump for 100 m³/h"
```

`--check` is read-only: it reports what is installed, what the overlay would mount and
whether the contract is met. `web` opens the browser app; `headless` runs one prompt and
prints the answer. A launch requires `--permission-mode read-only` or `workspace-write`.

The common choices are `--flowsheet PATH` for the case to open, `--study hazop` or
`--study intake` for a study roster, `--no-team` for the solo engineer, `--max-agents N`
for the live subagent pool, and `--persona software` for DSH's coding preset. `--help` lists
the rest, and `--print-config` prints the generated overlay without launching.

## First run: connect a model

A web launch starts with no model. The welcome card offers the provider routes the launcher
declares; choose one and save its key in DSH Settings → Models. The endpoint comes from the
provider's DSH catalog, not from azoth. A route with no key advertises no models, and the
composer stays frozen with the reason and the place to fix it. Once a key resolves, that
provider's default model is selected automatically; the composer's model menu changes it,
and later edits live in Settings → Models.

A headless launch names its route with `--provider` and optionally its model with
`--model`; the key must already be present. The key goes to DSH's credential store, never
to the log or the terminal.

## The surfaces

The new-session screen has a hero card, a row of starter questions and a session-mode
panel. The hero card says what the app is for: FEED here means Front-End Engineering
Design, the demo flowsheet is loaded by default, and results are screening values, not
design deliverables. The starters put a complete plant-terms question in the composer.

After the first turn, the conversation header carries a **Project** tab beside `Chat` and
a compact project strip; the tab shows the agent tree, the contract Gantt, the
producer/checker matrix, sign-offs and the typed delegation form. Both are session-scoped:
the new-session screen hides the conversation header, so they appear only once a session
has started. `New study workspace`, in the session-mode panel, is available on the
new-session screen and needs no turn.

The session-mode panel and the DSH preset chip read one roster. **Planner** routes the
question through group leads and specialists with a reviewer; **Engineer — solo** is one
engineer for a lookup or a small task; **Engineer — paired** has a checker who owns the
brief's scope and signs. The HAZOP and intake modes are four-role studies. The choice locks
after the first turn, and [the agentic layer](../agentic/index.md) describes each
composition.

## Scope risk and the planner assistant

Before a Planner session delegates, it scores the scope on five factors, each 1-5: closed
balances, cross-domain coupling, unverified models, number traceability and basis
feasibility. The band is the highest factor (low 1-2, medium 3, high 4-5); an unscored plan
is treated as high. An `azoth-planner-assistant` reviews the plan before delegation and, for
medium and high risk, the draft before the report; at high risk a closure calculation must
pass before the first sign-off. The score and sign-offs are in `azoth_plan status` and the
report's Risk and assurance table.

## Ask a question

Ask in plant terms — a pump, a pipe, a separator, a relief case, a fire case. The
calculation tools list the catalogue, read a specification, review a supplied dossier and
run a registered id. A result carries its warnings, its provenance block and its source.
Models are `unverified` or `partially_verified`, so a result is evidence for a finding, not
a design deliverable.

The planning guard asks for a plan before the first calculation, records the candidates
considered, and reviews after a checkpoint. A command that runs an interpreter other than
azoth is external compute: it needs a permit and your approval, or `--allow-external-compute`
at launch. A scope departure is put to you as a dispensation rather than applied silently.

## Choose a calculation

Ask in plant terms and let the catalogue choose; do not type an id from memory. The five
steps are the same on every surface:

1. Restate the question as the quantities it needs and the decision it supports.
2. Find candidates with `azoth_catalogue` — a plant-word `query`, a `namespace`, or a
   `group` — and read each item's purpose `summary`.
3. Read `azoth_spec` for the inputs, units, valid range and assumptions.
4. Prefer a `verified` or `partially_verified` azoth id over a `screening` placeholder; if
   no id exists, say so rather than inventing a number.
5. Run, then read the warnings and the provenance block before using the result.

The complete index is [`agents/index.toml`](../../../agents/index.toml); the readable
version is [the calculation index](../agentic/calculation-index.md), and the situation map
is [Choosing a calculation](../agentic/choosing-a-calculation.md).

## The demo flowsheet and studies

The default case is the demo flowsheet. The flowsheet tools read the document, its
diagnostics, its report and the catalogue, and edit it in memory; `--no-flowsheet` starts
without a case.

`--study hazop` composes the chair, process, safety and scribe roles and records the
worksheet on the DSH team board; it needs a flowsheet and the web profile. `--study intake`
composes the clerk, reader, assessor and auditor and returns a verdict on the supplied
evidence. A report, data table or notebook also passes through the deliverable experts
before it is issued.

## Permissions and trust

`--permission-mode` is mandatory. `read-only` keeps calculations and in-memory flowsheet
edits available while refusing file writes; `workspace-write` permits them. A non-loopback
`--host` requires `--allow-remote`; a remote browser is outside the trust boundary unless
the operator provides TLS and a trusted proxy.

The browser reads no repository file. It receives the provider table and the address of
this manual from the launcher, then uses DSH's remote APIs and session projections for
everything else. [The contract's security section](../agentic/harness.md#security-and-privacy)
states the caps, the trust boundaries and the telemetry position.

## Troubleshooting

| Symptom | What to do |
|---|---|
| The composer is frozen and no model is listed | Connect a provider and save its key in Settings → Models. A route with no key advertises no models. |
| I cannot find the Project tab | It appears in a started session's header, beside `Chat`, after the first turn; the new-session screen hides the conversation header. `New study workspace` is on the session-mode panel. `python tools/launch_dsh.py --verify-ui` proves the surface renders. |
| `--check` fails | Read the failing probe: it names the path, plugin, pin or contract clause. `--check` sends nothing and is safe to repeat. |
| A spawn is refused with `ACTIVATION_LIMIT_REACHED` | The live pool is at its cap. Lower `--max-agents` or let the planner work in waves. |
| A spawn or close is refused with `AZOTH_RISK_*` | The scope-risk gate is holding delegation or the report: score the plan, spawn the planner assistant, apply its blocking findings and record `azoth_plan signoff`. |
| A headless hierarchy session cannot be resumed | That is the headless profile's rule; start a new session. |
| The manual link is missing in the app | The launcher had no `[manual].url` to inject. Check `harness.toml` and `--print-config`. |
| A HAZOP or intake study was refused | Both are web-profile experiences; HAZOP also needs a flowsheet. |

## Where to read next

- [The DeepSeek Harness chapter](../agentic/harness.md) — the normative contract, launcher
  flags, providers, the tool surface, the bridge envelopes and the check report.
- [The agentic layer](../agentic/index.md) — the compositions and the skills.
- [Orchestration](../agentic/orchestration.md) — the role-process form of a team.
- [`agents/deepseek/README.md`](../../../agents/deepseek/README.md) — setup and orientation.
- [Python scripting and Jupyter](./python.md) — calling the library directly.
