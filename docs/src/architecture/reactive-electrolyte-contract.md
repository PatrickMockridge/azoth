# The reactive-electrolyte state contract

This is the first case study of [the closure contract](../calculus/closure.md). It
states the object NeqSim issue #6305 asks for: the complete state, equation space,
reference states and guaranteed directions of a reactive electrolyte flash, so that an
independent implementation and a regression test can tell whether they reproduced the
calculation.

The reference calculation is an explicit azoth extension, not a port of NeqSim's
current solver. The existing ported reactive flashes remain in place. Where the
reference and the port disagree, the difference is reported with evidence and the
reference is not tuned to the port's shortcuts.

## State and equations

For components `i`, elements `k` and phases `j`:

- overall component amounts `n_i` and the element inventory `b = A n`;
- temperature `T`, pressure `P`, and the specified `H` or `S` for those directions;
- phase amounts `n_ji >= 0`, compositions `x_ji` and phase fractions `beta_j`;
- the model for each phase and the reference state of every component in it.

The equilibrium conditions are the element balance `A n = b`, the non-negativity and
phase-admissibility conditions, and equality of chemical potentials
`mu_ji = sum_k A_ki lambda_k` for every present phase, where `lambda_k` is the element
potential. Charge is a declared element constraint row with an algebraic potential; it
is not a hidden species. A phase that cannot hold an ion does not admit it: the gas
phase is evaluated on its ion-free renormalised composition, and an ion in that phase is
an absence, not a trace component held at a floor.

An ion's standard potential is referred to infinite dilution in the declared solvent,
with its infinite-dilution correction and its temperature and pressure dependence part
of the model declaration. The same state evaluation supplies the potentials, enthalpy,
entropy, heat capacity, volume and compressibility factor. A property from a different
correlation is not accepted as the caloric partner of the fugacities.

Phase stability is a separate constrained trial-phase problem at fixed elements and
charge. A stationary equality solve is not called stable until no admissible trial phase
lowers the Gibbs energy. The returned object names the model and root that produced each
phase row, the element and charge residuals, the Gibbs energy, the convergence condition
met and the stability status.

The contract-level mathematical consequences are stated and proved in Lean in
[The thermodynamic phase](../calculus/phase.md): closed-system uniqueness and free
directions, element/charge potential uniqueness, constrained Gibbs stationarity and
the ion-free gas renormalisation. That proof fixes the contract, not a particular EOS
or numerical verification.

## First implemented slice

The fixed-phase TP direction and the trial-phase stability check are implemented in
`crates/azoth-reactions/src/electrolyte_contract` over the closure audit. The Fürst model
supplies the chemical potentials, compressibility, molar volume and residual enthalpy and
entropy from one Helmholtz evaluation; its electrolyte heat-capacity term is not yet
differentiated, so `cp` is refused rather than approximated. The ideal electrolyte fixture
proves the element, charge and equilibrium algebra before the real model is attached.

The phase set is fixed in this slice; phase appearance and disappearance as an active-set
change are a later extension. A certified two-phase Fürst state with a neutral salt
reproduces its properties on a fresh evaluation and is stable to a present-phase trial. A
single aqueous state is reported unstable to a gas trial when the trial distance is
negative.

The reference has a Rust implementation and a Python mirror in
`azoth.reactions.electrolyte_contract`; no public calculation id is registered yet,
because this is an explicit extension and not a port. Its record is
[`specs/extensions/electrolyte_contract.toml`](../../../specs/extensions/electrolyte_contract.toml):
it names the registered `eos.furst_electrolyte_phase`, the extension-only
`furst_electrolyte_full_state` caloric surface, and the Python mirror's declared
reference route. Every TP state and stability report carries that extension's provenance
block.

The full trace brine capture is **refused** by the audit: its spectator ions (`Na+`, `Cl-`)
fix the bulk charge while the trace ionic species carry the charge balance, so the scaled
Jacobian has a nearly singular charge mode. The residual is small, but the rank audit
refuses to call that direction closed. That is a conditioning finding, not a certificate:
a formulation that eliminates the spectator charge or normalises the trace charge balance
is required before the full brine can be certified.

## The ten directions

Each direction is a closure declaration in the sense of the closure contract. The
support matrix, by model, says which are certified and which are refused.

| Direction | What the closure must carry |
|---|---|
| 1. TP with a fixed maximum phase count | amounts and compositions, element and charge balances, equilibrium and presence complementarity; phase appearance and disappearance are active-set changes |
| 2. Reactive stability | a constrained trial-phase minimisation: stable, unstable with a negative direction, or refused |
| 3. PH | the same equilibrium with temperature unknown and the enthalpy equation from the same state |
| 4. PS | the same with entropy; refused where the model supplies no entropy |
| 5. Continuation | an explicit parameter manifold, branch identity, fold detection and path-independence where the solution is unique |
| 6. Restart and reuse | the returned state as warm start, the same branch, and a fresh evaluation equal to the carried state |
| 7. Property query | fresh `Z`, density, `ln phi`, `H`, `S`, `cp` and chemical potentials at the reported state |
| 8. Model substitution | a capability declaration per model; every unsupported direction refused, never approximated |
| 9. Derivatives | implicit solution derivatives and their finite-difference agreement; singular points refused |
| 10. Process and dynamic reuse | a state object re-evaluated at a new `T, P` with no history-dependent correction and a closed time-step system |

The Fürst electrolyte model is the first model. Its Helmholtz terms and temperature
derivative are the source of the caloric state; a direction whose model evaluation is
not yet complete is refused, not filled from a separate correlation. Other electrolyte
models enter the same contract with their own support rows.

*Status: **checked** — the fixed-phase TP and trial-stability directions are implemented
in Rust and Python and checked on ideal-electrolyte and Fürst fixtures; the remaining
directions are specified and refused.*

*Enforcement: check — `crates/azoth-reactions/tests/electrolyte_contract.rs` and `python/tests/test_electrolyte_contract.py` check the ideal and Fürst TP states, stability trials, property re-evaluation and the explicit trace-brine refusal; `python/tests/test_extensions_agreement.py` runs both implementations on the same fixtures; `tools/check_extensions.py` holds the extension record and provenance.*
