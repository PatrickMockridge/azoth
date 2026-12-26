# Provisional specification: closure-critical calculation categories

This page is a **provisional architectural specification**. It says when a
calculation category is subject to azoth's closure contract, what that obligation
contains, and what the associated Lean proof must establish. It is provisional because
the scope criteria and the category-level enforcement are being introduced while the
first case study is still the only fully worked instance; it is nevertheless normative
for new and changed categories that meet the criteria below.

It is a deliberate architectural choice and a divergence from NeqSim's
per-solver convergence conventions. It builds on the principles already normative in
[the specification](./specification.md) — calculations are declared, written twice from
one declaration, and carry provenance instead of an uncheckable status — and applies
them to the class of calculations whose state is defined by equations rather than by an
explicit formula. NeqSim remains the differential oracle. A divergence from NeqSim is a
finding to explain, not a reason to weaken the contract.

## Why this exists: the reactive-electrolyte history

The trigger was the reactive-electrolyte flash work, in this order:

1. NeqSim issue [#6216](https://github.com/equinor/neqsim/issues/6216) reported that an
   electrolyte phase state after a reactive flash could depend on initialization
   history and disagree with a fresh evaluation at the reported composition. NeqSim
   [#6222](https://github.com/equinor/neqsim/pull/6222) fixed that concrete symptom.
2. An independent implementation of the same calculation exposed the larger gap:
   the behaviour was defined operationally through the Java solver, while the complete
   state, equation space, reference states, phase admissibility, caloric partner and
   stability conditions were not written down. That became NeqSim issue
   [#6305](https://github.com/equinor/neqsim/issues/6305), with the upstream draft
   documentation in [#6317](https://github.com/equinor/neqsim/pull/6317).
3. Azoth's first attempt is PR [#204](https://github.com/PatrickMockridge/azoth/pull/204):
   the general [closure contract](../calculus/closure.md), the
   [reactive-electrolyte state contract](./reactive-electrolyte-contract.md), executable
   audits in Rust and Python, and the contract-level Lean proof in
   [the thermodynamic phase](../calculus/phase.md).
4. The review of NeqSim PR [#6329](https://github.com/equinor/neqsim/pull/6329) against
   PR #204 found useful concrete fixes — a common ionic/neutral potential scale,
   declared-reaction alignment, spectator conservation, liquid-root reference and
   recovery tests — but also showed that a better solver patch still did not define the
   state contract: convergence remained residual-based, the reference shift was
   state-dependent, ionic reactive stability was weakened, the gas ion floor was still
   numerical, and PH/PS caloric consistency remained incomplete.

The conclusion is category-level rather than one more bug fix: when a calculation
category has the structure of a coupled implicit state, the repository must require the
contract and its proof for the category as a whole.

## When a category is closure-critical

A **calculation category** is a family of related calculations or models, not a single
spec entry — for example, a family of flashes, equilibria, stability problems, network
solves or inverse problems. A category is **closure-critical** when any of the following
holds:

- its state is defined by simultaneous equalities and/or inequalities rather than by an
  explicit formula, with more than one unknown (phase amounts or compositions, reaction
  extents, element potentials, an active phase set, or a root);
- its answer depends on an active set, phase selection or appearance/disappearance, a
  branch, a root choice, or the starting state;
- residuals, element/charge balances, fugacity equality or stability are checked by
  convergence or acceptance code rather than guaranteed by construction;
- a returned state is consumed by a property query, restart, continuation, optimisation
  or another calculation that must reproduce the same state;
- the category has a known silent-failure mode: a free direction, a duplicate or missing
  equation, a hidden clamp/floor/default, a non-unique split, or a model-substitution
  boundary; or
- the category is central enough that independent implementations or model substitutions
  are expected to have to agree on its state.

A category whose state is an explicit function of its declared inputs — a direct
correlation, a one-line property formula, a conversion with no solved unknown or active
set — is **not** closure-critical and is not affected by this provisional policy.

Classification is recorded in the category's first explicit-extension record or spec:
a spec in scope marks `closure_critical = true` and carries its `[closure]`
declaration; `tools/check_closure.py` refuses a marked spec without that declaration.
When a category is in scope, the obligation applies to its directions and model rows,
not only to the first spec that happened to be marked.

## Obligations of a category in scope

A closure-critical category must make the following declarations and checks part of its
definition, not an optional solver detail:

1. **State and equation space.** Declare the unknowns `x`, parameters `p`, equality
   residuals `F(x; p) = 0`, inequalities and admissibility conditions, scales, units,
   domains, declared free dimension, branch and any declared redundant equations.
   Rounding, floors, clamps, seed-charge adjustments and defaults are either declared
   transformations with limits or they are not part of the closure.
2. **Model, reference and caloric declaration.** For every phase model declare and
   bound the model identity, phase admissibility, reference state (including solvent and
   infinite-dilution convention), the temperature/pressure dependence of that reference,
   and the enthalpy, entropy, heat capacity and volume used as the caloric partner of
   the chemical potentials. These must come from the same state evaluation; a separate
   correlation is not an acceptable partner.
3. **Closure audit and certificate.** Every accepted state returns a certificate with the
   scaled residual, rank and condition estimate, left and right null-space bases, active
   inequalities and multipliers/strict complementarity, domain margins, a fresh model
   evaluation, termination reason, branch and local-uniqueness/fold status. A solver
   success flag or an iteration limit is not a certificate. A free direction, duplicate
   equation, hidden bound or failed complementarity is refused or reported as a fold or
   non-unique state, not smoothed away.
4. **Directions and state reuse.** TP/PH/PS and other specified directions have their own
   `(x, F, active set)` declaration. Continuation tracks an explicit parameter manifold
   and detects folds; sensitivity uses the certified Jacobian and refuses where it is
   singular; property queries evaluate the model afresh at the reported state; restart
   and warm starts do not change the branch or hide a history-dependent correction; model
   substitution records which directions are certified and which are refused.
5. **Lean proof obligation.** The mathematical core of the category is stated and proved
   in `lean/Azoth/`, with each theorem named from the normative page, a non-vacuous
   witness where the claim could otherwise be true by emptiness, and the theorem or its
   witnesses gated with `#print axioms` in `lean/Azoth/Axioms.lean`. The proof must say
   what it does **not** establish: a particular EOS, existence or global Gibbs
   minimisation, numerical rank/tolerances, or correspondence to an implementation,
   unless separately formalised. A claim that cannot be formalised stays **specified** or
   **characterised** and is not dressed as a theorem.
6. **Executable evidence.** The executable layer has adversarial fixtures for the
   silent-failure modes, a fresh-evaluation check, refusal tests for every unsupported
   direction or model, and agreement between the Rust and Python implementations on the
   same stated cases. A green solver test is not a substitute for the certificate or
   the proof.
7. **Provenance and boundary.** The closure layer and every category in scope are
   explicit azoth extensions unless they are genuine NeqSim ports. Their records under
   `specs/extensions/` name the methods, limits, registered calculations and declared
   reference routes; no numeric surface is left as a parallel path outside the
   registered boundary or an explicit extension.

## Provisional boundary

This specification is provisional in the following narrow sense:

- it applies now to new or changed calculation categories that meet the criteria above,
  beginning with the reactive-electrolyte category and its first TP/stability slice;
- it does **not** retroactively reclassify every existing port, and an existing
  calculation is not called closure-critical merely because it has a solver; a category
  is admitted by the criteria and its gaps are recorded;
- the first review point is when a second category is admitted, when an existing
  category is changed into scope, or when NeqSim accepts or rejects the contract in
  #6305; the scope criteria and the proof obligation are revised at that point;
- the Lean theorem set is contract-level, as stated in
  [the thermodynamic phase](../calculus/phase.md); extending it to a new category is a
  separate proof obligation and must not be inferred from this policy.

The policy's enforcement is the existing gate set: `tools/check_closure.py` for a
marked spec's declaration, `tools/check_extensions.py` for the extension record and
provenance carriers, `tools/audit_lean_claims.py` and `tools/check_lean_axioms.py` for
the Lean statements and their axiom sets, and the scoped tests for the executable
contract. This page records the architectural decision; it does not replace the
normative statement of any one closure example.

*Status: **specified** — this is a provisional architectural specification: the policy
is stated and linked from the normative specification; the first in-scope category is
reactive-electrolyte flash and the criteria are subject to the review point above.*

*Enforcement: check — `tools/check_closure.py`, `tools/check_extensions.py`, `tools/audit_lean_claims.py` and `tools/check_lean_axioms.py` hold the declaration, extension, claim and axiom gates; the executable case-study tests are named in the reactive-electrolyte and closure pages.*
