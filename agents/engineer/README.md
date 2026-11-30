# Engineer orchestrator

The engineer runs as a pair: an **originator** who plans and calculates, and a **checker**
who owns the brief's numbered scope, validates the deliverable, challenges the method and
the plan, and signs. The pipeline is

`brief → scope → plan → calculate → challenge → sign`

and the formal composition is in
[`docs/src/agentic/orchestration.md`](../../docs/src/agentic/orchestration.md).

## Roles

- **checker** — the session root. It numbers every obligation in the brief before any
  calculation, sends the register to the originator, spawns it once, and manages it by
  messages. At completion it runs the scope, methodology and planning-revisit challenges,
  returns a numbered correction order, and signs or returns. It does not do first-pass
  engineering; its own calculations are spot checks.
- **originator** — the checker's sole subagent. It owns the engineering `azoth_plan`, runs
  the calculations, names the card and EOS on every row and conclusion, answers findings
  with new calculations, and writes the `prepared_by` block. It does not sign and does not
  present to the user.

## Selecting the mode

`python tools/launch_dsh.py web --permission-mode read-only` registers three presets:

- `azoth-engineer` — solo, the default.
- `azoth-engineer-checker` — the paired mode; its new-session label is
  "Engineer — paired (checker + originator)".
- `azoth-engineer-originator` — the pair member, spawned by the checker.

The mode is chosen per session with DSH's new-session agent-preset chip or Settings →
Agent presets. It locks after the first turn. The headless one-shot has no preset roster
and runs solo only. The `azoth-plan` guard is per session: the originator owns the
engineering plan and hands over a digest and the non-forced `azoth_plan close`; the checker
keeps a separate verification plan.

## The completion challenge

The checker tests every requirement against evidence, not prose: scope coverage; card and
code provenance; base versus sensitivity; first liquid against dew; grid endpoints; units
and normalization; transient `dt`, CFL, table bounds, feed and balances; the API surface;
basis closure; convergence and omissions; code defaults against the report; and the
required outputs. It then revisits the plan: fired falsifiers, unanswered primary
questions, and a close without `force`. The twelve checks and the three plan questions are
written out in `agents/deepseek/prompts/engineer-checker.md`.

## The deliverable review

When the deliverable is a report or document, or carries a chart, data table or notebook,
the checker also spawns the deliverable experts on the originator's first draft:
`azoth-report-editor`, `azoth-data-scientist` and `azoth-data-visualiser`. They return
numbered findings, not a rewrite. The originator applies the blocking findings, re-runs
the notebook or figure script and records each rejected finding with a reason; the
checker re-sends the corrected deliverable once. A finding that changes a headline number
re-enters the methodology checks before the signature.

## The second signature

The report ends with one scope-coverage table — requirement, brief words, evidence, check,
verdict, originator, checker — and a `prepared_by` block followed by a `checked_by` block.
The checker signs only when every requirement has evidence and PASS, every mandated
sensitivity is present or dispensed, the headline is reproduced on the declared base card,
the numerical and basis checks pass, no failed model is presented as a result, and the plan
is closed without `force`. The table and the blocks are the deliverable's verification
record, not a project diary.

## Limits

The checker is a second signature, not a proof: it is another session of the same model.
Independent recalculation, source and spec inspection, and the evidence demands are the
compensating controls. The results are `unverified` or `partially_verified` screening
values. A written deliverable needs `--permission-mode workspace-write`; a read-only run
can still review and sign in the conversation, but it has no draft on disk for the
deliverable experts to read. DSH has no hidden-preset flag, so the originator and the
three experts are visible in the selector; their prompts stop if they are chosen as a
root.

Setup: [`agents/README.md`](../README.md) and
[`agents/deepseek/README.md`](../deepseek/README.md).
