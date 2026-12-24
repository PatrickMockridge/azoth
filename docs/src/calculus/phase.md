# The thermodynamic phase contract

This page states the contract-level mathematics of the reactive-electrolyte phase
described in NeqSim issue #6305 and implemented in the explicit extension
`azoth.reactions.electrolyte_contract`. It is normative for the statements below;
`Azoth/Phase.lean` is their Lean proof. The page is not a proof about a particular
equation of state, a numerical tolerance or a global Gibbs minimum — those claims
are outside the contract layer and are addressed in the sections below.

## Closure semantics

A closure declaration's equations describe a state by its linearized system
`J v = 0`. Two statements fix what a certificate's free dimension means.

**Claim (closed systems have at most one state).** If no nonzero direction is sent to
zero by `J`, two states with the same residual are equal:

```
Closed J   ∧   J x = b   ∧   J y = b   ⟹   x = y
```

*Status: **proved**, as `Azoth.Phase.closed_iff_ker_eq_bot` and
`Azoth.Phase.closed_unique_solution`. `Azoth.Phase.free_direction_witness` is the
concrete witness that a nonzero kernel vector exists for a non-closed map.*

**Claim (a free direction destroys uniqueness).** If `J` has a nonzero kernel vector
`v`, every solution `x` has a second solution `x + v` with the same residual:

```
(∃ v ≠ 0, J v = 0)   ∧   J x = b   ⟹   ∃ y ≠ x, J y = b
```

*Status: **proved**, as `Azoth.Phase.free_direction_breaks_uniqueness`. Together
with the first claim this is the mathematical content of the closure contract's
`dof = 0` condition: a positive free dimension is not a solver choice but a second
admissible state.*

## Element and charge balance, potentials and stationarity

Let `A` be the element matrix whose rows are the element balances and, for a charged
system, the charge balance. The chemical potentials implied by element potentials
`lambda` are `mu_i = sum_k A_ki lambda_k`; charge is one of the rows of `A`, not a
hidden species.

**Claim (independent rows determine the potentials uniquely).** If the rows of `A`
are independent, the map `lambda ↦ (sum_k A_ki lambda_k)_i` is injective, so equal
chemical potentials imply equal element potentials.

*Status: **proved**, as `Azoth.Phase.potentialMap_injective_of_rows_independent` and
`Azoth.Phase.element_potentials_unique`.*

**Claim (potential equality is constrained Gibbs stationarity).** At a state where
the Gibbs energy has derivative `v ↦ sum_i mu_i v_i`, if
`mu_i = sum_k A_ki lambda_k`, then every direction conserving every row of `A` has
zero first-order Gibbs change:

```
HasFDerivAt G (potentialCLM mu) n   ∧   (∀ i, mu i = ∑ k, A k i * lambda k)
  ∧   (∀ k, ∑ i, A k i * v i = 0)
  ⟹   fderiv ℝ G n v = 0
```

*Status: **proved**, as `Azoth.Phase.gibbs_stationary_of_element_potentials`.
`Azoth.Phase.two_component_stationary_witness` is a non-vacuous two-component,
one-row instance with `A = [1, 1]`,
`G(n) = n₀ + n₁` and the conserving direction `(1, -1)`.*

## Gas admissibility and the ion floor

A gas phase does not admit an ion. The gas evaluation removes excluded components
and renormalises the admitted composition; the amount recorded for an excluded ion,
including a numerical floor, is not part of that composition.

**Claim (the ion-free gas composition is a probability vector).** A non-zero
admitted composition renormalises to one.

*Status: **proved**, as `Azoth.Phase.renormalise_sums_to_one`.*

**Claim (the gas composition is invariant to the ion-floor value).** Two gas
compositions that agree on the admitted components give the same renormalised gas
composition after excluded components are removed:

```
(∀ i, admitted i = true → v i = w i)
  ⟹   renormalise (removeExcluded admitted v)
        = renormalise (removeExcluded admitted w)
```

*Status: **proved**, as `Azoth.Phase.gas_composition_ignores_ion_floor`.*

## What this does not claim

The Lean module fixes the declared contract's consequences. It does not formalise
the Fürst, CPA or any other EOS; does not prove that a thermodynamic solution exists
or is a global Gibbs minimum; does not prove numerical rank, tolerance or
conditioning claims; and does not tie the theorem to a Rust or Python implementation
by extraction. Those remain the responsibility of the executable closure audit, the
simulation captures and the two-language agreement tests.

The page therefore makes the division `docs/src/calculus/implicit.md` and
`docs/src/calculus/normalisation.md` make: a proof removed the question whether the
mathematics is the right statement, not whether an implementation computes it.

*Enforcement: check — `tools/check_lean_axioms.py` and `tools/audit_lean_claims.py` hold the axiom gate and the claim references, while `crates/azoth-closure/tests/closure.rs`, `python/tests/test_extensions_agreement.py` and `tools/check_extensions.py` hold the executable closure contract and its provenance.*
