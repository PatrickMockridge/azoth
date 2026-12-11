# Planning hierarchy

The default agent: a planner that maps the request to eight group leads, each of which
answers a single-skill task itself or spawns one specialist per skill. The pipeline is

`question → group → skill → result`

The planner carries no domain method. A lead carries its group's answer, not its
method. A specialist owns exactly one catalog skill and cannot delegate. The reviewer
is a peer of the leads and checks units, provenance and claims independently.

| Lead | Domains |
|---|---|
| `azoth-lead-core` | library, eos, hydraulics, thermal |
| `azoth-lead-pvt` | pvt, subsurface |
| `azoth-lead-process` | process |
| `azoth-lead-safety` | safety |
| `azoth-lead-flow` | flow-assurance, subsea |
| `azoth-lead-field` | field-development, environment |
| `azoth-lead-data` | engineering-data, reporting |
| `azoth-lead-draughting` | draughting |

Depth is two: planner (0) → lead (1) → specialist (2). A specialist mounts no
`subagent` tool, so a third-level spawn is impossible. The live pool is
`[hierarchy] max_active_subagents` (64 by default); `--max-agents` overrides it. DSH
queues nothing at the cap, so the planner keeps unstarted tasks and starts them as
agents finish.

The planner sees the full catalog for routing. A lead's skill filesystem is scoped to
its domains, and a specialist's to its one skill; the launcher writes those trees to
`.dsh/agent-skills/<preset-id>/`.

A deliverable goes through a second, editorial pass. After the claims pass the reviewer,
the planner writes a report, data table or notebook to its first draft and spawns the
deliverable experts: `azoth-report-editor` for prose, structure, evidence tables,
captions and carried limits; `azoth-data-scientist` for data handling, statistics and
notebook reproducibility; and `azoth-data-visualiser` for every chart. They are leaves at
depth one, like the reviewer, and return numbered findings rather than a rewrite. The
planner applies the blocking findings, re-runs the notebook or figure script and re-sends
the draft once. The list is `[deliverables] experts`, independent of `[hierarchy]`,
because the paired checker spawns the same three.

Runnable through the default `tools/launch_dsh.py web --permission-mode read-only`, and
in headless: the `preset-root.js` plugin selects the planner at `agent/created`, and a
headless hierarchy session cannot be resumed. `--no-team` chooses the solo engineer as the default,
solo by default. The group table is `[hierarchy.groups]` in
[`agents/deepseek/harness.toml`](../deepseek/harness.toml); every catalog domain must be
assigned exactly once or the launch fails.

Setup: [`agents/README.md`](../README.md) and
[`agents/deepseek/README.md`](../deepseek/README.md).
