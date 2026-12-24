# The closure contract

A calculation whose answer is defined by coupled equations has a failure mode that a
formula does not: it can look closed while a direction is still free, or close a
direction with a bound, a clamp or a stopping rule that is not part of the equations.
This page states the contract for such a calculation. It is normative for the shape of
an implicit calculation, as the rest of this section is normative for its types.

It is an explicit azoth extension, not a NeqSim port. The executable form is
`crates/azoth-closure` and its Python mirror `azoth.closure`; the ionic reactive flash
is the first case study and is stated in
[the reactive-electrolyte contract](../architecture/reactive-electrolyte-contract.md).

## What a calculation declares

A **closure-critical** calculation is one whose state is not an explicit function of
its inputs: a flash, a network, an inverse problem, an equilibrium or an optimiser. It
declares:

- the free unknowns `x`, each with a name, unit, positive scale and domain;
- the parameters `p`, with the model or reference state behind each;
- the equality residuals `F(x; p) = 0`, each with a name, unit and positive scale;
- the inequalities `g(x; p) <= 0` and their kind, with the rule that decides the active
  set;
- the declared free dimension `d`: zero for a closed state, or the dimension of an
  explicit continuation manifold;
- any branch, and any equality row declared redundant.

The declaration is a claim that the calculation is well posed. It is not trusted. An
evaluation is audited against it.

## Degrees of freedom

Let `J` be the Jacobian of the scaled equality residuals with respect to the scaled
variables. Scaling is the declared scale of each equation divided by the declared scale
of each variable, so every entry is dimensionless before any rank decision. Let `J_a`
be the rows of the active inequality gradients, scaled the same way. Rank is numerical
rank under a relative singular-value threshold, never a count of rows.

The free dimension is

```
dof = n - rank([J; J_a])
```

for `n` variables. A right null vector is a direction in the variables that no
equation or active constraint sees. A left null vector of `J` is a combination of
equations that cancels.

- For a closed calculation `dof` must be zero. For a continuation manifold `dof` must
  equal the declared `d`; the remaining basis is the declared manifold and nothing
  else.
- A non-empty right null space is a free direction, not an invitation for a solver to
  pick a value from its initial guess.
- A non-empty left null space is either a redundant equation declared as such, with the
  physical closure still meeting the degree-of-freedom test, or a failure. A duplicate
  row can make the row count equal the unknown count while a missing equation is still
  missing.
- A bound, floor, clamp or regulariser cannot supply a degree of freedom silently. It
  is a declared inequality with a gradient and a multiplier, or it is not in the count
  and is reported as a limitation. An active inequality needs strict complementarity: a
  positive multiplier for `g = 0`, and a zero multiplier away from it.
- Every residual is produced in the unit its equation declares. That unit is checked
  before any scaling; a residual that looks small in bar is not a residual in pascal.

## The certificate

An audit issues a certificate only when the evaluation is converged, every residual
has its declared unit and lies below the scaled tolerance, no variable leaves its
domain, every inequality satisfies complementarity, the free dimension equals the
declared one, and any left null space is covered by a declared redundant equation.

The certificate carries the numerical record: the largest scaled residual and the
equation that carries it, the rank of the equality and active systems, the singular
values and a condition estimate where the combined system is square and nonsingular,
both null-space bases, the active inequalities, the domain margins and the branch. A
result without this record is not a solution.

The guarantee is local. A certificate states that the declared equations and
conditions hold at the reported state. A nonsingular `J` means the solution is locally
unique; a singular `J` is reported as a free direction, fold or non-unique state, and
the calculation does not claim closure there. Convergence of an iteration count or a
model's own success flag is not a certificate: a solver stopped at its iteration limit,
a line-search failure or a bound is refused.

## Directions, continuation and derivatives

Each direction of a calculation is its own `(x, F, active set)` declaration. A change of
direction changes the equations, not just the starting point. The active set is a branch,
not a guess: the model supplies every inequality's value, gradient and multiplier, and
the solver adds a violated inactive inequality or releases an active one whose multiplier
is not positive before it certifies the settling set. Continuation declares a
parameterised manifold and tracks a branch; a fold is detected and not crossed silently,
using a stated singular-value threshold in scaled variables. A solution derivative uses
the implicit function theorem from the certified `J`, and is refused where `J` is
singular. A property query evaluates the model afresh at the reported state and must
reproduce the carried values.

The ionic reactive flash directions in issue #6305 are the acceptance matrix for the
first case study. Each cell is either certified by this contract or explicitly refused
for a named model. The provisional rule for which calculation categories inherit this
contract and its Lean proof obligation is
[Closure-critical calculation categories](../architecture/closure-critical-policy.md).

## What this page does not claim

The audit does not prove that the declared equations are the right physics, that a
model's Jacobian is correct beyond the values supplied, or that a stationary solution
is a global minimum. Those are separate claims, carried by the model's own specification
and by the stability condition for the case. The closure contract makes the local
closure and its failure modes explicit and checkable.

Every certificate carries the `azoth.closure` explicit-extension provenance block from
`specs/extensions/closure.toml`; the methods, limits and implementation paths are in the
[explicit extension register](../architecture/extensions.md). The contract-level Lean
proof of linearized closure, element-potential stationarity and ion-free gas admissibility
is [The thermodynamic phase](./phase.md).

*Status: **checked** — the declaration, degree-of-freedom audit and certificate are
stated and checked; a damped Newton solver with an active-set loop, continuation and
implicit sensitivity are checked on synthetic closure fixtures in both languages; the
ionic case study is the first checked case, with its remaining directions refused.*

*Enforcement: check — `crates/azoth-closure/tests/closure.rs` refuses the underdetermined, redundant, hidden-clamp, unit-mismatch and non-converged fixtures, `crates/azoth-closure/tests/solver.rs` checks the solver, fold, root and sensitivity fixtures, `python/tests/test_extensions_agreement.py` compares the two implementations, and `tools/check_extensions.py` holds the extension record and provenance.*
