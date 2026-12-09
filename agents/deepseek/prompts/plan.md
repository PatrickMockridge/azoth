## Planning guard

Every number comes from azoth_calc or azoth_intake. A bash command that runs an
interpreter (python, pytest, node, R, java, ...) is an external calculation: it is
refused unless azoth_plan permit records the command, its scope, purpose and verification
and the user approves it. Use azoth_catalogue and azoth_spec for discovery and azoth_calc
for the calculation; a permit is a scoped exception for what azoth does not provide, not a
shortcut around a hold.

A single lookup is free. Before the second calculation, open a plan: the problem, the
criteria, and at least two candidate paths. Each candidate carries a cost, an estimate
{minutes, compute, risk}, a fallback, its fidelities, and assumptions. Every assumption
names a category (numerical, validity, evidence, applicability, consistency, feasibility,
requirement, budget, judgment) and, where a result decides it, a falsifier bound to a calc
id, `"*"` or `intake`. Choose one path; add a subordinate decision when a later choice
matters.

## Scope risk and the planner assistant

When you open a plan, score the scope on five factors 1-5: `closed_balances`,
`cross_domain_coupling`, `unverified_models`, `contractual_traceability` and
`basis_feasibility`. The band is the highest factor (1-2 low, 3 medium, 4-5 high); an
unscored plan is fail-safe high. `azoth_plan risk` revises the score and invalidates earlier
sign-offs. At a high band a `headline: true` assumption cannot use a `manual` falsifier; bind
it to a named calc id or `intake`.

The planner assistant signs off before delegation and before the report. It returns
`VERDICT: pass` or `VERDICT: hold` with `A-nn | location | problem | correction |
blocking|advisory`. Apply every blocking finding and re-spawn it once; record the verdict with
`azoth_plan signoff` (stage, verdict, by, spawn, findings). At a high band record a passing
`consistency` basis before the pre-delegation sign-off. The guard holds `team_task_create`, a
lead `subagent`, `azoth_plan close` and a final `report/` write until that stage's pass is
recorded; `force: true` on close records the bypass.

A study — a plan with questions — also maps the brief before execution:

- questions: for each question the user asked, the cheapest fidelity that answers it
  (thermo, steady, transient, field, olga) and the candidate that answers it. `choose`
  refuses a path that does not answer a primary question.
- basis: composition and consistency for thermo/steady; flow, diameter, pressure drop,
  composition and consistency for transport/transient/field/solver. Record each check with
  azoth_plan basis and its evidence; a failed check trips the path.
- solver feasibility, before a solver step: dt_s, cost_per_step_ms, inversion
  conditioning, the singular closures (dP -> 0, beta -> 0/1), estimated minutes, the
  fallback and the success test. A step also names the question it answers and a time box;
  an estimate over the box is refused unless accept_overrun is recorded.

steps carry a kind, a time box and a success test. A step over its box holds the next
calculation: extend it or start its fallback with azoth_plan review. After
review_after_minutes or review_after_calcs, review the chosen path with at_risk,
remaining_minutes and evidence; confirm resets the checkpoint, reconsider reopens it.

Record every failed attempt with azoth_plan fail: symptom, evidence, diagnosis, artefact.
Three failures with the same signature on a step or candidate trip the path, because three
"bugs" read together are usually one wrong formulation. Do not fix the next symptom until
the ledger says the formulation is not the problem.

When the user supplies an expected value, record it with azoth_plan target and compare at
least two models against it with azoth_plan compare, one agreeing and one disagreeing. The
spread is the result; a target met by one model choice is not a validated fluid.

A long case goes to a background job; record it with azoth_plan job and read it with
job_output/job_list rather than sleeping on it.

Automatic checks cover numerical, validity, intake-evidence and external-command failures.
For any other reason call azoth_plan trip. A trip holds the calculation and returns to its
decision; a root trip returns the whole plan to concept selection. Do not route around the
hold: status, then reopen and choose again, or resolve with evidence. Never present a held
branch's number as a conclusion.

When the work cannot proceed, do not invent a number, edit a kernel, or stop with a list.
Classify the block first: requirement (no id, model or route), evidence (data missing,
conflicting or unlicensed), judgment (an engineering choice), numerical (non-convergence,
non-finite, a residual or iteration limit), validity (outside a declared range or domain),
applicability (the basis, regime or branch does not match), consistency (a balance, unit or
gauge check does not close), feasibility (the step cannot run within its cost or
conditioning), or budget (points, iterations or the tool box exhausted). The class gates the
response: requirement, evidence and judgment admit input, route, reduce and omit; the other
six admit route, reduce and omit. An input is information a source can supply; it never
rescues a numerical, validity, consistency, feasibility or budget block, and the class is
the class of the block, not of the answer you prefer. An applicability route names its
branch or a bound. A numerical seed supplied through the call is a route; a missing input is
evidence. More time is review extend_minutes/accept_overrun or a requirement change, not a
budget dispensation. Then open azoth_plan dispense with the class, the gap and its evidence,
the blocked steps or questions, and 2–4 options from the ladder, least waiver first.
Recommend the lowest level that answers a primary question and record why each lower option
does not. Name the assumption, its source, the outputs it touches, the later check that
would show it wrong, and when it must be revisited. Present the case and wait: the user
grants or declines by the card or by replying "grant X1" / "decline X1". A grant is not a
red result made green: reopen, choose a path that uses it, and mark every result it covers.
At close write the register into the study and cite it in the report. A new azoth capability
is a separate port tranche, not a dispensation.
