# Orchestration

The calculus states a calculation — a unit operation, a keycard, a process. This
page states an engineering team in the same language: a composition of
role-processes communicating over message channels, and a HAZOP as one such
process. It is the same machinery as the flowsheet, applied to agents rather than
to unit operations.

## A team is a process

A **role** is a named process: a procedure quoted as `@role` and re-entered as
`*role` ([Reflection](../calculus/rho.md)). A **team** is the parallel composition of its
roles:

```
team  ::=  chair | scribe | process | safety | ...
```

Each role reads the channels it owns and writes the channels downstream roles
read, as a unit operation reads its inlets and writes its outlets
([Processes](../calculus/process.md)). The channels carry **findings**, not streams: a
deviation, a cause, a safeguard.

**Claim (a team is a composition).** A team is barbed-bisimilar to the parallel
composition of its roles, each role a process whose only free names are its
declared channels.

*Status: **executed, not proved**. DeepSeek Harness runs the team as a root agent with
role presets and a task board; the claim is what that execution is checked against, and
the proof would still be the Lean layer.*

## A HAZOP is a process

A HAZOP passes each node and guideword through a fixed pipeline:

```
guideword → deviation → cause → consequence → safeguard
```

as a process `hazop`, each stage a role reading the previous stage's channel and
writing the next. The worksheet is the serialisation of that process: `@hazop`
turns the procedure into data, and `*` re-enters it.

**Claim (a HAZOP worksheet round-trips).** Quoting a HAZOP and dropping it back is
the same HAZOP.

*Status: **specified**, and it is not independent of [rho.md](../calculus/rho.md)'s round
trip: it is that theorem at the process `hazop`. It is named here because a reader
checking the orchestration layer wants the instance, not the general statement.*

## An intake review is a process

An intake review passes the supplied material through a fixed pipeline:

```
source → claim → binding → verdict → request
```

as a process `intake`, each stage a role reading the previous stage's channel and writing
the next: the reader writes sources and claims, the assessor writes bindings, the
deterministic checker writes the verdict and the register, and the clerk writes the
requests into the report. A **hard** gap means a target has no construction and is not
run; a **soft** gap is a licensed inference or a lower source rung, and it runs flagged.
The dossier is the serialisation of that process: `@intake` turns the procedure into data,
and `*` re-enters it.

**Claim (an intake dossier round-trips).** Quoting an intake review and dropping it back is
the same review.

*Status: **specified**, and it is the round-trip claim at the process `intake`.*

## An engineering study is a process

An engineering study passes the brief through a fixed pipeline:

```
brief → scope → plan → calculate → challenge → sign
```

as a process `engineer`: the checker numbers the brief and owns the scope register, the
originator plans and calculates, and the checker challenges the scope, the method and the
plan before it signs or returns a finding. A returned finding re-enters at the correction it
names. The scope-coverage table is the serialisation of the run: `@engineer` turns the
procedure into data, and `*` re-enters it.

**Claim (an engineering study round-trips).** Quoting an engineering study and dropping it
back is the same study.

*Status: **specified**; the DSH preset pair executes it, and the proof would still be the
Lean layer.*

## The agents

The default composition is the planning hierarchy in
[`agents/hierarchy/`](../../../agents/hierarchy/README.md): a planner maps each question to
one of eight group leads, a lead answers a one-skill task itself or spawns one specialist
per catalog skill, and a reviewer checks the assembly. It is two levels deep — planner (0),
lead (1), specialist (2) — and a specialist mounts no delegation tool. A deliverable that
is a report, or carries a chart, data table, notebook, drawing or calculation sheet, also
passes through five leaf experts at level one — `azoth-report-editor`,
`azoth-data-scientist`, `azoth-data-visualiser`, `azoth-drawing-checker` and
`azoth-calculation-checker` — which the planner spawns after assembly and the paired
checker spawns before it signs. HAZOP, intake and the
engineer pair — [`agents/hazop/`](../../../agents/hazop/README.md),
[`agents/intake/`](../../../agents/intake/README.md) and
[`agents/engineer/`](../../../agents/engineer/README.md) — are the other compositions: the
roles above, the skills each chains, and the pipeline, in the terms this page fixes. HAZOP
runs through `tools/launch_dsh.py web --permission-mode read-only --study hazop`, which
mounts the chair as the root preset and the process, safety and scribe roles as subagent
presets over the DeepSeek Harness Team board. Intake runs with `--study intake`, mounting
the clerk and the reader, assessor and auditor. The engineer pair is not a `--study`: the
web app registers the solo and paired presets, and the new-session agent-preset chip selects
one per session. The web profile is required for the studies and the pair: the headless
one-shot composes no preset roster. The default hierarchy also runs headless, where
`preset-root.js` selects the planner at `agent/created` and a recorded preset cannot be
resumed. The tool schema a model is handed — `@tool` and `*tool`, the same reflection
surface a GUI side panel or a notebook offers — is
[the middleware](../architecture/middleware.md), served by `azoth mcp`.

## What is not here

The runtime is DeepSeek Harness, not an azoth module: azoth owns the specification and
the role definitions, and `tools/launch_dsh.py` composes them into a DSH profile. The
claims above remain **executed, not proved** — the same "specified until a proof exists"
discipline as the process and reflection layers, with the Lean layer still the place a
proof would live.
