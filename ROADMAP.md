# NeqSim port roadmap

What azoth has ported of [NeqSim](https://github.com/equinor/neqsim), what it has not,
and the order the rest is taken in — the physics the most callers need before the
physics the fewest do, so a property ordinary oil, gas and water work uses comes
before one only a specialist reaches for.

The mapping is one to one. Every class under NeqSim's `thermo/`, `thermodynamicoperations/`
and `physicalproperties/` trees is assigned to a tier below, each bullet naming the azoth
id that carries it where it is ported, the NeqSim class that would close it where it is
not, and the measurement where neither applies. The trees that are not physics are named
at the end rather than silently dropped, and they are of two kinds: **`process/`** — unit
operations and the flowsheet — is not physics but is a port target in its own right, the
specification putting it at tranche P11 and P12; while **`fluidmechanics/`** (azoth has
its own hydraulics) and the support packages are not ported at all. The column-by-column
record is `databank/manifest.toml`, which this file orders; it does not re-inventory it.

## The rules every port follows

[The specification](docs/src/architecture/specification.md) is normative. The three
rules a port follows, and the tie-breaker, are there; in short:

- a port names the paper for the method, the implementation for the port, and its own
  notes for the changes;
- a port never upgrades `verification.status` — reading NeqSim's Java is not reading
  the paper, so what is ported ships `unverified`;
- a port is accepted on azoth's tests, never on its provenance.

Where azoth and NeqSim would otherwise disagree, NeqSim wins. And nothing here is
"out of scope": a physics family NeqSim implements is *not ported*, with the class that
would close it named — never "out of scope".

## The tiers

The tiers are the order the port is taken in, and each carries what is ported and what
is not, so that "azoth does not do this" and "azoth has not reached this" stay different
statements.

### Tier 0 — the one data path

The cubic Peng-Robinson core is ported: `ComponentPR`, `AttractiveTermPr`,
`PhasePrEos`, `SystemPrEos`, `TPflash`, `PHflash`, `PSFlash`, the tangent-plane
stability test, `CriticalPointFlash`, the phase envelope, `RachfordRice` and the
classical vdW1f mixing rule, reading 14 of the databank's columns. **Both things it was
waiting on are read rather than owed**, and `tools/audit_manifest.py` is what holds the second:

- **the single `databank → keycard → every calculation` path** — demonstrated rather than
  declared: `eos.phase_transport` names its components, resolves them through the databank or a
  card, and reads each one's parameters off the entry. Thirty-three specs still take a component
  property as an *input* — `Tc`, `Pc`, `omega`, `molar_mass` — and those are the low-level terms
  NeqSim also constructs with the constant: an `AttractiveTerm` is built *with* an omega, and it
  is the `Component` that holds one. `eos.ideal_gas_cp` stays a scalar calc by design.
- **the gas diffusivity method** — ported, as `eos.phase_transport`'s gas branch: NeqSim's base
  `Diffusivity`, which `GasPhysicalProperties` assigns to a gas, taking the pair from the two
  components' Lennard-Jones parameters. **The `LJEPS` row said `not-ported` and the tree read
  it**, the same correction `PARACHOR` carries; the row, and the three
  `LIQUIDCONDUCTIVITY` columns beside it, name their reader now. `eos.viscosity` and
  `eos.thermal_conductivity` still do not read any of these — they port
  `PFCTViscosityMethodHeavyOil` and `PFCTConductivityMethod`.

### Tier 1 — oil and gas

The cubic family in breadth, the activity-coefficient models, the standard component
correlations, petroleum-fraction characterisation, and the transport properties every
process model needs.

- **Cubic EOS breadth.** Ported. The eleven selector systems are one id each -
  `eos.srk_phase`, `eos.pr78_phase`, `eos.pr_delft1998_phase`, `eos.pr_gassem_phase`,
  `eos.pr_danesh_phase`, `eos.pr_matcop_phase`, `eos.pr_lee_kesler_phase`,
  `eos.srk_matcop_phase`, `eos.srk_schwartzentruber_phase`, `eos.srk_twucoon_phase` and
  `eos.rk_phase` - each the class's `attractiveTermNumber` over the cubic this tree
  already had. The two volume-translated phases are `eos.srk_volcor_phase` and
  `eos.pr_volcor_phase`, the BNS characterisation is `eos.bns_characterization`, and the
  component side is `eos.cubic_component_constants` (the SRK/RK Omega pair) and
  `eos.srk_surface_tension_influence`. `PhaseCSPsrkEos` is `eos.csp_phase`: the
  corresponding-states map onto a pure-methane BWRS reference, ported at the `0e34f48`
  pin that carries the #5388 fix. **Four findings the probes pinned:** the Delft
  two-argument constructor is plain PR (`super(T, P, false)`, never term 7);
  `SystemPrLeeKeslerEos` does not implement the Lee-Kesler enthalpy override, as its own
  javadoc says; `AttractiveTermPrGassem2001.diffdiffalphaT` is a stub returning the PR76
  Soave form, so `cp_res` is not that alpha's derivative; and `SystemBnsEos` never
  updates the hydrocarbon's acentric factor, Omega pair or volume shift.
- **Mixing rules.** `EosMixingRuleHandler` (classic, Huron-Vidal, Wong-Sandler),
  `HVMixingRulesInterface`, `MixingRuleHandler`.
- **Activity-coefficient / GE models.** `ComponentGeNRTL`, `ComponentGENRTLmodifiedHV`,
  `ComponentGENRTLmodifiedWS`, `ComponentGEUniquac`, `ComponentGEUniquacmodifiedHV`,
  `ComponentGEWilson`, `ComponentGEUnifac`, `ComponentGEUnifacPSRK`,
  `ComponentGEUnifacUMRPRU`, `ComponentGEVanLaarAcid`, with `PhaseGENRTL`,
  `PhaseGEUniquac`, `PhaseGEWilson`, `PhaseGEUnifac`, `SystemNRTL`, `SystemUNIFAC`,
  `SystemUNIFACpsrk`, `SystemGEWilson`. The four `eos.ge_*_phase` ids carry
  `ComponentGE.fugcoef`'s two reference states: `gamma_i P0_i / P` for a `solvent`
  component and `(gamma_i / gamma_i^inf) H_i / P` for every other, with the IAPWS table
  preferred for its gases in water. The refusals, and the measurement behind each, are in
  the eos-family bullet below. `SystemPsrkEos` is `eos.psrk_phase`: SRK with
  `attractiveTermNumber = 4`, which installs `AttractiveTermMatCop` over `MC1..3`; the
  name overstates it, and its examples' `HV`/`UNIFAC_PSRK` route is the internal
  mixing-rule plumbing. `SystemVanLaarActivitySRK` is `eos.ge_flash`'s `van_laar_acid`
  arm, which carries the system's trace-carrier vapour fugacity, nitric acid K cap and
  damped update, plus its four CO2 density/kij calculations and the two
  `eos.*_solubility_in_co2_ppm` models.
- **Component correlations** read from `thermo/component/` (normal boiling point,
  Antoine vapour pressure) and `physicalproperties/` (standard liquid density, heat of
  vaporisation, liquid heat capacity) — the columns the manifest lists under those
  packages.
- **Petroleum-fraction characterisation.** `thermo/characterization/`: `Characterise`,
  `PlusCharacterize`, `TBPCharacterize`, `TBPfractionModel`, `PlusFractionModel`,
  `PedersenPlusModelSolver`, `LumpingModel`, `LumpingConfigBuilder`,
  `PseudoComponentCombiner`, `Recombine`, `OilAssayCharacterisation`, `TbpClosure`,
  `RefineryAssayBlend`, `BioFeedstock`, `BiomassCharacterization`.
- **Transport properties.** `physicalproperties/methods/` and `interfaceproperties/`.
  Ported, each with the id that carries it: `ChungViscosityMethod` and the liquid polynom
  `Viscosity` (`eos.chung_viscosity`, `eos.liquid_viscosity_pure`, `eos.aqueous_viscosity`),
  Wilke's mixing rule (`eos.wilke_viscosity`), `ChungConductivityMethod`,
  `MasonSaxenaConductivityMethod` and the polynom `Conductivity` (`eos.chung_conductivity`,
  `eos.mason_saxena_conductivity`, `eos.liquid_conductivity_polynom`), `Rackett` and
  `Costald` (`eos.rackett_molar_volume`, `eos.costald_molar_volume`), the seven diffusivity
  methods (`eos.chapman_enskog_diffusivity`, `eos.co2_water_diffusivity`,
  `eos.fuller_schettler_giddings_diffusivity`, `eos.hayduk_minhas_diffusivity`,
  `eos.siddiqi_lucas_diffusivity`, `eos.tyn_calus_diffusivity`,
  `eos.wilke_chang_diffusivity`), `ParachorSurfaceTension` (the pure and mixture forms,
  `eos.parachor_surface_tension` / `eos.parachor_mixture_surface_tension`),
  `FirozabadiRamleyInterfaceTension` (`eos.firozabadi_ramley_interface_tension`),
  `FilippovConductivityMethod` (`eos.filippov_conductivity`) and
  `FrictionTheoryViscosityMethod` (`eos.friction_theory_viscosity`), the phase-type
  dispatch that assigns the transport correlations (`eos.phase_transport`), and
  `InterfaceProperties`' tension dispatch (`eos.interface_properties`): model 0, the
  default, installs Parachor for gas-oil and gas-aqueous and Firozabadi-Ramley for
  liquid-liquid, models 3 and 5 are its aliases, and the string selector's two
  calculators are selectable. `LGTSurfaceTension` is `eos.lgt_surface_tension`, model 2's
  calculator, whose 200-step profile runs on `Mixture::helmholtz_gradient`, and
  `GTSurfaceTensionSimple` is `eos.gt_surface_tension_simple`, model 4's gas-oil and
  model 1's gas-aqueous and liquid-liquid slot, which adds the `dmu/dn` inner Newton, and
  `GTSurfaceTension` is `eos.gt_surface_tension`, model 1's gas-oil slot, solved through its
  reachable FullGT branch on a remeshed finite-difference grid (`GTSurfaceTensionODE` is
  unreachable upstream - `useFullGT = 1` has no setter). `CDFTSurfaceTension` is
  `eos.cdft_surface_tension`, the string selector's other calculator: a tanh profile on a
  2048-point grid, varied over its width, taking each phase's molar volume and mole
  fractions because that is all the class reads from the flashed system.
  `eos.interface_properties` now carries all six arms and the string selector's three
  calculators: the gas-liquid, gas-aqueous and liquid-liquid slots install model 0's
  Parachor/Firozabadi pair, model 1's `GTSurfaceTension`/`GTSurfaceTensionSimple` pair,
  model 2's `LGTSurfaceTension` in every slot, and model 4's
  `GTSurfaceTensionSimple`/`LGTSurfaceTension`/Parachor, from the flashed pair and the
  profile parameters. Its Parachor and Firozabadi slots read the databank's `parachor`
  (the `parachor_cpa` column for a CPA mixture, per upstream PR #4004) and `tc`, and both
  phases' translated densities - the SRK Peneloux shift, which the
  databank now carries beside the Peng-Robinson one, is what makes those densities
  NeqSim's rather than the untranslated cubic's. `FrictionTheoryConductivityMethod` is
  `eos.friction_theory_conductivity`, reached the only way the class reaches it - an
  explicit `setConductivityModel("friction theory")` - and taking the phase's own
  viscosity as an input, as the class reads `getViscosity()`.
  **`GTSurfaceTensionSimple` returns a partial integral from a collapsed profile** on
  CO2/water 0.02/0.98 at 313.15 K and 50 bar: densities are zero from step 3 and it answers
  `0.0145737553` over two steps. The port refuses that state; `gt_simple_profile_probe.tsv`
  is the reproduction. The captures `surface_tension_probe.tsv`,
  `surface_tension_solvers_probe.tsv`, `lgt_profile_probe.tsv`, `lgt_local_probe.tsv`,
  `gt_simple_profile_probe.tsv`, `gt_simple_initial_probe.tsv`, `full_gt_probe.tsv`,
  `cdft_probe.tsv` and `friction_conductivity_probe.tsv` record the default pairs, models
  1, 2 and 4, the profiles' negative-pressure segments, the GT-simple profile, the FullGT
  answers, the CDFT states with the parachor beside each so a silent fallback would show,
  and the friction-theory conductivity on both cubics.
- **Transport properties, the selectable models.** Nineteen ids carry the row's remaining
  classes. Viscosity: `eos.lbc_viscosity`, `eos.bns_lbc_viscosity`,
  `eos.pfct_mod86_viscosity`, `eos.amine_viscosity`, `eos.co2_viscosity`,
  `eos.methane_viscosity`, `eos.letsou_stiel_viscosity`, `eos.muzny_viscosity`,
  `eos.muzny_mod_viscosity`, `eos.kta_viscosity` and `eos.kta_mod_viscosity`.
  Conductivity: `eos.chung_dense_conductivity`, `eos.co2_conductivity`,
  `eos.water_conductivity` and `eos.hydrogen_conductivity`. Diffusivity:
  `eos.corresponding_states_diffusivity`, `eos.wilke_lee_diffusivity`,
  `eos.high_pressure_diffusivity` and `eos.amine_diffusivity`. **Three classes are not
  work**: `PFCTViscosityMethod` (the `PFCT`/`CSP` keys construct the Mod86 sibling and the
  class's only `new` is commented out), `LeeViscosityMethod` (no `src/main` construction,
  its static reached only by its own test) and `SurfaceTension` (the base of the five
  already-ported interface-tension calculators; both its calc methods throw). **The ids
  take the state their class reads, explicitly**: the physical-properties density where
  the class reads it, the phase density where it reads that, the Leachman hydrogen density
  for Muzny, and the effective critical volume the LBC class's own `getCriticalVolume`
  resolves. `AmineViscosity`'s Weiland term has no `/T` on its second bracket, so a 0.25
  protonated fraction answers about `1e152` Pa*s and the amine diffusivity inherits it;
  the port carries the formula and `transport_selector_probe.tsv` records the state as
  evidence. The CO2 models' Span-Wagner recovery and the high-pressure diffusivity's base
  matrix are outside the ids' contracts, and are stated so.
- **Flash breadth.** Six classes are attributed to their own kernels: `PUflash`,
  `THflash`, `TSFlash`, `TUflash`, `TVflash` and `VSflash` each name the flashops class
  they implement, not the dispatcher. Four new ids are
  `eos.ph_flash_single_comp`, `eos.ps_flash_single_comp`, `eos.seawater_ph_flash` and
  `eos.ionic_aqueous_phase_equilibrium`. The pure-component states share a saturation line
  solved on the feed's own cubic - `eos.pure_saturation` is Peng-Robinson only, which the
  existing `eos.vu_flash_single_comp` had inherited - and the ionic model is the general
  scope of `CO2BrinePhaseEquilibrium.run(true)`, which also fixed the CO2-brine trial's
  hard-coded component-zero seed. **Not work**: `QfuncFlash.run()` is never invoked;
  `VUflashQfunc`, `ImprovedVUflashQfunc`, `VHflash`, `dTPflash` and `TPgradientFlash` have
  no construction site from production code or only example-test callers; `VUflash` is
  reached only from `VUflashSingleComp`'s fallback, which
  `ThermodynamicOperations.VUflash`'s `isPureComponentWithinInternalEnergyRange` pre-filter
  makes unreachable. The EOS-CG pure-VU chain (`VUflashPureEOSCG`,
  `EOSCGSinglePhaseVUFlash`) moves to the reference-EOS row. **`VHflashQfunc` is now
  portable**: at the pin its coupled solve closes the 330 K, 25 bar state to volume and
  enthalpy residuals below `1e-11`; `validation/neqsim/captures/vh_qfunc_trace.tsv` is the
  answer and its residuals.
- **Phase envelopes.** The derivative and derivative-free saturation variants
  (`eos.bubble_pressure_der`, `eos.bubble_temperature_no_der`, `eos.dew_temperature_der`)
  and NeqSim's beta-grid envelope (`eos.pt_phase_envelope_grid`) are ported. **Not work**:
  `PTphaseEnvelope` is never constructed (`calcPTphaseEnvelope` uses
  `PTPhaseEnvelopeMichelsen`), `HPTphaseEnvelope` is a fixed 10x10 TPflash grid with a
  Swing progress bar, and `CricondenBarTemp`/`CricondenBarTemp1`/`PloadingCurve` have no
  construction site. The direct criconden refinements and `HCdewPointPressureFlash` are
  ported. At `588eeac` NeqSim #5474 replaced the refinement's revert path with
  `EnvelopeExtremum`, the bordered corrector `eos.cricondenbar_refinement` and
  `eos.cricondentherm_refinement` port; the `HCdewPointPressureFlash` wrapper, its damped
  fixed point and Wilson retry, is `eos.hc_dew_pressure`. `saturationops.CricondenbarFlash`
  is the trace plus the cricondenbar refinement, not an id.
  `validation/neqsim/Criconden.java` and its `captures/criconden_probe.tsv` are the
  evidence; the probe also prints the seed-tie state and the dew flash's first iteration.
- **Electrolyte phase boundary.** `ElectrolytePhaseBoundaryFlash` is
  `eos.electrolyte_phase_boundary_pressure`: a caller's pressure bracket bisected on
  `SystemPitzer`'s hybrid TPflash, with the target-present endpoint retained and the class's
  seven fail-closed diagnostics. **The Pitzer temperature specification is not reachable at
  this pin** - every candidate dies inside the hybrid flash's own acceptance gate - and the
  electrolyte-CPA fluid's CPA TPflash is `tier4.cpa.port`; the reactive boundary is
  `reactions.reactive_hybrid_eos_ge_flash`'s route, recorded and not composed here.
  `validation/neqsim/captures/electrolyte_phase_boundary_probe.tsv` is the evidence.
  **Not work**: `PloadingCurve2` opens a Swing window in its constructor, hard-codes MDEA at
  aqueous component 2 and CO2 at gas component 0, swallows a failed bubble point and returns
  a divergent 35x50 matrix whose pressures reach `2e50` bara;
  `captures/ploading_curve_probe.tsv` is the evidence.
- **Flow assurance.** `pvtsimulation/flowassurance/` is carried as **one named group — 21
  classes and 12,486 lines** — because it is not one family. **Its seven scale calculations are
  ported**, each with the id that carries it: `ScalePredictionCalculator`
  (`eos.scale_prediction`), `ScaleMassCalculator` (`eos.scale_mass`),
  `PitzerScaleActivityModel` (`eos.pitzer_scale_activity`),
  `BariteCelestiteSolidSolution` (`eos.barite_celestite_solid_solution`),
  `MultiMineralScaleEquilibrium` (`eos.multi_mineral_scale_equilibrium`),
  `FlowlineScaleProfile` (`eos.flowline_scale_profile`) and `WaterCompatibilityScreener`
  (`eos.water_compatibility`). **The remaining reachable calculators are ported too**:
  `DeWaardMilliamsCorrosion` (`eos.de_waard_milliams_corrosion`),
  `ErosionPredictionCalculator` (`eos.erosion_prediction`),
  `EmulsionViscosityCalculator` (`eos.emulsion_viscosity`),
  `PipelineCooldownCalculator` (`eos.pipeline_cooldown`),
  `HydrateRiskMapper` (`eos.hydrate_risk_map`) and `SurfCooldownAnalyzer`
  (`eos.surf_cooldown`). **One class is left**: `CO2CorrosionAnalyzer`, whose pH comes from an
  electrolyte-CPA flash this tree does not carry the system route for; it is Tier 4's alone.
  The asphaltene screens are Tier 3's and are ported there, with the defect that carried
  them, NeqSim `#3913`, closed at the pin; the one wax (`WaxCurveCalculator`) belongs to
  Tier 3's wax bullet. **The correlation and reservoir half
  of `pvtsimulation/` is here, as six `pvt.*` ids**: `pvt.black_oil_correlations`,
  `pvt.gas_correlations` and `pvt.water_correlations` are the three scalar tables,
  `pvt.decline_curve` the Arps and Duong arithmetic, and `pvt.gas_material_balance` and
  `pvt.oil_material_balance` the two material balances. **The laboratory experiments, the
  regression/tuning and the reservoir properties are ported; the evidence/history layer is
  owed**, with its classes named in the specs and in the paragraph below.

### Tier 2 — water and gas-water

Water and the aqueous models: the water EOS, water content and dehydration, acid-gas
solubility, electrolytes, salts and scale, freezing, and the reactions an aqueous phase
reaches equilibrium through.

- **The water EOS.** `ComponentWater`, `PhaseWaterIAPWS`, `SystemWaterIF97`,
  `thermo/util/steam/Iapws_if97` - **and `Iapws_if97` is the tree's already.** Regions 1, 2 and
  4 are `crates/azoth-eos/src/iapws_if97.rs`, with the dimensionless Gibbs functions and their
  derivatives, and `eos.water_phase` is that module as a model. **This is the fourth bullet in
  this register that names as owed what the tree already carries** - after the brine operations,
  the wax bullet's `WATcalc`, and the water-dew-point seeds. What is left of it is small and
  named here rather than left to be re-derived: `w`, the speed of sound, is computed and checked
  against NeqSim in the kernel's own test and is **not** an output of the model; and the Region 4
  saturation curve, which the module carries in both directions, has no id of its own - it is the
  boundary everything else in IF97 is selected by, and it is neither `eos.pure_saturation` (a
  cubic's roots crossing) nor `eos.antoine_vapor_pressure`.
  **The classes the bullet does name are the plumbing, and the same finding is in every bullet of
  this tier.** `ComponentWater`'s `calca`, `calcb` and `alpha` are zero and its `fugcoef` is
  `1.0`; `PhaseWaterIAPWS` reads IF97 and types itself by specific volume, `v_spec < 0.01` being
  `AQUEOUS` and anything above it `GAS`; `SystemWaterIF97` is a pure-water fluid you can flash,
  and it refuses any component but water.
  **The `System*` classes the bullets below name are not one finding, and the distinction is
  which of them a flash reaches.** **One is**: `SystemPitzer`, whose phase is
  `eos.pitzer_phase`, called by `eos.multiphase`, `reactions.reactive_hybrid_eos_ge_flash` and
  `eos.salt_precipitation`. **Four are not**: `eos.kent_eisenberg_phase`,
  `eos.desmukh_mather_phase`, `eos.furst_electrolyte_phase` (with its Mod2004 twin) and
  `eos.soreide_whitson_phase` are each a phase state whose resolver **no flash calls** -
  `soreide_whitson_mixture_of`'s only caller is the phase model itself. So the gap is a route
  from these phases into a flash, which is not the same thing as the phase's arithmetic being
  absent, and the reason it is missing differs by model: the Fürst one's Huron-Vidal rule
  refuses the `d ln phi / d n` Jacobian a flash needs, while the other three have never been
  wired. The one class in the family whose phase model really is not a cubic is
  `SystemWaterIF97`. Owed, with this reason.
  **The water row's live classes are ported**: `SeawaterProperties` (`eos.seawater_properties`),
  `CoolingWaterTransport` (`eos.cooling_water_transport`), `BrineSalinityCorrection`
  (`eos.brine_salinity_correction`, `eos.brine_mass_fraction`) and `SystemSeawater`
  (`eos.seawater_phase`). **`CpaWaterPhaseBoundaryCalculator` and its
  `WaterPhaseBoundaryResult` are `eos.cpa_water_phase_boundary` now**, and the row closes at
  6/6: the three independent boundaries are the **mixed-liquid** dew point
  (`waterDewPointTemperatureFlash(true)`, not this file's prescribed route), the ice point on
  `ComponentSolid.fugcoef2`'s water branch (273.16 K, the hardcoded 37.12 heat-capacity
  difference, the IAPWS Clapeyron fusion volume and a CPA-water reference) and the Guo-Finch
  hydrate (`CPAHydrateModel`, the model `PhaseHydrate.hydrateModelFor` selects for a
  `SystemSrkCPA`). The CPA row's own classes are cited in the spec's assumptions, not claimed.
- **Water content and dehydration.** Two of the four classes in this bullet are ids now.
  `WaterDewPointTemperatureFlash` is `eos.water_dew_point_temperature`: it **prescribes** its
  incipient phase - `1e-30` on every component but one `water`-or-`MEG` at `1.0` - and walks the
  temperature to the fugacity equality. `WaterDewPointTemperatureMultiphaseFlash` is
  `eos.water_dew_point_multiphase`: it brackets on where a *multiphase flash* reports an aqueous
  phase, and it reproduces the capture to `3e-13` K at all three of its states.
  **The third, `WaterDewPointEquilibriumLine`, is `eos.water_dew_point_line` now, and the
  measurement is why it waited.** It is the multiphase route swept over ten pressures, so its
  only output is the curve - and on the capture's own sweep from `1` to `200` bara **nine of its
  ten points reproduce to `4e-13` K and the first does not**: at `1` bara this library answers
  `224.4312` K where NeqSim answers `224.2818`, a `0.149` K that is a flash-level difference in a
  marginal state - at NeqSim's own answer the flash reports two phases, gas and aqueous, and it
  loses the aqueous phase only `0.149` K warmer. That point rides the model family's `1e-3`
  capture tolerance and is declared in the case's own `source`. The other state that held the
  class back was **not** a divergence but a stall - `111.6` bara, where `eos.tp_multiflash` took
  three hundred steps to a residual of `3.7e-5` against its own `1e-10` - and that is fixed: a
  stalled two-phase flash now warns and seeds from the feed instead of refusing.
  **And this bullet named the wrong blocker for the route, twice over** - the way the entry above
  it named the wrong reason for the brine operations and the wax bullet below named the wrong tier
  for `WATcalc`. `seedHydrocarbonLiquidFromFeed` and `seedAdditionalPhaseFromFeed` seed an
  **OIL** and a **GAS** and each **requires an aqueous phase to exist already**, so neither can
  fire on a lean gas; and the aqueous seed inline in `TPmultiflash.run()` is not what the route
  was missing either. What it was missing is that `TPmultiflash` **overrides** `stabilityAnalysis`
  with a second method of the same name - the same two Wilson trials **plus a pure-component
  fallback** - and this tree had ported the *base* method. That is `eos.multiflash_stability_test`.
  **`WATcalc` was filed in this bullet and is not a water calculation at all** - it is Tier 3's
  wax bullet now, with its own blocker.
- **Acid gas.** `ComponentSoreideWhitson` and `AttractiveTermSoreideWhitson` with
  `PhaseSoreideWhitson` (`eos.soreide_whitson_phase`) and `SystemSoreideWhitson`;
  `ComponentGEVanLaarAcid` with `PhaseGEVanLaarAcid` (`eos.ge_van_laar_acid_phase`).
  **All four brine operations are ported.** `CO2BrinePhaseEquilibrium` is
  `eos.co2_brine_phase_equilibrium`, `CalcIonicComposition` is `eos.calc_ionic_composition`,
  and `SaturateWithWater` is `eos.saturate_with_water`, all on the electrolyte-CPA route
  above. `ReactiveCO2BrinePhaseEquilibrium` is
  `reactions.reactive_co2_brine_phase_equilibrium`: that phase selection and the chemistry
  of `reactions.reactive_phase_equilibrium`, alternated in a bounded loop, with the
  unsymmetric activity coefficients `Phase.initRefPhases` builds. **Both captured states
  reproduce the phase inventory to `1e-9`; the pass count and the accepted residual are
  path-decided**, because this port's chemistry solve fails from the floored post-flash
  composition where NeqSim's converges - the adaptive-derivative refinement the reactions
  bullet below lists as not ported is the reason. The first is not a flash - it holds one aqueous phase and runs its own two trials
  and its own ion-confined split - and the second solves nothing at all: it reads a phase and
  reports molalities and activity coefficients at `Phase`'s two reference states. The third
  floods a feed with water and reads the water dissolved in the non-aqueous phases; **an
  associating fluid is the Statoil CPA**, the generic CPA mixture plus `PhaseSrkCPAs.calc_g`'s
  Chapman distribution and rule 10's temperature-dependent `cpakijT_SRK`. The two source CPA
  states reproduce to 0.2-0.3% once both are in; the multiphase flash's own one-phase answer
  carried a negative flash's extrapolated composition, which is fixed in both kernels. The
  coupling's gate was once recorded here as the EoS/GE hybrid seam, and that
  was wrong: it is `fluid instanceof SystemElectrolyteCPAstatoil`, which extends
  `SystemFurstElectrolyteEos` extends `SystemSrkEos`, so the hybrid route is not in its chain
  at all — that route is ported (`eos.hybrid_eos_ge_flash`,
  `reactions.reactive_hybrid_eos_ge_flash`) and was never the blocker.
- **Electrolytes.** Ported, each with the id that carries it: `ComponentGePitzer`,
  `PhasePitzer` (`eos.pitzer_phase`) and `SystemPitzer`, with the `Pitzer*` machinery
  (`PitzerNeutralInteraction`, `PitzerElectrostaticMixing`, `PitzerTemperatureFunction`,
  and the parameter catalogs);
  `ComponentKentEisenberg`, `PhaseKentEisenberg` (`eos.kent_eisenberg_phase`) and
  `SystemKentEisenberg`; `ComponentDesmukhMather`, `PhaseDesmukhMather`
  (`eos.desmukh_mather_phase`) and `SystemDesmukhMather`;
  `ComponentModifiedFurstElectrolyteEos`, `PhaseModifiedFurstElectrolyteEos`
  (`eos.furst_electrolyte_phase`) and `SystemFurstElectrolyteEos`, with the same three
  again for Mod2004 (`eos.furst_electrolyte_mod2004_phase`) over the parameters
  `FurstElectrolyteConstants` hardcodes.
- **Reactions.** Ported, each with the id that carries it: `ChemicalReaction`
  (`reactions.equilibrium_constant` - `ln K = K1 + K2/T + K3 ln T + K4 T`, its derivative and
  the heat of reaction, over all three data sources); `ChemicalReactionList`
  (`reactions.reference_potentials` - the greedy independent basis and the potentials
  `sum(nu_i mu_i) = -RT ln K` gives); `ChemicalEquilibrium` (`reactions.chemical_equilibrium`
  - the Smith-Missen Newton solve, with the electroneutrality row among the constraints); and
  `ChemicalReactionOperations` (`reactions.reactive_phase_equilibrium` - that solve as an
  operation on one phase, with the phase search's `-1` skip carried as a result rather than an
  error). The data is NeqSim's own: `element`, `STOCCOEFDATA`, `REACTIONDATA`,
  `REACTIONDATAPITZER` and `REACTIONDATAKENTEISENBERG`, compiled to `data/reactions/`.
  **The element table is what bounds what a fluid can react** - a substance with no row cannot
  enter the balance, and **the glycols have no row at all**, so a P9 inhibitor fluid is not
  reactive. **The three sources are different standard states and are not interchangeable**:
  `CO2water`'s `K1` is `253.235548` in `REACTIONDATA.csv` against `653.705141388` in
  `REACTIONDATAPITZER.csv`, which is why the source is an input rather than a default.
  **Not ported, each with a measured blocker**: the second refinement, which switches
  `useAdaptiveDerivatives` on and **converges on none of the three portable fluids** its oracle
  walks - two iterations, its loop's minimum, and the first refinement's answer left where it
  was; and the **sequential chemical dispatch** inside `TPflash` with the 100-line
  `ChemicalEquilibrium` that loops a system's phases, which are reachable only where
  `isChemicalSystem()` is true - and **every fluid that predicate accepts carries ions**, because
  NeqSim's reaction tables are water chemistry. **That second blocker was measured and it is
  sharper than "it needs ions"**: on a `SystemSrkEos` chemical system the ions are cubic
  components, so those two dispatches take their activity coefficients from a cubic built over
  the ion rows' *filler* critical constants - `IonFillerSensitivityProbe` perturbs them and the
  CO2-water brine's bicarbonate moves by a factor of thirteen at `1.1x`, and to `0.687` mol at
  `2x`. `mixture_of` refuses a cubic over an `ION` by decision, so porting them would rest the
  answer on invented data. **The trace-ion short circuit is ported** (it is a predicate over the
  composition the driver already has), and so is **the RAND solver's ionic branch**, which
  crosses as the three facts only an ionic fluid's caller knows.
  **`Kinetics` is ported as far as it can be pinned**: its rate law (two laws behind a selector)
  and its Krishna-Standart mass-transfer matrix are ids, both oracled on a real fluid, and the
  effective-diffusion assembly the matrix would otherwise need is eight lines whose input - the
  diffusivity model's binary matrix - is not observable from outside its class. `Kinetics` has no
  consumer outside `fluidmechanics/`'s reactive film model, which is not a port target, so its
  two ids have no in-tree caller and that is stated rather than hidden.
- **Duan-Sun, unreachable.** `ComponentGeDuanSun`, `PhaseDuanSun`, `SystemDuanSun` and
  `thermo/util/empiric/DuanSun.java` are **not ported, and no state they accept exists**:
  `SystemDuanSun.addComponent` throws for every name but `CO2`, and the phase it would build
  divides by the moles and molar mass of a component named `water`, which a system that admits
  only `CO2` does not have. **`#3841` closed the last way in**: `SystemThermo`'s model-name
  factory now throws `UnsupportedOperationException` for the conversion rather than building
  the system, with the reason this entry gives, so `new SystemDuanSun(` appears nowhere in
  `src/main` - the carried-as-unreachable case and no longer a reachable one with nothing to
  reproduce (NeqSim issues 3837 and 3839). `validation/neqsim/GeElectrolyteProbe.java` records
  the refusal.
- **Electrolyte-CPA.** `PhaseElectrolyteCPA`, `PhaseElectrolyteCPAAdvanced`,
  `PhaseElectrolyteCPAMM`, `PhaseElectrolyteCPAOld` and their `SystemElectrolyte*` are
  **carried as unreachable upstream**: 5,727 lines with no non-test construction site
  anywhere — each phase is built only by its own `SystemElectrolyte*`, and
  `SystemThermo`'s factory maps `Electrolyte-CPA-EOS` to `CPAstatoil` and never to
  `SystemElectrolyteCPA`. `SystemElectrolyteCPAstatoil` and `PhaseElectrolyteCPAstatoil`
  are **ported** as `eos.electrolyte_cpa_statoil_phase` — 145 lines, and the four
  differences from the Fürst fluid are the point of it: the ion covolumes are the
  `furstParamsCPA` set, the attractive term is `AttractiveTermCPAstatoil`, the mixing rule
  is the classical one with the CPA `kij` (rule 10), and the association's cross term is
  the CR-1 table rather than Elliott. The four brine operations that run on it are the
  acid-gas bullet's, above.
- **Salts and scale.** Ported, each with the id that carries it: `CheckScalePotential`
  (`eos.scale_saturation_ratio`, one salt's `IAP/Ksp` against its solubility product),
  `MultiSaltPrecipitation` over `CalcSaltSatauration` (`eos.salt_precipitation`, one mineral's
  extent, which is the per-mineral half of the complementarity loop), and
  `AddIonToScaleSaturation` (`eos.add_ion_to_scale_saturation`, the signed ion dose that
  reaches a named salt's saturation and the `compsalt` table after it, over the aqueous
  phase's own composition and its Pitzer coefficients; a MEG-bearing brine is refused
  because the dataset carries no neutral parameters for it). The
  `pvtsimulation/flowassurance/` scale set is the other route and is ported too, its seven ids
  named in Tier 1's flow-assurance bullet: the water-analysis screen, its Pitzer coefficients,
  the solid solution, the mass estimate, the coupled equilibrium and the two composers.
  **`CalciumSulfatePhaseBoundaryQualification` is `eos.calcium_sulfate_phase_boundary_qualification`**,
  the class's fail-closed evidence view.
  **All eleven `process/chemistry/scale/` classes are ported**, each with the id that carries it:
  `ElectrolyteScaleCalculator` (`eos.electrolyte_scale_calculator`),
  `BrineMixingScaleEvaluator` (`eos.brine_mixing_scale_evaluator`),
  `ScaleInhibitorPerformance` (`eos.scale_inhibitor_performance`), `ScaleKinetics`
  (`eos.scale_kinetics`), `ScaleRemediationAdvisor` (`eos.scale_remediation_advisor`),
  `ScaleControlAssessor` (`eos.scale_control_assessor`), `StreamScaleAnalyzer`
  (`eos.stream_scale_analyzer`), `ValveScaleDrift` (`eos.valve_scale_drift`) and
  `ScaleDepositionAccumulator` (`eos.scale_deposition_accumulator`),
  `ProductionChemicalScaleScenario` (`eos.production_chemical_scale_scenario`) and
  `ClosedLoopDepositionSolver` (`eos.closed_loop_deposition_solver`).
- **Freezing.** `FreezingPointTemperatureFlash` is ported as `eos.freezing_point`, on **both**
  of its routes. The Helmholtz one needs a `PhaseSolidHelmholtzEos`: `eos.hydrogen_phase` for
  the fluid and `eos.parahydrogen_solid_phase` for the solid, with the solid calibrated to the
  liquid it meets at the triple point. The tabulated one is `ComponentSolid.fugcoef2` over the
  candidate's own melt data, and its residual is the multiphase appearance condition over the
  fluid's phases - a log-sum-exp, where `eos.tp_solid_flash`'s equation is the solid's amount.
  Measured on NeqSim's own LNG test fluid, this reproduces its answer to `3.4e-9` relative at
  5 bara and `8.2e-8` at 50; at 20 bara NeqSim's bracket collapses and this solves anyway, to a
  second root the case records rather than pins. **`FreezingPointTemperatureFlashTR`,
  `FreezingPointTemperatureFlashOld` and `FreezeOut` are unreachable upstream**: none has a
  `new` anywhere in `src/main`, a reference of any kind outside its own file, or a site in
  `src/test`, and the reflection NeqSim does (`this.getClass()...newInstance()`) can only
  reach a class something else constructs. So the legacy pair is not work azoth has skipped,
  and `FreezeOut`'s amount-solve is not a solve that exists.

### Tier 3 — wax, hydrate, hydrogen, asphaltene

The specialist physics.

- **Plus-fraction characterisation.** The wax and asphaltene families' foundation.
  `thermo/characterization/` — 16,204 lines across 39 classes: `PlusFractionModel`
  and `TBPfractionModel`'s eight cut models, `PlusCharacterize`, `PedersenPlusModelSolver`,
  `LumpingModel`, `Recombine`, and the assay and refinery-blend machinery around them. A wax
  or asphaltene fluid is built from TBP and plus fractions, so this is what those models
  stand on. **The subsystem is ported, as eighteen ids over the tables it works on**:
  `characterization.pedersen_plus_split` and `whitson_gamma_split` divide a plus fraction into
  carbon-number cuts, `lumping` groups a cut table into equal-mass lumps and `delumping` splits
  one back into a finer grid,
  `characterize_to_reference` re-cuts one fluid onto another's slate,
  `tbp_cut_properties` describes a cut by any of the ten models, `tbp_closure` and `tbp_density`
  convert between a cut's boiling point, its molar mass and its gravity, `tbp_cut_boundaries`
  cuts a cumulative TBP curve into an assay, `assay_mass_fractions` resolves one to a mass basis,
  `oil_assay_derivation` derives each cut's molar mass and mole amount, `tbp_grouping` groups a
  phase by boiling point, `set_heavy_tbp_to_plus` picks the row a plus end begins at,
  `characterise_plus_fraction` is the chain from a C7+ end to lumps,
  `combine_reservoir_fluids` blends several fluids onto one slate,
  `characterize_to_common_slate` re-characterizes several onto a shared one,
  `transfer_binary_interaction_parameters` moves an interaction table between two, and
  `tbp_fraction_component` is `addTBPfraction`'s card for one cut - the Rackett compressibility
  among it, from the reference SRK phase's liquid root. `mixture_from_characterization` turns the
  rows any of them answers with into a `Mixture` and its ideal-gas model, and
  `oil_assay_to_mixture` is `OilAssayCharacterisation.apply`'s composition - an assay's cuts
  derived, carded and built into a fluid. What is owed of the class is only its parts that build
  nothing: `Recombine`, whose constructor is empty and whose `runRecombination` returns null.
- **Hydrate.** Ported, each with the id that carries it: `PhaseHydrate` over
  `ComponentHydratePVTsim`, which is the component model `PhaseHydrate` selects by default,
  through `HydrateFormationTemperatureFlash` (`eos.hydrate_formation_temperature`) and
  `HydrateFormationPressureFlash` (`eos.hydrate_formation_pressure`); `TPHydrateFlash`
  (`eos.hydrate_fraction`), **with the composition taken from both cavities and the material
  balance asserted at the answer**; `HydrateEquilibriumLine` (`eos.hydrate_equilibrium_line`);
  `HydrateInhibitorConcentrationFlash` (`eos.hydrate_inhibitor_concentration`) and
  `HydrateInhibitorwtFlash` (`eos.hydrate_inhibitor_wt`), the dosing pair; and
  `ComponentHydrateGF`, the second fitted component model, behind `hydrate_model = "guo_finch"`
  on all three hydrate ids. The dose pair needed one piece of machinery this library did not
  have: the **phase label** `PhaseEos.init` assigns - a volume ratio against `1.75`, then
  whether a phase's hydrocarbons outweigh its aqueous components - which `eos.hydrate_inhibitor_wt`
  carries because it is the only model here that asks which phase is the aqueous one.
  **The Pitzer route is ported**: `eos.pitzer_hydrate_formation_temperature` and
  `eos.pitzer_hydrate_formation_pressure` carry `PitzerHydrateFlash` with
  `ComponentHydratePitzer`, whose water reference is the pure-water Antoine pressure, over
  `eos.hybrid_eos_ge_flash`. A salty CO2 state runs the manual PHREEQC CO2-chloride dataset
  the upstream test applies, selected by the `pitzer_dataset` input. The tranche also closed
  the two defects it exposed: the hybrid flash's role activation
  (`activateSupportedHybridPhaseRoles`) and the neutral layer's contribution to an ion's
  Pitzer coefficient. `HydrateEquilibriumDiagnostics` is an audit of a state rather than a
  model, and what it asserts belongs in a test. **Carried as unreachable
  upstream**: `ComponentHydrateKluda`, which has no construction site anywhere in `src/main`,
  `ComponentHydrateStatoil` and `ComponentHydrateBallard`, whose only sites are two
  commented-out lines in `PhaseHydrate`, and `OLGAhydrateCurveGenerator`, which only a test
  builds. `process/chemistry/hydrate/` is carried with the process tier.
- **Wax.** Ported, each with the id that carries it: `ComponentWax` (`eos.wax_solid_fugacity`,
  its `fugcoef2`), `TPmultiflashWAX` (`eos.tp_multiflash_wax`) and `PhaseWax`, which is the
  class `SystemThermo` adds when the wax check is on. **The three other component models
  `PhaseWax` can be given by name are ported too** — `ComponentWonWax`
  (`eos.won_wax_fugacity`), `ComponentWaxWilson` (`eos.wilson_wax_fugacity`) and
  `ComponentCoutinhoWax` (`eos.coutinho_wax_fugacity`) — and `eos.tp_multiflash_wax` selects
  them with its `wax_model` input. **The class's defects are closed at the pin** (NeqSim
  `#3914`): the probe used to report `NaN` via Won's and Wilson's `sqrt` arguments and
  Coutinho's `8.0e+252`, and the four models now report `0.145` / `0.137` / `0.124` / `0.017`
  at 275 K. **A model phase needs the class's stability seed**: its coefficient reads the
  phase's own composition, so `TPmultiflashWAX.stabilityAnalysis`'s tangent-plane trial supplies
  the wax composition and the candidate's feed fraction — `captures/wax_stability_probe.tsv` —
  and the flash keeps the state above its floor converged or not, as the class does, with
  `phase_count` saying which answer was returned. `WaxCharacterise` is
  `characterization.wax_characterise`: the Pedersen split of the TBP and plus fractions, the
  placeholder named formers and the wax pseudo-components' fusion data (NeqSim `#5210`), and
  `eos.tbp_fraction_properties` is the cut correlations it reads. **`WATcalc` belongs here and
  not in Tier 2's water bullet, where it was filed**: its threshold is a wax mass fraction of
  `1e-8` and its predicate is `hasWax`; it is `eos.wax_appearance_temperature`, and its old
  blocker — a characterized plus fraction, which is `WaxCharacterise` — is resolved.
  **`pvtsimulation/flowassurance/WaxCurveCalculator` is `eos.wax_fraction_curve`**: the
  temperature sweep, the per-point flash, the grid WAT and the monotonicity pass; its
  multiple-pressure convenience, its three static array utilities and its `calculateWAT`
  wrapper are the caller's (this id per pressure, three array passes and
  `eos.wax_appearance_temperature`). `WaxModelCorrelations` is the internal core the four
  models share: the Morgan-Kobayashi vaporization enthalpy, the former-composition
  normalisation, the coefficient guard and the solid coefficient. `process/chemistry/wax/` is
  carried with the process tier.
- **Asphaltene.** Ported in full. The row was carried on the solid-check defect
  (`SystemThermo.addSolidPhase` turning on the multiphase check and collapsing the fluid),
  **filed upstream as NeqSim `#3913` and closed at the pin**; the solid the family scans over
  is `eos.solid_fugacity` and `eos.tp_solid_flash`. The wax family's three models above are
  `#3914`.
  **The flow-assurance solids are ported**: `AsphalteneSolidModel`
  (`eos.asphaltene_solid_calibration`, `eos.asphaltene_solid_model`,
  `eos.asphaltene_solid_onset`), whose `sizeAsymmetryKij` is what `AsphalteneOnsetFunction`
  reads; `NaphthenatePrecipitationModel` (`eos.naphthenate_precipitation_model`) and
  `NaphthenateModelFitting` (`eos.naphthenate_model_fitting`); and
  `SilicaScaleSaturation` (`eos.silica_scale_saturation`,
  `eos.silica_dissolution_constant`). The fitting's `applyTo` and the report maps are the
  caller's.
  **The two pure screens are ported**: `DeBoerAsphalteneScreening` as
  `eos.de_boer_boundaries` and `eos.de_boer_asphaltene_screening`, and
  `RefractiveIndexAsphalteneScreening` as `eos.refractive_index_from_density`,
  `eos.refractive_index_onset_from_sara` and `eos.refractive_index_stability`. Their report
  methods and the system-backed bubble-point and in-situ-density helpers are the caller's.
  **The onset pair is ported**: `AsphalteneOnsetTemperatureFlash` as
  `eos.asphaltene_onset_temperature` (the dissolution transition at `439.24375` K on the
  2 mol% fluid at 60 bara and `320.80625` K on a lean one) and
  `AsphalteneOnsetPressureFlash` as `eos.asphaltene_onset_pressure`, the same scan and
  bisection with the pressure coordinate - the pin's 450 K fixture brackets
  `429.345703125` bara, and the placeholder row's zero density tables are why the pressure
  onset exists only where the fluid's own fugacities move it. `FloryHugginsAsphalteneModel`
  is `eos.flory_huggins_asphaltene` (the state, both solubility-parameter routes, the gamma
  split and the live-oil basis) and `eos.flory_huggins_asphaltene_onset` (the pressure scan;
  the probe's calibrated fluid brackets `97.07470703125` and `80.0` bara).
  **The fitting pair is ported**: `AsphalteneOnsetFunction` as
  `eos.asphaltene_onset_function` - the size-scaled interaction and the mass-conserving
  molar mass, with the class's finite start/minimum fallbacks - and
  `AsphalteneOnsetFitting` as `pvt.asphaltene_onset_fitting`, the generic
  Levenberg-Marquardt `pvt.regression` already carries. The association and combined modes
  need a CPA phase and are a caller's; the fitting's CPA/Pedersen models likewise.
  **The analyzer and its two reports are ported**: `AsphalteneStabilityAnalyzer` as
  `eos.asphaltene_stability` (the CII and its bands, the De Boer delegation, the onset pair,
  the bubble point and the precipitation envelope), `AsphalteneMethodComparison` as
  `eos.asphaltene_method_comparison` (De Boer, SARA and the thermodynamic onset with the
  three-flag verdict), and `AsphalteneMultiMethodBenchmark` as
  `eos.asphaltene_multi_method_benchmark` (the De Boer, SARA, refractive-index and
  Flory-Huggins arms, their agreement, error statistics and the seven literature cases).
  The benchmark's CPA-EOS and Pedersen-cubic arms need a caller CPA system, a multiphase
  L-L sweep and `PedersenAsphalteneCharacterization`'s re-characterisation; its JSON,
  comparison table and wall-clock timing are presentation.
  The 10 bara temperature transition the probe records is `isAsphalteneRich`'s liquid branch,
  not a solid: a fresh solid-check flash at those states reports two fluid phases.
- **Hydrogen and cryogenic.** Ported, each with the id that carries it:
  `thermo/util/leachman/` as `eos.hydrogen_phase`, the Leachman equation of state for the two
  spin isomers with both the dilute and the dense root selectable;
  `thermo/util/solid/ParaHydrogenSolidHelmholtzEquation` as `eos.parahydrogen_solid_phase`;
  `thermo/util/solid/ArgonSolidHelmholtzEquation` as `eos.argon_solid_phase`;
  `thermo/util/hydrogen/HydrideStorageScreening` as `eos.hydride_gravimetric_capacity`,
  `eos.hydride_volumetric_capacity`, `eos.hydride_desorption_gibbs_energy`,
  `eos.hydride_equilibrium_fugacity` and `eos.hydride_equilibrium_temperature`; and
  `thermo/util/hydrogen/ParaOrthoH2Correction` as `eos.parahydrogen_equilibrium_fraction`,
  `eos.parahydrogen_normal_conversion_heat`, `eos.parahydrogen_conversion_heat`,
  `eos.parahydrogen_equilibrium_rotational_cp`, `eos.parahydrogen_frozen_rotational_cp`,
  `eos.parahydrogen_cp_correction`, `eos.parahydrogen_conductivity_factor` and
  `eos.parahydrogen_equilibration_time`.
  **`GERG2008H2` is `eos.gerg2008_h2_phase`**, the Beckmüller et al. (2022) hydrogen
  extension of the equation over the same kernel, with its post-`SetupGERG` table set.
  **`GERG2008NH3` is `eos.gerg2008_nh3_phase`**, the Neumann et al. (2020) ammonia
  extension: ammonia as a 22nd component, the Gao reference equation for its pure residual
  and the GBS departure functions for the argon and hydrogen pairs.
  **The GERG-2008 phase surface is `eos.gerg2008_eos_phase`**, NeqSim's
  `PhaseGERG2008Eos`: the liquid and vapour density roots through
  `ReferenceEosLiquidDensitySolver`, the three parameter sets through `NeqSimGERG2008`, and
  the per-component fugacity coefficients of `ComponentGERG2008Eos`.
  **The Leachman phase surface is `eos.leachman_eos_phase`**, NeqSim's
  `PhaseLeachmanEos` over `NeqSimLeachman`'s two density roots and
  `ComponentLeachmanEos`'s analytic fugacity coefficient, with `SystemLeachmanEos`'s
  single-component configuration.
  **The single-phase PH and PS flashes are `eos.gerg2008_ph_flash`,
  `eos.gerg2008_ps_flash`, `eos.leachman_ph_flash` and `eos.leachman_ps_flash`**:
  NeqSim's `PHflashGERG2008`, `PSFlashGERG2008`, `PHflashLeachman` and
  `PSFlashLeachman`, each a damped temperature inversion over the phase surface above,
  with `SystemGERG2008Eos`'s two-phase configuration and its standard,
  hydrogen-enhanced and ammonia-extended model types, and `SystemLeachmanEos`'s one
  hydrogen component. Each answers the branch the wrapper produces: the phase root is
  an input, standing for the single-phase `TPflash` classification, and a two-phase
  starting state is the class's logged early return rather than an answer.
  **The rest of `thermo/util/gerg/` is ported**: `NeqSimEOSCG`,
  `EOSCG` and `EOSCGCorrelationBackend` as `eos.eos_cg_properties` and
  `eos.eos_cg_eos_phase` (the given-density vector and the two roots over
  `eos.eos_cg_phase`'s `EOSCGModel`); `NeqSimAGA8Detail` and `DETAIL` as
  `eos.aga8_detail_phase`, the detailed AGA8 method; and `SystemGERGwaterEos` as
  `eos.gerg_water_phase`, PR with the ISO 18453 water alpha.
  **Not ported, and blocked**: `ComponentGERG2004`, `PhaseGERG2004Eos` and
  `SystemGERG2004Eos` are thin wrappers over the JNI `GERG2004EOS`
  (`System.loadLibrary("test2")` under a `TODO: does not work`, every method
  `native`), and only a Windows `gerg2004.dll` ships - there is no Java arithmetic
  to port and no Linux oracle.

### Tier 4 — the long tail

Port on demand, as a caller needs them:

- **CPA.** `ComponentPrCPA`, `ComponentSrkCPA`, `ComponentSrkCPAs`, `ComponentSrkCPAMM`,
  `ComponentUMRCPA`, `PhasePrCPA`, `PhaseSrkCPA` and its mixing variants,
  `CPAMixingRuleHandler`, `CPAMixingRuleType`, `SystemPrCPA`, `SystemSrkCPA`.
- **SAFT.** `ComponentPCSAFT`, `ComponentPCSAFTa`, `ComponentSAFTVRMie`, `PhasePCSAFT`,
  `PhasePCSAFTa`, `PhaseSAFTVRMie`, `SystemPCSAFT`, `SystemPCSAFTa`, `SystemSAFTVRMie`,
  `TPflashSAFT`.
- **Reference equations of state.** `ComponentSpanWagnerEos`, `ComponentVegaEos`,
  `ComponentEOSCGEos`, `PhaseSpanWagnerEos`, `PhaseVegaEos`, `SystemSpanWagnerEos`,
  `SystemVegaEos`, `PHflashVega`, `PSFlashVega`, `EOSCGSaturationVUFlash`, and
  `thermo/util/spanwagner/`, `thermo/util/Vega/`.
- **UMR.** `ComponentUMRCPA`, `ComponentGEUnifacUMRPRU`,
  `AttractiveTermUMRPRU`, `SystemUMRPRUEos`, `SystemUMRPRUMCEos`.
- **Flow assurance's one remainder.** `CO2CorrosionAnalyzer` couples the de Waard-Williams
  correlation to an **electrolyte-CPA flash for pH**, and this tree carries the
  electrolyte-CPA phase without the system route that solves an aqueous pH - so the coupled
  analyzer has no route here. **Everything else in `pvtsimulation/flowassurance/` is ported**:
  the flow-assurance solids (Tier 3's asphaltene bullet: `AsphalteneSolidModel`, the
  naphthenate pair and `SilicaScaleSaturation`), the seven scale calculations (Tier 2's
  salts bullet), `DeWaardMilliamsCorrosion`, `ErosionPredictionCalculator`,
  `EmulsionViscosityCalculator`, `PipelineCooldownCalculator`, `HydrateRiskMapper` and
  `SurfCooldownAnalyzer` (Tier 1's flow-assurance bullet). The six asphaltene screens
  belong to Tier 3's asphaltene bullet and `WaxCurveCalculator` to its wax bullet; neither
  is here.
- **Solids.** Ported, each with the id that carries it: `ComponentSolid`
  (`eos.solid_fugacity`, the tabulated coefficient), `SolidFlash`
  (`eos.tp_solid_flash`, the fluid flash carrying one pure solid), `PHsolidFlash`
  (`eos.ph_solid_flash`, the outer PH temperature loop around it), `SystemSolidHelmholtzEos`,
  `PhaseSolidHelmholtzEos`, `ComponentSolidHelmholtzEos` and `SolidHelmholtzState`
  (`eos.solid_helmholtz_phase`, the one-phase pure-solid Helmholtz system state), and the
  solid physical-properties `Density` (`eos.solid_density`). The `thermo/util/solid/`
  equations are `eos.argon_solid_phase` and `eos.parahydrogen_solid_phase`.
  `PhaseSolidComplex` is a 39-line phase-type marker whose non-`"wax"` branch has no
  production caller and is carried in the internal inventory. **Not ported**: `SolidFlash1`,
  because it normalises nothing and leaves phases whose compositions do not sum to one
  (measured on a water/methane feed: `x` summing to `0.819`). **Unreachable upstream**:
  `SolidFlash12`, which has no `new` in `src/main` and no reference outside its own file, and
  `SystemArgonSolidHelmholtzEos`, whose only sites are two tests and an inventory file — so
  the argon solid this library carries as `eos.argon_solid_phase` is a phase state with no
  system that builds it.
- **Humid air.** Carried by six ids over `HumidAir`: `eos.humid_air_saturation_pressure`,
  `eos.humid_air_humidity_ratio`, `eos.humid_air_relative_humidity`,
  `eos.humid_air_dew_point`, `eos.humid_air_enthalpy` and
  `eos.humid_air_saturated_heat_capacity`.
- **Sulfur.** Carried by five ids over `SulfurThermodynamics`:
  `eos.sulfur_allotrope_distribution`, `eos.sulfur_vapor_pressure`, `eos.sulfur_dew_point`,
  `eos.sulfur_s8_heat_capacity` and `eos.sulfur_species_data`.
- **Amines.** Carried by seven ids over `thermo/util/amines/`, the two transport models,
  and two buffered-pH screening ids over `process/corrosion`: `AmineKentEisenberg` as
  `eos.amine_molarity` and
  `eos.amine_co2_partial_pressure`, `AmineHeatOfAbsorption` as
  `eos.amine_co2_heat_of_absorption`, `eos.amine_h2s_heat_of_absorption` and
  `eos.amine_total_heat_released`, `AmineSystem` as `eos.amine_system` - its
  species slate, the 1e-10 reaction traces, and the Kent-Eisenberg and heat accessors
  it delegates - and `AminePhysicalProperties` as `eos.amine_physical_properties`, the
  four calculators its constructor installs (Filippov conductivity, amine viscosity,
  amine diffusivity and the gas `Density` body) at one phase state. The class's TP flash,
  bubble-point flash, pH and experimental rigorous CO2 partial pressure read the
  electrolyte-CPA system flash, which is `tier4.cpa.port`'s; its own javadoc calls that
  path experimental and uncalibrated. The amine viscosity and diffusivity methods are
  `eos.amine_viscosity` and `eos.amine_diffusivity`. `AmineBufferedPH` and `BufferAmine`
  as `eos.amine_buffered_ph` and `eos.amine_alkaline_reserve`: the in-situ pH temperature
  correction with its neutral-pH margin and verdict, and the fixed 60-step zero-margin
  bisection with the spent fraction, remaining acid capacity and derived amine inventory.
  The simple treating pair `SimpleAmineAbsorber` and `SimpleAmineRegenerator` are
  `process.simple_amine_absorber` and `process.simple_amine_regenerator`: the acid-gas
  removal run and design screening, and the rich-amine stripping, lean and acid-gas
  outlets and reboiler-duty split. `CO2CaptureTemplate` is
  `process.co2_capture_template`: the four-row amine table, parsing, applicability,
  circulation estimate, specific reboiler duty and amine loss; its `create` flowsheet
  constructor composes `SimpleTEGAbsorber` and the equipment train, and its unit list is
  recorded in the capture.
- **Adsorption.** Carried by four ids over the vendored `AdsorptionParameters` table:
  `LangmuirAdsorption` as `eos.langmuir_adsorption`, `FreundlichAdsorption` as
  `eos.freundlich_adsorption`, `SipsAdsorption` as `eos.sips_adsorption` and
  `BETAdsorption` as `eos.bet_adsorption`. The table is compiled to
  `data/adsorption/adsorption_parameters.csv`; its `eps`, `z0` and `beta` columns are
  carried for the two phase-coupled classes, which are the row's internal remainder:
  `CapillaryCondensationModel` reads the phase's surface tension, density and saturation
  pressure through the internal `FluidPropertyEstimator`, and `PotentialTheoryAdsorption`
  integrates 500 layers over a cloned system's fugacity coefficients. **The mercury bed's
  screen is the saturation-mole-fraction subset of the first:**
  `process.mercury_removal_bed` carries the Kelvin onset, the Dubinin-Radushkevich filling
  and the two estimator correlations the screen reads (the modified Rackett liquid volume
  and the Macleod-Sugden tension); the pore-size-distribution integration, the fugacity and
  partial-pressure bases and the property overrides remain with the class.
  `BETAdsorption`'s saturation pressure comes from that estimator, so `eos.bet_adsorption`
  takes it as an input.
- **Minerals.** Carried by three ids over the standard-state table and the two buffer
  catalogues: `StandardStateSpecies` as `eos.standard_state_species` (the fifteen
  NIST-JANAF, Robie-Hemingway and CODATA rows), `MineralH2SBuffers` as
  `eos.mineral_h2s_buffer` (the six `all()` reactions) and `MineralMercuryBuffers` as
  `eos.mineral_mercury_buffer` (the seven `all()` reactions), all evaluated through
  `SolidGasReactionEquilibrium`. `ReservoirH2SEstimator` and `ReservoirMercuryEstimator`
  are `eos.reservoir_h2s_estimator` and `eos.reservoir_mercury_estimator`: they clone the
  reservoir fluid and solve the buffered gas by repeated `TPflash` through
  `solveForGas`/`solveGasExchange`, and the mercury one reads `MercuryPhaseEquilibrium`.
- **Reactive and equilibrium, the rest.** `thermodynamicoperations/chemicalequilibrium/ChemicalEquilibrium`
  - **a name collision**: two classes are called `ChemicalEquilibrium`, and this one is a 100-line
  operation that loops `solveChemEq` over a system's phases until the composition stops moving,
  while the 1,211-line solver Tier 2 ports is the other. It is **reachable** -
  `ThermodynamicOperations` builds it - and it is **blocked on the same predicate as the flash's
  dispatch**: its whole body sits inside `if (system.isChemicalSystem())`, so on every fluid azoth
  admits it is the empty operation, and on the fluids it acts on the flash has already solved the
  chemistry. Its loop over phases is also a fiction - `solveChemEq` discards the caller's index -
  which its oracle records. `flashops/reactiveflash/` is **no longer here**:
  `ReactiveMultiphaseTPflash` and `ReactiveMultiphasePHflash` are Tier 2's
  `reactions.reactive_tp_flash` and `reactions.reactive_ph_flash`, with the stability analysis,
  the modified-RAND solve and the DIIS accelerator behind them.
- **Black oil.** `blackoil/`.
- **Standards.** `standards/` — standard and regulatory calculations.

## Not a port target

The following NeqSim trees are deliberately not ported, so that the mapping above is
complete rather than silent about them:

**`process/` is not in this list.** It is not physics, but it *is* a port target: the
unit-operation tier, which the specification puts at tranche P11, and the flowsheet executor
at P12. It is founded on the process calculus — `crates/azoth-process` carries the channel
types, the stream record, the palette loader, the checker and the executor, and `specs/unit_ops/`
declares 33 unit operations of which **32 carry models and 31 carry runnable kernels**. The
two that are not runnable say why, and the executor refuses them by name. **`unit_ops.simple_absorber` is refused on measured
evidence**: `SimpleAbsorber` is not the stage-wise absorber its ports describe but a fixed-point
loop over MDEA/CO₂ loading whose `setNumberOfStages` writes a field its `run` never reads:
`run` adds MDEA and water, calls `chemicalReactionInit()` and `setMixingRule(4)`, then flashes
the chemical system. **The amine electrolyte chemistry has since landed** as
`reactions.amine_electrolyte_tp_flash`, `reactions.amine_electrolyte_bubble_pressure`,
`reactions.amine_system_flash` and `reactions.amine_system_bubble_point`, but the fixed-point
block is not built because the oracle fails: the NeqSim probe captures no fixed-point state -
all three targets hit the 30-iteration cap (target 0.00 ends at residual `-0.01809`), and
targets 0.75 and 0.50 lose the aqueous phase while the loading reads a stale phase 1. The
class failure is recorded and no convergence path is invented. `process.simple_amine_absorber`
and `unit_ops.simple_teg_absorber` are the separate absorber ports.
**`process.simple_teg_absorber` is now a registered process model**, and
`unit_ops.simple_teg_absorber` declares its four ports and stage parameter; its unit-op
executor kernel is still a separate port, so the CO2 capture template plan's preflight reports
the contactor as unimplemented and the plan as not runnable.

**The distillation column is no longer parked, and the family it founded is ported.**
`unit_ops.distillation_column` is the one entry that is a solver rather than a composition of
kernels this library already has — 40,058 lines across 46 files in NeqSim's
`process/equipment/distillation/`, `NaphtaliSandholmSolver` alone 5,153 — and its declaration now
carries the feed stage, the two ends and the two product specifications a rigorous column takes.
**Both solves are in**, the sequential-substitution core and Naphtali-Sandholm, and the oracle is
differential because NeqSim carries no absolute reference numbers for a column. Four of the five
entries beside it are in as well: the FUG shortcut column, the absorber and the stripper, which
are one class under two sets of names, and `unit_ops.packed_column`, whose packing turned out to
be a report read after the solve — measured, NeqSim's packed column at a 2.0 m bed and its base
column at four stages are bit-identical on all twenty-two captured quantities. **The fifth is a
measured non-port and a tranche of its own**, as its own bullet below says, and so are the
reactive trays the base class reaches for — and **those are in now too**: their two flashes
take a cubic, the tray flashes the fluid the column carries, and a reactive answer whose two
phases are the same state is refused rather than given an outlet it did not earn. That is the same discipline the rest of
this record follows — each class beside the column is either ported or recorded as a non-port with
the class and the blocker named — and it replaces an earlier sentence here which claimed the five
were "neither owed nor refused", which the fifth entry's own measurement contradicted.

**The trays' side draws and pumparounds are in as well.** `SimpleTray`'s three draw fractions
are a split of the tray's own outlet phase — `getGasOutStream` is the vapour scaled by
`1 - gasSideDrawFraction`, `getLiquidOutStream` the liquid by `1 - liquid - pumparound`, and each
draw that same phase scaled by its own fraction — so a draw carries the tray's composition,
temperature and pressure and a different flow. **Both of the column's closures count them**,
which is what `columnReportsSideDrawAsOutletStream` asserts, and a fraction on an end is refused
because this port's ends are kernels rather than stages. **The draw's flow specification and
the pumparound's return have both landed**, in `580dc8c2` and `b2d3ccbd`, so what
remains is the **coordinated pair** of a specified draw flow and a pumparound on one column,
which is refused on a measurement: on the liquid-and-pumparound row NeqSim's own balance does
not close — it answers `RECONCILED_PRODUCTS` with a `2.4e-3` imbalance and products `0.02` mol/s
above this port's — where this port closes to `1e-8`, and the capture is
`process_column_tear.tsv`.

**P11's palette is closed.** The nine kernels the column's unparking deferred have all landed -
`component_splitter`, `ejector`, `flare`, `gas_scrubber`, `plug_flow_reactor`,
`stirred_tank_reactor`, `tank` and `three_phase_separator` - each a registered `process.*` id
with a spec, two implementations, a NeqSim capture and a case set; so have the classes the column
is the source of, beside the column itself, and so has `gibbs_reactor`. **The plug-flow reactor's
axial profile is published rather than summarised** - the summed reaction rate, on a vocabulary
dimension added for it, the per-station molar flows as a matrix, and the residence time - so the
class's `toJson()` has nothing left to serialise that the result does not already carry:

- **`gibbs_reactor` was not the composition the P11 plan expected, and it cost a tier of its
  own.** `GibbsReactor.run` never calls `ChemicalEquilibrium`: the class is 3,163 lines carrying
  its own Lagrange-multiplier Newton solve and its own species database, whose formation
  properties are not the databank's. The tier compiled that database from the class's two CSVs,
  read the solver, and built it - `data/reactors/`, `reactor::gibbs_solver`, and the id. **The
  port reproduces the class to the accuracy the class's conditioning permits**: one iteration
  from the same state agrees to `8e-14` on the major species, and the hundred damped steps the
  class takes separate two runs by the class's own `cond(J) = 6.12e6`. **The solver's own
  machinery is in**: a singular Jacobian falls back to `SimpleMatrix.pseudoInverse`'s
  construction (`solve_least_squares`), the Armijo and adaptive step controls and the Tikhonov
  augmentation are optional inputs at the class's own defaults, and `getConditionNumberHistory()`
  is an output - all held to `process_gibbs_algorithms.tsv`, the capture the class's own
  algorithm test supplies. **`runTransient` is stated as the interface's fallback rather than
  owed**, because neither reactor overrides it.

**And the one that was a second physics is ported.** `unit_ops.rate_based_packed_column` is
4,081 lines of segment model - axial slices through the packing, each with gas and liquid film
coefficients, an interface equilibrium and an interphase heat balance, coupled counter-currently
by a profile solver - and no `src/main` caller. It is `process.rate_based_packed_column` now,
and its **packing is inside the equations** rather than a report read after a solve, which is
why it needed `hydraulics.packing_hydraulics` and the phase-level transport dispatch before it
could be a model at all. On the class's own absorber state re-cased on PR it converges in
fifteen passes at a residual of `6.02e-10` mol/s where NeqSim's own row says fifteen and
`6.009670053264138e-10`, and the products, the segment temperatures, `kGa`, `kLa`, the wetted
area, the flood and the pressure drop agree inside `1e-4`. **Three of the class's own fallbacks
are taken on its own states, and that is measured**: the effective-diffusivity vector is never
populated upstream, so the reference is the constant while the pair matrix is real; and a
gas-and-aqueous interface answers a surface tension of `0.0`, so the constant stands in there.
What stays owed is named with its class: the equation-oriented column solver with its homotopy
continuation, the simultaneous-residual segment solve whose own test NeqSim disables, and the
second mass-transfer correlation, which is a constant multiplier rather than a correlation.
`unit_ops.simple_absorber` stays refused, as above.

**The third was refused for a defect in its own declaration, and the entry was fixed rather than
the executor worked around.** `unit_ops.packed_column` had a kernel and a registered `process.*`
id, and its palette entry declared the *packing* rather than the column - `feed_stage`,
`number_of_stages`, the two pressures and the two ends are what `PackedColumn.run` reads through
`super.run`. The entry now carries them, and the kernel derives the stage count from
`packed_height` in one place instead of the model doing it: **`packed_height` replaces
`number_of_stages`**, which is why the entry declares no stage count at all. It is the palette
failing its own test, caught by the dispatch table's first run - and the test's remedy was the
entry's.

- **`fluidmechanics/`** — azoth has its own hydraulics (`hydraulics.*`); this tree is
  NeqSim's parallel one and is not the port source.
- **`statistics/`, `util/`, `mcp/`, `mathlib/`, `integration/`, `datapresentation/`,
  `api/`** — infrastructure and tooling, not physics.

### The classes the ported entries still owe

**A capability that is missing has no parameter to key a declaration to.** The porting fact now
has a field — a `[[unported]]` row in the model spec, which `tools/check_unported.py` holds to
both implementations — and a row is only available where the port *refuses a value of a declared
input*. Where the class is absent rather than the value refused, the spec's input and output
lists are the statement, and the class that would close the gap is named here instead. A
sentence claiming the same fact in a spec is refused by that same tool, because a sentence is
a claim nothing holds.

- **The cost-estimation package is ported, as four ids.** `process.cost_estimation` is
  `CostEstimationCalculator`'s factor tables, Turton correlations, module stack, labour hours
  and vessel BOM; `process.equipment_cost_estimate` is the 21 per-equipment estimators behind
  one flat discriminated record row; `process.process_cost_estimate` is `ProcessCostEstimate`'s
  roll-up, discipline split, project stack, OPEX and simple economics over stated per-unit
  summaries; and `process.topsides_facility_cost` is `TopsidesFacilityCostEstimator`'s module,
  bulk, project and MTO stack. **The live `ProcessSystem` walks are the oracle's, not the
  ids'**: the probe runs them, the ids take the rows they print, the same flattening
  `process.risk_matrix` makes. The class's own quirks travel with the arithmetic - the
  material factor applied both inside several estimators and again in the module stack, the
  heat exchanger design's `getHeatTransferArea` returning the base class's zero so its
  estimator always falls back to weight, the electrolyzer design returning the base
  weight-based estimator unless the electrolyzer one is constructed explicitly, and the
  operating-cost walk reading `getDuty()` as kilowatts where the cooler returns watts. Costs
  are USD magnitudes declared dimensionless, the `total_pressure_drop_mbar` precedent, so no
  currency dimension is added; the JSON adapters, the reports and the serialization remain
  session surface. Held to four captures and the class's own tests.

- **The PVT simulation package's core is ported, as twenty-three ids.** The six correlation and
  reservoir ids are `pvt.black_oil_correlations` (the `BlackOilCorrelations`/
  `SaturationPressureCorrelation` table with the two classes' conversion literals kept apart
  and the `_p_sat` clamp), `pvt.gas_correlations` (the Z-factor, pseudo-critical and
  pseudo-pressure set with both Hall-Yarborough forms), `pvt.water_correlations` (the water
  and brine table with its three salinity conventions), `pvt.decline_curve` (the Arps and
  Duong arithmetic with its two fits), and the p/Z, Cole, Havlena-Odeh and drive-index
  material balances. The ten laboratory ids are `pvt.saturation_test` (both saturation
  searches and their grid-top fallbacks), `pvt.constant_mass_expansion`,
  `pvt.differential_liberation` (the gas-removal ledger and the stock-tank flash),
  `pvt.constant_volume_depletion` (the restoration loop and its material-balance residual),
  `pvt.separator_test` (the continuous, staged and train modes with the first-stage
  optimisation), `pvt.swelling_test` (the pinned upstream case), `pvt.mmp` (the slim tube,
  the key tie line and the delegated rising bubble), `pvt.property_sweep` (the density and
  viscosity sweeps), `pvt.regression` (`PVTRegression`'s twelve parameters, the four
  experiment targets, the two ledgers and the simplified uncertainty) and
  `pvt.tune_to_saturation` (`TuneToSaturation`'s sign-flipping plus-molar-mass search over
  the saturation scan). **The four reservoir-property ids are
  `pvt.van_everdingen_hurst_aquifer`** (the positive spectral influence functions, the
  legacy bounded policy, the Carter-Tracy recurrence and the influence table -
  `RadialInfiniteInfluence` is that calculation's kernel, not an id),
  **`pvt.fetkovich_aquifer`** (the exact prescribed-pressure march, the within-interval
  extrema and the finite-inventory refusal), **`pvt.generalized_material_balance`** (the
  four fits over the column-scaled least squares with the condition gate and the published
  residuals) and **`pvt.relative_permeability`** (the Corey and LET tables in the four
  Eclipse forms). **The three evidence ids are `pvt.cvd_material_balance`** (the vapor
  inventory from the pressure and Z ratios, the signed produced/remaining/liquid components,
  the four closures and the liquid-state resolution), **`pvt.gas_density_consistency`** (the
  outward-rounded gas-density interval and the closed-interval overlap test) and
  **`pvt.separator_path`** (the staged cascade whose offgas is flashed at the final basis,
  with the corrected volumes and the `1e-8` component balance). The AQUTAB and
  Eclipse-keyword texts are session surface, not results.
  **The classes' own contradictions travel with the arithmetic**: the
  `_p_sat` Vasquez-Beggs exponent's opposite sign, the BlackOil Glaso's specific-gravity
  divisor, the gas-FVF standard state's 288.71 K, the CCE's midpoint saturation state and
  `1e5` Bg, the separator train's one-stage-lagged stage density, and the MMP's Celsius
  temperature. **Owed with the class, and why**: `CalibratedPvtModel` holds two live fluid
  checkpoints and JSON provenance, and its only id-shaped piece is a private comparison whose
  vectors mix dimensionless properties with kg/m3 ones; `MaterialBalancePvtHistory` stores a
  `CalibratedPvtModel` it never reads, so its arithmetic is row alignment plus the ported
  `pvt.generalized_material_balance`; `DepletionPvtHistoryGenerator` composes CCE/CVD/DLE with
  serialized `SystemInterface` snapshots and a path file; `CompositionalReservoirHistory` is
  blocked on `SimpleReservoir`, a 1,121-line `ProcessEquipmentBaseClass` with producer streams
  and `runTransient`, which is an equipment object rather than a fluid plus flash;
  `ReservoirHistoryEnsemble` is blocked on that replay; `PVTFluidStudy` is JSON capture, Java
  serialization, native snapshots and E300 export/audit, with its simulate methods dispatching
  to ported ids; and `DepletionSnapshot` is a data holder whose arithmetic already sits inside
  the three laboratory ids that use it. **Also owed**: the five regression parameters this
  port does not carry (the plus-molar-mass multiplier,
  the gamma shape and minimum molecular weight, and the LBC and Pedersen viscosity
  parameters), the regression's separator experiment, `pvtsimulation/util/parameterfitting/`,
  `BlackOilTableValidator.validate`, `SlimTubeSim`, the reports (`PVTReportGenerator`,
  `generateQCReport`, `toEclipseKeyword`, `toJson`/`toMap`), the **TBP wax model**
  (`wax_tbp_model`: `WaxFractionSim` and `ViscosityWaxOilSim` need
  `getWaxModel().addTBPWax()`, whose fluid cannot cross as characterization rows, and the
  class's model refuses a databank n-alkane wax former, so no expressible wax state exists to
  hold a parity to), the **upstream TBP parity** (`lab_upstream_tbp_parity`: the saturation,
  DLE, CVD and separator classes' own tests use TBP fluids those ids cannot take; the
  regression's CCE case is the first PVT laboratory case on a TBP fluid), and the CVD's
  `cvd_kvalue_qc_method`.

- **The mechanical-design tree** — `process/mechanicaldesign/` and the `*MechanicalDesign`
  class beside each equipment class — is where most of them are. **The entries that carry a
  design declare the parameters it reads**, behind `mechanical_design` or on the entry's own
  input list; the old sentence that none did is withdrawn. **`DistillationColumnMechanicalDesign` is ported and wired** onto
  `process.distillation_column`: `crates/azoth-process/src/column/mechanical.rs` is `calcDesign`,
  `python/src/azoth/process/reference/mechanical.py` its twin, and the id now declares the six
  inputs it reads — `tray_efficiency`, `max_flooding_factor`, `tray_type`,
  `contactor_internals_type`, `material_grade` and `max_operation_pressure`, five of them class
  defaults — and publishes its eleven quantities, held to all three binary rows of
  `validation/neqsim/captures/process_column_mechanical_design.tsv` by cases on that id. Two of
  the eleven have no vocabulary unit — the weir loading in m3/(hr·m) and the tray drop in mbar —
  and are declared dimensionless on `total_pressure_drop_mbar`'s precedent. **`packed` is a
  `[[unported]]` row**: the class's packed arm is a second machine, refused by name in both
  languages. **`packed_column` is not one of the ids still owed this, and the reason is the
  refusal above**: its class builds the designer with `internalsType = "packed"`, so driving
  `calcDesign` on it takes exactly the branch this port refuses by name. **The absorber pair is
  landed too**, on `process.absorption_column` and `process.stripping_column`: the same six inputs
  and the same eleven quantities, held to the capture's `absorber_mechanical` row by a case on the
  absorber. **The geometry is not a declared surface on those two** — `AbsorptionColumn` carries
  no tray spacing, weir height or hole diameter of its own, so the two entries declare the six
  *class* inputs alone and the vessel is built at the designer's own defaults, which is what the
  capture's row is. **`stripping_column` has its own row too**: the capture's
  `hydrocarbon_stripper_mechanical` is built from the case's own recipe - it inherits every getter
  and overrides none, and one absorber row was not enough to claim the shape - and the case holds
  the eleven outputs to it.
  **`AbsorberMechanicalDesign` is a measured
  non-port**: its only `src/main` caller is `SimpleAbsorber.getMechanicalDesign()`, and
  `SimpleAbsorber extends Separator`, so driving it on an `AbsorptionColumn` throws — it is the
  separator family's sizing, which this tree already refuses. **`ReactorMechanicalDesign` is
  landed on `process.gibbs_reactor`**: eleven declared inputs and thirteen outputs, held to
  `validation/neqsim/captures/process_reactor_mechanical_design.tsv`'s three rows.
  **`PlugFlowReactor` is not owed it**: the class overrides no `getMechanicalDesign`, so it
  answers the base `MechanicalDesign`, whose `calcDesign` only reads design specifications and
  computes no vessel.
  **The rotating machines' four designs landed.** `ExpanderMechanicalDesign` is on
  `process.expander` behind `mechanical_design`: no design parameters, because the class
  exposes no setter, and its API 617 wheel, shaft, rotor, casing, weights and module are held
  to `process_expander_mechanical_design.tsv`'s radial, axial and two casing-derate states.
  `PumpMechanicalDesign` is on `process.pump` with its API 610 sizing and the assessment's
  status and scalars - the per-check prose is not a result - held to
  `process_pump_mechanical_design.tsv`'s plain, multistage, chart, vendor-NPSH, purchaser and
  sealless states. `CompressorMechanicalDesign` is on `process.compressor` with its
  unclipped impeller screen, driver, rotor, weights and module, held to
  `process_compressor_mechanical_design.tsv`'s casing thresholds, NACE state and two chart
  machines; its `CompressorCasingDesignCalculator` audit is a separate report and is not
  published. **`TurboExpanderCompressorMechanicalDesign` landed too**, on
  `process.turbo_expander_compressor`: both ends' sizing and the shared shaft, held to
  `process_turbo_expander_mechanical_design.tsv`; the seal-gas envelope, shear pins, thrust
  balance and anti-surge report are its configured auxiliary surfaces and are not published.
  The rotating machines' mechanical-design family is closed.
  **`TrayHydraulicsCalculator` is no longer one of them**: its arithmetic is the registered
  `hydraulics.tray_hydraulics` id.
- **`ColumnInternalsDesigner`** is two halves and both are in. Its **packing** side is done
  twice over: the report is `process.packed_column`'s own outputs, and the **sizing** —
  `calculatePacked`, `sizeColumnDiameter`, `roundToStandardDiameter` — is
  `hydraulics.packing_sizing`, which `calcPackingHydraulics`'s branch on a non-positive
  `column_diameter` now takes. Its **trayed** half — `calculateTrayed` and the getters it feeds,
  `getRequiredDiameter`, `getMaxPercentFlood`, `getTotalPressureDrop`, `getAverageTrayEfficiency`,
  `getTrayResults`, `getPackingResult` and `getControllingTrayIndex` — is
  `crates/azoth-process/src/column/designer.rs`, and its quantities are the outputs
  `process.distillation_column` publishes (`required_diameter`, `internals_design_ok`,
  `max_percent_flood`, `min_percent_flood`, `average_tray_efficiency`, `controlling_tray_index`,
  `total_pressure_drop`), held to `validation/neqsim/captures/process_internals_designer.tsv`.
  The pressure-drop coupling `DistillationColumn.updatePressureProfileFromHydraulics` performs
  when `hydraulicPressureDropCouplingEnabled` is set — which changes the tear's shape and not
  only its outputs — is ported too, on the same id.
- **`GravityDrainageMargin` and `PackingFoulingModel` are recorded as non-ports**, and the
  measurement is the record: `git grep` over `f0c7436:src/main` answers **one file for each,
  the class itself**, so neither has a `src/main` caller at the pin, and each has a single test
  of its own in `src/test`. **Neither name appears anywhere in the pinned jar**, which is where
  every capture in this tree came from, so neither is in the artifact the oracle was read from.
  A port would be a class nothing calls.
- **`MechanicalDesign`** — `process.ejector`'s `updateDesign` container is ported: the four
  areas, their diameters, the fixed length multiples, the two connection estimates and the
  swept volumes. The base class's weights are still absent rather than guessed, and its cost
  estimate is the cost tranche's: `process.equipment_cost_estimate` carries the per-equipment
  stacks and `process.process_cost_estimate` the roll-up.
- **`process.filter`'s loaded state, one transient step and mechanical design landed** — the
  carried solids loading, breakthrough, the loading's pressure drop, the bypass above its
  cracking drop and the terminal-drop replacement check; then `runTransient`'s
  `calculateSteadyState=false` branch as `time_step`, with the accretion at the pre-step
  efficiency, backwash and regeneration removing loading, and the residence time published;
  then `FilterMechanicalDesign.calcDesign`'s element count, vessel, ASME-shaped pressure
  boundary, nozzle and weights. The class's "element-integrity check" is two stored values: the
  steady run reads neither, while the design's collapse utilization and integrity warning do.
  What remains is the session-level loop and the `toJson` DTO; `FilterCostEstimate` (USD) is
  `process.equipment_cost_estimate`'s filter branch.
- **`getCapacityUtilization` is ported**, as a pair of optional inputs — `internal_diameter` and
  `design_gas_load_factor`, **both or neither**, because half a vessel has nothing to check — and
  an optional `capacity_utilization`. **It reads the system `run` entrained rather than the flash
  it started from**: `Separator.run` applies `addPhaseFractionToPhase` before the getter, which
  the capture's pair settles at `0.0033609430039118087` against the dry `0.003341057093792472`.
  Its two rules are its own — `rho_l` is the `oil` phase's, `aqueous`'s where there is no oil and
  `1000.0` where there is neither, which is not the columns' `10.0` floor, and a stream with no
  gas phase answers `0.0` — and NeqSim's `NaN` where the liquid is no denser than the gas is
  refused rather than carried.
- **The energy port** — `process.stirred_tank_reactor` runs `PHflash(inlet + duty)` when an
  `EnergyStream` is connected, and this library's five-field record has no place for one. The
  duty is declared out with the port named rather than guessed at.
- **`process.pipe`'s transient**: `AdiabaticPipe.runTransient` re-runs the steady state, so the
  line participates in a dynamic system without line-pack or wave propagation; this port has
  the steady state and no transient, with the rest of the tree. **`process.mixer`'s
  pressure-mismatch flag landed** — it reports the spread and warns when it exceeds the
  class's `0.5` bar tolerance — and its `runTransient` is owed with the rest of the tree.
- **`process.distillation_column`'s cold seed** — `runBostonSullivanRefinement`, declined on a
  measurement: without it the class's first Newton step moves the variables by `1e11` times their
  own size. **`process.shortcut_distillation_column`'s `setNumberOfTrays` override is inert, and
  says so** — the class computes the stages, it has no tray hydraulics or tray optimization, and
  `getResultsJson` only serialises fields the result already carries.
- **`process.throttling_valve`'s eight other sizing standards are carried**, each as the class's
  own machine: the IEC pair, the production choke and the five multiphase choke correlations,
  held to `process_valve_standards.tsv`. **`ControlValveSizing_IEC_60534_full`'s Reynolds, laminar
  and piping branches are unreachable through `ValveMechanicalDesign`** (`D1` and `D` are `0`,
  and no setter reaches them), so the reachable route is the simplified sizing with
  `Rev = Infinity`. The controller remains a transient surface.
- **The `eos` family's**: `ComponentGE.fugcoef`'s **Henry's-law branch is complete** - the
  four `eos.ge_*_phase` ids resolve both reference states, which the vendored table's
  `REFERENCESTATETYPE` selects on 116 of its 349 rows (114 `solute` and the two literal
  `0.0`). **Three states are refused rather than given a number**: a non-ion row carrying
  the four zeros NeqSim evaluates to `1.802 bar`, a solvent-tagged IAPWS species in water
  (upstream's one-component reference phase throws), and a solvent component with no
  Antoine row. **`SysNewtonRhapsonPHflash`**, which
  NeqSim's `ThrottlingValve` and `Compressor` select and which `eos.ph_flash` and `eos.ps_flash`
  decline on a measured two-phase `(dH/dT)_P` factor of two; **`PHflashSingleComp`** and
  **`PSflashSingleComp`**; **`VHflashQfunc`**'s coupled 2×2 with a cross term, and `VHflash`,
  which has no construction site; **`eos.tp_multiflash`'s seeding is complete** - the
  pure-component fallback, `stabilityAnalysisEnhanced` at its default post-flash call site,
  `seedAdditionalPhaseFromFeed` (a **GAS**), `seedHydrocarbonLiquidFromFeed` (an **OIL**) and
  the inline **aqueous** seed are all ported, and the one piece left is the opt-in pre-solve
  enhanced call, which needs `setEnhancedMultiPhaseCheck(true)` and has no model input; and
  `eos.soreide_whitson_phase`'s two newer parameterisations, **Chabab 2019** and
  **Burgoyne-Nielsen 2026**. The CPA rules and the hydrate coupling are P7's and P9's, each
  gated on a component family or a system type this crate does not carry.
- **`PhaseEos.getSoundSpeed` is `eos.sound_speed`** — the phase value, the beta-weighted system
  value and the phase. The system value doubles on an unflashed system (two phase objects, both
  `beta = 1.0`), which the port records and does not reproduce; `PhaseGE`'s constant `1470.0`
  m/s and `PhaseDefault`'s `NaN` are not models. **`EquilibriumSoundSpeed` is
  `eos.equilibrium_sound_speed`** - the fixed-entropy pressure stencil, the pure-fluid
  saturation quality and the closure checks. **Its consumer landed as `process.hem_release`**:
  `HomogeneousEquilibriumReleaseModel`'s 49-sample isentropic scan, the throat flux maximum and
  choked test, the throat's equilibrium sound speed and Mach warning, and the four stations,
  held to `process_hem_release.tsv` on PR - the class's own tests are SRK and are captured as
  evidence. **`LeakModel.calculateSourceTerm` landed as `process.leak_blowdown`**: the
  inventory from the corrected density and the vessel volume, the record-then-update loop with
  its simplified orifice, capped jet velocity, unclamped momentum and droplet SMD, and the
  isentropic update with its initial-mass denominator and back-pressure floor. Its scalar
  methods are its internal arithmetic, not ids; the class's four silent fallbacks are refused,
  its cached density is not reproduced (the port flashes every step), and its single-phase
  `getBeta()` is recorded as the molar artefact it is. `SourceTermFrame`'s payload is that
  result; its schema, UUID, sequence, time and fingerprint are session state, with this
  library's provenance block as the envelope. **The rest of the source-term family landed as
  nine ids**: `process.ideal_gas_release`, `process.legacy_screening_release`,
  `process.prescribed_slip_release`, `process.drift_flux_release`, `process.finite_rate_release`,
  `process.component_selective_release`, `process.ranz_marshall_release`,
  `process.bubble_transfer_zone_release`, `process.ideal_gas_fanno_release` and
  `process.real_gas_fanno_release`, held to their nine captures and the NASA GFSSP case. The
  real-gas march runs thousands of PH flashes per state in its Python mirror, so its
  cross-implementation cases live in the `slow_sweep` module and the nightly carries them. The shared machinery is the equilibrium station's
  phase records, the prescribed-slip and Zuber-Findlay/Harmathy closures, the Ranz-Marshall
  correlation and the uniform and component-selective relaxations; the Fanno pair carries a
  conservative solid and hydrate gate that refuses what its per-component solid flash cannot
  reproduce. What remains owed in `process/safety/release/` is
  `SourceTermResult`'s six file exporters (PHAST, FLACS, KFX, OpenFOAM, CSV, JSON - the
  time-series container is the result, the writers are session output), `ReleaseOrientation`
  (stored and read by no arithmetic), `ReleaseFlowEnsemble` (zero callers), `SourceTermSession`,
  the two pipe-decompression units and the two coupled inventories (they need `runTransient`),
  and the frame's canonical JSON envelope if byte-compatible output is ever required. The
  package's `ReleaseInventory`, `NonEquilibriumReleaseInventory`, `ReleaseModelEvidence` and
  `CoupledReleaseSource` are named here as neither ported nor refused: they are a later
  scoping, not silently dropped.
- **The dispersion family** — `process/safety/dispersion/` is six ids.
  **`process.gas_dispersion` is `GasDispersionAnalyzer.analyze`**: the ambient TP flash of the
  released composition, the gas phase's Le Chatelier LFL and fuel data, the density-ratio model
  selection, and the flammable and toxic endpoints over the passive Briggs plume or the dense
  Britter-McQuaid fit, held to `process_gas_dispersion.tsv`'s thirteen PR rows, four SRK
  evidence rows and the class's zero-rate refusal. **`process.gaussian_plume` is
  `GaussianPlume`'s sigma curves, two-image concentration and log-scan distance to a
  threshold**, its own id because `ConsequenceAnalysisEngine` in `src/main` calls it, and its
  arithmetic is the analyzer's Gaussian arm. **`process.probit` is `ProbitModel`**: the probit,
  the standard normal CDF over the class's Abramowitz-Stegun `erf`, and the five factory
  triples, the other direct `ConsequenceAnalysisEngine` caller.
  **`process.heavy_gas_dispersion` is `HeavyGasDispersion`**: the signed reduced gravity, the
  unfloored Britter parameter and the fit's `0.01`-floored distance, held to the two distances
  the analyzer's dense arm publishes. **`process.hazardous_area` is `HazardousAreaCalculator`**:
  the notional source diameter, the ideal mole-to-mass LFL, the de-rated jet distance and the
  grade-to-zone mapping; its only `src/main` readers are its own test and a documentation
  example, and the criterion is the pure public surface. **`process.toxic_library` is
  `ToxicLibrary`**: the ten-row IDLH/ERPG-2/AEGL-2 table, its exact-then-lowercase lookup and
  the `R = 8.314` conversion. **The javadoc's case-insensitivity is narrower than the code**:
  the eight formula keys are exact-case only, and the capture pins both spellings.
  The DTO's scenario name and `toJson` are session surface; the analyzer's callers are the QRA
  `ConsequenceAnalysisEngine` (ported as `process.consequence_analysis`),
  `ReleaseDispersionScenarioGenerator` and `CfdSourceTermCase`.
- **The fire and explosion family** — `process/safety/fire/`'s four pure consequence models.
  **`process.jet_fire` is `JetFireModel`**: the API 521 / Mudan-Croce point source, Wayne's
  transmissivity, and its 25-iteration fixed-point inverse. **`process.pool_fire` is
  `PoolFireModel`**: Thomas's flame height, Mudan's smoke-corrected SEP and vertical-cylinder
  view factor, and the bisection contour — whose two-argument constructor reads only the
  diameter and the burn rate (`#4976`, fixed by the pin). **`process.vce` is `VCEModel`**: the
  Sachs-scaled distance and the class's plateau-plus-power-law **fit** to the TNO curves, not
  the curves themselves. **`process.bleve` is `BLEVECalculator`**: the CCPS diameter, duration
  and SEP, sharing Wayne's transmissivity with `jet_fire`. All four publish **no distance for
  an unbracketed target**, which is the class's `NaN` (`#4975`, fixed by the pin); `bleve`
  refuses a radiative fraction outside `[0, 1]`, as the class now does (`#4977`), and both
  radiation models publish unit transmissivity at zero humidity (`#4978`). Held to the four
  captures.
- **The QRA capstone** — `process.consequence_analysis` and `process.event_tree`.
  **`process.consequence_analysis` is `ConsequenceAnalysisEngine`**: its four convenience
  branches (`addJetFire`, `addPoolFire`, `addVCE`, `addToxicDispersion`) as one flat
  discriminated record list, the class's thermal, overpressure and toxic dose arithmetic
  (`R = 8.314`, exposure seconds divided by 60), and the per-outcome frequency and summed
  individual risk, held to `process_consequence_analysis.tsv`. The engine owns only the dose
  formulas and the zero-dose answer (`-Infinity`'s probit published as zero); the flux,
  overpressure and plume concentration are the ported ids' own. **The generic `addOutcome`
  plugin, `report` and `toEventTree` are not carried**: they are presentation, and the tree
  is **`process.event_tree`**, `EventTreeAnalyzer`'s full `2^n` bit-order enumeration with a
  20-branch cap (`1 << n` has none) and the class's path spelling, held to
  `process_event_tree.tsv`.
- **The passive fire protection demand** — **`process.pfp_demand` is
  `PfpDemandCalculator`**: the lumped bare-steel time to critical temperature (7850 kg/m3,
  490 J/(kg K)), the **strict** `t_bare < t_req` test, the conduction-limited thickness from
  the actual `T_fire - T_steel,avg` difference, and the H60/H120/J60/J120 rating at the class's
  `3600 + 1e-6` s long-duration boundary, held to `process_pfp_demand.tsv`. It takes the
  incident flux as an input; `process.jet_fire` and `process.pool_fire` produce it. The port
  refuses a critical temperature at or below the initial one and a fire temperature at or
  below the mean steel temperature, both of which the class now rejects (`#5004`, `#5005`,
  fixed by the pin). **It has no
  executable caller**: `ActiveFireProtectionScreening.setBareSteelTimeToCriticalS` is the
  hand-off its javadoc names and `HazopConsequenceAutoPopulator` names the class in a
  recommendation string; the old "(2 callers)" counted the class's two tests.
- **The firewater family and the API 537 flare flame** — the last self-contained package in
  NeqSim's `process/safety/`. **`process.fire_water_demand` is `FireWaterDemandCalculator`**:
  the area and object demand over a record list, the simultaneous factor, the hourly rate
  and the water and foam volumes, with the ratio absent where the class answers NaN.
  **`process.deluge_nozzle_layout` is `DelugeNozzleLayout`**: the flow and coverage criteria,
  the larger count (a tie on flow), the grid spacing and the delivered density.
  **`process.fire_monitor_coverage` is `FireMonitorCoverage`**: the nominal and effective
  densities, the wind drift, the coverage fraction, the compliance flow (absent where the
  class answers `+Infinity`) and its four-way verdict. **`process.fire_water_coverage_assessment`
  is `FireWaterCoverageAssessment`**: the coverage, flow and pressure questions and the
  five-way verdict, with the spare flow and pressure margin required as inputs; the class's
  unavailable-data state is `supply_data_incomplete` (`#5017`, fixed by the pin).
  **`process.active_fire_protection_screening` is
  `ActiveFireProtectionScreening`'s arithmetic**: the extinguishing classification, the
  strict blowdown-versus-steel test, the margin and the selective saving; the class's flux,
  inventory, presentation flags and prose are not carried. **`process.api537_flare_flame_model`
  is `Api537FlareFlameModel`**: Kent's flame length, the `atan2` tilt, the point-source
  ground flux, one sterile radius per target flux, the two sound levels and the equivalent
  flame temperature, with the setters' guards on stack height, wind speed and transmissivity
  mirrored (`#5018`, fixed by the pin). Held to six captures. **All six have no executable caller**: the
  cross-references inside `FireWaterDemandCalculator` are javadoc links, and each class's
  only reader is its own test.
- **The risk and SIS arithmetic** — the static core of `process/safety/risk/`, seven ids.
  **`process.fault_tree` is `FaultTreeAnalyzer` and `FaultTreeNode`**: the flat node list, the
  recursive AND/OR/VOTING probability (OR is the exact complement union, not the javadoc's
  rare-event sum), the beta correction the class's code applies on OR while its javadoc names
  VOTING, and the minimal cut sets sorted by cardinality and name where the class's `HashSet`
  fixes no order. The unvalidated `k`, duplicate basic names, the NaN probability and the
  `1 << n` overflow at 31 basics are measured by the capture and refused. **`process.bow_tie`
  is `BowTieModel.calculateRisk`**: the active-threat sum, the functional prevention and both
  barriers' product, the maximum severity and the class's zero RRF at a zero mitigated
  frequency; a mitigation barrier and a threat-to-barrier link are read by no formula.
  **`process.safety_instrumented_function` is `SafetyInstrumentedFunction`**: the RRF (absent at
  a zero PFD, where the class answers `+Infinity`), the required PFD and SIL, the claimed-SIL
  band's warning (the class prints it, the port publishes `pfd_within_claimed_sil`), the
  proof-test years, the three architecture PFDs and the spurious-trip availability.
  **`process.lopa` is `LOPAResult`**: the inclusive target test and signed gap, the RRFs, the
  required additional SIL, the caller's layer rows (recorded rather than multiplied) and the
  four STS0131 bands. **`process.sil_verification` is `SILVerificationResult`**: the achieved
  SIL, the 1.5x upper PFD, the exact-match fault-tolerance table, the substring diagnostic
  coverage and the five issue checks, with the class's NaN-passes-as-SIL-4 state refused.
  **`process.nog070_sil_determination` is the `nog070/` catalogue**: eighteen minimum SILs and
  a `pfdToSil` whose SIL-0 band differs from the SIF id's required-SIL map.
  **`process.risk_matrix` is `RiskMatrix`'s static core**: the five probability and consequence
  bands, the score and four levels, the 1e6-hour MTBF sentinel at zero failures and the two cost
  terms, with the production loss and the failure frequency as inputs where the class reads a
  process system and a reliability database. All seven have live `src/main` callers — the MCP
  LOPA, SIL and RiskMatrix runners, the engineering-safety workflows, the barrier register and
  the STS0131 gate — except `FaultTreeAnalyzer`, whose only reader is its own test. Held to
  seven captures. **The simulation seam holds what the seven do not**: `OperationalRiskSimulator`
  (the ProcessSystem baseline and the production impact), `RiskModel`'s Monte Carlo (its
  `ProcessSystem` field is read by no live path), `SISIntegratedRiskModel`/`SISRiskResult`,
  `DynamicRiskSimulator`, `PortfolioRiskAnalyzer`, `RealTimeRiskMonitor`,
  `PhysicsBasedRiskMonitor`, `ConditionBasedReliability`, `OREDADataImporter`, `RiskMLInterface`
  and `BowTieAnalyzer.autoGenerateFromProcess`; `BowTieSvgExporter` is presentation. The safety
  tree still carries **229 top-level public types** across `barrier/`, `alarp/`, `inherent/`,
  `escalation/`, `vibration/`, `compliance/`, `processsafetysystem/`,
  `overpressure/`, `rupture/`, `depressurization/`, `release/`, `esd/`, `sif/`, `opendrain/`,
  `blowby/`, `vacuum/`, `settleout/`, `pump/`, `reaction/`, `inventory/`,
  `mdmt/`, `leakdetection/`, `cfd/`, `envelope/`, `scenario/` and `dto/`, plus the risk
  subpackages (232 `.java` files excluding `package-info.java`). The bullets above port their
  own classes - the risk core, the twelve release models, the five overpressure calculators,
  the six dispersion ids, the five rupture ids, the four self-heating ids, the four hazid
  worksheet ids, the four safety-review worksheet ids, the six safety screens, the nine
  safety worksheets and vibration screens and the eight depressurization ids. The safety-tree
  remainder is seven studies: **`process.trapped_inventory`** (`TrappedInventoryCalculator`),
  **`process.safety_envelope`** (`SafetyEnvelopeCalculator`), **`process.trapped_liquid_fire_rupture`**
  (`TrappedLiquidFireRuptureStudy`), **`process.mass_balance_leak_detection`**
  (`MassBalanceLeakDetector`), **`process.esd_response_time`** (`EsdResponseTimeSimulator`),
  **`process.safety_system_performance`** (`SafetySystemPerformanceAnalyzer`) and
  **`process.open_drain_review`** (`OpenDrainReviewEngine`). What remains is session surface:
  the JSON adapters and exporters, the report prose, the live-`ProcessSystem` walks and the
  study hand-offs (`createDepressurizationFluid`, `createRuptureSourceTerm`,
  `toPassiveFireProtectionDemand`).
- **The self-heating family** - four ids. **`process.semenov_self_heating` is
  `SemenovSelfHeatingAnalyzer.analyze`**: `psi` against `1/e`, the critical-temperature
  bisection on [150, 2000] K, the margin and the three-value verdict.
  **`process.porous_media_self_heating` is `PorousMediaSelfHeatingAnalyzer.analyze`**: the
  Frank-Kamenetskii parameter against the shape's critical value (0.878 slab, 2.000
  infinite cylinder, 3.322 sphere, 2.520 cube, 2.760 equicylinder), the closed-form
  critical dimension and the pipe-insulation configuration.
  **`process.self_heating_induction` is `SelfHeatingInductionSolver.solve`**: the explicit
  Euler march, its conduction- and reaction-limited step, the ignition/steady/time-cap
  termination and the decimated history. **`process.basket_test_regression` is
  `BasketTestRegression.regress`**: the least-squares line that recovers `E` and, with the
  conductivity, `P`. **At the reported critical dimension `delta_ratio` is
  0.9999999999999952**, below one, so that state screens marginal; **at the reported
  critical temperature `psi_ratio` is 1.0000004**, so the Semenov critical state screens as
  a self-ignition. The two criticality models agree away from the critical point and part
  at +0.5 K, where the transient reaches a steady 21.877 K rise and the steady-state screen
  predicts ignition. `setKinetics`, `createAnalyzer` and `toJson` are not carried; the
  class's `setKinetics` identity is captured as evidence.
- **The HAZID worksheets** - four ids. **`process.hazop_template` is
  `HAZOPTemplate.generateGrid` and `fromProcessSystem`'s seed table**: seven guide words per
  stated parameter, or the equipment-type seed set (separator/scrubber, compressor/expander,
  pump, valve, heat exchanger, pipe, default), the seed rows first with `TBD` placeholders.
  **`process.fmea_worksheet` is `FMEAWorksheet`**: `RPN = S O D`, the descending stable
  ranking and the inclusive threshold filter. **`process.hazop_consequence_population` is
  `HazopConsequenceAutoPopulator.populate`**: the eleven generic and six equipment-specific
  mappings, the equipment categorisation and the neutral flow fallback, filling only
  null/blank/`TBD` cells. **`process.mah_bow_tie_skeleton` is `MahBowTieBuilder.build` and
  `MahCatalogue`**: the eleven ISO 17776 categories with their default threats,
  consequences and barrier classes at 0.001/year, severity 4 and PFD 0.01. **A seeded
  separator's NO FLOW is the neutral fallback, not the pump deadhead mapping**, because the
  category is the equipment type; the generic table reads only a manual or non-flow
  deviation. `quantify` (a solved flowsheet's outlet temperatures and the 150 degC /
  -46 degC limit resolution), `StidHazopDataSource` (a JSON adapter), `report`/`toJson` and
  `fromProcessSystem`'s flowsheet walk are not carried.
- **The safety-review worksheets** - four ids. **`process.api14c_safe_chart` is
  `Api14cSafeChartBuilder`**: the class-name classifier and the API RP 14C Appendix A
  required-device table, with the present-versus-required comparison. The class's required
  sets are `HashSet`s, so the rows are published in the device declaration order.
  **`process.barrier_register_validation` is `BarrierRegister.validate`**: the register,
  element, barrier and performance-standard rules, with the class's measured iteration - a
  linked barrier is validated once per element, an unlinked barrier gets only the linkage
  finding, and a shared standard is validated once per barrier. **`process.s001_clause10_review`
  is `ProcessSafetySystemReviewEngine.evaluate`**: the fifteen Clause 10 checks over
  normalized evidence, the coverage result first, the confidence increments and the verdict
  cascade; the evidence is tidy key-value rows coerced the way Java coerces them.
  **`process.s001_secondary_pressure_protection` is `S001SecondaryPressureProtectionCriteria.evaluate`**:
  the pressure bands, the frequency, leakage and proof-test criteria, with the class's
  true-only leakage flags. **The class's `<= 12` test passes a negative or zero proof-test
  interval**, and the port refuses a non-positive one. The JSON adapters (`Stid...DataSource`,
  `ProcessSafetySystemReviewInput.fromJsonObject`, the function-id merging), the messages and
  detail maps, the performance analyzer's live-detector and SIF arms, `TR2237Templates` and
  the report exporters are not carried.
- **The safety screens** - six ids. **`process.gas_blowby` is `GasBlowbyAnalyzer.analyze`**:
  the isentropic nozzle forms at the critical ratio, the 15 C standard volume and the
  relief-capacity verdict; equality at the critical ratio is choked and a zero margin is
  adequate. **`process.pump_deadhead` is `PumpDeadheadAnalyzer.analyze`**: the shut-off
  deadhead pressure against the protected rating and the minimum-flow recirculation rise,
  with the class's 1.20 and 0.30 defaults. **`process.runaway_reaction` is
  `RunawayReactionAnalyzer.analyze`**: the adiabatic rise, MTSR, margin, the time to maximum
  rate and the two-phase flag, with the no-MAT bands at 50 and 200 K inclusive.
  **`process.mdmt` is `MDMTCalculator`**: the four analytic UCS-66 curves, the silent
  6-100 mm clamp and the stress-ratio reduction; the curves are the class's approximations,
  not the figure's table. **`process.vacuum_collapse` is
  `VacuumCollapseAnalyzer.analyze`**: the blocked-in inventory's TP flash, the constant-volume
  flash at every cooling step, the minimum pressure against the external rating and the
  make-up gas; the cubic is the databank PR and the port's TV flash matches the capture.
  **`process.settle_out_pressure` is `SettleOutPressureAnalyzer.analyze`**: the no-gas
  compartment inventory, the mole-weighted settle temperature and pressure and the rating
  verdict; its real-gas Z arm needs a fluid and is owed. The unit-string setters, the
  fluid-derived `k`, molar mass, density, specific heat and Z, the cooling curve, the
  restriction-diameter setter and every report are not carried. Held to six captures.
- **The safety worksheets and vibration screens** - nine ids. **`process.piping_fiv_gas` and
  `process.piping_fiv_liquid` are `PipingFivScreening.screenGas` and `screenLiquid`**: the AVIFF
  momentum-flux and velocity scores, the D/t factor floored at 40, the 0.15 and 0.10 branch
  factors, the pulsation and support clamps the class applies silently, and the 0.3/0.5/1.0
  bands. **`process.acoustic_induced_vibration_screening` is
  `AcousticInducedVibrationScreening.screen`**: the Carucci-Mueller PWL in the class's imperial
  form (the SI inputs converted before it, the molar mass declared kg/mol), the design-line
  allowable and the -10/0/+10 dB bands. **`process.flow_induced_pulsation_screening` is
  `FlowInducedPulsationScreening.screen`**: the quarter- and half-wave eigenfrequencies, the
  inclusive +/-20% lock-in envelope, the strongest locked mode's weight and every mode's row.
  **`process.norsok_p002_compliance` is `NorsokP002ComplianceChecker`**: five numeric checks at
  the class's inclusive defaults and two recorded checks, each row stating only the field its
  criterion reads. **`process.sts0131_gate` is `Sts0131Gate`**: the PSV area margin, the MDMT
  comparison and the four pass-through checks, with the declared WARNING severity emitted by no
  builder. **`process.inherent_safety` is `InherentSafetyEvaluator.overallIndex`**: the mean of
  the four Kletz pillars, an absent pillar being the class's zero. **`process.alarp_audit` is
  `ALARPAuditReport.evaluate`**: each measure's ICAF against `VSL x disproportion_factor`, a
  zero-risk measure's infinity published as an absent value while its verdict still compares it.
  **`process.escalation_graph` is `EscalationGraphAnalyzer.propagate`**: cumulative loads over
  every failed source, an inclusive threshold, a duplicate item's last threshold and the worst
  case in the items order. The classes' reports and recommendation strings are presentation.
  Held to nine captures.
- **The depressurization family** - eight ids, the transient blowdown chain.
  **`process.depressurization` is `DepressurizationSimulator.run`**: the vessel-volume mole
  alignment, the lightest-phase vapour withdrawal capped at a quarter of the phase per step,
  the choked/subsonic orifice, the mass and energy balance, the lumped wall and the two fire
  boundaries, the VU flash with its single-component dispatch and ideal-gas fallback, and the
  API 521 half-pressure/7 barg crossings, the monotonic flags and the min/max temperatures.
  **`process.depressurization_acceptance` is `STS0131AcceptanceCriteria.evaluate`**: the
  last-sample limiting time reduced by the positive escape and rupture times, the linear
  interpolations, the peak rate at or before it and the three optional criteria.
  **`process.psv_valve` is `PsvValveModel.update` and `massFlowKgPerS`**: the pop/reseat
  hysteresis, the cycle counter and the API 520 choked/subcritical flow, one step per call
  with the state as inputs. **`process.vessel_filling` is `VesselFillingSimulator.run`**: the
  inlet stagnation enthalpy, the mole alignment, the VU march, the lumped wall, the Woodfield
  mixed-convection coefficient and the liner limits. **`process.blocked_outlet_overpressure`
  is `BlockedOutletOverpressureAnalyzer.run`**: the filling run to the relief set pressure
  and the first crossing sample. **`process.non_equilibrium_blowdown` is
  `NonEquilibriumBlowdownModel.run`**: the vapour and liquid zones, the vapour TV flash that
  sets the pressure, the wetted-fraction wall split, the Rohsenow boiling capped at the
  critical flux, the interfacial coupling, the boil-off transfer and the class's clamps.
  **`process.multi_vessel_blowdown_study` is `MultiVesselBlowdownStudy.run` over
  `addSourceResult` sources**: the common grid, the per-source interpolation that stops at a
  source's last sample, the peak total and the header Mach check.
  **`process.dynamic_psv_sizing` is `DynamicPsvSizingStudy.run`**: the steady API 521 area
  against the ideal-gas PSV-cycling bisection, with the start pressure
  `set_pressure x initial_pressure_fraction`. The tier-C governance classes
  (`CoupledReliefBlowdownFlareCalculation` and its input and result, the dynamic
  blowdown/flare runner, data source and handoff, and `LineEquipmentListEvidence`) are the
  engineering-calculation module contract and session surface; they compose these ids and are
  not carried. Held to eight captures.
- **The relief and overpressure arithmetic** — seven ids. **`process.psv_sizing` is
  `ReliefValveSizing`'s three area methods and the API 520 D to T ladder**: gas with the
  conventional/balanced-bellows `Kb` and the rupture-disk `Kc`, liquid with `Kw`, the
  Reynolds `Kv` and `Kp`, and three-phase omega; the capacity helper is published and is
  **not** the sizing inverse — `R = 8314` against a molar mass the javadoc calls kg/mol
  makes a round trip sqrt(1000) low, measured at 0.0342 kg/s for a 1.0 kg/s sizing.
  **`process.psv_fire_sizing` is `dynamicFireSizing`**: the `max(peak, average)` design
  flow, the one-minute heat-up, the 21 % overpressure, the blowdown pressure and the Cv
  helper; `initialPressure` and `vesselVolume` are read by no formula.
  **`process.fire_case_relief` is `FireCaseRelief`'s no-fluid path**: the `pi D h` fallback,
  Table 4's 21000/34500 heat input, the 350 kJ/kg latent default, and a `hasFireFighting`
  that is read by nothing. **`process.overpressure_acceptance`** carries the 1.10/1.16/1.21
  factors and accepts on the equality. **`process.pipeline_pressure_protection`** is the
  fully-rated / two-barrier / insufficient verdict. **`process.relief_disposal_network`**
  sums the simultaneous loads and names the first peak. **`process.tr3001_compliance`** runs
  the six checks, with a fire-basis needs-review that the class's own study cannot reach.
  **The thermo-bound relief loads landed too, as four ids and the study that composes them.**
  `process.blocked_outlet_relief`, `process.control_valve_failure_relief`,
  `process.check_valve_leak_relief` and `process.tube_rupture_relief` evaluate a fluid at the
  relieving conditions through a shared `ReliefFluidState` and the package-private
  `NozzleFlow`'s isentropic gas form. **The DTO's `specificHeatRatio` is `getKappa`, the
  isentropic exponent, not `getGamma`'s `Cp/Cv`** - 1.27958 against 1.33194 on the gas
  capture row, and thousands on a liquid - and **no load publishes the density the state
  computes**, so a liquid study row states its own. `process.overpressure_protection_study`
  is `OverpressureProtectionStudy.evaluate`: the governing case, the gas/liquid/omega sizing
  over the ported API 520 arithmetic, the selected capacity as the class's area ratio, and
  the accumulated-pressure check. **A zero-rate credible row still governs and still runs
  acceptance**, and the class's silent reset of a tube-rupture count below one is refused
  rather than reproduced. **`ReliefSizingCalculation`'s explicit-SI kernel remains owed**
  because it is published only inside the `process/engineering/calculation` readiness
  envelope this tree does not carry; its equations are `process.psv_sizing`'s API 520 set
  with a candidate ladder.
- **The dispersion remainder** — three ids. **`process.heavy_gas_dispersion`** is
  Britter-McQuaid's signed reduced gravity, unfloored parameter and floored distance, with the
  two methane rows holding it to the analyzer's dense arm. **`process.hazardous_area`** is
  IEC 60079-10-1's notional diameter, ideal mole-to-mass LFL, de-rated distance and zone.
  **`process.toxic_library`** is the ten-row IDLH/ERPG-2/AEGL-2 table and the `8.314` ppm
  conversion. **The table's javadoc says case-insensitive and the code is not**: the eight
  formula keys are exact-case only, measured in the capture and stated rather than fixed.
- **The rupture core** — four ids. **`process.blowdown_pressure_profile`** is
  `BlowdownPressureProfile`'s step or linear lookup, its absolute `1e-10` second window, both
  endpoint clamps and the gauge offset. **`process.pipe_fire_rupture_material`** is
  `PipeFireRuptureMaterial`'s six workbook tables, its lowercased `contains` selector, the
  clamped interpolation and the Sellars-Tegart strain rate with the class's temperature
  correction. **`process.pipe_fire_rupture`** is `PipeFireRuptureStudy.run()`: the thick-wall
  von Mises stress, the strain-stretched geometry, the thermal mass, the strict accumulated-
  strain test and the spreadsheet release. **The workbook Pipe 1 state ruptures at 115.0 s,
  32.0255 barg and 22.344 kg/s**, where the class's own test allows `110 ± 5`; the
  `+273.0` offset is carried, `spreadsheetGasThermalMass` defaults to true, the gas mass uses
  gauge pressure as if absolute, and a no-rupture result carries no release estimate because
  the class's builder is handed null on that path. **`weldFactor` is validated and read by no
  formula**, so the id declares no such input. **`process.vessel_rupture`** is
  `VesselRuptureAnalyzer.analyze` over `MaterialStrengthCurve`: the thin-wall von Mises stress,
  the generic retained-strength curve, the first margin at or below zero with the linear
  crossover, and the API 5L fallback table with the class's `L`-grade normalisation. The
  severe X65 state ruptures at `t = 0`; the grade helper's first route is a
  `MaterialPipeProperties` query, and the capture shows the jar's database answering with the
  fallback's own values. The class's javadoc requires strictly increasing history times and
  its code does not check; the port refuses them. What remains in `rupture/` is
  `TrappedLiquidFireRuptureStudy`/`Result` (a TP flash and the inventory model), the eight
  governance classes (data source, runner, handoff, readiness, evidence, topology, standards
  validator, uncertainty); `PipeFireRuptureScenario` and `PipeFireRuptureInput` are the
  study's input groups rather than ids, and `FireExposureScenario`'s heat flux is that
  scenario's own.
- **The reactions family's**: the **ionic branch** of `reactions.reactive_tp_flash` now
  runs. A charged feed evaluates its phases with `eos.furst_electrolyte_phase`, pins ions
  out of the gas, and takes each ion's potential from the Fürst infinite-dilution binary.
  [NeqSim #6216](https://github.com/equinor/neqsim/issues/6216), which reported the
  electrolyte phase state depending on initialization history, is fixed by
  [NeqSim #6222](https://github.com/equinor/neqsim/pull/6222); this port evaluates each
  trial composition freshly, so the Java initialization history has no counterpart here.
  **`reactions.reactive_ph_flash` still refuses a charged feed**: its energy balance reads
  a phase enthalpy and the Fürst phase state publishes only the root and fugacity
  coefficients, so the ionic branch has no enthalpy to close the outer temperature loop.
  The **entropy-specified
  variant** is `reactions.reactive_ps_flash`, and both reactive PH and PS delegate `NR = 0`
  to the conventional `PHflash`/`PSFlash`. **`useAdaptiveDerivatives`** on
  `reactions.chemical_equilibrium`, which `solveChemEq` sets from the second refinement
  onward — azoth has that derivative, and a procedure over vectors has no phase to reach it
  through; and **`SimplexSolver`**, whose estimated vertex
  `LinearProgrammingChemicalEquilibrium` seeds through, where this port solves the program
  exactly.
- **The steady-state entries, and the transient and design surface beside each.** Every
  `process.*` class NeqSim carries also carries a `runTransient`, and most carry a mechanical
  design and a performance or control surface the steady `run` never reads. Owed entry by
  entry: **`Splitter`'s capacity map and mechanical design landed** - the two lazy SOFT
  constraints, the header-diameter read and the empty-map answers, and `calcDesign`'s NPS
  sizing, wall, manifold volume, drop and weights - and what remains owed there is
  `runTransient`; `calculateSplitterCost` is the splitter branch of
  `process.equipment_cost_estimate`, its costs dimensionless USD magnitudes because the
  vocabulary has no currency unit; **`Flare`'s radiation model, dispersion surrogate and
  capacity check landed** - the point-source flux and its inverse, the tip's exit velocity and
  momentum flux over the system density, and the three design-axis utilisations with their
  overload flag - what remains owed there is `runTransient`, the cumulative accumulators and
  the performance DTO's per-component emission map; **`Heater`'s bounded outlet temperatures
  landed** - the two HARD limits, their inverse/minimum utilization and the hard-flag quirk -
  **and so did its instrument design**: the static list of eight (or six, or another type's),
  its I/O counts and the SIL trips behind `instrument_design`; **and its electrical design's
  motor surface**: the duty as shaft power, the IEC 60034 motor tables, the voltage taps,
  currents, losses and auxiliary loads behind `electrical_design`; **and its utility
  specification as carried state**: five values and their `has_*` predicates; **and its mechanical
  design's thermal estimate**: the LMTD, approach, UA and the five candidate types with their
  required areas, geometry models and selection; **and its cable and switchgear**: the tray
  ampacity derating, the voltage-drop upsizing, the starter, breaker and fuse ratings and the
  short-circuit rating and weight; **and its VFD**: the topology, pulse, harmonic, cooling,
  weight and enclosure tables and the input losses the drive adds. The detailed
  `ShellAndTubeDesignCalculator` is `thermal.shell_and_tube_design`, and `runTransient` is
  the steady re-run plus the clock, recorded as a measured non-port - the two-stream
  `HeatExchanger` branch's thermal estimate is `process.heat_exchanger`'s and has landed -
  and the transformer and hazardous-area classification are the class's carried fields that
  `calcDesign` never reads;
  `Compressor`'s
  catalogue and readers, the anti-surge controllers (its surge curve, read-outs, run-time
  recycle block and steady recycle calculator have landed), and
  `useGERG2008`/`useLeachman`/`useVega` property overrides - **its two alternative map
  lookups, the `CompressorChartKhader2015` map, the speed-solve mode, the no-chart
  polytropic default branch and the deposit model have landed**;
  **`Expander`'s recovered-power capacity constraint landed** - the HARD rating, its two
  thresholds and the disabled chart constraints - **and so did its stated-power mode and the
  outlet-temperature solve**: `shaft_power` back-computes the efficiency, and
  `outlet_temperature` is the inherited secant (the expander's `run` never reads
  `useOutTemperature`, so it is a method rather than a mode). What remains owed there is the
  dynamic nozzle and the transient;
  **`HeatExchanger`'s thermal-hydraulic rating and correlation-based UA landed** as
  `thermal.shell_and_tube_rating` and `process.heat_exchanger`'s `use_rating_pressure_drop`,
  held to `thermal_rating_probe.tsv` and `process_heat_exchanger_rating.tsv`; **its
  tube-vibration screen landed** as `thermal.shell_and_tube_vibration`, held to
  `tube_vibration_probe.tsv`, **and so did its LMTD correction factor** as
  `thermal.lmtd_correction_factor`, held to `lmtd_correction_probe.tsv`, **and its
  condensation correlation** as `thermal.shah_condensation`, held to
  `shah_condensation_probe.tsv`, **and its boiling correlations** as
  `thermal.boiling_heat_transfer`, held to `boiling_heat_transfer_probe.tsv`, **and its
  two-phase pressure drop** as `thermal.two_phase_pressure_drop`, held to
  `two_phase_pressure_drop_probe.tsv`, **and its fouling model** as
  `thermal.fouling_model`, held to `fouling_model_probe.tsv`, **and its tube-insert
  enhancement** as `thermal.tube_insert_model`, held to `tube_insert_probe.tsv`, **and its
  TEMA standard** as `thermal.tema_standard`, held to `tema_standard_probe.tsv`, **and its
  zone-by-zone rating** as `thermal.zone_rating`, held to `zone_analysis_probe.tsv`, **and its
  incremental zone analysis** as `thermal.incremental_zone_analysis`, held to
  `incremental_zone_analysis_probe.tsv`, **and the detailed design loop** as
  `thermal.shell_and_tube_design`, held to `shell_and_tube_design_probe.tsv`, with the
  material table vendored; the exchanger package is closed, and `runTransient`'s enabled
  branch is `process.heat_exchanger`'s one-step surface, held to
  `process_heat_exchanger_transient.tsv`;
  **its `useDeltaT` closure landed as `use_delta_t`**, held to
  `process_heat_exchanger_delta_t.tsv`, **and so did its mechanical design's two-stream
  thermal estimate**: the LMTD and approach from the four stream temperatures, the
  type-specific areas and the five-candidate selection, held to
  `process_heat_exchanger_mechanical_design.tsv`; **`Separator`'s
  capacity surface landed** - utilisation, the maximum allowable and superficial velocities,
  the no-argument gas load factor and the overload flag, with the sizing rule's and the load
  factor's density rules kept apart - **and `SeparatorCapacityAssessment` landed as
  `process.separator_capacity_assessment`**, the fail-closed snapshot with its optional
  mechanical-design gas limit; **the droplet-performance calculator landed as
  `process.separator_performance`** - the standard path's six fractions and four efficiencies
  over the class's droplet distributions, grade curves and settling solve, **and the enhanced
  chain landed too**: the regime map, inlet-device model and geometry calculator feed the
  gravity, mist and API 12J stages, with the design K read from the shipped database's
  wire-mesh, vane-pack and axial-cyclone records and refused by name for the others, and the
  inlet device's two overrides and the post-inlet d50/d32 published; the capture's eleven
  states are `process_separator_performance_enhanced.tsv`; **`getGasLoadFactor(int)`'s
  phase-indexed and `sizeFromFlow` landed** - the operating holdup against the design gas
  area, and the closed-form diameter; **`SeparatorMechanicalDesign.calcDesign` landed** as a
  `mechanical_design` group on the same id - the sized vessel, its shell and skid weights, its
  module box, the seven levels, the three nozzles and the surge and retention times, held to
  `process_separator_mechanical_design.tsv` on the port's PR fluid and on the class's own SRK
  fixture - **and `Separator.autoSize` landed as `auto_size`**, with the shipped design
  database's K and Fg and `performSizingCalculations`, held to
  `process_separator_autosize.tsv`; and
  **`GasScrubberMechanicalDesign` landed too**, on `process.gas_scrubber` with the scrubber
  standard's `1.1` factor, `5 d` length and `2 d` module - held to
  `process_gas_scrubber_mechanical_design.tsv` - and **`getDeRatedGasLoadFactor` is refused with its measurement**: the
  class's interphase model is a pre-flash clone whose zero-density phases answer a surface
  tension of `0.0`, so the getter's factor is exactly `0.5` on every two-phase state where
  the live Parachor answers `0.0089` and the formula would give `0.946` (capture
  `process_separator_sizing.tsv`);
  **`ThreePhaseSeparator`'s levels and its oil/water retention times landed, and so did
  `calcInterfaceSettlingTime`** - the 150 µm Stokes settle, held to
  `process_three_phase_settling.tsv` on the initialised state, because the class's own call on
  a fresh run reads an uninitialised aqueous density and answers `Infinity`; **the three
  outlet valve fractions landed as stored state**, and `getMassBalance` is recorded as a
  zero-by-construction residual the port does not publish; the droplet calculator is
  `process.separator_performance`; **`GasScrubber`'s vessel sizing and mesh pad landed**;
  still owed are `Tank`'s residence-time `autoSize` — its wall temperature and steel mass are
  `runTransient`'s, with the level solve —; `ThrottlingValve`'s controller path;
  `Filter`'s session transient loop, its loading, one step, mechanical design and cost having
  landed (`process.equipment_cost_estimate`); **`StirredTankReactor`'s vessel volume, residence time and agitator power landed as
  carried state** - declared, echoed, and their product published - with only its
  `runTransient` still owed. **The
  turbo-expander landed**: `TurboExpanderCompressor` and `ExpanderChartKhader` are one coupled
  machine, the chart's only reader. **`MapTurboExpanderCompressor` landed as its own id**,
  `process.map_turbo_expander_compressor`: the second shaft, its speed bisected over the same
  chart's measured lines. What is still owed is the map surface around it:
  `RadialExpanderGeometryMap`, the synthetic-map generator whose consumers
  (`TurboExpanderMapIngestion`, `TurboMachineryChartLibrary`) nothing here calls; both
  classes' `toJson`/`toMap` reports and the map machine's `feasible` flag. **The expander
  chart's two stated sound speeds are closed**: its own surface reads them from
  `eos.sound_speed`, and the class's `830.84` m/s is recorded as its unflashed doubling.
  **Anti-surge landed** - the two boundary splines, the chart's
  generated surge and stonewall curves, the machine's surge read-outs, `run`'s recycle
  block and the steady `AntiSurgeRecycleCalculator` (`process.anti_surge_recycle`). What it
  left owed is the legacy
  `Calculator.runAntiSurgeCalc` step, `AntiSurgeController` and the dynamic/application layer
  (`AntiSurgeDynamicBenchmark`, `AdvancedAntiSurgeControlSystem`, `CompressorAntiSurgeApplication`,
  `CompressorOperatingHistory`, `RecycleFlowCoordinator`).
- **Three behaviours of the same shape, in `eos` and `reactions`.** `RachfordRice.calcBeta`
  clamps its root to `[1e-12, 1 - 1e-12]` and declines to iterate where no root exists - the
  port returns the root the equation gives, so the negative flash stays visible;
  `HydrateInhibitorConcentrationFlash` and its `...wtFlash` sibling are the models that add
  methanol or MEG to `eos.hydrate_formation_temperature`; and the `EPS` pinning and
  `getLogInfiniteDiluteFugacity` reference-state correction behind
  `reactions.reactive_tp_flash`'s ionic refusal. `Separator`'s `oilInGas` and `waterInGas` go
  with them: no oil or aqueous phase exists here, and they are the only fields that re-run the
  *vapour*.

- **The characterisation methods that rebuild a fluid rather than a table.** The arithmetic is
  ported and the fluid is built from it: `PseudoComponentCombiner`'s `combineReservoirFluids`,
  `characterizeToCommonSlate` and `transferBinaryInteractionParameters` are
  `characterization.combine_reservoir_fluids`, `characterization.characterize_to_common_slate`
  and `characterization.transfer_binary_interaction_parameters`, each over rows;
  `characterization.tbp_fraction_component` is `addTBPfraction`'s card for one cut, its Rackett
  compressibility a reference SRK liquid root; and `mixture_from_characterization` turns rows
  into a `Mixture` and its ideal-gas model. So the rows are the whole of the fluid's
  description, and three engine-side quirks travel with them: `getCpD`'s `1e-10` offset, the
  acentric factor `setm` rewrites, and the coefficient `init` then re-derives from it.
  `characterization.characterize_to_reference` carries all four of the class's own options -
  `inheritReferenceProperties`, `delumpBeforeRecharacterization` with its resolution, and
  `sharedImaginaryBoundaries`, which is `determineReferenceEqualMassBoundaries`. They are
  composed into a fluid by `mixture_from_characterization`, and an assay reaches it through
  `oil_assay_to_mixture` - the derivation, the cards and the assembler in that order. **What is
  left of the subsystem is what builds nothing**: `Recombine` is unreachable (its constructor is
  empty and `runRecombination` returns null), `normalizeComposition` computes a total and never
  uses it, and `generateValidationReport` reports on data; none is an id.

## Beyond the port

**The interoperation surface is built.** It is `crates/azoth-process`'s `middleware` module and
three bindings of it — `azoth-wasm` for a browser, `azoth.process.Session` for a notebook, and
`azoth edit`/`azoth forms` for a shell. Its shape is
[The middleware](docs/src/architecture/middleware.md), and **what is still not built is named
there** rather than counted here. The editor it feeds is `ui/`.

**The editor hosts two documents and a drawing viewer beside the flowsheet.** `azoth-sheets`
owns a calculation book of the 102 standalone calculations, and `azoth-safety` owns a safety
study: safety scenarios, one registered model each, and bow-ties whose frequency and RRF are
`process.bow_tie`'s. Each has its own command model, envelope and route — `/sheets` and
`/safety` — and its own bindings (`SheetEditor`/`SafetyEditor` in wasm, `azoth sheets`/`azoth
safety` in the shell); the read-only drawing rides `/dexpi`. The **Case** menu switches the four
interfaces from one registry in `ui/src/interfaces.ts`. The safety interface runs the thirty-one
scalar safety models across ten families, and the bow-tie, natively; the record-shaped models
and the rupture, release and QRA families are listed with their manual pages and no native view
yet. Every safety calculation is browsable in the workspace's **Catalogue**, grouped by the
family the library serves, with the status its shape earns and a link to its manual page. A
HAZOP worksheet, a printable safety report, a flux-versus-distance chart and scenario bundles
remain unbuilt.

**Three holes in the checker closed on the way, and each was the same shape.** The checker
verified units, ports, names and connections, and never that a value was *there*, was of the
*right kind*, or *named* something the run could do: `MissingParameter` (closed with P12),
`ParameterKind`, and `Acceleration` — a tear's `acceleration_method` reached `executor::session`
and nothing else, so a misspelt name, or `broyden`, validated clean and then failed the run. The
first two were reachable from a form; the third became reachable when the command model gave a
front-end a way to write one.

**Nothing in this tier is waiting on a prerequisite, and the three that were are now cases.**
The paragraph here used to name them: `pipe` waited on a density and a viscosity assembled from
a `Mixture`, and `compressor`/`expander` waited on a molar-entropy field on the stream record.
All three landed - `pipe` with the two-density formula its own capture pins, and the two
isentropic machines on `Stream::entropy` - so what the paragraph recorded as a blocker is now
three registered ids with oracles.

**P12 is landed.** The executor is `crates/azoth-process`'s `executor` module, and it needed no
calculation this tier owes - its work was ordering, a tear's fixed point, a session and a codec,
each a use of machinery the crate already carried. It runs `specs/flowsheets/demo.toml` and
converges its recycle, held to a NeqSim `ProcessSystem` capture, and every instance's answer is
cross-checked against that unit's own registered model, which is the claim "the executor calls
the kernels" made testable.

**A flowsheet is a self-contained simulation**, and the document's shape is
[the process schema](docs/src/architecture/process-schema.md)'s. What this tier added is that it
runs with no argument but the file: from the library, from `azoth run --flowsheet` and from
`azoth.process.run_flowsheet`, whose `feeds` parameter is an override of a boundary the document
already states. The checker gained the shape rule that holds an input's record to being one, and
the shipped document's own input is held to the NeqSim capture's feed rather than agreeing with
it by memory.

**The low-flow cutoff is ported, and it closed a divergence rather than adding a feature.**
`Recycle.deactivateOnLowFlow` switches a tear off when its inlet carries less than `minimumFlow`
kg/hr: the four residuals are *declared* zero rather than measured, the tear is marked inactive,
and `solved()` answers true for it - so an empty loop stops at one pass instead of running until
the zero-flow floor closes it a pass later. The class's `runUnitProfiled` then skips an inactive
unit, so the extra pass the outer loop still insists on does not advance the tear's own counter.
That is why the capture beside this reads `recycle_iterations=1` for the shipped document while
the loop around it runs twice, and the port now reproduces both numbers.

**The tear's acceleration is carried, and Broyden is refused with the measurement that closes
it.** The two methods and `[[recycles]]`'s own convergence fields are
[the process schema](docs/src/architecture/process-schema.md)'s. What is recorded here is the
evidence. Wegstein is wired where `Recycle.run` applies it, held to
`captures/process_flowsheet_accelerated.tsv` at `1.9e-11` relative, and both methods' arithmetic
is held step by step to `captures/process_acceleration.tsv` - which is where each one's delay
boundary and Wegstein's `q` factors are visible. Broyden's refusal is measured rather than
conservative: the class writes its accelerated composition through `Component.setx` on both
phases, a two-phase system does not read back what it was written, and on the condensing graph at
a tolerance the loop never closes at, NeqSim runs all hundred passes at `8.6243` mol/s where the
transcribed step reports convergence after eighteen at `0.0833`. That capture also records the
class's Broyden step taking the wrong sign against its own comment - `dx = -B^{-1} f` written,
`+B^{-1} f` computed - which walks away from a fixed point one Newton step would reach.

**A `many` outlet is addressable by position, so a splitter can be wired.** The grammar is
[the process schema](docs/src/architecture/process-schema.md)'s. What it buys is a **purge**,
and a purge is what gives a loop a steady state: the test over it wires half a split back to the
mixer and half to a boundary, and at a tolerance that means it, the loop closes at the feed's own
flow where `demo.toml` at any tolerance cannot.

**A parameter's declaration says whether a kernel can run without it, and the checker reads it.**
That was the last hole P12 named, and it is the one that let `specs/flowsheets/demo.toml` ship:
`unit_ops.separator` requires `gas_in_liquid`, the file never supplied it, and `validate` printed
`OK` for as long as the file existed - so the checker's own promise, that a flowsheet printing
`OK` is one an executor can consume, was false. `Param` now carries `required`, as
[the process schema](docs/src/architecture/process-schema.md) states, and the flag's two sources
agree on all twenty-eight runnable entries - which `tests/palette.rs` re-checks on every run.

**The fitting catalogue is cited but not production-verified.** The twenty-three rows from
NeqSim's `Fittings.STANDARD_LD_VALUES` are equivalent-length defaults, not a verified Crane
TP-410 transcription, and one azoth-only row is still an estimated dummy. **`verified` requires
a licensed copy of TP-410 or manufacturer data and a named reviewer**; the sweep can replace
placeholders with cited defaults, but it cannot manufacture the primary source. That is a
data-verification gap, not an unported calculation.

**What is named as not built, with the class that would close each**: Broyden through
`BroydenAccelerator`, for the measured reason above. The tier's own acceptance is the NeqSim
capture beside it: an executor whose convergence is only checked against its own arithmetic is an
executor nobody has measured.
