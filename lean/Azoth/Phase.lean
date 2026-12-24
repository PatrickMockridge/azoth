/-
The thermodynamic phase contract, as `docs/src/calculus/phase.md` states it.

This module fixes the contract-level mathematics of the reactive-electrolyte state
described in NeqSim issue #6305 and in
`docs/src/architecture/reactive-electrolyte-contract.md`. It does not model a
particular equation of state. What it proves is what the declared state and
equations mean:

* a linearized state with no free direction has at most one solution, and a
  nonzero free direction gives a second solution with the same residual;
* when the element matrix has independent rows, the equality of chemical
  potentials determines the element potentials uniquely;
* chemical potentials equal element potentials is the constrained stationarity
  condition for the Gibbs energy under all element-conserving directions, with
  the charge row carried as one of the balance rows;
* the gas phase evaluated on its ion-free renormalised composition is a
  probability vector and is independent of the amount assigned to an excluded
  ion.

What is not proved here: existence or global minimality of a thermodynamic
solution, any particular EOS, numerical rank or tolerance, or correspondence
between this statement and a Rust or Python implementation. Those are the
responsibility of the executable closure audit, the captures and the two-language
tests.
-/

import Mathlib.Analysis.Calculus.Deriv.Inv
import Mathlib.Analysis.Calculus.FDeriv.Add
import Mathlib.Analysis.Calculus.FDeriv.Comp
import Mathlib.Analysis.Calculus.FDeriv.Const
import Mathlib.Analysis.Calculus.FDeriv.Mul
import Mathlib.Analysis.Calculus.FDeriv.Basic
import Mathlib.Tactic

open scoped BigOperators

namespace Azoth

namespace Phase

/-! ## Closure semantics -/

variable {n m : ℕ}

/-- A linearized system is closed when no nonzero direction is sent to zero. -/
def Closed (J : (Fin n → ℝ) →ₗ[ℝ] (Fin m → ℝ)) : Prop :=
  ∀ v, J v = 0 → v = 0

/-- A closed linearized system has trivial kernel. -/
theorem closed_iff_ker_eq_bot (J : (Fin n → ℝ) →ₗ[ℝ] (Fin m → ℝ)) :
    Closed J ↔ LinearMap.ker J = ⊥ := by
  constructor
  · intro hJ
    rw [LinearMap.ker_eq_bot]
    intro x y hxy
    have hdiff : J (x - y) = 0 := by
      rw [map_sub, hxy, sub_self]
    have hxy0 : x - y = 0 := hJ (x - y) hdiff
    exact sub_eq_zero.mp hxy0
  · intro hker v hv
    have hmem : v ∈ LinearMap.ker J := by simpa [LinearMap.mem_ker] using hv
    rw [hker] at hmem
    simpa using hmem

/-- A closed linearized system has at most one solution for a given residual. -/
theorem closed_unique_solution {J : (Fin n → ℝ) →ₗ[ℝ] (Fin m → ℝ)}
    {x y : Fin n → ℝ} {b : Fin m → ℝ} (hJ : Closed J) (hx : J x = b) (hy : J y = b)
    : x = y := by
  have hsub : x - y = 0 := by
    apply hJ
    rw [map_sub, hx, hy, sub_self]
  exact sub_eq_zero.mp hsub

/-- A free direction gives a second solution with the same residual. -/
theorem free_direction_breaks_uniqueness {J : (Fin n → ℝ) →ₗ[ℝ] (Fin m → ℝ)}
    {x : Fin n → ℝ} {b : Fin m → ℝ} (hfree : ∃ v, v ≠ 0 ∧ J v = 0) (hx : J x = b) :
    ∃ y, y ≠ x ∧ J y = b := by
  rcases hfree with ⟨v, hv, hvJ⟩
  refine ⟨x + v, ?_, ?_⟩
  · intro h
    have hzero : v = 0 := by
      have h' := congrArg (fun z : Fin n → ℝ => z - x) h
      simpa using h'
    exact hv hzero
  · rw [map_add, hx, hvJ, add_zero]

/-- A concrete free direction, so the non-uniqueness result is not vacuous. -/
theorem free_direction_witness :
    ∃ (J : (Fin 2 → ℝ) →ₗ[ℝ] ℝ) (x y : Fin 2 → ℝ),
      (∃ v, v ≠ 0 ∧ J v = 0) ∧ J x = 0 ∧ J y = 0 ∧ x ≠ y := by
  let J : (Fin 2 → ℝ) →ₗ[ℝ] ℝ := LinearMap.proj (0 : Fin 2)
  let v : Fin 2 → ℝ := Pi.single 1 (1 : ℝ)
  have hv : v ≠ 0 := by
    intro h
    have h1 := congrFun h 1
    have hv1 : v 1 = (1 : ℝ) := by simp [v]
    rw [hv1] at h1
    norm_num at h1
  have hvJ : J v = 0 := by
    simp [J, v]
  refine ⟨J, 0, v, ⟨v, hv, hvJ⟩, ?_, hvJ, ?_⟩
  · simp [J]
  · intro h
    have h1 := congrFun h 1
    have hv1 : v 1 = (1 : ℝ) := by simp [v]
    rw [hv1] at h1
    norm_num at h1

