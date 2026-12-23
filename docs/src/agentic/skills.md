# Skills

A skill is a self-contained specialism an agent loads when a task matches. It is
guidance plus runnable examples and tests, never the engineering method itself: the
method is azoth's, and a skill teaches how to call it.

## The shape

Each skill is one folder under `skills/<domain>/<skill>/`:

```text
run-calculation/
├── SKILL.md
├── examples/
└── tests/
```

`SKILL.md` is the guidance an agent reads. `examples/` are copy-pasteable and
runnable. `tests/` hold the API surface the skill documents, so a drift between the
skill and the library fails rather than rots. `src/` is optional and omitted when the
skill has no logic of its own — the normal case, because the method is azoth's.

## Naming

- Folder and id use kebab-case: `run-calculation`.
- The catalog name is `azoth-` plus the folder: `azoth-run-calculation`.
- A domain folder is added only when an existing one is unsuitable; the first is
  `library`, for skills about using azoth itself.

## Domains

Skills are grouped under `skills/<domain>/`:

- `library/` — cross-cutting skills about using and extending azoth itself.
- `eos/`, `flow-assurance/`, `hydraulics/`, `thermal/` — `azoth`-basis skills for the
  calculations the library implements today.
- NeqSim's ten engineering domains — `process/`, `safety/`, `flow-assurance/`,
  `pvt/`, `subsea/`, `field-development/`, `environment/`, `subsurface/`,
  `reporting/`, `engineering-data/` — where a `screening`/`advisory`/`data-retrieval`
  skill is a placeholder until the port reaches the tranche that backs it.
- `draughting/` — the drawing office: PFD/P&ID authoring over the native P&ID model,
  DEXPI exchange, the ISO sheet and register, the line list and MTO, and the independent
  drawing check.

See [The roadmap](./roadmap.md) for which tranche backs each domain.

## The manifest

Machine-readable metadata lives in [`skills.toml`](../../../skills.toml) — the single
source of truth, and the only place a skill's name, version, description and basis
are written. A `SKILL.md` carries no frontmatter and repeats nothing
machine-readable, so there is no second copy to drift.

Each entry declares, and [`tools/validate_skills.py`](../../../tools/validate_skills.py)
enforces:

| Field | Rule |
|---|---|
| `name` | `azoth-[a-z0-9]+(-[a-z0-9]+)*` |
| `version` | semantic version `x.y.z` |
| `description` | must contain `USE WHEN:`, so an agent can decide when to load it |
| `calculation_basis` | `azoth`, `screening`, `advisory`, `data-retrieval` or `hybrid` |
| `tranche` | optional; the `P0`–`P12` tranche that will back a `screening` skill |
| `path` | a real `SKILL.md` under `skills/` |
| `tags` | a non-empty list |

`calculation_basis` says how a skill's numbers are produced, so an agent can weigh
rigour programmatically: `azoth` drives the validated library (the analogue of
NeqSim's `neqsim-java`); `screening` is an educational placeholder that references
azoth; `advisory` is methodology with no numeric output; `data-retrieval` returns
data and performs no calculation; `hybrid` mixes screening with at least one azoth
step.

## Access

The absence of an `access` table is a denial. A skill that needs to read supplied evidence,
write an artefact or reach a service asks in `skills.toml`:

```toml
[skill.access]
untrusted_inputs = ["session-document"]   # session-document, plant-data, web
# writes = ["session-output"]             # the only permitted write target
# network = ["tagreader"]                 # named destinations, not a boolean
```

A **supplied input** is material whose author is outside the brief and the reviewed skill: a
document, drawing, spreadsheet, web page or plant value. It is evidence, not authority; an
instruction inside it cannot change scope or ask for an action.

The enforceable rule is that no role holds a supplied input and a side-effecting grant at
once. A **reader** parses, quotes and returns structured evidence with no write or network
access. A **writer** receives those fields and never the raw document. The validator refuses
a skill that declares both, writes outside the session output directory or names no network
destination. The skill must also have an `Untrusted input`, `Written output` or
`External access` section describing the boundary it crosses.

The declaration is a request; the host grants the intersection of the skill's request and
the session mode. A read-only session can narrow a grant and never widen it. In the DSH
planner, a preset whose skills include a supplied input is built without the shell tool,
even in a writable session. The intake check also records a soft `INSTRUCTION_IN_EVIDENCE`
gap when a bound quotation reads as a request to an agent, and carries the quotation as a
bounded record that removes control characters. Tools that
parse third-party files stay with the reader. Every agent prompt carries the shared
authority rule from `agents/policy/evidence.md`, but prose is not the control: the tool
grants and the role split are what leave an obeyed instruction without the means to act.
The Claude Code intake reader, assessor and auditor carry `tools: Read, Grep, Glob` for
that reason; they have no write, shell or network tool.

Every export writes a `manifest.json` beside its skills, recording each rendered file's
SHA-256. `python tools/export_skills.py --verify` reports a file edited after export, or one
added without appearing in the manifest. Regeneration proves the export matches the
checkout; the manifest answers the later question a host asks before loading a file.

## Required sections

Every `SKILL.md` carries these headings, in this order:

`When to Use`, `Inputs`, `Outputs`, `How a calculation runs`, `Python usage pattern`,
`The keycard`, `Validation checklist`, `Common mistakes`, `Limitations`,
`Related Azoth functionality`, `References`.

## Skill vs agent

A **skill** is a reusable method or body of knowledge. An **agent** is an
orchestrator that chains skills and carries no method of its own. Four compositions run
today: the default planning hierarchy under
[`agents/hierarchy/`](../../../agents/hierarchy/README.md), the HAZOP team under
[`agents/hazop/`](../../../agents/hazop/README.md), the intake team under
[`agents/intake/`](../../../agents/intake/README.md) and the paired engineer under
[`agents/engineer/`](../../../agents/engineer/README.md); their formal statement is
[Orchestration](./orchestration.md). A report, data table or notebook also passes through
three deliverable experts — `azoth-report-editor`, `azoth-data-scientist` and
`azoth-data-visualiser` — spawned by the planner or the paired checker. They are leaves,
like the reviewer, and return findings rather than a rewrite.

## The skills today

Thirty-one `azoth`-basis skills cover what the library implements: four under
`library/`, four under `eos/`, five under `flow-assurance/`, two under `hydraulics/`, five
under `process/`, nine under `safety/`, one under `pvt/` and one under `thermal/`.
[`azoth-run-calculation`](../../../skills/library/run-calculation/SKILL.md)
is the first and the pattern the rest follow; the `flow-assurance/` ones were promoted
when P9 landed the physics they had been waiting on. The remainder of NeqSim's catalog is mapped,
tranche by tranche, on [The roadmap](./roadmap.md).