/-! ## Element and charge balance, potentials and Gibbs stationarity -/

variable {N M : ℕ}

/-- The total of balance row `k` for an amount or direction `v`. -/
def elementTotal (A : Fin M → Fin N → ℝ) (v : Fin N → ℝ) (k : Fin M) : ℝ :=
  ∑ i, A k i * v i

/-- A direction conserves every element and charge row of `A`. -/
def elementConserving (A : Fin M → Fin N → ℝ) (v : Fin N → ℝ) : Prop :=
  ∀ k, elementTotal A v k = 0

/-- The chemical potentials implied by element potentials `lambda`: `mu_i = sum_k A_ki lambda_k`.

The rows of `A` include the charge row where the system has ions, so this map
treats charge as one more balance constraint rather than a hidden species. -/
def potentialMap (A : Fin M → Fin N → ℝ) : (Fin M → ℝ) →ₗ[ℝ] (Fin N → ℝ) where
  toFun := fun lambda i => ∑ k, A k i * lambda k
  map_add' := by
    intro x y
    funext i
    simp [mul_add, Finset.sum_add_distrib]
  map_smul' := by
    intro c x
    funext i
    simp only [Pi.smul_apply, smul_eq_mul, RingHom.id_apply]
    rw [Finset.mul_sum]
    apply Finset.sum_congr rfl
    intro k _
    ring

/-- Independent balance rows make the potential map injective. -/
theorem potentialMap_injective_of_rows_independent (A : Fin M → Fin N → ℝ)
    (hrows : ∀ c : Fin M → ℝ, (∀ i, ∑ k, A k i * c k = 0) → c = 0) :
    Function.Injective (potentialMap A) := by
  intro x y hxy
  have hdiff : ∀ i, ∑ k, A k i * (x k - y k) = 0 := by
    intro i
    have hi := congrFun hxy i
    change (∑ k, A k i * x k) = (∑ k, A k i * y k) at hi
    have hzero : (∑ k, A k i * x k) - (∑ k, A k i * y k) = 0 := sub_eq_zero.mpr hi
    rw [← Finset.sum_sub_distrib] at hzero
    simpa [mul_sub] using hzero
  have hzero := hrows (fun k => x k - y k) hdiff
  funext k
  exact sub_eq_zero.mp (congrFun hzero k)

/-- Under independent rows, the chemical potentials determine the element potentials. -/
theorem element_potentials_unique (A : Fin M → Fin N → ℝ)
    (hrows : ∀ c : Fin M → ℝ, (∀ i, ∑ k, A k i * c k = 0) → c = 0)
    {lambda lambda' : Fin M → ℝ}
    (hmu : potentialMap A lambda = potentialMap A lambda') : lambda = lambda' :=
  potentialMap_injective_of_rows_independent A hrows hmu

/-- The linear functional `v ↦ sum_i mu_i v_i`, the derivative of Gibbs energy when
the component chemical potentials are `mu`. -/
noncomputable def potentialCLM (mu : Fin N → ℝ) : (Fin N → ℝ) →L[ℝ] ℝ :=
  ∑ i, mu i • ContinuousLinearMap.proj i

/-- The potential functional is the dot product with `mu`. -/
theorem potentialCLM_apply (mu : Fin N → ℝ) (v : Fin N → ℝ) :
    potentialCLM mu v = ∑ i, mu i * v i := by
  simp [potentialCLM, ContinuousLinearMap.sum_apply, ContinuousLinearMap.smul_apply,
    ContinuousLinearMap.proj_apply, smul_eq_mul]

/-- **Chemical potentials equal element potentials is constrained Gibbs stationarity.**

At a state where the Gibbs energy has derivative `potentialCLM mu` and
`mu_i = sum_k A_ki lambda_k`, every direction preserving the element and charge
rows has zero first-order Gibbs change. -/
theorem gibbs_stationary_of_element_potentials
    (G : (Fin N → ℝ) → ℝ) (n : Fin N → ℝ)
    (A : Fin M → Fin N → ℝ) (lambda : Fin M → ℝ) (mu : Fin N → ℝ)
    (hmu : ∀ i, mu i = ∑ k, A k i * lambda k)
    (hG : HasFDerivAt G (potentialCLM mu) n)
    {v : Fin N → ℝ} (hv : elementConserving A v) :
    fderiv ℝ G n v = 0 := by
  rw [hG.fderiv, potentialCLM_apply]
  have hsum : (∑ i, mu i * v i) = ∑ k, lambda k * elementTotal A v k := by
    calc
      (∑ i, mu i * v i)
          = ∑ i, (∑ k, A k i * lambda k) * v i := by
            apply Finset.sum_congr rfl
            intro i _
            rw [hmu i]
      _ = ∑ i, ∑ k, (A k i * lambda k) * v i := by
            apply Finset.sum_congr rfl
            intro i _
            rw [Finset.sum_mul]
      _ = ∑ k, ∑ i, (A k i * lambda k) * v i := Finset.sum_comm
      _ = ∑ k, ∑ i, lambda k * (A k i * v i) := by
            apply Finset.sum_congr rfl
            intro k _
            apply Finset.sum_congr rfl
            intro i _
            ring
      _ = ∑ k, lambda k * (∑ i, A k i * v i) := by
            apply Finset.sum_congr rfl
            intro k _
            rw [Finset.mul_sum]
      _ = ∑ k, lambda k * elementTotal A v k := rfl
  rw [hsum]
  apply Finset.sum_eq_zero
  intro k _
  rw [hv k, mul_zero]

/-- A concrete non-vacuous instance of constrained stationarity: two components, one
balance row `A = [1, 1]`, `lambda = 1`, `G n = n_0 + n_1`, and the element-conserving
direction `(1, -1)`. -/
theorem two_component_stationary_witness :
    ∃ (A : Fin 1 → Fin 2 → ℝ) (n v : Fin 2 → ℝ) (lambda : Fin 1 → ℝ) (mu : Fin 2 → ℝ),
      (∀ i, mu i = ∑ k, A k i * lambda k) ∧
      HasFDerivAt (fun x : Fin 2 → ℝ => x 0 + x 1) (potentialCLM mu) n ∧
      elementConserving A v ∧
      fderiv ℝ (fun x : Fin 2 → ℝ => x 0 + x 1) n v = 0 := by
  let A : Fin 1 → Fin 2 → ℝ := fun _ _ => 1
  let n : Fin 2 → ℝ := fun _ => 1
  let v : Fin 2 → ℝ := fun i => if i = 0 then 1 else -1
  let lambda : Fin 1 → ℝ := fun _ => 1
  let mu : Fin 2 → ℝ := fun _ => 1
  let G : (Fin 2 → ℝ) → ℝ := fun x => x 0 + x 1
  have hmu : ∀ i, mu i = ∑ k, A k i * lambda k := by
    intro i
    simp [A, mu, lambda]
  have hGfun : (⇑(potentialCLM mu) : (Fin 2 → ℝ) → ℝ) = G := by
    funext x
    simp [potentialCLM_apply, mu, G]
  have hG : HasFDerivAt G (potentialCLM mu) n := by
    simpa only [hGfun] using (potentialCLM mu).hasFDerivAt
  have hv : elementConserving A v := by
    intro k
    simp [elementTotal, A, v, Fin.sum_univ_two]
  refine ⟨A, n, v, lambda, mu, hmu, hG, hv, ?_⟩
  exact gibbs_stationary_of_element_potentials G n A lambda mu hmu hG hv

/-! ## Gas admissibility and the ion floor -/

variable {N : ℕ}

/-- Delete components that a phase does not admit. -/
def removeExcluded (admitted : Fin N → Bool) (v : Fin N → ℝ) : Fin N → ℝ :=
  fun i => if admitted i then v i else 0

/-- Renormalise a composition, returning zero for a composition with no amount. -/
noncomputable def renormalise (v : Fin N → ℝ) : Fin N → ℝ :=
  if h : (∑ i, v i) = 0 then 0 else fun i => v i / (∑ j, v j)

/-- A non-zero composition renormalises to one. -/
theorem renormalise_sums_to_one {v : Fin N → ℝ} (h : (∑ i, v i) ≠ 0) :
    ∑ i, renormalise v i = 1 := by
  rw [renormalise]
  simp only [dif_neg h]
  rw [← Finset.sum_div]
  exact div_self h

/-- The gas phase composition after removing excluded ions depends only on the
admitted amounts; changing an excluded ion's amount (including a numerical floor)
cannot change it. -/
theorem gas_composition_ignores_ion_floor
    (admitted : Fin N → Bool) {v w : Fin N → ℝ}
    (hagree : ∀ i, admitted i = true → v i = w i) :
    renormalise (removeExcluded admitted v) = renormalise (removeExcluded admitted w) := by
  have hvec : removeExcluded admitted v = removeExcluded admitted w := by
    funext i
    by_cases hi : admitted i = true
    · simp [removeExcluded, hi, hagree i hi]
    · have hif : admitted i = false := by
        cases hb : admitted i <;> simp_all
      simp [removeExcluded, hif]
  rw [hvec]

end Phase

end Azoth
