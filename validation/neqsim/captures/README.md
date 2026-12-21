# Probe captures

A **capture** is a probe's standard output, committed verbatim. The probes live one
directory up, are compiled and run by hand against the jar their own recipe names -
`neqsim-588eeac.jar` for the databank-pin rows and `neqsim-588eeac.jar` for the code rows
taken at that pin - and what they print is what lands here.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar CpaSweep.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar CpaSweep > captures/cpa_sweep.tsv
```

**Every capture is taken at the pin.** An earlier refresh took eight captures from `f0c7436c`
plus the packing fix `834b5c4f`, the Kirkbride fix `1f7581f9`, the characterization fix
`c93c8153` and the re-vendored `COMP.csv`/`REACTIONDATA.csv`; this pin carries all of them, so
the sweep re-takes every capture at `588eeac` with no per-capture override. The built-in
packing rows are the reference after the fix: `Pall-Ring-50` is `120.0`, `0.96`, factor `66`,
and the file's plastic ring is reachable as `Pall-Ring-50-plastic` (`111.1`, `0.919`, `180`).

**A probe that declares NeqSim's own package compiles with `-d .` and runs under that
package's name**, because what it needs is package-private; `WaxReferenceProbe`,
`PcsaftCompositionProbe`, `WaterDewPointSeedProbe`,
`SoreideWhitson2026ParameterSetProbe` and `Criconden` are the five, and each says in its
header why - `WaterDewPointSeedProbe` for `TPmultiflash.multiPhaseTest`, which is the flag
its whole chain of seeding hinges on and which no probe outside the package can read,
`SoreideWhitson2026ParameterSetProbe` for the 2026 parameter set's package-private class, and
`Criconden` for `WilsonSaturationEstimate`, the package-private estimate
`HCdewPointPressureFlash` retries from.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar -d . PcsaftCompositionProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar neqsim.thermo.component.PcsaftCompositionProbe \
  > captures/pcsaft_composition_probe.tsv
```

**`TpMultiflashSeedProbe` attributes every phase addition in the multiphase flash.** It
declares NeqSim's package because `multiPhaseTest` and the two ablation flags are
package-private and the gas/oil seeds are private methods, so a probe outside would have to
read the chain rather than measure it. Each construct runs on its own fresh fluid, and the
full chain is run twice more with the post-flash enhanced check and the inline aqueous seed
ablated: a construct whose ablation changes the phase inventory fired. **Every measurement
builds a new fluid**, because `setMultiPhaseCheck(true)` is a system flag and a reused fluid
makes the next `TPflash` a multiflash rather than the two-phase seed the probe starts from.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar -d . TpMultiflashSeedProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar neqsim.thermodynamicoperations.flashops.TpMultiflashSeedProbe \
  > captures/tp_multiflash_seed_probe.tsv
```

**`Criconden` is the criconden refinement and HC dew probe.** It prints, at full precision
and with a stable key, the scanned cricondenbar and cricondentherm with their phase
compositions, the seed-tie state `EnvelopeExtremum.seedFugacityError` compares, the refined
`CricondenBarFlash` / `CricondenThermFlash` state (temperature, pressure, both compositions,
K, phase types, beta and molar volumes), the `saturationops.CricondenbarFlash` entry, the
dew flash's first iteration at the initial pressure, and each HC dew case's first-run
supercritical flag, Wilson estimate, final flag and phase state - including the pure-propane
refusal. The probe declares NeqSim's `flashops.saturationops` package for
`WilsonSaturationEstimate`, so it is compiled with `-d .` and run under its package name.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar -d . Criconden.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar neqsim.thermodynamicoperations.flashops.saturationops.Criconden \
  > captures/criconden_probe.tsv
```

**A state is passed as `T_K P_bara name z name z ...`** - the name and its mole fraction are
two arguments, not one `name:z` token. Seven probes take that form, and each refuses an odd
argument count rather than silently dropping a name whose fraction is missing. The other
three that read arguments take `T_K P_bara n_water` triplets.

**A state that a probe only prints when it is invoked for one needs its own recipe here**,
because this file is the registry `tools/oracle_sweep.py` reads: a run with no recipe has
no committed capture to compare against, so the next pin move cannot say whether it moved.
`PcsaftProbe`'s three aside from its two defaults are the ones a test asserts. **A probe that
takes no argument needs one too**, because the recipe is also what names the capture a bare run
writes - `IapwsIf97Probe` prints its whole state grid and reads nothing.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar IapwsIf97Probe > captures/iapws_if97_probe.tsv
```

**`BIPEstimatorProbe` and `SoreideWhitson2026ParameterSetProbe` are the mixing-rule
correlations.** The first prints the Chueh-Prausnitz and Katz-Firoozabadi pairs, the
86 g/mol Katz boundary, the mercury Tb/MW coefficients over paraffinic, naphthenic and
aromatic hydrocarbons and both cubic coefficient sets, the ineligible `0.0` rows, and the
name classifier. The second prints the 2026 eight-gas table over the upstream test's four
conditions with both temperature derivatives, the analytic derivatives beside the centered
finite differences, the non-aqueous constants and the two unsupported pairs. **The
parameter-set class is package-private**, so its probe declares NeqSim's package and is
compiled with `-d .`.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar BIPEstimatorProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar BIPEstimatorProbe > captures/bip_estimator_probe.tsv
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar -d . SoreideWhitson2026ParameterSetProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar neqsim.thermo.mixingrule.SoreideWhitson2026ParameterSetProbe > captures/soreide_whitson_2026_probe.tsv
```

**`TwuCoonProbe` is the two SRK Twu-Coon systems.** It prints, for
`SystemSrkTwuCoonParamEos` and `SystemSrkTwuCoonStatoilEos`, the term each component
actually gets, its `attractiveTermNumber` and `TwuCoon1..3`, and the two phases a TP
flash produces at their own compositions. The grid pins the three facts the class names
hide: term 12 gives every component `AttractiveTermTwuCoonParam`; term 18 gives
`AttractiveTermTwuCoonStatoil` to **mercury alone** and `AttractiveTermSrk` to
everything else, so a mercury-free Statoil fluid is the plain `SystemSrkEos` block
printed beside it; and methanol's `0,0,0` triple is `alpha = 1`, not an absent set. The
derivative block prints `alpha`, `diffalphaT` and `diffdiffalphaT` on a temperature
grid, which is the check on the alpha term's `psi` and `psi_t`.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar TwuCoonProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TwuCoonProbe > captures/twu_coon_probe.tsv
```

**`CubicPhaseBreadthProbe` is the tier-1 batch 1.1 oracle.** It forces the ammonia, BWRS,
SRK-Peneloux, TST and BNS phase classes to one gas or liquid phase each and prints every
state variable, phase getter, component parameter, volume convention, unit conversion, BIP
matrix and volume translation the port reads. The ammonia and BWRS liquid states are recorded
to show the root the two gas-root-only ids do not carry. **The CSP sections are evidence, not
a port target:** at this pin `PhaseCSPsrkEos` constructs its pure-methane BWRS reference with
`temperature = 0`, its own `TestCSPsrk` bubble-point state throws
`TooManyIterationsException`, and a TP flash leaves `F`, `Hres`, `f_scale` and every
`ln_phi` NaN. That defect is filed upstream; the capture keeps the measurement.

**The code pin moved to `0e34f48` for the CSP, PSRK and Van Laar carrier captures.** The
databank stays at `b40bb11`; the two are different records (see
`docs/src/architecture/specification.md`). `PhaseCSPsrkEosProbe` is the CSP port's oracle at
the fixed pin - every previously-NaN state, scale and Helmholtz derivative - and
`PsrkPhaseProbe`, `VanLaarCarrierProbe` and `BwrsPinDeltaProbe` are the PSRK phase, the
carrier hooks/helpers and the BWRS pin-delta measurement. `Co2DensityProbe` records what
the class's `getDensity` returns: the SRK Peneloux-corrected volume, not the raw cubic one.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar CubicPhaseBreadthProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar CubicPhaseBreadthProbe \
  > captures/cubic_phase_breadth_probe.tsv
```

**The cubic-breadth group is four probes at the `0e34f48` code pin.**
`CubicSelectorProbe` forces each of the eleven `System*` selector classes to a gas and a
liquid state and prints the installed attractive term, its parameters, the alpha on a
reduced-temperature grid and every phase getter; its branch states cover the Delft
methane-by-name alpha (the two-argument constructor is plain PR - the class's own
`super(T, P, false)` - so the probe uses the three-argument one), MatCopPr's water and TEG
overrides, Danesh above `Tc`, and a supercritical Gassem state. `VolcorPhaseProbe` prints
the translated phases' whole `g`/`f` derivative surface beside the untranslated base
system's state, with the `init(0)`/first/`second init(3)` sequence and a caller-set
`volumeCorrectionT` branch. `BnsSystemProbe` reads `SystemBnsEos`'s private arrays by
reflection and records the sticky helium slot count, the BIP matrix and the error
messages. `CubicComponentProbe` prints `ComponentSrk`/`ComponentRK`/`ComponentTST`/
`ComponentSrkPeneloux`/`ComponentAmmoniaEos` constants, the surface-tension influence
grid, and the already-ported TST/BWRS/Peneloux states re-measured at this pin.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar CubicSelectorProbe.java \
  VolcorPhaseProbe.java BnsSystemProbe.java CubicComponentProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar CubicSelectorProbe \
  > captures/cubic_selector_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar VolcorPhaseProbe \
  > captures/volcor_phase_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar BnsSystemProbe \
  > captures/bns_system_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar CubicComponentProbe \
  > captures/cubic_component_probe.tsv
```

## The water and brine families

**`SeawaterPropertiesProbe`, `CoolingWaterTransportProbe`, `BrineSalinityCorrectionProbe`,
`SystemSeawaterProbe`, `CalciumSulfateProbe` and `AddIonScaleSaturationProbe` are the tier-2
water rows.** The first three print the published IAPWS and Batzle-Wang checks and their
refusals; `SystemSeawaterProbe` prints the nine-state independent-implementation grid, the
default fluid, a `setSalinity(20)` re-init and the invalid states; `CalciumSulfateProbe`
prints every getter of the COMPSALT gypsum/anhydrite qualification, whose atmospheric answer
is `REJECTED` on its own evidence envelope; and `AddIonScaleSaturationProbe` prints the
`COMPSALT` column names, the electrolyte-CPA no-MEG table and MEG refusal, and the
`SystemPitzer` matrix the port is written against.

**The AddIon capture's Pitzer rows are the oracle.** The class reads
`getActivityCoefficient` off the phase it is pointed at, so the phase model decides the
numbers; the port's model is `eos.pitzer_phase`, so the oracle is the `SystemPitzer` halite
brine at 25, 60 and 90 C and at 400 bara, a dilute brine that doses up, a chloride dose, an
unknown salt, an absent ion and an absent target, and a MEG brine. At `588eeac` the
`Ksp-water` columns are found and the electrolyte-CPA no-MEG table is populated - the MEG
state is refused by the reactive balance guard, and the Pitzer MEG topology by its
neutral-parameter coverage. The hydromagnesite topology is refused by the Pitzer dataset
(missing `Mg++|Na+` theta and psi), so the class's special branch is carried from its source
and is not captured.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar SeawaterPropertiesProbe.java \
  CoolingWaterTransportProbe.java BrineSalinityCorrectionProbe.java SystemSeawaterProbe.java \
  CalciumSulfateProbe.java AddIonScaleSaturationProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar SeawaterPropertiesProbe \
  > captures/seawater_properties_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar CoolingWaterTransportProbe \
  > captures/cooling_water_transport_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar BrineSalinityCorrectionProbe \
  > captures/brine_salinity_correction_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar SystemSeawaterProbe \
  > captures/system_seawater_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar CalciumSulfateProbe \
  > captures/calcium_sulfate_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar AddIonScaleSaturationProbe \
  > captures/add_ion_scale_saturation_probe.tsv
```

## Humid air and sulfur

**`HumidAirProbe` records both saturation branches; `SulfurThermodynamicsProbe` records the
allotrope equilibrium.** `HumidAir.saturationPressureWater` is the Wagner-Pruss series at
and above 273.16 K and a two-term ice fit below it; the capture prints both sides of the
branch, the critical point, the `Infinity` at 0 K and the `NaN` at 700 K, and the class's
dew point at `w = 0`, a finite non-root (248.75 K) that the port refuses.
`SulfurThermodynamics` minimises an ideal S2-S8 Gibbs mixture; the capture prints the
species table, the 17 vapour-pressure anchors and the interpolation between them, the
distribution at four states plus the 250 K and 6500 K clamps, and the two inversions of
the table's own endpoints that the class refuses because its interpolated bar values round
outside the closed range (`1.3332199999999981e-8` and `202.65000000000003` bar).

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar HumidAirProbe.java \
  SulfurThermodynamicsProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar HumidAirProbe \
  > captures/humid_air_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar SulfurThermodynamicsProbe \
  > captures/sulfur_thermodynamics_probe.tsv
```

## Hydrogen screening and para/ortho corrections

**`HydrideStorageScreeningProbe` records the hydride capacity pair and the two inverses;
`ParaOrthoH2CorrectionProbe` records the spin-isomer thermodynamics.** The first prints the
gravimetric percent (the class's own unit; the spec publishes the fraction) and the
volumetric g/L (numerically kg/m3) of MgH2, LaNi5, NaAlH4 and the class test's Li+B row,
the desorption Gibbs energy, equilibrium fugacity and equilibrium temperature over three
(enthalpy, entropy) systems, and the overflow, underflow and no-root edges the class
refuses. The second prints the para/ortho partition sums' answer from 10 K to 1000 K, the
conversion heat between compositions, the equilibrium and frozen rotational Cp and their
difference, the bounded thermal-conductivity factor at one and two arguments, and the
equilibration time for all four catalyst rows, with `NONE` printing `Infinity` and the
class's own refused states recorded beside them.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar HydrideStorageScreeningProbe.java \
  ParaOrthoH2CorrectionProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar HydrideStorageScreeningProbe \
  > captures/hydride_screening_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ParaOrthoH2CorrectionProbe \
  > captures/para_ortho_h2_probe.tsv
```

## GERG-2008-H2

**`Gerg2008H2Probe` records the hydrogen extension of GERG-2008 beside the base model.**
It prints, for both `GERG2008` and `GERG2008H2` after `SetupGERG()`, the density,
compressibility, internal energy, enthalpy, entropy, heat capacities, speed of sound,
Gibbs energy, Joule-Thomson coefficient and isentropic exponent at six states — pure
hydrogen, the class tests' CH4/N2/H2, CH4/H2, N2/H2 and CO2/H2 binaries, and a 15 %
hydrogen natural-gas blend — and dumps the post-setup coefficient tables by reflection:
the fourteen `[i][15]` hydrogen pair entries of `bvij`/`gvij`/`btij`/`gtij`, the `fij`
and `mNumb` entries, and departure models 7 (CH4-H2), 8 (N2-H2) and 9 (CO2-H2). The
tables are the transformed notation the parent's `SetupGERG()` produces, not the raw
assignments in `setupImprovedHydrogenParameters()`.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar Gerg2008H2Probe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar Gerg2008H2Probe \
  > captures/gerg2008_h2_probe.tsv
```

## GERG-2008-NH3

**`Gerg2008Nh3Probe` records the ammonia extension of GERG-2008 beside the base model.**
It prints, for both `GERG2008` and `GERG2008NH3` after `SetupGERG()`, the molar mass,
density, compressibility, internal energy, enthalpy, entropy, heat capacities, speed of
sound, Gibbs energy, Joule-Thomson coefficient and isentropic exponent at twelve states —
four pure-ammonia states (gas, high-pressure gas, near-critical and supercritical), the
CH4+NH3, N2+NH3, O2+CO+NH3, H2+NH3 and Ar+NH3 binaries, a natural-gas + hydrogen + ammonia
blend, and two ammonia-free states (pure methane and an AGA8 gas) that pin the base
answers. It also dumps the post-setup tables by reflection: `NcGERG`; ammonia's
`MMiGERG`/`Dc`/`Tc`, `kpol`/`kexp`, and `n0i`/`th0i` entries; the `[i][22]` row of
`bvij`/`gvij`/`btij`/`gtij` for every component; the Gao 20-term reference arrays
(`gaoPow*`, `gaoGauss*`, `gaoB*`); and the private GBS departure tables (`nh3Dep*`,
`nh3Pol*`, `nh3Gbs*`), which the class reads outside the parent's model arrays. The tables
are the transformed notation `SetupGERG()` produces, not the raw assignments in
`setupPureAmmoniaParameters()` and `setupBinaryReducingParameters()`.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar Gerg2008Nh3Probe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar Gerg2008Nh3Probe \
  > captures/gerg2008_nh3_probe.tsv
```

## GERG-2008 phase surface

**`Gerg2008EosPhaseProbe` records the phase surface over the ported GERG-2008 kernels.**
For each state it initialises `PhaseGERG2008Eos` twice — as `GAS` and as `LIQUID` — and
prints the density root (`mol/L` and `kg/m³`), the `PropertiesGERG` 15-vector (pressure, Z,
`dP/dD`, `d²P/dD²`, `d²P/dTD`, `dP/dT`, `u`, `h`, `s`, `cv`, `cp`, `w`, `g`, `JT`, `kappa`),
the bar-scaled molar volume, the pressure and residual derivatives, the per-component
`ln φ`, residual chemical potential and `dFdN`, and the component's neutralized cubic
members. It also calls `phaseDensity(0)`/`phaseDensity(2)` and
`ReferenceEosLiquidDensitySolver.solve` directly on the three upstream test mixtures
(CH4/C₂H₆, a rich natural gas, CO₂/H₂) over the temperature and pressure grid, with and
without the slope supplier and with `legacyRefinement`, which is where the hidden liquid
root at 230 K/1800 kPa separates (≈1.18 against ≈13.66 mol/L). The probe is in package
`neqsim.thermo.util.gerg` because `phaseDensity`, `DensityGERG` and the `dPdDsave` slope
supplier are package-private. `REFUSED` rows record the non-positive temperature and
pressure guards.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar -d /tmp/azoth-probes \
  Gerg2008EosPhaseProbe.java
../../tools/gated.sh java -cp /tmp/azoth-probes:neqsim-588eeac.jar \
  neqsim.thermo.util.gerg.Gerg2008EosPhaseProbe \
  > captures/gerg2008_eos_phase_probe.tsv
```

## Leachman phase surface

**`LeachmanEosPhaseProbe` records the phase surface over the ported Leachman hydrogen
equation.** For each state it builds a fresh `SystemLeachmanEos` (solids off), takes the
`PhaseLeachmanEos`, and initialises it once as `GAS` and once as `LIQUID`, printing the
density root (`mol/L` and `kg/m³`), the `propertiesLeachman` 15-vector (pressure, Z,
`dP/dD`, `d²P/dD²`, `d²P/dTD`, `dP/dT`, `u`, `h`, `s`, `cv`, `cp`, `w`, `g`, `JT`, `kappa`),
the `a0` and `ar` slots, the bar-scaled molar volume beside the physical `1e-3/D`, the
phase and base getters, and the component's analytic `fugcoef`, `dFdN` and neutralized
cubic members. It also runs `DensityLeachman(0)` and `DensityLeachman(2)` per isomer and
`ReferenceEosLiquidDensitySolver.solve` on the Leachman pressure and `dPdDsave` lambdas with
the class's own bounds, beside a local copy of the 2000-interval arithmetic fallback.

Two root facts constrain the port. The liquid gate is `T < T_c` **and** a `LIQUID`
initialisation; at or above `T_c` a liquid request silently takes `DensityLeachman(0)`
(the 40 K/50 bara and 400 K/100 bara pairs are equal). At the triple point
`DensityLeachman(2)` returns `ierr = 1` — its ideal-gas fallback — while the shared solver
finds the dense root at 38.1854658 mol/L, which is why `NeqSimLeachman` scans rather than
reusing the kernel's flag-2 path.

The phase's `Z` is not the kernel slot. After the final `super.init` it is
`Z_kernel · (R_L/R_NeqSim) · (M_component/M_L)`: the phase's `molarVolume` uses the
databank molar mass 2.016 g/mol while the kernel's density uses `M_L = 2.01588 g/mol`, and
the base class uses `R = 8.3144621`. The capture prints `phase_z` and `props.z` side by
side; the product is 1.0000653, and `ln φ = ar00 + ar01 − ln(phase_z)` (the component's
analytic `fugcoef`). The internal molar volume is `M_component·1e5/(D·M_L) ≈ 100.006/D`;
the physical volume is `1e-3/D`. The base `getdPdTVn` uses `+ar11` where the kernel's
`dPdT` uses `−ar11`, and the base `getSoundSpeed`/`getKappa` recompute with NeqSim's `R`;
all three are evidence, not the model's contract. Zero temperature and zero pressure do not
throw through the class (`NO_REFUSAL` rows) — they return degenerate states, so the model
refuses them in its range checks instead. The probe is in package
`neqsim.thermo.util.leachman` because `R_L`, `M_L`, `Tc`, `Dc` and `dPdDsave` are
package-private.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar -d /tmp/azoth-probes \
  LeachmanEosPhaseProbe.java
../../tools/gated.sh java -cp /tmp/azoth-probes:neqsim-588eeac.jar \
  neqsim.thermo.util.leachman.LeachmanEosPhaseProbe \
  > captures/leachman_eos_phase_probe.tsv
```

## GERG-2008 / Leachman PH and PS flash wrappers

**`GergLeachmanFlashProbe` records the four single-phase flash wrappers.** For each row it
builds a `SystemGERG2008Eos` (or `SystemLeachmanEos`) at 298 K, runs a `TPflash` at the
reference pressure, reads the enthalpy and entropy from the phase's 15-slot array
(`slot[7]`, `slot[8]` times the phase moles), sets the target pressure, classifies the target
state with a second `TPflash`, and then runs the wrapper class directly. It prints the
reference and target phase counts and types, the H/S targets, the final temperature, `z`,
`h`, `s`, `cp`, and the closure at the answer. The PH `+100` rows use a fresh system at the
declared start temperature, because upstream chains its second flash on the first answer.
The GERG methane/ethane state at 230 K/18 bar splits two-phase and the wrapper logs and
returns with the temperature unchanged, which the `early_return` row records; the
pure-hydrogen candidates at 19.5-21 K stayed single-phase in this pin's TPflash, so that row
records no split. The system section prints the two-phase default and the model-type switch
(`GERG2008-EOS`, `GERG2008-H2-EOS`, `GERG2008-NH3-EOS`) and the Leachman configuration. The
H/S values are the equations' own slots, not differences from a caller's datum.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar -d /tmp/azoth-probes \
  GergLeachmanFlashProbe.java
../../tools/gated.sh java -cp /tmp/azoth-probes:neqsim-588eeac.jar \
  GergLeachmanFlashProbe > captures/gerg_leachman_flash_probe.tsv
```

## Amine screening and CO2 equilibrium

**`AmineProbe` records the two `thermo/util/amines` utility classes that produce numbers.**
It prints `AmineKentEisenberg.amineMolarity` over the class test's mass fractions and
molar masses (the class's own mol/L; the spec publishes mol/m3), the Kent-Eisenberg CO2
partial pressure for MEA, DEA and MDEA over loadings and temperatures, the three
`AmineHeatOfAbsorption` calculations - the differential CO2 heat at every amine type and
at both piecewise kinks (`0.35` for DEA, `0.4` for MEA), the H2S heat, and the 50-step
total heat per mole of amine - and the class's refused and non-finite states beside
them.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar AmineProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar AmineProbe > captures/amine_probe.tsv
```

## The amine system builder

**`AmineSystemProbe` records `AmineSystem`'s private state after every setter, the component
slate `createSystem` adds, and the screening accessors.** It reads the mass and mole
fractions, the loadings and the heat calculator's own fields by reflection, so the setter
order and the heat calculator's 0.30/0.0 defaults are visible; it prints every component's
name and amount, including the 1e-10 traces `chemicalReactionInit` appends through
`ChemicalReactionOperations.addNewComponents` (CO2, the neutral amine for DEA/MDEA/aMDEA,
and H2S when the sulfide ions are present). The last two scenarios are evidence rather than
case values: the setters called in the wrong order, and the flash path's four methods
recorded as outcomes or exceptions.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineSystemProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineSystemProbe > captures/amine_system_probe.tsv
```

## The amine physical properties

**`AminePhysicalPropertiesProbe` records `AminePhysicalProperties`'s four model assignments,
every input the installed calculators read, and their answers.** It drives eight SRK amine
states - loaded, light-loaded and unloaded MDEA, the piperazine-activated blend, MEA, DEA,
and two states varying temperature and pressure - through `PhysicalPropertyModel.AMINE`,
printing the installed model classes, the state, each component's critical constants,
LIQCOND polynomial, volume correction and Rackett compressibility, the initialized and
re-initialized calculator outputs, and the diffusivity matrix and effective vector after
one and two `calcDiffusionCoefficients` calls. The last scenario is evidence: the aqueous
phase of `AmineSystem.createSystem()` for 50 wt% MDEA at loading 0.4, on the
electrolyte-CPA fluid, with the same class installed and the water's non-zero
`volcorrCPA_T` visible.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AminePhysicalPropertiesProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AminePhysicalPropertiesProbe > captures/amine_physical_properties_probe.tsv
```

## The amine-buffered pH screening

**`AmineBufferedPHProbe` records the `BufferAmine` pKa correlations, the water neutral-pH
correlation, the verdict bands and free-base fractions, the buffered-pH temperature
correction with its warning boundaries, the fixed 60-step zero-margin bisection, and the
alkaline-reserve calculation with and without an acid load and molar mass.** Each scenario
prints Celsius and kelvin inputs, the class's mg/L and g/mol acid inputs, every result
getter, and the warning list; absent or undefined result values are the class's `NaN`.
The refusal block records every out-of-range setter and missing-state exception, and the
zero-margin block records the state restored after bisection.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineBufferedPHProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineBufferedPHProbe > captures/amine_buffered_ph_probe.tsv
```

## Adsorption isotherms and parameters

**`AdsorptionProbe` records the four `solidadsorption` isotherms that produce a number.**
It reads its `(component, solid)` pairs from the vendored `AdsorptionParameters.csv`, so
the capture's keys and the compiled table cannot drift, and prints every row's loaded
parameters through the class getters (`getQmax`, `getKLangmuir`, `getKFreundlich`,
`getNFreundlich`, `getKSips`, `getNSips`, `getBETConstant`, `getSaturationPressure`), then
the surface excess over 22 pairs covering all 14 solids and the nine components at 298.15
and 323.15 K and 0.01, 1 and 10 bar. The BET section prints `getSaturationPressure` for
each component, the `x = 0, 0.5, 1, 1.5` branch (`x >= 1` answers `qm * 2147483647`, the
class's `Integer.MAX_VALUE`), and one `setMaxLayers(3)` finite-layer case. A `("CO2",
"NOPE")` pair pins the class's default parameters, and the zero-temperature rows pin the
`NaN`/`Infinity` the port's range refuses. A negative pressure cannot be probed: the
`SystemSrkEos` constructor refuses it before an isotherm is built.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar AdsorptionProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar AdsorptionProbe \
  > captures/adsorption_probe.tsv
```

## Mineral thermochemistry and buffers

**`MineralProbe` records the standard-state species table and both buffer catalogues.**
No fluid is built: the two reservoir estimators are the package's only fluid-coupled
members and are not probed. The catalogue section prints each of the six H2S and seven
mercury reactions with its species, coefficients, phases, gas list and element maps; the
species section prints all 15 factories' data (phase, pressure model, temperature range,
`dHf298`, the constructor-computed `S298`, the two uncertainties and the citation) and a
state grid over `Cp`, `H(T)-H298`, `S(T)`, the apparent Gibbs energy, the pressure
integral and the two flags, including the troilite transition temperatures, the pyrite
and water ±0.5 K edges, and the water metastable threshold at `tsat(1 bar)`. The
reaction section prints the equilibrium constant, its uncertainty, `ΔG°`, `ΔH°`, `ΔS°`,
the condensed pressure correction and the fugacity quotient at unit activities; the
buffer section prints the target fugacity for each key at a base state, the conditional
gas sets, the activity cases and `mercuryVapourPressure`. The class's answers at `T = 0`
(`-Infinity`/`NaN`) and `P = 0` (a negative constant-volume integral) are pinned as the
states the port's ranges close, and the eight `REFUSED` rows pin the missing/zero/
negative fugacity and the non-positive, gas and out-of-reaction activity messages.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar MineralProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar MineralProbe \
  > captures/mineral_probe.tsv
```

## Transport and surface tension

**`SurfaceTensionProbe` records model 0 and the two calculators it installs.** With no
argument it prints the default pair - Parachor for gas/oil and gas/aqueous, Firozabadi-Ramley
for liquid/liquid - and calls both calculators directly on the same states. The `solvers`
invocation adds models 1, 2 and 4, which build the GT and LGT density-profile solvers; those
rows are the next tranche's expected values and are kept out of the bare run so the weekly
sweep does not pay for a solver no test asserts yet. `TransportMethodsProbe` selects
`Filippov` conductivity and `friction theory` viscosity on the densest phase and prints every
intermediate, because both correlations carry bar/Pa/micropoise conversions that a final
number alone would hide.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar SurfaceTensionProbe.java TransportMethodsProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar SurfaceTensionProbe > captures/surface_tension_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar SurfaceTensionProbe solvers > captures/surface_tension_solvers_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TransportMethodsProbe > captures/transport_methods_probe.tsv
```

**`TransportSelectorProbe` is the tier-1 transport row's oracle.** It drives every class
behind `setViscosityModel`, `setConductivityModel` and `setDiffusionCoefficientModel`, the
automatic pure-water/pure-hydrogen, Span-Wagner CO2, BNS and amine routes, and the two
orphan classes; it prints the installed model class, the phase state and every
per-component property the class reads, then each result. The loaded-MDEA rows are
evidence rather than a case: `AmineViscosity`'s Weiland term has no `/T` on its second
bracket and answers about `1e152` Pa*s at a 0.25 protonated fraction, and the amine
diffusivity inherits it. The trace-loading row is the case-able state.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar TransportSelectorProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TransportSelectorProbe \
  > captures/transport_selector_probe.tsv
```

**`LgtProfileProbe` records the gradient-theory profile behind model 2, not only its final
number.** It prints the influence parameter, aT and b of every component, then the 200-step
molar-density path, the pressure at each step (negative from step 53 to 198, where the cubic's
homogeneous path crosses its loop) and the accumulated `z`. `LgtLocalProbe` rebuilds the
class's one-phase local system outside the class: at the negative-pressure steps
`getGibbsEnergy(T, P)` is NaN while `getChemicalPotential(phase)` is finite, because
`ComponentEos` overrides the potential with the T,V form
`H_id - T S_id + R T ln(n R T/V / P_ref) + R T dF/dN`. That is the primitive a port needs, and
it is why the profile does not stop at the loop.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar LgtProfileProbe.java LgtLocalProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar LgtProfileProbe > captures/lgt_profile_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar LgtLocalProbe > captures/lgt_local_probe.tsv
```

**`GtSimpleProfileProbe` records the profile `GTSurfaceTensionSimple`'s inner Newton
produces**, and `GtSimpleInitialProbe` the step-0 chemical potentials and `dmu/dn` it starts
from. The CO2/water block is the one to read twice: the class's densities are **zero from
step 3** and it returns the two-step partial integral `0.0145737553`, which is why the port
refuses that state.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar GtSimpleProfileProbe.java GtSimpleInitialProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar GtSimpleProfileProbe > captures/gt_simple_profile_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar GtSimpleInitialProbe > captures/gt_simple_initial_probe.tsv
```

**`GeHenryProbe` measures `ComponentGE.fugcoef`'s two reference states.** It reads nothing and
prints its whole grid, so it needs the recipe for the same reason. The states cover the IAPWS
arm in water, the databank arm with and without water, the `900` sentinel, the four-zero rows
(which NeqSim evaluates to 1.802 bar), the three solvent-tagged IAPWS species whose
one-component reference phase throws, the ions' 1e12 cap, and the UNIFAC group refusals; the
last block is a solute-bearing gamma-phi flash transcribed from `NrtlGammaPhiFlash.java`.
`gamma_inf_water_synced` is the UNIFAC reference phase rebuilt with its groups and `calcaij`,
so the raw path can be checked against the intended one.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar GeHenryProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar GeHenryProbe > captures/ge_henry_probe.tsv
```

**`BrineProbe` prints the electrolyte-CPA phase's layers and then runs the four brine
operations.** It reads nothing and covers its whole grid, so it needs the recipe for the same
reason. Two things in it are measured rather than assumed: the two halves of
`PhaseElectrolyteCPA`'s sum are printed separately (`FCPA` and `F_super`), and the statoil RDF
is printed beside the interface default's value. **Its reactive fluids call
`chemicalReactionInit()` before `setMixingRule`** - the reaction tables grow the system from
five components to nine, and the electrolyte mixing rule's `wijCalcOrFitted` is built at the
count of the moment, so the other order throws `Index 4 out of bounds for length 4` from
`calcWij`.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar BrineProbe > captures/brine_probe.tsv
```

**`ReactiveBrineProbe` carries what that capture does not: the nine species and the residuals.**
`BrineProbe`'s reactive block prints the component *count* and never the names - and a
`removeJunkReactions` reconstruction from the reaction tables gives eight, where
`chemicalReactionInit()` grows the brine to nine. It prints the residuals the coupling is
accepted on as well, because `ReactiveCO2BrinePhaseEquilibrium.run` reads its reaction residual
from the pass *before*, and on the first pass that accessor answers `NaN` - which is why a pass
that has solved nothing cannot be accepted.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ReactiveBrineProbe > captures/reactive_brine_probe.tsv
```

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PcsaftProbe 150 50 methane 1 > captures/pcsaft_probe_methane_150_50.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PcsaftProbe 300 100 propane 1 > captures/pcsaft_probe_propane_300_100.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PcsaftProbe 400 50 methane 1 > captures/pcsaft_probe_methane_400_50.tsv
```

**`PcsaftaProbe` compares `SystemPCSAFTa` with `SystemPCSAFT` at the same phase states.**
For each state it prints the system, phase and component classes, model, mixing rule, Z,
molar volume, residual enthalpy and entropy, `dFdV`, `dFdVdV`, the association site count,
`hcpatot`, `FCPA`, `dFCPAdV`, `dFCPAdVdV`, `dFCPAdT`, every component's PC-SAFT and
association parameters, `ln phi` and site fractions. It uses the 3.32.0 pin jar.

```bash
../../tools/gated.sh java -cp .:neqsim-c34cfa4.jar PcsaftaProbe > captures/pcsafta_probe.tsv
```

**`ProcessProbe` takes a unit operation's name and prints that unit operation's inlet and
outlet on the palette's record**, so one recipe per unit operation and one capture each. It
is the only probe here that drives `neqsim.process` rather than `neqsim.thermo`.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pump > captures/process_pump.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe splitter > captures/process_splitter.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe splitter_capacity \
  > captures/process_splitter_capacity.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe splitter_mechanical_design \
  > captures/process_splitter_mechanical_design.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe mixer > captures/process_mixer.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe separator > captures/process_separator.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe throttling_valve > captures/process_throttling_valve.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heat_exchanger > captures/process_heat_exchanger.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe stream > captures/process_stream_properties.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe column > captures/process_column.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe column_solvers > captures/process_column_solvers.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe column_efficiency \
  > captures/process_column_efficiency.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe column_divergence \
  > captures/process_column_divergence.tsv
```

## The DEXPI 2.0 Process exchange

`dexpi_process_simple.tsv` is `Dexpi20ProcessModelWriter`'s output for one small
`ProcessSystem`, read back and printed as an inventory: the steps and their types, each
stream's source and target step, and the mass flow, pressure and temperature with their
reference units. It is the export half of `crates/azoth-dexpi`'s oracle. **There is no import
half**: NeqSim has no native DEXPI 2.0 Process reader, so the reader is held to the model and
to round-trip rather than to this probe.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar Dexpi20ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar Dexpi20ProcessProbe \
  > captures/dexpi_process_simple.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar Dexpi20ProcessProbe simple \
  --xml ../dexpi/neqsim/process_simple.dexpi.xml
```

The capture committed here was taken with the jar on hand, `neqsim-588eeac.jar`, because the
pin's `neqsim-588eeac.jar` is not built on the machine that wrote it. The writer's
serialisation is the same in both; refresh the capture at the pin when it is built, which is
what `tools/oracle_sweep.py` does for every probe.

`dexpi_plant_simple.tsv` is the same process serialised as a P&ID by `Dexpi20XmlWriter`:
tagged items with their types and nozzle sub-tags, and the internal segments between them.
NeqSim's default Plant export draws no boundary segments, so the comparison is on the items
and the internal edges; the reader side has no NeqSim oracle at all beyond `DexpiXmlReader`
on Proteus files, which is exercised by hand against the official sample.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar Dexpi20PlantProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar Dexpi20PlantProbe \
  > captures/dexpi_plant_simple.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar Dexpi20PlantProbe \
  --xml ../dexpi/neqsim/plant_simple.dexpi.xml
```

## The heat exchanger's delta-T mode

`process_heat_exchanger_delta_t.tsv` is `HeatExchanger.runDeltaT`, which `setDeltaT` enables:
the class perturbs each side by `delta_t`, estimates its capacity from the enthalpy change,
sets the side with the larger swing and closes the other by `PHflash`.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heat_exchanger_delta_t \
  > captures/process_heat_exchanger_delta_t.tsv
```

**The rating capture's 100 K PR fixture is degenerate here.** The closure asks the hot side
for more enthalpy than its inventory carries, and the class answers an outlet at `~0` K with
a `NaN` enthalpy; the PR rows here therefore use the class's own `HeatExchangerTest.testRun2`
fluid on PR, where the same arithmetic stays in a state the cubic is for. **The SRK row is
that test's own `15780.77130`**, and it is a labelled control rather than a PR case.

## The heat exchanger's thermal-hydraulic rating

`process_heat_exchanger_rating.tsv` is `HeatExchanger.runThermalHydraulicRating`, which
`setUseRatingPressureDrop(true)` enables: both inlets are flashed and required single-phase,
the calculator is fed their five transport properties, the correlated pressure drops move
the outlet pressures, and the outlets are `PHflash`ed at the effectiveness-NTU duty. The
rows are the class's own `HeatExchangerFoulingRatingTest` re-cased on **PR** (the class test
is SRK); the SRK row is a labelled control and is not a PR case. The refusals are the
class's own: a multiphase feed, a capacity clone across a phase transition, and the three
configuration checks.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heat_exchanger_rating \
  > captures/process_heat_exchanger_rating.tsv
```

## The rating calculator, directly

`thermal_rating_probe.tsv` drives `ThermalDesignCalculator` with stated geometry and fluid
properties, so the arithmetic is observable without a flash: Kern and Bell-Delaware, square
and triangular pitch, laminar/transition/turbulent tube side, the fouling pair, a deposit
layer, a stated wall viscosity and bypass area, and the two entry points' refusals. The J
factors come from the class's own `toMap()`, because they have no getters. Both `calculate()`
and `calculateStrict()` are printed where they disagree: the permissive path leaves zeros,
the strict one throws.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ThermalRatingProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ThermalRatingProbe \
  > captures/thermal_rating_probe.tsv
```

## The tube-vibration screen

`tube_vibration_probe.tsv` drives `VibrationAnalysis` directly: the natural frequency
under all three end conditions, the vortex-shedding frequency with the Fitzhugh pitch
correction, Connors' critical velocity for both layouts, the first three acoustic modes,
the effective acoustic velocity, and `performScreening` on a passing state and on one
state for each of the three critical mechanisms. The degenerate rows print the class's
`Double.MAX_VALUE` sentinel and its "passed" answer; the port refuses those geometry
states at the boundary instead.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar TubeVibrationProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TubeVibrationProbe \
  > captures/tube_vibration_probe.tsv
```

## The LMTD correction factor

`lmtd_correction_probe.tsv` drives `LMTDcorrectionFactor` on the class's own R/P state and
on six edge states: R = 1, a small effectiveness, no heat transfer, equal inlets, a
temperature cross, a state that needs four shell passes, and one no number of passes up to
six clears. Each row prints `R`, `P`, the two dedicated shell-pass wrappers, `F_t` for one
to six passes and the required-pass count. **The multi-pass path converts the overall P to
a per-shell P1**, and an undefined conversion answers 1.0 rather than zero — which is why
the cross row reads 1.0 at two passes.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar LmtdCorrectionProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar LmtdCorrectionProbe \
  > captures/lmtd_correction_probe.tsv
```

## The condensation correlations

`shah_condensation_probe.tsv` drives `ShahCondensation` directly on the class's R134a-like
test fluid: the liquid-only coefficient, the local coefficient at mid, zero and high
quality with its clamps, the average over a quality range, the vertical-tube coefficient in
both regimes, and the validity predicate. **At a quality of one the local coefficient is
zero** — the clamp sends `x` to one and both terms vanish — and a quality below zero clamps
to zero and answers the liquid-only coefficient.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ShahCondensationProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ShahCondensationProbe \
  > captures/shah_condensation_probe.tsv
```

## The boiling correlations

`boiling_heat_transfer_probe.tsv` drives `BoilingHeatTransfer` on the class's R134a-like
test fluid: the Chen local coefficient with and without wall superheat, the Gungor-Winterton
local coefficient across the quality clamp, the horizontal stratified correction, the
Martinelli parameter and the two Chen factors, the Simpson average, and the composed state
each case pins. **The boiling quality clamp is `[0.001, 0.999]`**, unlike the condensation
correlation's `[0, 1]`.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar BoilingHeatTransferProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar BoilingHeatTransferProbe \
  > captures/boiling_heat_transfer_probe.tsv
```

## The two-phase pressure drop

`two_phase_pressure_drop_probe.tsv` drives `TwoPhasePressureDrop` on the same R134a-like
test fluid: the Friedel gradient across quality, with no surface tension and with no flux;
the total drop and the Simpson average over a quality range in both directions, with odd
and below-minimum interval counts; the Muller-Steinhagen-Heck gradient; and the
gravitational and acceleration terms, and the composed state each case pins, including
zero flux and quality one. **At quality zero the Friedel and M-S-H gradients both reduce
to the liquid-only Fanning term, and at quality one both reduce to the vapour-only term**,
the gravitational endpoints are exactly `rho * 9.81`, and the average is
direction-symmetric because the class takes the absolute value of the Simpson sum over the
span. A zero flux answers zero for every flow term and leaves the gravitational gradient.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar TwoPhasePressureDropProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TwoPhasePressureDropProbe \
  > captures/two_phase_pressure_drop_probe.tsv
```

## The fouling model

`fouling_model_probe.tsv` drives `FoulingModel` on its three model types: the fixed
resistance, the Kern-Seaton asymptotic approach, and the Ebert-Panchal threshold model with
its analytical resistance, rate, threshold temperature and threshold velocity. Every row
states its operating conditions, so a row is a state a caller can rebuild. **The threshold
temperature answers `Double.MAX_VALUE` when the target rate exceeds the deposition rate at
zero fouling**, and the threshold velocity is the class's 50-step binary search over
`[0.1, 10]` m/s, stopping at an endpoint unless the asymptote crosses the fixed resistance
inside the bracket. The three-hour Euler row pins the stateful `advanceTime` path beside the
analytical one.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar FoulingModelProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar FoulingModelProbe \
  > captures/fouling_model_probe.tsv
```

## The tube-insert enhancement

`tube_insert_probe.tsv` drives `TubeInsertModel` on its four insert types: the plain tube,
the twisted tape, the wire matrix and the coiled wire, across each regime boundary and the
twist-ratio clamp, with `applyEnhancement` applied to a 1000 W/(m2 K) and 5000 Pa plain
state. **The twisted tape's blockage factor cancels the tape thickness** (`t/(t/0.05)` is
`0.05` for any non-zero thickness), and **the coiled wire's pitch cancels against itself**,
so both parameters are carried and unread; the laminar branches read neither Reynolds nor
Prandtl number.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar TubeInsertProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TubeInsertProbe \
  > captures/tube_insert_probe.tsv
```

## The TEMA standard

`tema_standard_probe.tsv` drives `TEMAStandard`: five common and two custom configurations across
the three construction classes, every tube size, pitch pattern and baffle type, all eight
`recommendConfiguration` branches, the tube-count estimate at one, two and four passes on one
geometry, and the unsupported span across the diameter bands and the three material factors.
**The class speaks millimetres in every static method**, the tube count is an `int`
truncation, and a material name is matched by upper-cased substring (`STAINLESS` or `SS`,
`COPPER` or `CU`, `TITANIUM` or `TI`). A designation not in the common table - `AEW`, which
the recommendation itself can return - makes `getConfiguration` answer null, so the probe
builds `AJW` instead.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar TemaStandardProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TemaStandardProbe \
  > captures/tema_standard_probe.tsv
```

## The exchanger's zone-by-zone rating

`zone_analysis_probe.tsv` drives `ThermalDesignCalculator.calculateZones` on the documented
desuperheating example, a three-zone desuperheating/condensing/subcooling case, the same case
under Bell-Delaware with two sealing pairs and with a 1 mm inner deposit, the degenerate zone
properties the permissive path does not answer, a zero and a negative LMTD, empty and null
arrays, and the base state before, during and after the loop. **Each zone overrides only the
eight transport properties** (density, viscosity, cp and conductivity on both sides), runs the
full permissive `calculate()` and restores them; mass flows, fouling, deposit, method and
geometry are the base's. The required area is `dutyFraction * totalDuty / (U * lmtd)`, zero
when either denominator is non-positive.

**The loop restores properties, not results**: after `calculateZones` the result fields still
hold the last zone's answer, and a fresh `calculate()` on the base reproduces its pre-loop U
(`340.717857335297` both times) - which is the row that proves the restore. **A zero
viscosity, conductivity or density is not refused by the permissive path**: the tube-side HTC
comes back `32.08`, `NaN` and `32.08` respectively while U stays `24.29`, and the zero-density
row carries an infinite velocity and a `NaN` pressure drop. The port refuses these states;
the capture marks them as the class's own unanswered answers. The strict entry point throws
for all eight refusal states, and the messages are in the `strict_refusals.*` keys.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ZoneAnalysisProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ZoneAnalysisProbe \
  > captures/zone_analysis_probe.tsv
```

## The exchanger's incremental zone analysis

`incremental_zone_analysis_probe.tsv` drives `IncrementalZoneAnalysis` - the HTRI-style
incremental rating, not `calculateZones` - on one liquid zone, a liquid/vapour pair, the
condensing/evaporating/vapour cycle, a `TWO_PHASE` tube regime, the three LMTD branches, a
single-point quality range, zero flow, no zones, the constructor's target counts and the
zone-count baffle scaling. **The tube side dispatches on the regime**: `CONDENSING` uses
Shah's liquid-only coefficient and its average, `EVAPORATING` uses Gungor-Winterton with a
heat flux of `duty/(tube_count*pi*tube_id*tube_length/zones)`, and every other regime -
**including `TWO_PHASE`** - falls through to the single-phase Gnielinski/laminar path. The
shell side is always Kern and ignores its phase regime. The tube drop is Friedel for the two
two-phase regimes and Fanning otherwise; the shell drop's baffle count is
`max(1, round(L/S/N))`, which is why it rises with the zone count while the summed tube drop
does not.

**The class never subdivides.** The constructor clamps `targetZoneCount` to at least three and
stores it, but `calculate()` reads `zones.size()`; the probe pins identical results at 3, 20
and 100. A zero tube flow is not refused: the laminar branch answers `32.08` W/(m**2 K) and
U `24.59`. With no zones the minimum approach is `Double.MAX_VALUE` and every total is zero.
The LMTD falls back to `max(|dt1|,|dt2|)` when either endpoint difference is non-positive,
and to the arithmetic mean when the two differ by less than 0.01 K.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar IncrementalZoneAnalysisProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar IncrementalZoneAnalysisProbe \
  > captures/incremental_zone_analysis_probe.tsv
```

## The shell-and-tube design calculator

`shell_and_tube_design_probe.tsv` drives `ShellAndTubeDesignCalculator` on its defaults, every
rear-head clearance branch, the standard-size table's ends, all five tube sizes, the three
pressure levels, the allowable-stress derating boundaries, five material pairs, the NACE
threshold and both compliance flags, joint efficiencies and nozzle sizes, and the optional
thermal and vibration block on both shell-side methods and with one side only. It also pins
two calls on one instance and the four refusals.

**The material table is the H2 design database**, and a failed lookup is silent: the class
leaves `shell.material` at `Carbon Steel SA-516-70`. Every row here printed an `ASME-II-A`
specification, so the database initialized; a row printing a `Carbon Steel ...` string is a
failed lookup and is not usable as a case. The warning in that case is that the jar's CSV
load did not run; a Maven classpath build is the fallback.

**Two upstream defects are pinned.** The NACE test is `"Yes".equalsIgnoreCase(csv)` against a
column that holds `true`/`false`, so **every grade reads not compliant** - the stainless row's
two issue strings fire as readily as the carbon row's. And the price test is
`contains("STAINLESS")` against `"ASME-II-A SA-..."`, so **every grade prices as carbon steel**
at 1.5 USD/kg; `carbon_carbon` and `carbon_ss` therefore have identical costs, and the
5 USD/kg branch is unreachable. The calculator's other quirks are in the capture too: the
shell minimum wall is the TEMA *tube*-wall minimum, the weight uses a separate tubesheet
estimate rather than the reported UHX thickness, and `calculate()` twice duplicates
`appliedStandards`.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ShellAndTubeDesignProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ShellAndTubeDesignProbe \
  > captures/shell_and_tube_design_probe.tsv
```

## The heat exchanger's mechanical design

`process_heat_exchanger_mechanical_design.tsv` is `HeatExchangerMechanicalDesign.calcDesign`'s
two-stream branch: the four stream temperatures give the LMTD and approach, `getUAvalue()` is
the starting UA, and the five candidate types give their areas at their own typical
coefficients. The pinned rows set the two outlets to the **reference state** - the pin, and
the other side at the duty's enthalpy from a fresh flash - because `runSpecifiedStream`'s own
clone-and-flash lands its enthalpy elsewhere; the class's `duty` field stays zero there,
which is what the estimate reads.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heat_exchanger_mechanical \
  > captures/process_heat_exchanger_mechanical_design.tsv
```

## The heat exchanger's transient step

`process_heat_exchanger_transient.tsv` is `HeatExchanger.runTransient`'s enabled branch, one
step at a time: a forward-Euler wall energy balance, optional per-side CSTR holdup
temperatures, and a `PHflash` of each side. The class reads `inStream[0]` as the **shell** and
`inStream[1]` as the **tube** - the reverse of the rating's stream 0 - and the capture prints
the private CSTR temperatures by reflection because they have no getters. **The outlet enthalpy
shift is applied as a power where a joule belongs** (`h_out = h_in - q`, not `q*dt`), so the
`dt_quirk_*` rows print identical outlets at `dt = 0`, `0.5` and `1` while the wall moves by
`dt`; the `wall_upstream_1000kg_*` rows are the upstream test's own flow, where that shift is
about `-17` kJ/mol and is evidence rather than a case. The three gate rows pin the fallback to
`Heater.runTransient` (the steady run), and the last rows are uncased evidence: a zero-flow
side answers, a two-phase side answers, and `calculateSteadyState=false` throws a
`NullPointerException` because `Heater.runTransient` reads its single-stream `outStream`.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heat_exchanger_transient \
  > captures/process_heat_exchanger_transient.tsv
```

## The cooler's dynamic temperature control

`process_cooler_transient.tsv` is `Cooler.runTransient`'s configured branch: a manual
controller's requested opening moves the valve by a first-order actuator, an NTU scaled by
opening and inverse mass flow gives the equilibrium outlet, and a second first-order lag moves
the outlet. The first rows pin the gate (no configuration is the steady run) and the design
point's equilibrium; the manual rows pin the actuator and the thermal lag, the two carried
steps pin the state contract, and the same-UUID row is evidence of the class's per-step cache,
which a one-step id keeps outside. `cooler_invalid_design` is the class's own refusal.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe cooler_transient \
  > captures/process_cooler_transient.tsv
```

## The transient drift-flux pipe

`transient_pipe.tsv` is `TransientPipe.run`'s isothermal march on a 100 m, 100 mm, five-cell
SRK methane/n-butane line at 50 bar and 300 K. The two cases are the same line with a
constant-flow inlet and with the inlet closed, both against 40 bar at the outlet for 1 s.
The rows print the inlet stream's flashed phase state and overall density, the five result
profiles, the allocated pressure-history matrix (the initial row and the ten-step row), the
step and time counters, the class's mass inventory, and the final per-section primitive
state. The section rows are after `updateOutletStream`, whose constant-flow branch rewrites
the outlet section's phase velocities; the `profile` rows are the getters' stored values and
are the case's expected values.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar TransientPipeProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TransientPipeProbe > captures/transient_pipe.tsv
```

## The compressor's no-chart modes

Three captures on `CompressorDepositTest`'s machine: the polytropic branch, the
compression-ratio and fixed-power modes, and the deposit model with its run-time effect.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe compressor_polytropic \
  > captures/process_compressor_polytropic.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe compressor_modes \
  > captures/process_compressor_modes.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe compressor_deposit \
  > captures/process_compressor_deposit.tsv
```

`compressor_polytropic` prints the class's own densities and enthalpies beside its reported
outlet, and **those do not reproduce that outlet on PR**: the formula on the printed numbers
gives `0.2-0.44%` less enthalpy than the class reports, because its in-place isentropic state
differs from a fresh `PSflash`. `compressor_modes` is `setCompressionRatio`,
`setMaxOutletPressure` and `setPower`; `compressor_deposit` is the mass-to-multiplier mapping,
the class's `0.77` inverse row, and the clean-versus-fouled machine.

**`ProcessProbe absorber_efficiency` is the absorber's Murphree override, and NeqSim's own solve
does not converge with it.** It runs the lean-oil absorber at `0.6` column-wide and at `1.0` with
methane overridden to `0.6`: **both take the 80-iteration cap**, reporting `FAILED` and
`FALLBACK_PRODUCTS` with temperature residuals of `3.25` and `22.66` K - where the same state with
no correction converges in 17 passes at `9.4e-5` and `RIGOROUS_CONVERGED`. So the correction is
what breaks it, and this capture is **evidence of a divergence rather than an oracle for a state**.
What it does pin to its own numbers is the resolution the override reads, printed per stage as
`tray_murphree_efficiency=` and `component_murphree_efficiency=`.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe absorber_efficiency \
  > captures/process_absorber_efficiency.tsv
```

**`ProcessProbe column_tear` is the coordinated tear, and NeqSim does not converge it.** The
column carries a side-draw flow specification *and* a pumparound, which puts it on
`solveWithColumnTearVariables`' outer loop over every active tear variable rather than either of
its two fast paths. **Neither row converges, and the pair is a thousand times worse**: the side
draw alone ends at a residual of `4.4e-4` after 30 iterations with **18 of 30 candidates
rejected**, and with the pumparound beside it at `0.447` with an **empty candidate history** - so
the specification's search never runs and the loop is not the fast path with one more variable.
This capture is the *measurement* behind this port's refusal to carry the pair, not an oracle for
a state.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe column_tear \
  > captures/process_column_tear.tsv
```

**`ProcessProbe column_divergence` is the Murphree divergence instrument.** It runs the same
binary column at `0.6` and `0.85` and prints two things `process_column.tsv` does not carry: the
class's per-pass `getConvergenceHistory()`, and per tray the *flashed* system's two phase
compositions beside the vapour the tray hands up with its phase count and phase-0 type. Without
those, the `7` K between the two implementations on tray 3 is a number with no reading attached.
`0.6` is the control: this port reproduces that row to `1e-4` K, so installing its endpoint and
running one pass of the port's map must move no tray - and it does not.

**`ProcessProbe column_efficiency` measures the per-stage efficiency rule.** It runs the
Murphree binary column three times: at `0.6` column-wide, at `0.6` with stage 3 overridden to
`0.85` through `setMurphreeEfficiency(3, 0.85)`, and at `0.6` with the same override spelled as
the array `setMurphreeEfficiencies` takes with `NaN` everywhere else. **The second and third
blocks are identical apart from their label**, which is what makes `NaN` the fall-through
`getEffectiveMurphreeEfficiency` documents rather than an absence. Each override block carries a
`tray_murphree_efficiency=` line, which is the class's *resolved* vector over all six stages -
and the first block has none, because it has no override to resolve.

**`ProcessProbe column_solvers` takes a solver's name after the subcommand** to run one
strategy alone, which is how a slow rung is measured without paying for the others. The
capture is the whole ladder: the binary column under all ten of `ColumnSolverFactory`'s
strategies and the deethanizer under `NAPHTALI_SANDHOLM`, which is the only one that converges
it. Two of the ten are left out of the deethanizer rows on purpose, and the probe says which:
`MESH_RESIDUAL` takes 594 s for the pair and `AUTO` had not returned after 900 s.

**`ProcessProbe packed_column` is the equilibrium packed column, and it prints the report's
inputs as well as its outputs.** Sixteen rows: eleven stage-count rows, where the height's
`ceil(h / 0.5)` rule and its two-tray floor are visible, and five solved ones. **Every solved row
prints, per tray, the four properties `ColumnInternalsDesigner.getTrayProperties` reads** - the
vapour's and the liquid's density, the liquid's viscosity, and the interphase surface tension -
plus the calculator's own verdicts beside the column's.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe packed_column \
  > captures/process_packed_column.tsv
```

**Four things those keys pin, and each was unread before.** `isDesignOk()`, `isWettingOk()` and
the column's `isHydraulicsOk()` are three predicates that all read as "the hydraulics are fine",
and on these rows **all three are false**, so the row alone cannot tell them apart - which is
what makes publishing one under another's name a way to reproduce every row while answering a
different question. `getPressureDropPerMeter()` beside the column's `getPackingPressureDrop()`
settles a name that does not say which it is: on the 2.3 m row they are `0.08962289003108304` and
`0.20613264707149095`, **a ratio of exactly the bed height**, so the column's is the total.
`resolved_packing` and `resolved_packing_factor` (`Pall-Ring-50`, `66.0`) and
`calculated_diameter_m` (`0.3`) are the geometry and the sized diameter the report used.

**And `interphase_surface_tension_N_per_m` is `0.0` on every tray**, which is the measurement
behind the surface tension the report takes: `getTrayProperties` asks
`fluid.getInterphaseProperties().getSurfaceTension(0, 1)` and answers its own `0.02` fallback when
that is not finite and positive. So the route is the fallback, shown at the call rather than
inferred from the wetted area - and it is a **hydrocarbon** pair here, not the gas-and-aqueous one
the rate-based column's `estimateSurfaceTension` meets, so the `0.0` is not specific to water.

**`PackingProbe` drives `PackingHydraulicsCalculator` directly, on states of its own.** The
equilibrium packed column's capture prints the calculator's *outputs* and not the inputs it
reads - the two mass flows, the four transport properties, the two diffusivities and the
packing geometry - so this probe states them and prints both sides.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PackingProbe > captures/packing_probe.tsv
```

**`PackingProbe size` is the second capture it writes, and the one the sizing path needs.** The
four rows above *set* a diameter, and `PackedColumn`'s own capture reaches sizing only through a
solved middle tray, so `sizeColumnDiameter` - the trial flood at **1.0 m**, the design velocity
from `designFloodFraction`, the area from the vapour's volumetric flow, and the round up to the
class's standard-diameter table - was measured by nothing. Five states: the absorber, structured
packing, a high liquid load, a light load that reaches the table's **0.3 m floor**, and the
absorber again at a `0.5` flood fraction. **That last pair is the measurement of the one claim** -
the flood fraction moves the sized diameter from `0.3` to `0.4` m and leaves the calculation
untouched - and **the light and high-liquid rows share a flooding velocity to the last digit**,
which is the Eckert fit's `FLV` clamped at its ceiling of `5` on both.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PackingProbe size \
  > captures/packing_sizing_probe.tsv
```

**`TrayHydraulicsProbe` drives `TrayHydraulicsCalculator` directly, on states of its own.** This is
the tray hydraulics of `distillation_column`, `absorption_column` and `stripping_column`, and **none
of their captures holds its output**: all three declare `max_allowable_gas_load_factor` and refuse it
rather than reading it, and `getFsFactor()` is the quantity that would answer it. So this probe states
the geometry and the load and prints both sides - sixteen inputs, twenty-four answers and one
**sizing** - which is what makes the port's case set an oracle rather than a self-consistency
check.

**The twenty-fifth line is `sized_column_diameter_m`, and it is printed last because it is the
one call that changes the object it is read from**: `sizeColumnDiameter` writes the trial `1.0` m
into `columnDiameter`, re-derives the areas and the flooding velocity there, and leaves the sized
value behind - so every line above a row is read at the diameter that row stated. The eight
answers are `0.8`, `0.8`, `0.9`, `1.1`, `0.5`, `0.5`, `0.8` and `1.4` m, **every one of them an
entry of the class's own thirty-one-size table**: the two `0.5`s are the two low-vapour rows and
the two `0.8`s include the stated-weir row, because a stated weir length moves nothing. The spec
declares no output for it - it is a companion of `hydraulics.tray_hydraulics` rather than one of
its results - so the two languages hold it in their own tests instead.

Eight states: the class's own defaults, the other two tray types it names (`valve` and `bubble-cap`)
at that same state, a load above flood and a load where weeping trips, the weeping state again on a
`valve` tray, a stated weir length where the class's own is `-1.0`, and a wider column so the areas
are not all one diameter's.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TrayHydraulicsProbe > captures/tray_hydraulics_probe.tsv
```

**Two behaviours the rows carry that a single state would not show.** A `bubble-cap` tray's minimum
vapour velocity is `0.0`, so `isWeepingOk` can never go false for it and its turndown ratio is `0.0`
at every load - the verdict is the *type's*. And a stated weir length is read back
(`calculated_weir_length_m` answers the stated `0.7` rather than the derived `0.73`) while moving
none of the flood, the pressure drop or the turndown, so the class reads the field and the
arithmetic does not.

**`ProcessProbe capacity` is the two capacity-limit families, on solved columns.**
`DistillationColumn` computes `Fs = u·sqrt(rho_g)` over the **total** cross-section against
`maxAllowableFsFactor` (`2.5`), with a utilization, a within-limit verdict and a minimum-diameter
inverse; `AbsorptionColumn` adds the Souders-Brown `Ks = u·sqrt(rho_g/(rho_l - rho_g))` against
`maxAllowableGasLoadFactor` (`0.15`) and overrides the Fs limit to `3.0`. **No capture in this
directory measured either family before**: `distillation_column`, `absorption_column` and
`stripping_column` all declare `max_allowable_gas_load_factor` and refuse it rather than reading
it, and the Fs family is declared nowhere.

Seventeen rows: the port's own `binary_methane_butane_4_stages` at three diameters and two stated Fs
limits, the lean-oil absorber and the hydrocarbon stripper, three stated limits on the absorber,
three rows whose *outlet* is reflashed - because the outlet is what both families read - and three
on a solved `PackedColumn`, whose two diameters are not one.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe capacity > captures/process_column_capacity.tsv
```

**Five things the rows carry that one row would not.** `getPhase(0)` of an outlet is not the phase
a reader expects: on the solved absorber the **liquid** outlet is two-phase and its phase 0 is the
*gas* it carries (`11.576297622897625` against the system's `645.1739799825267`), so `rho_l - rho_g`
is `0.30`, the class's `10.0` floor is met and its `DEFAULT_LIQUID_DENSITY = 1000.0` is substituted
on the ordinary row. The reflashed-to-one-liquid row is the control: `K` is
`0.00826846105398939` against the fallback's `0.006694885232955643`, a factor of `1.235`, so the
substitution and not the field is what the answer rests on - and reflashing the same outlet to a
*gas* reproduces the fallback row to the last digit. Second, the two families read different
densities, which the two-phase gas-out row separates: the Fs family takes the system's
`15.34351809893286` and the K family phase 0's `14.4273646532561`. Third, `getFlowRate("m3/sec")`
is `n·M/rho` on every row - `_mass_over_density_m3_per_s` equals `_volumetric_flow_m3_per_s` to the
last digit - which is the identity the port spells a volumetric flow with. And fourth, both
verdicts are in the capture: `fs_factor_within_design_limit=false` at a stated `0.01` and
`gas_load_factor_within_design_limit=false` at a stated `0.005`.

**And the stripper row is what settles which vapour that is.** `getLiquidOutStream` answers a
stream carrying the *tray's* two-phase system, so its phase 0 is the vapour that tray leaves with -
`9.221459471348782` against the gas outlet's `11.267630874486859` on `hydrocarbon_stripper`, a
*negative* difference the class's `10.0` floor turns into the substitution. The liquid product's
own density would answer `0.0011870273688000244` against the class's `0.0009402581113639056`: a
port that read the product is exact on the absorber row and 26 per cent out on the stripper's,
which is why one row cannot settle it and two can.

The three minimum diameters are invariant under the diameter they are compared against
(`0.09032514302269502` on all three binary rows), since they are functions of the flow, the
density and the limit alone.

**A `PackedColumn` has two diameters and the Fs family reads only one of them.**
`setColumnDiameter` writes the class's own `columnDiameter`; `calcPackingHydraulics` *ends* by
writing the inherited `internalDiameter` from it, or from the designer's `getRequiredDiameter` when
it is not stated - so an unstated packed column carries `0.3` m, the diameter the sizing resolved,
and `fs_factor=0.22662865172417535` is measured against that and not against a caller's number. The
stated `0.5` row reads back `0.5` and moves the factor to `0.08158631462070312`, which is the
*distillation* column's own `diameter_0_5` row exactly: the packing's height is what makes that
column's stage count, and the capacity family is indifferent to the packing. Both packed rows also
read `max_allowable_fs_factor=2.5`, so `PackedColumn` overrides neither default.

**A single phase carries the feed's root, and none of these rows is such a state.** The flash's
negative-flash branch reports the *trial* composition's root for an `all_vapour`/`all_liquid`
answer - 95.79 kg/m3 against the feed's 36.69 at 95/5 methane/ethane, 50 bar and 303 K - and the
columns' capacity family now reads the feed's, as NeqSim's `getPhase(0)` does. Every row here is
two-phase (where the two roots agree) or a stable single phase whose flash root is already the
feed's, so no captured number moves. The negative-flash state is pinned by
`process_separator_capacity_assessment.tsv`'s `36.692464746744186` and by the two unit tests that
mount it.

**`ProcessProbe designer` is `ColumnInternalsDesigner`'s trayed half - the class the tray
calculator is driven *by*.** It walks the column's trays, picks the **controlling** one by the
largest vapour mass flow, sizes a diameter off that one and runs a calculator per tray at the
diameter it resolved, summing them. **No capture in this directory held it before**: it is the
class `DistillationColumn.updatePressureProfileFromHydraulics` builds inside its tear loop, and
`hydraulics.tray_hydraulics` is its arithmetic rather than its report.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe designer > captures/process_internals_designer.tsv
```

Seven rows: the binary column at the designer's own defaults, at the other two tray types, at a
stated `columnDiameterOverride`, at a looser flood fraction, and at a different geometry - then
the lean-oil absorber, which is the no-ends case.

**Four things the rows carry.** `getTrays()` **includes the ends**: the binary column's four
stages walk as six trays and the absorber's five as five, so a port that read the middle trays
would miss the reboiler and the condenser. **The controlling tray's calculator is discarded** -
it exists only to size the diameter - and it is built **without a relative volatility** while
every tray in the summation loop carries one, so the sizing branch runs at the class's own
default `2.0` on a state whose trays read `9.25` and `20.0`. **The relative volatility is a
spread and not a K-value**: `getTrayProperties` takes `getPhase(0)`'s mole fraction over the
liquid phase's for every component, divides the largest ratio by the smallest and **caps the
result at `20.0`**, which two of the binary column's six trays reach. And `design_ok` is false on
all seven rows while the sized diameter is `0.5` m on every binary row - the standard-diameter
table's granularity, which a stated `0.5` override reproduces to the last digit.

**`ProcessProbe coupling` is the pressure-drop coupling, and it refutes the premise it was built
to test.** `setHydraulicPressureDropCouplingEnabled(true)` makes `updatePressureProfileFromHydraulics`
run inside `updateColumnTearVariables`: it builds a designer at the stated internals type, takes
its `getTotalPressureDrop`, and rewrites one end so the *difference* between the two equals that
drop - `bottomTrayPressure = topTrayPressure + drop/1e5` where the top is positive,
`topTrayPressure = max(1e-6, bottomTrayPressure - drop/1e5)` otherwise - then rebuilds the
profile. Six rows: the captured binary column with the coupling off and on, on at a looser tear
tolerance and under another internals type, and the lean-oil absorber with it off and on.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe coupling > captures/process_hydraulic_coupling.tsv
```

**The flag does not gate the coupling alone.** `hasActiveColumnTearVariables` is
`!sideDrawSpecifications.isEmpty() || !pumparounds.isEmpty() || hydraulicPressureDropCouplingEnabled`,
so **turning the coupling on is what puts the column on `solveWithColumnTearVariables`** - the
coordinated loop `process_column_tear.tsv` measured as not converging on a side-draw flow
specification and a pumparound, which is why this capture was written before anything was ported.

**It converges on every row, and that is the finding.** `binary_coupling_on` reaches
`RIGOROUS_CONVERGED` in **2 tear iterations with 0 rejected candidates and 0 rollbacks**, a tear
residual of `7.564364502033816E-7`, and the same for the valve type, a looser tolerance and the
absorber (`2`, `51` inner iterations, residual `3.285096581696264E-7`). So this tear is **not**
the coordinated one of the side-draw row: that one searches a *candidate list* over several
coupled variables and rejects 18 of 30, while this one is a single scalar - the end pressure -
updated by a contraction, so two passes suffice.

**And it reproduces `applyHydraulicPressureDrop`'s own arithmetic to the last digit**: the
binary column's stated `20.0` bara becomes `19.017815747452257`, which is `19.0` plus the
`1781.574745225591` Pa the designer summed over `1e5`. The inner-iteration count is the sum over
the loop's three solves - `15 + 22 + 22 = 59` - which is what makes the tear's two iterations
visible in the sweep count rather than in the answer.

**`ProcessProbe mechanical` is `DistillationColumnMechanicalDesign`, and it found one defect
upstream.** `calcDesign` reads **tray 0** and nothing else - the vapour outlet's molar flow and
its fluid's density and molar mass, then the liquid outlet's - and from those sizes the diameter,
the height and the wall thickness. Four rows: the binary column this port already reproduces, the
same column at a stated `2.0` m diameter override, the same column with a `valve` tray, and the
lean-oil absorber. **No capture in this directory held the class**, which is 1,348 lines with a
public surface of forty-odd getters.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe mechanical > captures/process_column_mechanical_design.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe reactor_mechanical \
  > captures/process_reactor_mechanical_design.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe gibbs_algorithms \
  > captures/process_gibbs_algorithms.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe valve_sizing \
  > captures/process_valve_sizing.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe valve_standards \
  > captures/process_valve_standards.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe filter_models \
  > captures/process_filter_models.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe filter_loading \
  > captures/process_filter_loading.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe filter_dynamic \
  > captures/process_filter_dynamic.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe filter_mechanical_design \
  > captures/process_filter_mechanical_design.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heater_instruments \
  > captures/process_heater_instruments.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heater_electrical \
  > captures/process_heater_electrical.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heater_vfd \
  > captures/process_heater_vfd.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heater_utility \
  > captures/process_heater_utility.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heater_mechanical \
  > captures/process_heater_mechanical_design.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pipe_modes \
  > captures/process_pipe_modes.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe compressor_curve \
  > captures/process_compressor_curve.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe compressor_map_lookup \
  > captures/process_compressor_map_lookup.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe compressor_khader \
  > captures/process_compressor_khader.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe compressor_speed_solve \
  > captures/process_compressor_speed_solve.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe expander_steps \
  > captures/process_expander_steps.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe expander_capacity \
  > captures/process_expander_capacity.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe expander_power_modes \
  > captures/process_expander_power_modes.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe expander_chart \
  > captures/process_expander_chart.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe turbo_expander \
  > captures/process_turbo_expander.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe map_turbo_expander \
  > captures/process_map_turbo_expander.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe equilibrium_sound_speed \
  > captures/process_equilibrium_sound_speed.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe anti_surge \
  > captures/process_anti_surge.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe sound_speed \
  > captures/process_sound_speed.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pump_curve \
  > captures/process_pump_curve.tsv
```

**`calcDesign` runs two sizings and publishes the second one's diameter beside the first one's
numbers, and the override row is what makes that a measurement rather than a reading of the
source.** The Souders-Brown pass fixes the diameter, recomputes a flooding factor at it and takes
a weir loading from `0.7 D`; then `calculateContactorCapacity` builds the internals designer,
hands it `resolveRatingDiameter` as an override, and **replaces the diameter with the designer's**
- while the flooding factor and the weir loading keep the value they were computed at. So the
`2.0` m row reports `column_diameter_m=2.0` beside a `flooding_factor` of
`0.029981966003039984` and a `weir_loading` of `4.992709047038033`, **which are the defaults
row's, to the last digit**, while `column_wall_thickness_m` moves to `864.7798742138365`. The
`valve` row moves the Souders-Brown `kFactor` from `0.1` to `0.12` and the designer's internals
type with it, which is one tray type answering in two places.

**Four keys were added to every row so the class's own units are in the capture rather than in
this entry.** The `_m`, `_Pa` and `_W` labels on the block *below* them are the probe's and are
wrong for three of the quantities; `column_wall_thickness_mm`, `total_pressure_drop_bar`,
`tray_pressure_drop_mbar_per_tray` and the two `_kw` keys state the same numbers in the unit each
getter's javadoc gives. **And three keys name what the designer inside `calcDesign` answered**
(`internals_required_diameter_m`, `internals_max_percent_flood`,
`internals_total_pressure_drop_pa`), so the two halves of the call are separable in the record
rather than only in the source.

**The two density reads never ask the fluid to initialise, and on the absorber the liquid one
answers `0.0`.** `getWeirLoading()` is then **`Infinity`** - the volume flow is a mass flow over
that zero - and `getTrayPressureDrop()` collapses to its own `5.0` mbar constant, dropping the
liquid head without a word. **The library's own `ColumnInternalsDesigner.getTrayProperties` reads
the same tray and does call `fluid.initProperties()`**, which is what makes it an omission rather
than a convention. The capture carries both sides: the binary row's `435.74537901070215` against
the absorber's `0.0`, and the same read after one `initProperties()` - `645.1756172849634`, with
`2.664675513235188` and `8.164586402782746` after a second `calcDesign()`. **Filed as
[equinor/neqsim#4140](https://github.com/equinor/neqsim/issues/4140)**, with the minimal
reproduction and the class's own test as its starting point.

**The plan's second item, `AbsorberMechanicalDesign`, is not a port target, and that is measured
rather than assumed.** Its only constructor call site in `src/main` is
`SimpleAbsorber.getMechanicalDesign()` (`SimpleAbsorber.java:383`) - and `SimpleAbsorber extends
Separator`, so driving the class on an `AbsorptionColumn` (a `DistillationColumn`) throws
`ClassCastException` from `PressureVesselDesignStandard.java:36` through
`SeparatorMechanicalDesign.readDesignSpecifications:271`. It is the separator family's sizing for
a machine this port already refuses, which is why `process.absorption_column`'s mechanical design
is the *column's* own design and nothing here has a row for it.

**Three quantities of the same class are *not* defects, and an earlier version of this entry said
they were.** `getTotalPressureDrop()` is in **bar**, `getReboilerDuty()` in **kW** and
`getColumnWallThickness()` in **mm**, each as its javadoc says; the `_Pa`, `_W` and metre labels
beside them in this capture are **the probe's**, and reading them as the class's units is what
produced the false claim. **And the `216.19496855345912` mm wall is the probe's own artefact**:
`DistillationColumn` sets the design pressure from `getEconomicDesignPressure()` before it calls
`calcDesign`, and this row constructs the design directly and so sizes against the base class's
`100.0` bara initialiser - a property of the measurement, not of the class. Both corrections are
in the issue's own "what I am not claiming" section.

**A fifth row is the stripping column's own**, and it is the same class a second time.
`StrippingColumn extends AbsorptionColumn extends DistillationColumn`, so it inherits
`DistillationColumnMechanicalDesign` and overrides no getter of it. The row is built from the same
recipe as `process_absorber.tsv`'s `hydrocarbon_stripper` row - five trays at 12 bara, 150 kg/hr of
stripping gas against 900 kg/hr of rich liquid, both at 70 C, the `1e-4` K gate and direct
substitution - so the two captures describe one state rather than two copies of one. It carries
the same `#4140` read: `tray0_liquid_density_kg_per_m3=0.0`, `weir_loading=Infinity` and
`tray_pressure_drop_Pa=5.0`, which one `initProperties()` moves to `631.6396155323132`,
`3.480252186825798` and `8.098192314185997`. The vessel is `0.5` m by `8.8` m at
`216.19496855345912` mm - the base class's `100.0` bara initialiser, the same artefact the binary
rows carry - with `8` actual trays at the `0.65` efficiency and both duties zero, because a
stripper has no ends.

**`ProcessProbe reactor_mechanical` is `ReactorMechanicalDesign`, which is `GibbsReactor`'s own
vessel.** `GibbsReactor` overrides `getMechanicalDesign()` (`GibbsReactor.java:700`) and lazily
builds it; `PlugFlowReactor` overrides nothing, so its `getMechanicalDesign()` is
`ProcessEquipmentBaseClass`'s, whose `calcDesign()` only reads design specifications and computes
no vessel - **there is nothing there to capture.** The reactor class reads the **inlet** stream of
a `TwoPortInterface` and nothing else: its pressure, temperature, volumetric flow
(`getFlowRate("m3/hr")`) and the fluid's system density (`getDensity("kg/m3")`), then a catalyst
volume from a space velocity, a vessel from a bed fill fraction and a target L/D, an ASME VIII
Div 1 shell and head, an Ergun bed drop and a weight. **No capture in this directory held the
class.**

**The three rows separate every branch that changes an answer.** The defaults row is the ammonia
feed at 300 bara, where `flow/GHSV` floors the catalyst volume at `0.01` m3 and the shell is
`69.85605419136324` mm at a `330.0` bara design pressure. The CSTR row takes the LHSV branch,
which is the only place `reactorType` is read, and its `1.5` 1/hr keeps the vessel **above** the
`0.5` m diameter floor - at every default-GHSV flow the floor answers, and a capture that only
ever reads `0.5` does not measure the cube root: this row reports
`vessel_diameter_m=0.5385511691956425` and `vessel_length_m=2.15420467678257`. The high-pressure
row feeds 1 bara with `maxOperationPressure` stated as `150.0`, so `max(inlet, maxOperation)`
takes the max branch (`165.0` bara design) and its 299 m3/hr over the default `5000` keeps the
GHSV division above the floor on a gas whose density is `0.2767` kg/m3, where the Ergun inertial
term is a third of the answer.

**Two branches cannot answer, and the capture is what makes that a measurement.**

- **The head thickness is always the shell's.** The 2:1 ellipsoidal form divides by
  `2SE - 0.2p` and the shell by `2SE - 1.2p`, so at every positive design pressure the head is
  thinner and `Math.max(head, shell)` reports the shell. `head_thickness_mm` equals
  `shell_thickness_mm` on all three rows, to the last digit.
- **The L/D clamps are unreachable.** The diameter is built at the target `4.0` and the length is
  `4.0 * D`, so the ratio is exactly `4.0` and neither the `2.0` floor nor the `8.0` ceiling can
  fire on any state the class can reach.

**Five configured parameters are setters with no getters.** `ghsv`, `lhsv`,
`catalystBulkDensity`, `catalystParticleDiameter` and `bedVoidFraction` therefore appear as
`requested_` keys - the probe's statement of what it configured, with the class's own
initialisers on the defaults row - and are not a reading of the class. The six that do have
getters are printed as `class_` keys, and `calcDesign`'s own `super.calcDesign()` leaves
`joint_efficiency=1.0` and `corrosion_allowance=0.0` at the pin, which is why those two are class
defaults and not design-standard output.

**`ProcessProbe gibbs_algorithms` is the Gibbs solver's two step controls, on the states
`GibbsReactorAlgorithmTest` solves.** `useArmijoLineSearch` and `useAdaptiveStepSize` are both
`false` by default, so no row of `process_gibbs_reactor.tsv` reaches either; and
**`useAdaptiveStepSize` is named nowhere in this tree's record** - the rules below are its first
statement. Five rows, each printing the whole path rather than the class's own "it converged":
the iteration count, the final error, the outlet, and both diagnostic histories.

**The Armijo row does not backtrack, and printing the step history is how that is known.** The
class's own Armijo test caps the step at its `damping` of `0.01`, and every one of the row's 100
steps is exactly `0.01` - the line search accepts `alpha_max` on every pass. Its baseline
(`fixed_methane_adiabatic`, the same feed, damping and gate with the search off) agrees to `1e-15`
on the whole Gibbs history, which is the class's own assertion made measurable rather than assumed.

**The adaptive pair separates the two branches, and on this state Armijo adds nothing.**
`adaptive_hydrogen` and `armijo_adaptive_hydrogen` carry step histories that differ in the
fifteenth digit: the adaptive limit answers `1.0, 1.0, 0.0193, 0.0247, 0.0127, ...` and the line
search accepts each of them.

**The row that does backtrack is the undamped one.** `armijo_ammonia_undamped` starts from a full
Newton step (`damping = 1.0`) and its history reads `1.0, 1.0, 1.0, 1.0, 1.0, 0.5, ... 0.001953125
... 0.03125, ...` - contractions by `armijoRho = 0.5`, nine of them in one pass. It converges at
the `min_iterations` floor with a final error of `7.0e-16`, **and the class's own
`getMassBalanceConverged()` reports false on the row** - a second stopping flag this port does not
carry, printed so the capture states it.

**Two more rows carry the regularisation and the condition-number diagnostic.**
`regularized_methane` turns `useRegularization` on at the class's `1e10` threshold: its first
condition number is `2.901938724391527e12`, so the augmentation fires - `max(tau,
maxDiag*1e-8)` on the composition block's diagonal, then a re-solve - and the row reaches the
same adiabatic equilibrium the baseline does. `diagnostic_ammonia` leaves the flag off and
records the history anyway.

**The history is the whole run, not the first five passes.** The class's disjunction is
`useRegularization || !conditionNumberHistory.isEmpty() || iteration <= 5`, so once the first
number is recorded every later pass adds one. Every row prints it, and the port's entries agree
with the class's where the trajectories do - `1.192020268e7` against `1.1920202268595556e7` on
the ammonia row's first entry. **The lengths differ where the trajectories do**: the ammonia row
stops at 104 passes against the class's 117, which is the conditioning divergence the baseline
rows already carry.

**`ProcessProbe valve_sizing` is `ControlValveSizing`, the `ValveMechanicalDesign` default.**
`setValveSizingStandard` selects the IEC and multiphase-choke families; a valve that never calls
it runs the default, which is the class `ThrottlingValveSizingStateRegressionTest` exercises. The
rows are that regression state and two others, **re-cased on PR** so the port can rebuild them:
the rich gas (methane/ethane/propane/n-butane `0.1/0.2/0.4/0.3`) at `296.25` K and `1.82925`
bara, methane at `10` bara and water at `14.8` bara. Each row prints what the sizing reads -
volumetric flow, density, `Z`, `gamma`, molar mass - and then drives the three modes: the first
`run` auto-sizes (`calcKv` through `getMechanicalDesign()`), `isCalcPressure` solves the drop
from the trim, and the flow mode states the sized `Kv` and asks `calculateMolarFlow()`.

**Two facts are measured and one divergence is bounded.** The flow mode reproduces the inlet flow
to `1e-17` and the pressure mode returns the stated pressure to `5e-7` bara - the inverse pair is
consistent on the class's own state. **The gas `Kv` agrees to `3e-5` and the liquid to `3e-8`**:
the gas branch reads `gamma`, and the two libraries' heat capacities differ by the divergence the
plug-flow reactor's own test measures, which the choked `Kv` scales as `1/sqrt(Fgamma)`; the
liquid branch reads only the density. The `allow_choked` row is the cap: capping `x` at
`Fgamma xT` raises the rich gas's `Kv` from `607.954` to `873.111`.

**`ProcessProbe valve_standards` is the eight `setValveSizingStandard` alternatives.** The order
is the factory's: the standard is selected first, then the choke diameter and discharge
coefficient (both no-ops on the single-phase classes), and only then a stated `allowChoked`,
because the factory constructs a new method object and resets the flag. The single-phase rows
reuse the rich gas and water states above. **`IEC 60534 full` is the simplified sizing on the
reachable route**: with `D1 = D = 0` it returns before its Reynolds/piping iteration, so its map
carries `Rev = Infinity`, `laminar = false`, and its `Kv` equals `IEC 60534`'s. **The IEC liquid
forward answers `FF = -Infinity` and never chokes**: the sizing passes the system `Z` into the
`Psat` slot and `getPC()` is the unset `0`; its inverse passes the phase pressure as `Psat` and
the phase pseudo-critical pressure as `Pc`, so it does choke and returns `9425` mol/s against the
`26100` inlet. **`prod choke` divides the gas `Kv` by `Cd = 0.85`** and leaves the liquid branch
alone. The two-phase rows are the separator capture's methane/n-butane `0.7/0.3` feed at `20`
bara and `300` K, whose gas and oil phases the probe prints; Sachdeva's `y_c` and the two
regimes are captured at `15` and `5` bara, and the four Gilbert-family correlations ignore the
downstream pressure. **`massFlowRate` is the choke model's own and the `Kv` is derived from it**:
the class's flow method ignores the sized `Kv`, and its pressure method answers `P1 * y_c`. An
all-gas inlet gives `GLR = Infinity` and a `NaN` mass flow (`0 * Infinity`), captured as evidence
rather than a case.

**`ProcessProbe pump_curve` is `PumpChart`, the performance curve, and `Pump.run`'s chart
branch.** The chart rows are fluid-free: the eight-speed table `PumpChartTest` states, read at the
flow and speed its own run reaches, at both edges of the measured reduced-flow range and past
both; the three-point curve in metre and in `kJ/kg`; `PumpDensityCorrectionTest`'s reference
densities; `PumpNPSHCurveTest`'s NPSH table; and `PumpViscosityCorrectionTest`'s Hydraulic
Institute factors at `1`, `50`, `75`, `100` and `500` cSt. **The run rows use PR water, not the
SRK water the class tests build**, because the chart branch multiplies the head by the inlet
density and the port's fluid is PR - a row on SRK water would price the equation of state rather
than the chart. The NPSH-available rows are `PumpNPSHTest`'s water states at `25/60/80` C and its
n-hexane state, and the last row puts the NPSH table on a running pump at `40` m3/hr.

**Two of the class's states are cached rather than pure, and the rows say which.** `getHead`,
`getEfficiency`, `getNPSHRequired` and the density correction are functions of the chart; the
viscosity factors are not - `getFullyCorrectedHead` recomputes them only when the viscosity moved
by more than `0.1` cSt, so a chart that has just been handed `calculateViscosityCorrection`'s
factors keeps them. The `viscosity_*` rows are the seeded factors at the class's own BEP
(`30` m3/hr, `88` m); the `viscosity_run_*` rows use a fresh chart, which recomputes them at its
own best-efficiency point - and that is the state `Pump.run` meets.

**`ProcessProbe filter_models` is `FilterPressureDropModel`'s four branches and the
particle-capture update.** The rows are `FilterTest`'s states re-cased on PR methane at 298.15 K
and 20 bara: `FIXED`, `FLOW_SCALED` at the reference flow and at twice it, `TABULATED` at the
midpoint of a two-point curve, `ERGUN` at one and two thousand kg/hr, and the beta-ratio capture
row. Each prints the actual flow, density and viscosity the class reads beside the calculated
clean drop, the applied drop and both records. **The Ergun rows' viscosity is printed because the
port takes it as an input**: azoth's viscosity dispatch is a separate calculation, and these rows
are the packed-bed arithmetic rather than a second viscosity model.

**`ProcessProbe pipe_modes` is `AdiabaticPipe`'s fittings and `calcFlow`, and
`PipeBeggsAndBrills`.** The rows are `AdiabaticPipeTest`'s 50 km gas state re-cased on PR:
the plain line, the same line with two standard elbows (Crane L/D 30 each, so the effective
length is `50000 + 60 D`), the line asked for 80 bara - where `calcFlow` bisects the flow and
writes it back onto the inlet stream - and the Beggs-and-Brills march at five segments. Each
row prints the effective and equivalent lengths, the drop, the velocity, Reynolds number and
friction factor, and both records.

**`ProcessProbe compressor_curve` is the default `CompressorChart` and `Compressor.run`'s
fixed-speed polytropic branch.** The chart rows are fluid-free: the eight-speed
`CompressorChartTest` table read at five flows and speeds, the `getSpeedValue`/`getFlow`
inverses at stated states, and the surge/stonewall lookups and `getFlowRangeStatus` at
`11683` rpm. The run row re-cases `CompressorCalculationTest.testRun` on PR - its nine-component
gas, the same table in kJ/kg and speed `11918` - and prints the chart head, the polytropic
efficiency and the power beside both records. **The class's own test asserts `1163805.3` J,
`55.404` kJ/kg and `0.43175` on SRK; on PR the same state answers its own numbers**, which is
what the port is held to.

**`ProcessProbe compressor_map_lookup` is the two alternative map lookups.**
`CompressorChartAlternativeMapLookup` reads the measured speed lines directly - a natural cubic
spline along each, averaged over the one or two nearest speeds, with no speed scaling - and its
extrapolating subclass adds linear extrapolation past the flow knots and a head scaled by
`speed / max(s1, s2)`. The rows are a three-speed synthetic table read at exact speeds, between
them and outside them; the base class's flow outside the knots, where it prints the
`OutOfRangeException` its spline throws; and `CompressorChartTest.runCurveTest`'s machine on PR
with each class, which the two differ on (`155.99` against `158.26` bara). **The pinned jar's
source scales the blended head and the working tree's does not**; the rows are the jar's, which
is the oracle.

**`ProcessProbe compressor_khader` is `CompressorChartKhader2015`.** The map is fitted in the
*reference* fluid's phase sound speed - a default methane/ethane/propane mix rescaled to the
chart conditions' 20 g/mol - and read in the *process* fluid's system value; both are printed.
`setCurves` also stores a second corrected-flow column for the efficiency **without** the
`3600` the head's has, and the getters never read it: both interpolate against the head's
corrected flow, which is why the port carries one axis. The rows re-case
`CompressorChartKhader2015Test` on PR - the nine-component gas at 24 C, 48 bara, 3 MSm3/day and
speed 10000, then the test's own reference-like three-component gas. **The three-component
row's machine run is not cased**: its outlet lands on a state where our `PHflash` refuses
(`SolverNotConverged`, residual `0.193`) while the class converges, so the capture prints it as
a finding; the chart read itself matches the class to `1e-5` in both rows.

**`ProcessProbe compressor_speed_solve` is `Compressor.run`'s `solveSpeed` branch.** The
state is `CompressorChartTest.runCurveTestMaxMinSpeed`'s - the PR seven-component gas at
75.73 bara and 29.96 C, 559401.4 kg/hr, the fan-law chart's 7000-10500 rpm lines, its surge
curve and a control factor of 1.0, with anti-surge inactive. The rows are five successive
runs on one machine, so each starting speed is the previous run's answer: a 240 bara target
reaches `10992.86` rpm **above the map's ceiling**, because `limit_speed` is off; with the
limit on the same target pegs at `10500` and reports the chart's `215.4439` bara; a 100 bara
target pegs at the `7000` floor with `106.1631` bara; from 15000 rpm and the limit off the
Newton passes below the floor and reaches 100 bara at `6669.27` rpm; and a 90 bara target
with no floor finds `6064.93` rpm, below the map's measured lines, by the fan law's reduced
extrapolation. **The pinned test's fourth block is stale against the jar**: it asserts
`106.16307446` bara and `7000` rpm after `setSpeed(15000)`, which are the third block's
numbers, while the jar reaches its stated 100 bara at `6669.27` rpm. The capture is the jar's.

**`ProcessProbe expander_steps` is `Expander.run`'s stepped polytropic branch.** The class's
own `ExpanderPolytropicStepsTest` is a *relative* oracle - five steps against forty, to `0.1` K
and `0.5 %` - so the capture supplies the absolute rows: the 82/10/5/3 methane/ethane/propane/
n-butane gas at 25 C, 90 to 30 bara and 50 000 kg/hr, a polytropic efficiency of `0.80`, at
**five and forty steps**, plus the isentropic row at the same efficiency. The five-step power is
`-999.9` kW and the forty-step `-1003.5` kW, `0.354 %` apart, inside the class's own band.

**`ProcessProbe expander_chart` is `ExpanderChartKhader`.** The rows are
`TurboExpanderEnhancementsTest`'s 2-D table - IGV `{0.6, 1.0}`, U/C `0.5..0.9`, the efficiency
and head rows - read at the exact nodes, the IGV midpoint, and both U/C extrapolation ends; the
optimum U/C; and the head round-trip with no reference fluid (`37.0` kJ/kg at the design node).
The second block gives the reference fluid and a CO2-rich fluid the composition-aware row needs:
**the class's cached reference sound speed is the *phase* value (`415.42` m/s) while its
`getStageHeadDrop` reads `SystemInterface.getSoundSpeed()`, which is twice that** (`830.84`),
so the capture prints both. The chart's own surface now reads them from
`eos.sound_speed` - the reference fluid's PR phase value in place of the class's SRK one - and
the `830.84` is recorded as the unflashed doubling, which a flashed system does not report.

**`ProcessProbe turbo_expander` is `TurboExpanderCompressor`.** The rows are
`TurboExpanderCompressorTest`'s reference state re-cased on PR - the nine-component gas at
456 000 kg/hr, 60.95 bara and -23 C into the expander, 423 448 kg/hr at 42 bara and 17 C into
the compressor, with the test's UC and Q/N curves and design numbers - the same compressor at a
lower expander pressure, `testMassBalance`'s small methane/ethane pair, and
`testOutletTemperatureSpecConsistency`'s inverse, where the forward outlet temperature is
stated back and the design efficiency returns at `0.8800000059`. The last row is
`TurboExpanderEnhancementsTest`'s map-and-IGV-penalty state: the chart attached, the IGV held at
`1.0`, and the `{0.4, 1.0} -> {0.85, 0.90}` penalty, which moves the efficiency from `0.85720`
to `0.76261`. Each row prints the solved speed, both powers, both efficiencies, the polytropic
head, UC/QN, the IGV opening and both outlet records; `getMassBalance` is exactly zero on both
sides.

**`ProcessProbe map_turbo_expander` is `MapTurboExpanderCompressor`, the second shaft.** The
nine-component gas at 60 bara and 25 C expands to 30 bara at `0.85`, and the same fluid at
48 bara and 20 C is compressed on the Khader map at a 0.9 m impeller and chart conditions
25 C/50 bara/20 g/mol, with a `0.98` mechanical efficiency. **The balanced row bisects over the
map's own measured speeds**, 8200 to 12913 rpm, to `1e-3` rpm: it settles at `10418.06` rpm with
both powers at `1.6387` MW and a residual of `-0.10` W, which is the bisection's tolerance and
not zero. The specified row runs the compressor on its isentropic route to 58 bara at `0.78` and
stops at the class's default 3000 rpm, reporting `0.7705` MW consumed against `1.6387` MW
available - the residual is a read-out, not a solve. **The turndown row is the pegged one**: the
expander at 31 bara leaves only `90.8` kW on the shaft, less than the slowest map line draws, so
the speed is clamped at 8200 rpm, the status is `UNDER_POWER_SURGE` and the class's own
`feasible` is false. The row prints both outlet records, the shaft speed, the available and
consumed powers, the residual and the class's `ShaftMode`/`OperatingStatus` enums.

**`ProcessProbe anti_surge` is the compressor's surge surface.** Three blocks: the
`SafeSplineSurgeCurveTest.testSurgeCurve10250` table read at the points that test asserts
(`9321.84` at head 130, `0` at 190, `11941.98` at 10, the head round trip and the monotonic
pair); the eight-speed chart's own `generateSurgeCurve` / `generateStoneWallCurve` read at three
heads and at speed 11683; and three `Compressor.run` states - one read out with a 0.10 control
margin and the surge curve `{2789, 2550, 2500, 2200}` over `{80, 72, 70, 65}` kJ/kg, then the
same machine at 0.30 and 4.00 MSm3/day with `AntiSurge` active and the default 1.05 factor.
**The deep-surge row prints `polytropic_fluid_head` beside `polytropic_head` because they
disagree**: after a recycle the class recomputes the fluid head as the recycled power over the
*restored* flow, which inflates it by `1 + fraction` (`680.5` against `67.6` kJ/kg), and every
read-out is evaluated at the inflated number. Its discharge pressure is the one number the case
does not record: it belongs to a pass whose head the run does not report.

**`ProcessProbe equilibrium_sound_speed` is `EquilibriumSoundSpeed`, the HEM derivative.** The
rows are `EquilibriumSoundSpeedTest`'s states re-cased on PR, with volume correction left at its
default (the test disables it; azoth's PR carries the Peneloux shift, so the capture is only
comparable on one convention): dense CO2 at 298.15 K and 150 bara, where the equilibrium speed
and the frozen phase value coincide at `456.226` m/s; nitrogen at 350 K and 100 Pa, the ideal-gas
limit; the CO2 feed's isentrope at 40 bara, two-phase, where the equilibrium speed `57.082` is a
seventh of the phase value `408.758`; the CO2/2% N2 isentropes at 50, 40 and 20 bara and the
CO2/2% H2 one at 40 bara, each built by the test's wide temperature bracket; and the same 40 bara
state at relative steps `2e-4`, `2e-3` and `0.01`. **The phase-entry row is a finding and is not
cased**: at 46.5 bara and `284.3849043789973` K the state sits on the saturation line, and the
class's flash returns the dense liquid root labelled `GAS` with the liquid entropy, on which it
reports `392.303` m/s and a forward stencil; this library's flash selects the vapour root there,
whose own entropy gives a two-phase isentrope, so the two implementations are answering at
different roots of a degenerate state rather than disagreeing about the arithmetic.

**`ProcessProbe sound_speed` is the cubic's isentropic speed.** `PhaseEos.getSoundSpeed` is
`c^2 = -gamma (v^2/M) (dP/dv)_T` with `gamma = cp/cv`, and its two derivatives are closed forms
of the Helmholtz residual; the rows print the phase value, the beta-weighted system value,
`Cp`, `Cv`, `Z` and the density for a flashed nine-component gas at two states, a two-phase
methane/n-butane state, liquid propane and a low-pressure gas. **The system value doubles on an
unflashed system** - two phase objects with `beta = 1.0` each - which is where the turbo
capture's `830.84` against `415.42` came from; every row here flashes first, so the system value
is the phase value on one phase and a weighted mean (not a mixture speed) on two.
`PhaseGE.getSoundSpeed` is a constant `1470.0` m/s and `PhaseDefault`'s is `NaN`; neither is a
model, and `EquilibriumSoundSpeed` - the re-flash finite-difference utility - is a separate
class, owed.

**`WaterCpSentinel` asks a question about the *data* rather than about a model.** `COMP.csv`
gives 131 of its 389 rows the whole of water's ideal-gas Cp polynomial - the same five numbers
`devtools/generate_water_caloric_alpha_reference.py` fits for water - and 130 of those rows are
substances other than water. This drives one single-component `SystemSrkEos` per name in the
table and compares `getCp0` against water's **exactly**, because two different molecules cannot
share an ideal-gas heat capacity: an exact match is not a tolerance question, and a near one
would be evidence of nothing. It parses the `NAME` column quote-aware, since names carry commas
inside them, and its capture is the sorted list of the names that match.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar WaterCpSentinel > captures/water_cp_sentinel.tsv
```

**`ProcessProbe rate_based` runs every state on two cubics.** The probe states an iteration cap
of 60 rather than the class's 20 because the packing fix moves the stripper to 21 passes and the
TEG profile to 33; every row's converged state is independent of the cap. `RateBasedPackedColumnTest` uses
SRK and this library's process layer resolves PR, so each state is run on both and the pair
measures what the cubic moved; the PR rows are the ones the port is held to. `teg_dehydration`
and `teg_circulation` are `SystemSrkCPAstatoil` with mixing rule 10, which PR cannot
represent, so they are evidence for a refusal rather than an oracle for a state.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe rate_based \
  > captures/process_rate_based_packed_column.tsv
```

**`ProcessProbe rate_based_billet` runs the same absorber state twice at each
`MassTransferCorrelation`, on two packings.** That parameter is not a correlation: it scales the
two film coefficients by constants the packing row carries. On the built-in `Pall-Ring-50` those
constants are `1.0` and `0.40`, so the pair is the identity; on `Pall-Ring-50-plastic` (`cp =
0.698`, `ch = 2.725`) it is `1.1354166...` on `kGa` and `0.698` on `kLa` - the state the pin's
`Pall-Ring-50` resolved to. The capture's own two ratios are what the port's test reads, and the
liquid one is `0.6978956` rather than `0.698` because the base `kLa` moved `1.495e-4` between the
two converged states.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe rate_based_billet \
  > captures/process_rate_based_billet.tsv
```

**`ProcessProbe rate_based_solvers` measures the two solvers this port refuses.** It runs the
class's own absorber state - the PR row `process_rate_based_packed_column.tsv` holds and the port
reproduces to `1e-4` - five ways: the pair this port carries as the control, then
`SegmentSolver.SIMULTANEOUS_RESIDUAL` and `ColumnSolver.EQUATION_ORIENTED` alone, then both, then
`EQUATION_ORIENTED` at the settings of the class's own test for it. **No refused row converges**,
and the control reproduces the baseline exactly (fifteen passes at `6.770219315721526e-10` mol/s),
which is what makes the rest a reading rather than a mis-set-up state. The segment solve takes the
full 20-pass cap at a `0.25` mol/s outlet residual against a `1e-9` gate and publishes a vapour at
`4.3e-31` K; the column-wide Newton stalls after two passes at a residual of `118.6` against its own
`1e-6` gate and publishes a `300` K vapour beside a `463` K liquid, and at its own test's settings
the norm is `30.5` against `1e-5`. **That test asserts finiteness and never convergence** - it caps
the Newton at two iterations and removes the homotopy - and its companion caps them at one.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe rate_based_solvers \
  > captures/process_rate_based_solvers.tsv
```

They are committed rather than regenerated in CI because the jar is gitignored, so a gate
that ran the JVM could not run on a runner that has no NeqSim checkout. Committing the
output is what lets `tools/gen_neqsim_cases.py --check` be a build gate: it reads a capture
and emits `validation/eos/*.json`, so a case and the probe output it came from move
together or the gate fails.

**`tools/oracle_sweep.py` runs them all at once and is the step a pin move starts with.**
It re-runs every probe and every recipe below, compares each against the capture committed
here, and reports the keys that moved - and then any number in a Rust test that still holds
the *previous* value, which is what a commit regenerating these cannot see on its own. It
also names the probes with no capture and the captures no run reproduces; both are gaps of
the same kind, one on each side.

**A capture is a pinned artifact, not a live one.** Regenerating one means running the probe
again, and the cases derived from it move with it — which is the point, and also the reason
they are here rather than fetched.

**One capture cannot be regenerated at all.** `multi_salt_probe.tsv` is the multi-mineral
complementarity loop's only oracle — a brine of `Ca++`, `SO4--`, `CO3--` and `HCO3-` whose
three minerals take three rounds — and it was written before `PitzerParameterCoverage`
existed. Both pinned revisions refuse that brine, because the legacy dataset carries no theta
for `Ca++|Na+` or `Cl-|SO4--`, so the capture is a *record* of a state no current NeqSim will
run rather than something to re-measure. `tools/oracle_sweep.py` reports it as a capture with
no probe, which is the honest form of that.

Each capture's own header says what it is and, where the probe emits a key table, what each
key came from.

**The scale family's three probes** record the water-analysis scale calculations: the
saturation-index calculator with every intermediate it exposes (Ksp, ionic strength,
Debye-Huckel A, the free ions, the five SIs) across the upstream tests' brines and both pH
paths; the binary Pitzer model with its raw eight-salt parameter table read by reflection and
the 29-point Hamer-Wu NaCl curve; and the solid solution, mass calculator, multi-mineral
equilibrium in three activity modes, flowline profile and water-compatibility screener. The
last two compose the first, and both inert pH arguments are proven inert by running the same
state twice.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ScalePredictionProbe > captures/scale_prediction_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PitzerScaleActivityProbe > captures/pitzer_scale_activity_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ScaleFamilyProbe > captures/scale_family_probe.tsv
```

**The hydrate group's two probes** record the Pitzer-brine saturation the hybrid EoS/GE
flash exists for: the temperature solve and the pressure solve on CO2/water, CO2 with NaCl,
MgCl2 and CaCl2 brines, methane and a CO2/methane mixture; the structure pinned to auto, sI
and sII; the public `ThermodynamicOperations` round trip; and the two refusals a feed without
a guest and one without water produce. The second probe walks the salt suppression curve over
the same three salts. The fluid is the upstream test's one-kilogram water basis, with the
PHREEQC CO2-chloride parameters at its zero zeta map.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PitzerHydrateProbe > captures/pitzer_hydrate_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PitzerHydrateSalinityProbe > captures/pitzer_hydrate_salinity_probe.tsv
```

**The process-scale group's probe** records the five process-chemistry scale calculators:
the activity-corrected `ElectrolyteScaleCalculator` over the upstream brucite seawater and
advanced-models brines, the pH and temperature grid, the Debye-Hueckel floor, the absent-ion
state and the 50-bar pressure correction; the `BrineMixingScaleEvaluator` over the two
upstream formation/seawater pairs and its steps floor; the `ScaleInhibitorPerformance` MIC
grid with every warning and the efficiency on both sides of the MIC; the `ScaleKinetics`
supersaturation grid with the transport and reaction branches and the clamped setters; and
the `ScaleControlAssessor` over the RCA and skill states, the absent-scale NaN, the zero-dose
identity and the 0.999 efficiency cap.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessScaleProbe > captures/process_scale_probe.tsv
```

**The stream analyser probe** records `StreamScaleAnalyzer` on the equilibrium capture's own
brines, so the two layers can be compared directly: the sulphate-limited water in Davies and
B-dot, the co-precipitating water, and the corners - zero flow, no minerals, an absent
barium, and the auto-pH path, where the class's broken Henry constant removes the carbonate
row rather than moving it. Every row prints the per-mineral initial and final indices, the
precipitated mg/L and the kg/day rate, with the total and the dominant mineral.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar StreamScaleAnalyzerProbe > captures/stream_scale_analyzer_probe.tsv
```

**The valve drift probe** records `ValveScaleDrift`: a uniform radial deposit on a trim
port, its open-area fraction, fouling fraction and effective Kv, and the time to plug and
to pin the opening for a stated clean opening. The valve is constructed without a stream
and given a Kv directly - nothing in the drift arithmetic reads a fluid. The states are
the not-advanced, thirty-day, one-year and pinned deposits, zero growth, an unset port, a
clean opening already at 100 percent, a negative advance the class ignores, a reset, and a
growth rate taken from the evaluated `ScaleKinetics`.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ValveScaleDriftProbe > captures/valve_scale_drift_probe.tsv
```

**The deposition probe** records `ScaleDepositionAccumulator` over a real Beggs-and-Brills
pipe: the pipe's own segment temperatures and pressures (which are the state the port's model
takes directly), then the accumulator's per-segment CaCO3 index, deposit mass and wall
thickness, its total, its worst thickness and its time to half-block. Two profiles are run -
an isothermal one whose temperature list is a single value, so the class evaluates one
segment over the whole length, and a cooled one with eleven segments - across the inhibitor,
five-year service, doubled base rate and no-calcite corners.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ScaleDepositionProbe > captures/scale_deposition_probe.tsv
```

**The treatment-scenario probe** records `ProductionChemicalScaleScenario`: caustic, MDEA and
HCl pH adjusters, two triazine scavenger doses, a scale and a corrosion inhibitor, no
bicarbonate, a large caustic dose that trips the chemical-induced calcite warning, the B-dot
and Pitzer activity models, and an unsupported active. Each row prints the treated pH and
bicarbonate, the dose equivalents, the scavenger capacity and residual H2S, the baseline and
treated indices and their change, and the warning map with its messages.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProductionChemicalScenarioProbe > captures/production_chemical_scenario_probe.tsv
```

**The Beggs-and-Brills probe** records the pipe's per-segment state: the pressure, the flow
regime, the liquid holdup, the three superficial velocities, the no-slip density and
viscosity, the Reynolds number and the pressure drop, plus the outlet and the total drop.
The states are a horizontal wet-gas line at two diameters, an uphill and a downhill leg, a
liquid-rich line, a three-phase oil/water/gas line, single-phase gas and liquid, a rough
wall, and the three liquid-rich or high-flow states that reach the INTERMITTENT and
DISTRIBUTED branches the others do not; one high-flow state is refused upstream for a
negative outlet pressure and is recorded as such.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PipeBeggsAndBrillsProbe > captures/pipe_beggs_and_brills_probe.tsv
```

**The closed-loop deposition probe** records `ClosedLoopDepositionSolver` over the same pipe:
the iteration count, convergence, the final effective diameter, the last accumulator pass and
the diameter, thickness and mean-velocity histories. The states are a one-year service that
meets the tolerance on its first step, a thousand-year service that iterates three times, the
iteration cap reached before convergence, a blocked line, a brine that deposits nothing, an
inhibited line, a tolerance wider than the step, and a Peng-Robinson fluid.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ClosedLoopDepositionProbe > captures/closed_loop_deposition_probe.tsv
```

**The flow-assurance remainder probe** records the six reachable calculators of
`pvtsimulation/flowassurance` outside the scale set: de Waard–Milliams CO2/H2S/S8 corrosion,
the API RP 14E / DNV RP O501 erosion screen, the six emulsion-viscosity models and the inversion
point, the lumped pipeline cooldown march (supplied U and layer resistances, a step that does not
divide the horizon, target crossings), the hydrate risk map over four profile points (including a
dry fluid and a zero-water fluid), and the surface cooldown no-touch analyser (required-time
bands, an operating-temperature override, a seabed above the hydrate temperature, and the
no-water refusal).

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar FlowAssuranceRemainderProbe > captures/flow_assurance_remainder_probe.tsv
```

**The flow-assurance solids probe is the next flow-assurance row at the `0e34f48` code pin**,
and the one the remainder probe does not cover: `SilicaScaleSaturation`’s five PHREEQC-Pitzer
reference rows and its guards; `NaphthenatePrecipitationModel`’s reference state over pH 5–9,
the CO2-buffered route, the acid-free and calcium-limited states and every guard;
`NaphthenateModelFitting`’s synthetic recovery, unreached-onset and impossible fits with their
standard errors; and `AsphalteneSolidModel`’s host fluid and condensate blends — the component
cards printed as the rows a mixture is assembled from — with its calibration, fugacity traces,
onsets, lower-onset and second-temperature calibrations, exponent fit and guards, under both
SRK and PR.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar FlowAssuranceSolidsProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar FlowAssuranceSolidsProbe \
  > captures/flow_assurance_solids_probe.tsv
```

**The asphaltene-screens probe is the two pure screening classes of the asphaltene row at the
`0e34f48` code pin**: `DeBoerAsphalteneScreening.boundaries` at nine densities — the raw
quadratics beside the capped triple, so the no-problem cap and the zero-width slight band are
visible — and the screening over the upstream test states with the asphaltene-content multiplier
and its 0.5 floor, a negative undersaturation, and the NaN API at zero and negative density;
`RefractiveIndexAsphalteneScreening`'s density correlation across the `fri = 1` domain end, its
SARA onset correlation at both `raRatio` clamps and both ends of the `[1.42, 1.55]` clamp, every
stability band and each branch where a missing RI answers NaN, the critical dilution ratio at
both ends of `(0, 1)`, and the setter arithmetic from API and density.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar AsphalteneScreeningProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar AsphalteneScreeningProbe \
  > captures/asphaltene_screening_probe.tsv
```

**The asphaltene onset pin probe** takes the onset classes at `588eeac` from a start the
fluid is whole at, which the older `AsphalteneOnsetProbe` could not: it prints the databank
row's constants (the `TC` column is Celsius, so the row is 1050 K), sweeps the asphaltene
inventory over five loadings and the solid fraction at 60, 100 and 150 bara, records the
pressure class's answer beside a scan that builds a fresh system at every trial, and runs the
temperature class in both directions from two starts at 60 and 10 bara. **It pins no upper
pressure onset**: the placeholder solid's zero density tables make precipitation rise with
pressure, so an undersaturated fluid stays whole all the way down and a rich one is already
precipitated at the start. The temperature onset is pinned at every loading, e.g.
`439.24375` K at the 2 mol% fluid and 60 bara.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar AsphalteneOnsetPinProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar AsphalteneOnsetPinProbe \
  > captures/asphaltene_onset_pin_probe.tsv
```

**The Flory-Huggins probe** takes `FloryHugginsAsphalteneModel` at `588eeac`: its defaults,
a pressure ladder for both `delta_L` methods (density correlation and EOS cohesive energy),
the three-slice `gammaSplit`, the onset and lower-onset scans — which return their own start
while the default fluid is supersaturated everywhere — and a model calibrated to an 80 bara
onset, where the upper onset is `97.07470703125` bara and the lower `80.0`, with the
precipitated fraction on both sides of each crossover.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar FloryHugginsProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar FloryHugginsProbe \
  > captures/flory_huggins_probe.tsv
```

**The characterization fluid-rebuild probe** records `PseudoComponentCombiner`'s two fluid
builders and its binary-interaction transfer: two and three unequal reservoir fluids combined at
a target pseudo-component count, a target beyond the pool, base-only fluids and a base-only fluid
beside a pseudo one; the common slate at equal and weighted settings, an inferred and an explicit
count, a zero-weight fluid and the no-pseudo clone path; and the BIP transfer from a reference to
a target with different pseudo names, fewer pseudo components, and a missing base name. Each
component is one wide row (`fluid|name|pseudo|` then the nineteen pseudo fields), and the BIP
rows print the reference's and the target's initial matrices beside the transferred one. Every
source is a real TBP fraction, so the properties are finite and the TBP model's own defaults
cannot leak into a row.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar CharacterizationFluidRebuildProbe > captures/characterization_fluid_rebuild_probe.tsv
```

**The oil-assay probe** resolves six assays on one declared basis each, then the same assay
class's bulk sulfur and nitrogen: a mass-basis assay with all three cuts stated, a zero-yield
cut that omits them (it does not contribute, so the bulk value still resolves), a positive-yield
cut that omits them (the getter refuses by cut name), and a volume-basis assay whose qualities
are mixed on the resolved mass fractions. The bulk getters are linear mass mixing over the
positive-yield cuts, and the row's own closure and basis refusals are captured beside them.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar OilAssayProbe > captures/oil_assay_probe.tsv
```

**The refinery-blend probe** drives the five closed-form classes in
`neqsim.thermo.characterization`: the ideal-additive-volume assay blend with and without sulfur
and nitrogen, a zero-mass source whose properties are never read, the Refutas transform and its
inverse, a mass-basis viscosity blend and the equal-viscosity clamp, the unique binary target,
the quality-constrained interval and its two minimum-cost endpoints, the batch receipt with its
fixed 60 degF water density, and the label-addressable ledger. Each refusal is printed with the
class's own message, because the port's refusal fields are those messages.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar RefineryBlendProbe > captures/refinery_blend_probe.tsv
```

**The GE gamma probe** runs the modified-NRTL GE phase's `getExcessGibbsEnergy` and then
reads each component's cached `gamma`: water/ethanol and CO2/water under the Huron-Vidal rule
with and without `DijT`, and CO2/water under Wong-Sandler. The `getExcessGibbsEnergy` call is
load-bearing - the cached field is `1.000002` otherwise - and the probe prints the rule's
`HValpha`/`HVgij`/`HVgijT` entries beside the logarithms.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar GeGamma > captures/ge_gamma_probe.tsv
```

**The UNIFAC-PSRK system probe** flashes `SystemUNIFACpsrk` on methanol/water at 298.15 K and
1 bar and prints the phase count, each phase's composition and K-values, and the betas. It is
the oracle for `eos.ge_flash`'s `liquid_model = "unifac_psrk"`.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar UnifacPsrkSystemProbe > captures/unifac_psrk_system_probe.tsv
```

**The refinery linear-blend probe** captures `RefineryLinearBlendOptimizer`'s Commons Math
`SimplexSolver` answer beside an independent enumeration of every feasible vertex, so the
capture says whether the selected vertex is the only optimum. Three cases have a unique
optimum, one is infeasible, and one has equal source costs over a wide envelope - two optimal
vertices, which is why its row's fractions are not pinned. The receipt margins and binding
flags are printed for the three solved cases.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar RefineryLinearBlendProbe > captures/refinery_linear_blend_probe.tsv
```

**The TBP fraction component probe** records what `SystemThermo.addTBPfraction` makes of one
cut: the component's own getters after the call, and the intermediates that are not on it - the
model's Edmister acentric factor and the fitted `m`, and the molar volume of the one-component
SRK reference phase `calcRacketZ` flashes at 15 C and one atmosphere. Six cuts span the
boiling-point switch at 540 g/mol and the heavy coefficient switch at 1120, and the last one
pins the class's clamp on a fitted `m` whose root runs past -0.99.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar TbpFractionComponentProbe > captures/tbp_fraction_component_probe.tsv
```

## Which captures a layer diff can read

`tools/neqsim_layer_diff.py` compares a model's intermediates against a capture key by key,
and it can only read `key = value` rows. **Two of the electrolyte captures are not in that
shape at all**: `pitzer_arithmetic.tsv` and `soreide_alpha_derivatives.tsv` print aligned
columns of numbers with no keys - `T`, `alpha`, `dalpha/dT`, and the Debye-Hückel parameter
against temperature - so they are read by hand, and the models built against them are pinned
by their cases rather than by a layer diff.

`pitzer_probe.tsv`, `soreide_whitson_probe.tsv` and `ge_electrolyte_probe.tsv` *are* keyable,
and still have none, because what they print is **which parameters a model selected** - the
dataset id, the active ions, the missing binary terms, the `kij` table - rather than a
model's own arithmetic. A layer diff exists to say which layer of a calculation moved, and
that is not a question those captures answer.

`furst_probe.tsv` was written in the readable shape and in the order the phase builds its
layers, for exactly this reason, and `python/src/azoth/eos/layers.py` carries the dumper
that meets it.

## The release model

`process_hem_release.tsv` is `HomogeneousEquilibriumReleaseModel.calculate` on the pinned
`ReleaseFlowModelTest`, `ReleaseFlowBenchmarkTest` and `ReleaseFlowEnsembleTest` states, plus
the states those tests only reach through a builder or a flag.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe hem_release \
  > captures/process_hem_release.tsv
```

**The `pr` rows are the oracle** because this library's databank route resolves Peng-Robinson
and no other fluid. The NeqSim tests build `SystemSrkEos`; their `srk` rows are here as
evidence beside the oracle, not as cases, and the difference between the two EOS on the same
state is visible row to row. Each row carries the request, the status, the rate, the choked
flag, the throat sound speed, every diagnostic and every station's pressure, temperature,
density, enthalpy, entropy, velocity, mass flux, gas mass fraction and composition.

Two rows are not cases because azoth has no input that expresses them: an empty fluid, which
the class refuses as `INVALID`, and `setHydrateCheck(true)`, which it refuses as
`UNSUPPORTED`. Both are printed with their status.

**One row is a measured divergence.** The 80/20 propane/n-butane state at 300 K and 20 bar
into 3 bar is `INVALID` in the class on both EOS - its bracketed mixture entropy root does
not close - and this port converges, returning a valid result. The port's flash is not the
class's, and a root one finds and the other does not is a fact about the two numerical
routes rather than a tolerance to widen. The row stays evidence, and the port's answer is
not cased against a class that has none.

## The release source-term models

Ten captures, one per `ReleaseFlowModel` implementation beside the homogeneous-equilibrium
one: `ideal_gas_release`, `legacy_screening_release`, `prescribed_slip_release`,
`drift_flux_release`, `finite_rate_release`, `component_selective_release`,
`ranz_marshall_release`, `bubble_transfer_zone_release`, `ideal_gas_fanno_release` and
`real_gas_fanno_release`. The states are the pinned tests' own, re-cased on PR; the SRK rows
are the tests' EOS and evidence beside the oracle.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe ideal_gas_release \
  > captures/process_ideal_gas_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe legacy_screening_release \
  > captures/process_legacy_screening_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe prescribed_slip_release \
  > captures/process_prescribed_slip_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe drift_flux_release \
  > captures/process_drift_flux_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe finite_rate_release \
  > captures/process_finite_rate_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe component_selective_release \
  > captures/process_component_selective_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe ranz_marshall_release \
  > captures/process_ranz_marshall_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe bubble_transfer_zone_release \
  > captures/process_bubble_transfer_zone_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe ideal_gas_fanno_release \
  > captures/process_ideal_gas_fanno_release.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe real_gas_fanno_release \
  > captures/process_real_gas_fanno_release.tsv
```

Each row carries the request (including the pipe path where the model takes one), the model
id, the status, the rate, the choked flag, the sound speed, every diagnostic and every
station's pressure, temperature, density, enthalpy, entropy, velocity, mass flux, phase mass
fractions, phase densities, phase velocities and phase component mass fractions. Model
parameters are printed as their own key=value lines so a case can state them as inputs.

**The PR re-casing moves the two-phase windows.** The pinned tests flash methane/n-heptane
at 300 K and 30 bar with SRK; under PR the same feed is two-phase at methane fractions around
0.11 to 0.13 rather than 0.0875 to 0.1375. The usable PR rows are therefore at 0.1125 and
0.125, and the class rows at 0.10 are kept as SRK evidence. A state that is single-phase at
the opening under PR is a captured `unsupported` row, not a case.

## The legacy blowdown

`process_leak_blowdown.tsv` is `LeakModel.calculateSourceTerm` on the `LeakModelTest`
states, re-cased on PR, plus the propane, subsonic, no-forward-flow, mixture and
over-depletion rows. The SRK rows are the tests' own EOS and evidence beside the oracle.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe leak_blowdown \
  > captures/process_leak_blowdown.tsv
```

**The class's density is cached.** `implied_velocity_density` is the density the class's
jet velocity actually divided by, and on the methane row it is `35.2554` at every step
while the fresh density falls to `19.38` - the class initialises physical properties once
and the `PhysicalProperties` density never updates. The port flashes each step and uses the
fresh corrected density, so the rate on the choked branch (density-independent) agrees while
the velocity, momentum and SMD on a later state do not; that is a class defect the port
records rather than reproduces. The class's `getBeta()` is also a *molar* phase fraction and
a single-phase state reports `1.0` whatever its phase type; the probe prints the phase count
and types beside it.

**The long horizons are evidence, not cases.** The isentropic recurrence multiplies a
`3e-5` difference in the initial `getGamma` through the pressure: over ten steps the class
and the port agree to `4.4e-4`, over thirty to `1.4e-1` and over sixty to `1.6e-1`. The
short horizons are cased; the long rows stay here as the measurement of that sensitivity.
The over-depletion row also shows the class's zero-filled tail - it allocates two slots and
records one - which the port reports as `number_of_points` against `recorded_points`.

## The separator capacity

`process_separator_capacity.tsv` is `Separator`'s steady capacity getters on the same
methane/n-butane fluid as `process_separator.tsv`, swept over the vessel, the orientation and
the design liquid level, plus the pin's `SeparatorTest` states re-cased on SRK.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe separator_capacity \
  > captures/process_separator_capacity.tsv
```

Each row prints the geometry and the class's own defaults beside the five getters it answers -
utilisation, maximum allowable velocity, superficial velocity, the no-argument Souders-Brown
load factor and the overload flag - and the densities, gas area and flows they were formed
from. **The PR rows are the oracle**; the SRK rows are `SeparatorTest`'s own cubic as evidence,
and the `GasScrubber` row at minimum setup prints the vertical/`0.1`/`0.11` defaults this port
does not adopt.

**The pin's near-dry scrubber state is single-phase in this jar.** `96/3/0.05`
methane/ethane/n-heptane at 90 bara and 25 C prints one `GAS` phase on both cubics, so its
`getGasLoadFactor` takes the dry `1000.0` fallback and never reaches the `10.0`
`MIN_LIQUID_GAS_DENSITY_DIFFERENCE` floor the test exists to guard. The row stays as evidence
that the floor is not reachable from that state; the port pins the floor on constructed
densities instead.

## The separator sizing and derating

`process_separator_sizing.tsv` is `Separator.getGasLoadFactor(int)`,
`getDeRatedGasLoadFactor` and `sizeFromFlow` on the capacity capture's fluid, swept over
orientation, the operating level and the safety factor.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe separator_sizing \
  > captures/process_separator_sizing.tsv
```

Each row prints the geometry, both fractions (the design level and the operating one), every
phase's density and the interphase surface tension the derating reads, then the no-argument
and phase-indexed load factors and `sizeFromFlow`'s diameter. **The horizontal rows are the
point**: the superficial velocity divides by the design gas area while the indexed overload
divides its radicand by `1 - liquidVolume/separatorVolume`, so the two differ by `sqrt(2)` on
the `0.8`/`0.5` state and agree on a vertical vessel.

**`getDeRatedGasLoadFactor` reads a stale interphase model.** The separator's
`getInterphaseProperties()` was built on a pre-flash clone whose phases carry zero density, so
the Parachor it computes is `0.0` N/m on every row - `class_derating_factor` is exactly `0.5`
on a two-phase state and `1.0` on a single phase. The probe also builds a `ParachorSurfaceTension`
over the live system and prints its answer (`live_parachor_surface_tension_n_per_m`, `0.008919878`
on the two-phase rows) and the factor the class's own formula would give
(`intended_derating_factor`, `0.94599`). The port refuses the getter rather than baking the
stale model's `0.5` into a state function.

## The separator mechanical design

`process_separator_mechanical_design.tsv` is `SeparatorMechanicalDesign.calcDesign` on the
class's own `SeparatorMechanicalDesignTest` fixture, in two rows: the test's SRK fluid and the
same composition on PR, which is the cubic this port's separator carries.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe separator_mechanical \
  > captures/process_separator_mechanical_design.tsv
```

**The class has no company standard set, and `super.calcDesign()` installs nine defaults.**
The row prints the keys and each standard's class, then every value this fold reads from them:
`K = 0.11` m/s, `Fg = 0.8`, volume safety `1.0`, retention `60` s, allowable stress `425`,
joint efficiency `1.0`, maximum operation pressure `100` bara and corrosion allowance `0`.

**Two surprises the port reproduces rather than tidies.** The design's phase volume is the
cubic's *untranslated* `getVolume()`, not mass over the physical-properties density: on the PR
row that is `0.11035858` m3 against `0.110877` from the translated density, and using the
density moves the diameter by `0.23%`. And `calcLiquidRetentionTime` divides a m3/s flow as
though it were m3/hr, which is the row's `394 159` s.

## The separator's `autoSize`

`process_separator_autosize.tsv` is `Separator.autoSize(safetyFactor)` on the PR fixture, at
the class's no-argument `1.2` and at an overridden `1.5`.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe separator_autosize \
  > captures/process_separator_autosize.tsv
```

**`autoSize` reads the design database, not the code's initialisers**: the shipped
`technicalrequirements_process` table's midpoints give `K = 0.107` and `Fg = 0.5`, and
`readDesignSpecifications` hard-sets the retention to `120` s. With no pressure-vessel code
installed, `performSizingCalculations` leaves the wall, the weights and the outer diameter at
zero and `volumeTotal` at the class's `2.0`.

## The gas scrubber mechanical design

`process_gas_scrubber_mechanical_design.tsv` is `GasScrubberMechanicalDesign.calcDesign` on the
same two-cubic fixture, through a `GasScrubber` rather than a `Separator`.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe gas_scrubber_mechanical \
  > captures/process_gas_scrubber_mechanical_design.tsv
```

**The subclass is a second sizing machine.** It calls the separator's `calcDesign` first (on
the separator standard's `1.0` safety), then re-sizes on the scrubber standard's `K = 0.11`
and volume factor `1.1`: vertical `Fg = 1`, `length = 5 d`, and a module `2 d` high rather
than the separator's `2 d + 1`. The row prints both standards' values so the override is
visible. The first two rows leave the mesh-pad, vane-pack and cyclone fields at their absent
defaults; the third configures a pad on the sized vessel (`setMeshPad` and
`setMeshPadElevationM`) and then reads the inherited `sizeFromFlow(1.5)`.

## The separator capacity assessment

`process_separator_capacity_assessment.tsv` is `Separator.getCapacityAssessment` on the
capacity capture's states plus the pin's #3154 state, swept over the status branches.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe separator_capacity_assessment \
  > captures/process_separator_capacity_assessment.tsv
```

Each row prints the snapshot's every getter beside the state it was taken on. **The mechanical
limit is stated as a fraction of the Souders-Brown flow and printed as the absolute number the
probe set**: the class stores `maxDesignGassVolumeFlow` in m3/hr and the snapshot reports
`/3600`, which is the port's input unit. The **PR rows are the oracle**; the SRK #3154 rows
are evidence.

**The #3154 state exposed a flash defect that the port now avoids.** At 50 bar and 303 K the
port's `pt_flash` answers `all_vapour` through its negative-flash branch, whose trial
composition's root is the *other* side of the cubic: `Z = 0.34` against the feed's `0.93`, and
a gas density of `95.79` kg/m3 against NeqSim's `36.69`. The class reads the feed's composition
and root for a single phase, and `labelled_phases_at`'s note already said so for the
composition; the separator and gas-scrubber capacity surfaces now take the root from the feed
too (`labelled_phases_at_from_feed`), and so does the columns' capacity family. Its own
capture rows are single-phase, so the change does not move one of them - which is why the
family's regression is a unit test at the measured negative-flash state rather than a row.

## The three-phase separator's vessel state

`process_three_phase_separator.tsv` is `ThreePhaseSeparator.run` on a 0.5/0.3/0.2
methane/n-butane/water feed at 300 K and 20 bar: the plain flash, a pressure drop, a heat
input, two entrainment transfers and a dry feed. **Four rows append the vessel**: a 1 m
diameter and 3 m tan-tan length, a stated pair of levels, a negative pair, and the dry feed in
the same vessel.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe three_phase_separator \
  > captures/process_three_phase_separator.tsv
```

**The retention times are a mechanical-design read.** `calcOilRetentionTime` takes NLL and NIL
from `getMechanicalDesign()` - `0.5` and `0.2` of the internal diameter by default - and the
effective liquid length from `getEffectiveLengthLiquid()`, which is `0.82 * separatorLength`.
The oil's volume is the circular segment between NIL and NLL, the water's the segment below
NIL, each times that length, over the phase's own volumetric flow. The class reports minutes;
the port stores seconds. **The level setters do not enter it**: `setWaterLevel` and
`setOilLevel` store separate fields, clamp at zero, and only `getOilThickness` reads them, so
the stated-level row carries the same two times as the bare-vessel row.
`calcInterfaceSettlingTime` is printed as evidence; its own capture is below.

## The three-phase interface settling

`process_three_phase_settling.tsv` is `ThreePhaseSeparator.calcInterfaceSettlingTime` on two
vessels - 1 m x 3 m and 1.2 m x 4 m - with the same feed.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe three_phase_settling \
  > captures/process_three_phase_settling.tsv
```

A **150 µm water droplet** settles through the oil layer by Stokes on the oil phase's own
viscosity, `9.81 d^2 (rho_w - rho_o)/(18 mu_o)`, over the layer between NIL and NLL, in
minutes. **The class's own call on a freshly run separator answers `Infinity`**: the aqueous
phase's density has not been initialised, so it reads `0.0` and the velocity is negative. The
row prints that answer beside the same call after `initPhysicalProperties()`, and the port
reproduces the initialised one - `0.1239` and `0.1487` min, both below the class's one-minute
limit.

## The separator performance standard path

`process_separator_performance.tsv` is `SeparatorPerformanceCalculator`'s standard path on the
class's own test states: the two-phase wire mesh, the vertical vane-pack scrubber, the
three-phase state, gravity alone, the gas-bubble carry-under and the plate-pack coalescer with
no gas-liquid distribution, then the calibration test's base and tuned machines, the
gravity-section-off state and a log-normal distribution with custom lookup tables on both
internals and coalescer.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe separator_performance \
  > captures/process_separator_performance.tsv
```

## The separator performance enhanced chain

`process_separator_performance_enhanced.tsv` is
`SeparatorPerformanceCalculator.calculateEnhanced` on `EnhancedPerformanceCalculatorTest`'s
own six states - two-phase horizontal, three-phase horizontal, vertical, the no-device and
inlet-cyclone pair, and the high-velocity flooding row - plus the mist-position and
weir-position setters, the vane-pack and axial-cyclone design-K records, and the
inlet-device overrides.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe separator_performance_enhanced \
  > captures/process_separator_performance_enhanced.tsv
```

**The enhanced path is a second solver, and a capture of the final efficiency cannot say
which stage moved.** Every row prints the chain's own intermediates: the predicted flow
regime, the inlet device's bulk efficiency, pressure drop, nozzle velocity and momentum
flux, the geometry's areas, settling heights and residence times, the gravity and mist
efficiencies, the K factor and its utilisation, and the API 12J compliance record with its
two comments. The default device is `HALF_PIPE`, not none; the pair sets `NONE` and
`INLET_CYCLONE` explicitly. `process.separator_performance`'s `enhanced` input runs this
chain; six of the capture's eleven states are this id's cases, and the remaining five are
the class's own evidence.

## The anti-surge recycle calculator

`process_anti_surge_recycle.tsv` is `AntiSurgeRecycleCalculator.solve` on the charted machine
`anti_surgeMachine` builds: the nine-component gas at 24 C and 48 bara, the eight-speed
`CompressorChartTest` table, speed `11918`, and the surge curve `{2789, 2550, 2500, 2200}`
m3/hr over `{80, 72, 70, 65}` kJ/kg. **Three states**: 0.30 MSm3/day at a 0.05 control margin,
4.00 MSm3/day at the same margin, and 0.30 again at 0.10 - the two inside the control line and
the one above it.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe anti_surge_recycle \
  > captures/process_anti_surge_recycle.tsv
```

**The calculator is a loop around the machine, not a machine.** `solve` runs the compressor
once, compares `getInletStream().getFlowRate("m3/hr")` with `getSurgeFlowRate() * (1 + margin)`,
and - where the natural point is short - clones the suction fluid at the cooler's temperature
and the suction pressure, sets the recycle mass in kg/hr, and joins it to the natural suction
through a `Mixer`. The fixed point updates the recycle mass by the volume-flow error over the
mixed inlet's volume per unit mass, damped at 0.8, and stops when the error is under 0.5% of
the control flow. Each block prints the result's own getters and the machine state the last
run left behind.

**The converged state is the oracle's own, to six figures.** The port's inlet volume flow is
2.9% below NeqSim's on the same natural state (the capture's `compressor_inlet_m3_hr` against
the port's charted case), but the loop drives the *ratio* to the control line, so the converged
inlet, surge flow and control flow agree to `6e-5` and the recycle mass to `6.1e-5`. The
`iterations` count is five in both active rows on both implementations, which is why the case
pins it.

## The flare's radiation, dispersion and capacity surface

`process_flare.tsv`'s first four blocks are `Flare.run` on four gases: the record through,
the duty and the CO2 emission beside it. **Five blocks append the surface `run` never reads**:
the point-source radiation flux at a stated ground distance and its inverse for a stated
threshold, the tip's dispersion surrogate, and the three-axis capacity check.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe flare \
  > captures/process_flare.tsv
```

**The radiation model puts a point source at the flame height**, `flameHeight` (30 m by
default): the flux at a horizontal distance is `radiantFraction * heatDuty / (4 pi (d^2 +
h^2))`, and the distance for a threshold is its inverse with the flame-height sphere removed -
so at 1 mol/s every contour falls inside the sphere and the class answers zero. The
`performance_high_duty` row is 100 mol/s, where the 1 kW/m2 contour is at `24.48` m. The
capacity check divides the operating point by three optional design limits; the probe states
each as a multiple of the state it checks, so the printed design value is the oracle rather
than a typed number. **`performance_clamped_fields` pins the setters' clamps**: a negative
height is zero, a fraction above one is one, and a zero tip diameter is `1e-4` m.

## The expander's and the pump's mechanical designs

`process_expander_mechanical_design.tsv` and `process_pump_mechanical_design.tsv` are
`ExpanderMechanicalDesign.calcDesign` and `PumpMechanicalDesign.calcDesign` on the states
their branches divide: radial/axial and brake/generator for the expander; the plain,
multistage, chart, purchaser, sealless, zero-flow and vendor-NPSH states for the pump.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe expander_mechanical \
  > captures/process_expander_mechanical_design.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pump_mechanical \
  > captures/process_pump_mechanical_design.tsv
```

**The pump's effective defaults are the database's midpoints, not the field
initialisers.** `super.calcDesign()` loads `TechnicalRequirements_Process.csv`, so the
captured `npsh_margin_factor` is `1.20`, the AOR `0.65/1.25` and the rated-point band
`0.80/1.10`; the probe prints them so the port declares the oracle's values.
**The base fields are not one unit**: the expander stores them in millimetres, while the
pump stores `innerDiameter`, `outerDiameter` and `tantanLength` in metres and
`wallThickness` in millimetres. The pump's `zero_flow` block is evidence only - the model
refuses `inlet_n = 0`.

## The compressor's mechanical design

`process_compressor_mechanical_design.tsv` is `CompressorMechanicalDesign.calcDesign` on
the states its branches divide: two polytropic efficiencies, the three casing thresholds
(vertical at `20` bara, horizontal at `80`, barrel at `150`), a NACE state, and two chart
machines at `3` and `1` MSm3/day.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe compressor_mechanical \
  > captures/process_compressor_mechanical_design.tsv
```

**The design reads the class's polytropic fluid head, not the chart's metre head.** The
no-chart polytropic branch's head is `power / kg_per_s / 1000 * eta`; the chart branch's is
the chart head converted back with `9.81`. The impeller screen is not clipped: the barrel
row keeps the head-based candidate and prints the two issues, which is the branch's own
report. `CompressorCasingDesignCalculator`'s checks are a separate audit and are not in
the published surface.

## The turbine-expander-compressor's mechanical design

`process_turbo_expander_mechanical_design.tsv` is
`TurboExpanderCompressorMechanicalDesign.calcDesign` on the coupled machine: the design point,
a lower expander inlet pressure, and a `120` bara expander inlet. It reads **both ends** - the
expander's states size its wheel and casing, the compressor's suction and discharge size its
impeller and casing, and the shared shaft takes the two powers.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe turbo_expander_mechanical \
  > captures/process_turbo_expander_mechanical_design.tsv
```

**The design is reachable only after `initTECMechanicalDesign()`**: the equipment's field is
null until that call, and nothing in `run` constructs it. The compressor's `BARREL` arm is
not reached on these states, because its discharge is set by the machine's own chart rather
than by the expander's power; it is stated rather than cased. The seal-gas envelope, shear
pins, thrust balance and anti-surge report are the class's configured auxiliary surfaces and
are not in this capture.

## The gas-dispersion screening

`process_gas_dispersion.tsv` is `GasDispersionAnalyzer.analyze` on the states its own
`GasDispersionAnalyzerTest` and `DispersionBenchmarkValidationTest` use, re-cased on PR,
plus the source-term, manual-LFL and forced-model states those tests leave implicit.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe gas_dispersion \
  > captures/process_gas_dispersion.tsv
```

**The `pr` rows are the oracle** because this library's databank route resolves
Peng-Robinson and no other fluid. The tests build `SystemSrkEos`; their `srk` rows are
evidence beside the oracle. **The input fluid's own temperature and pressure are discarded**:
`prepareExpandedGas` sets the clone to the boundary conditions' ambient temperature and
pressure and flashes it there, so only the composition enters. Every row prints the result
getters, the conditions and the builder flags it was built from. The last row is the class's
own refusal of a non-positive rate, printed as evidence.

## The Gaussian plume

`process_gaussian_plume.tsv` is `GaussianPlume`'s sigma-y, sigma-z, concentration, ground
centreline and distance-to-threshold on the states its test uses and on the scan's two ends.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe gaussian_plume \
  > captures/process_gaussian_plume.tsv
```

**`distance_to_threshold_m` is `NaN` when the scan never reaches the threshold and
`100000.0` when it never falls below it**: the second is the scan's end, not a physical
distance, and both are printed as the class answers them. The `zero_emission` row is the
constructor's own zero.

## The probit

`process_probit.tsv` is `ProbitModel`'s `probit`, `probabilityFromDose` and `probability(Y)`
on the five factory triples and the class's two monotonic test pairs.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe probit \
  > captures/process_probit.tsv
```

**The `zero_dose_evidence` row prints `-Infinity`**: `probit(0)` is the class's guard, and
`probability` of it is `0.0`. Neither is a published number; the row is the measurement the
refusal rests on.

## The jet fire

`process_jet_fire.tsv` is `JetFireModel`'s radiative power, Wayne transmissivity, incident
heat flux and distance-to-flux on its own test state, the humidity range, a sub-metre
distance and a small target.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe jet_fire \
  > captures/process_jet_fire.tsv
```

**`relative_humidity=0.0` answers `NaN`**: the correlation's `log10(rh * 1700 * d)` has no
finite value at zero, and the class's clamp admits the value. The row is printed as the
class answers it. The `zero_distance` row prints `Infinity`, and the `zero_target` row the
class's `IllegalArgumentException`.

## The pool fire

`process_pool_fire.tsv` is `PoolFireModel`'s burn rate, Thomas flame height, Mudan SEP,
view factor, incident flux and distance-to-flux on its own test state, plus the
unreachable-target and dead-parameter states.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pool_fire \
  > captures/process_pool_fire.tsv
```

**The arithmetic reads only the pool diameter and the burn rate.** The constructor's heat
of combustion, liquid density and radiative fraction are stored and never used, and
`pool_fire_dead_parameters` is the same geometry with all three changed and identical
results. **`distanceToFlux` returns its near bound when the target is above the near-field
flux**: a 10 m pool tops out near 12.6 kW/m2, so the 12.5 kW/m2 row answers 5.1 m with an
11.7 kW/m2 flux, and the 1 MW/m2 row answers the same 5.1 m. A zero target answers the
search's far bound, 1000 m.

## The vapour-cloud explosion

`process_vce.tsv` is `VCEModel`'s combustion energy, scaled distance, dimensionless
overpressure, side-on overpressure and distance-to-overpressure on its own test state, all
ten strength classes at one distance, and the unreachable-target state.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe vce \
  > captures/process_vce.tsv
```

**The overpressure curve is a power-law fit to TNO Fig. 4.10, not the figure's curves**: a
plateau per strength class, then `plateau * Rbar^-beta`. **`distanceToOverpressure` returns
its near bound, 0.1 m, when the target is above the plateau**: a class-4 cloud answers
20.7 kPa with 0.1 m and a 10.1 kPa overpressure. The zero-target row is the class's
`IllegalArgumentException`.

## The BLEVE fireball

`process_bleve.tsv` is `BLEVECalculator`'s diameter, duration, SEP, transmissivity,
incident flux and distance-to-flux on its own test state, a small target, the unreachable
target, and a negative radiative fraction.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe bleve \
  > captures/process_bleve.tsv
```

**The transmissivity is `JetFireModel`'s**, and `bleve_humidity_05_50m` agrees with
`jet_fire_humidity_05`'s 50 m value digit for digit. **The constructor does not validate
the radiative fraction**: `bleve_negative_fraction` answers a negative SEP, a negative
flux and the near bound as a distance. The zero-distance row prints `Infinity`; the
zero-target row answers the end of the bisection's numerical range.

## The event tree

`process_event_tree.tsv` is `EventTreeAnalyzer.evaluate` on the class's own two- and
three-branch tests, a no-branch tree and a certain/impossible pair, plus the class's two
refusals and the shift count the port's cap rests on.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe event_tree \
  > captures/process_event_tree.tsv
```

**The leaves are the full `2^n` enumeration in bit order**: branch `b` is bit `b`, the path
is `name=Y`/`name=N` joined `"; "`, and a no-branch tree is one leaf with an empty path and
probability one. The two refusal rows print the class's exceptions; the 21-branch row
prints `1 << 21` without building the tree.

## The consequence analysis

`process_consequence_analysis.tsv` is `ConsequenceAnalysisEngine`'s four convenience
branches (`Jet fire`, `Pool fire`, `VCE`, `Toxic dispersion`) and `evaluate` on the class's
test state, each branch alone, a mixed scenario, a zero exposure, a zero emission, and the
zero-distance and negative-probability evidence.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe consequence_analysis \
  > captures/process_consequence_analysis.tsv
```

**The dose is the class's**: `exposure * I^(4/3) / 1e4` for the fires, the overpressure in
Pa for the VCE, and `ppm * exposure_minutes` for the toxic branch over the class's
`R = 8.314` conversion. A zero dose is the class's `-Infinity` probit, answered as a
probability of zero. The toxic rows print the class's minutes and the port's seconds,
because the vocabulary has no minute unit.

## The passive fire protection demand

`process_pfp_demand.tsv` is `PfpDemandCalculator`'s bare-steel time, strict PFP verdict,
conduction-limited thickness and rating on the class's three test states, an equal survival
time, both sides of the `3600 + 1e-6` s rating threshold, the J60 branch, the 1 K driving
floor, every optional override, the two non-physical temperature states and the class's
seven refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pfp_demand \
  > captures/process_pfp_demand.tsv
```

**The verdict is strict**: `tBare < tReq`, so the equality row needs no protection. The
rating's long duration is `tReq > 3600.0 + 1.0e-6`, so `3600.000001` is H60 and its
`Math.nextUp` is H120. `driving_temperature_k` shows the class's `max(1, Tfire - steelAvg)`
floor. The class's temperature setters are unguarded: equal temperatures publish a zero time
and an infinite thickness, and a critical below the initial publishes a negative time and
thickness; the port refuses both.

## The fire-water demand

`process_fire_water_demand.tsv` is `FireWaterDemandCalculator`'s area and object demand,
simultaneous factor, hourly rate and the water and foam volumes on the class's six tests,
the horizontal-vessel wetted area, a zero area demand and a negative object the class
accepts.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe fire_water_demand \
  > captures/process_fire_water_demand.tsv
```

**The ratio is the class's NaN**: `objectToAreaDemandRatio` answers NaN when the area
demand is zero, and the port publishes the output as absent. `addObject` validates nothing,
so the negative-surface row publishes a negative demand. The minutes are the class's; the
port's duration input is in seconds.

## The deluge nozzle layout

`process_deluge_nozzle_layout.tsv` is `DelugeNozzleLayout`'s flow and coverage criteria on
the class's three nozzle factories, a pressure below the nozzle minimum, a reduced coverage
efficiency and a failed clearance check.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe deluge_nozzle_layout \
  > captures/process_deluge_nozzle_layout.tsv
```

**The larger count governs**, and a tie is the flow criterion. The nozzle's K, minimum
pressure, maximum spacing and clear depth are the factories' values; its name is JSON-only.

## The fire-monitor coverage

`process_fire_monitor_coverage.tsv` is `FireMonitorCoverage`'s density and wind-drift
screening on the class's large-deck, drift, obstructed and three further states, including
a state where the drift removes all coverage.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe fire_monitor_coverage \
  > captures/process_fire_monitor_coverage.tsv
```

**`flowNeededForComplianceLpm` is `+Infinity`** when `windCoverageFraction` is zero; the
port publishes the output as absent. The characteristic dimension is the class's NaN
default, `sqrt(targetArea)`.

## The fire-water coverage assessment

`process_fire_water_coverage_assessment.tsv` is `FireWaterCoverageAssessment`'s
coverage/flow/pressure priority on the class's four tests, a coverage gap with supply in
hand, and the unset-supply state.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe fire_water_coverage_assessment \
  > captures/process_fire_water_coverage_assessment.tsv
```

**An unset supply is NaN and reads as feasible**: `fwca_unknown_supply` publishes
`flow_feasible=true` and `pressure_feasible=true` with no supply set. The port requires the
spare flow and the pressure margin so an unknown supply cannot pass as a verdict.

## The active fire protection screening

`process_active_fire_protection_screening.tsv` is `ActiveFireProtectionScreening`'s four
scenarios, the blowdown margin both ways, the class's NaN times and a negative demand the
setter accepts.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe active_fire_protection_screening \
  > captures/process_active_fire_protection_screening.tsv
```

**The class's prose is not carried**: the verdict, the ranked measures, the substitution
reason and the escalation-control credit are presentation. `isWaterCreditableForEscalationControl`
is the literal `true` and `isPassiveSubstitutionPermitted` the literal `false`.

## The API 537 flare flame model

`process_api537_flare_flame.tsv` is `Api537FlareFlameModel`'s flame geometry, ground flux,
sterile zones and noise on the class's test state, no wind, tilted wind, the documentation
example, a zero flow, a reduced transmissivity, the three clamps and the five refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe api537_flare_flame \
  > captures/process_api537_flare_flame.tsv
```

**The sterile zone is the class's four constants**: 1.58, 4.73, 6.3 and 9.46 kW/m2, printed
in that order and flattened by the port into a per-target list. `setWindSpeedMPerS` and
`setTransmissivity` clamp, and `setStackHeightM` is unguarded: the negative-stack row
publishes flame geometry below grade.

## The fault tree

`process_fault_tree.tsv` is `FaultTreeAnalyzer`'s AND, OR, 2-of-3 voting, β-factor and
minimal-cut-set states, plus the gates the class does not validate.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe fault_tree \
  > captures/process_fault_tree.tsv
```

**The cut sets are printed in the port's order, `(cardinality, members)`**, and
`class_cut_set_order` beside them is the class's own `HashSet` iteration order — the
evidence that the class fixes none. **β is applied on OR only**, though the javadoc names
OR / VOTING: `ft_beta_on_voting` is unchanged at 0.028. `k <= 0` answers 1.0 and `k > n`
answers 0.0; a 31-basic tree overflows `1 << n` and answers an empty cut-set set.

## The bow-tie model

`process_bow_tie.tsv` is `BowTieModel.calculateRisk`'s threat sum, the functional
prevention-barrier product, the maximum severity and the RRF, on the class's own test
state and the degenerate ones.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe bow_tie \
  > captures/process_bow_tie.tsv
```

**A `MITIGATION` barrier is read by no formula**: `bt_mitigation_ignored` adds one at PFD
0.5 beside a prevention barrier at 0.01 and the mitigated frequency moves by the 0.01 only.
**`linkBarrierToThreat` drives no arithmetic**: both prevention barriers multiply whether
linked or not. The class validates no input: a negative frequency, a PFD above one and a
NaN are accepted and published.

## The safety instrumented function

`process_safety_instrumented_function.tsv` is `SafetyInstrumentedFunction`'s RRF,
mitigated frequency, required PFD and SIL, the proof-test interval, the three architecture
PFD formulas and the spurious-trip availability.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe safety_instrumented_function \
  > captures/process_safety_instrumented_function.tsv
```

**`getRiskReductionFactor` is `+Infinity` at PFD 0**, which the port publishes as an absent
output. **`validatePfd` only prints to `System.err`** (`sif_pfd_zero`, `sif_out_of_band`
and `sif_negative_pfd` each warn and are accepted); the port publishes
`pfd_within_claimed_sil` and a range warning instead. `calculateRequiredPfd` answers 1.0 at
an unmitigated frequency of zero.

## The layer of protection analysis

`process_lopa.tsv` is `LOPAResult`'s target/gap/RRF/SIL arithmetic on the MCP runner's
canonical target-met and gap states, a true equality boundary, a floating-point boundary
one step away, zero mitigated, zero target, and the four STS0131 bands with their exact
boundaries.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe lopa \
  > captures/process_lopa.tsv
```

**`gapToTarget` is `mitigated - target`**, whatever the javadoc says about a positive
shortfall. **The layers drive no arithmetic**: `frequencyBefore` and `frequencyAfter` are
the caller's, and the class multiplies nothing. `getRequiredAdditionalRRF` is `+Infinity`
when the target is zero and not met, and the required SIL then reads 4.

## The SIL verification

`process_sil_verification.tsv` is `SILVerificationResult`'s achieved SIL, PFD upper bound,
hardware fault tolerance, diagnostic coverage, systematic capability and the five issue
conditions, over the canonical state, each issue class, the architecture table and the
states the class accepts.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe sil_verification \
  > captures/process_sil_verification.tsv
```

**Diagnostic coverage is a substring rule**: `contains("oo2") || contains("oo3")` answers
0.6 and everything else 0.5, so `4oo2` gets 0.6 and `2oo4` gets 0.5. **A NaN or negative
PFD is reported as achieved SIL 4 with `verificationPassed = true`**; the port refuses it.
The issue descriptions and recommendations are prose and are not carried.

## The NOG 070 SIL determination

`process_nog070_sil_determination.tsv` is `Nog070SilDetermination`'s PFD-to-SIL mapping,
the 18-row minimum-SIL catalogue, the compliant, non-compliant and CUSTOM states and the
class's guards.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe nog070_sil_determination \
  > captures/process_nog070_sil_determination.tsv
```

**`pfdToSil` maps `[0.1, 1)` to SIL 0**, where `SafetyInstrumentedFunction.getRequiredSil`
maps it to 1: the two are different functions and both are reproduced. CUSTOM carries a
catalogue minimum of 0, so an omitted project minimum is compliant by construction.

## The risk matrix

`process_risk_matrix.tsv` is `RiskMatrix`'s static core — the five probability bands, the
five consequence bands, the score and level, MTBF, downtime and the two cost terms — on the
class's band tests, the boundaries, a cost state, zero failures, and the inputs the class
silently maps to its top category.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe risk_matrix \
  > captures/process_risk_matrix.tsv
```

**The probe reaches the package-private setters by reflection** (`setConsequenceData`,
`calculateRisk`, `calculateCost`) over `new RiskMatrix(new ProcessSystem())`, so the capture
pins the class's own arithmetic rather than a second implementation of it. The class derives
the consequence from `ProductionImpactAnalyzer`; the port takes the production loss as an
input, as `process.consequence_analysis` takes the streams' results. A negative or NaN
frequency answers `VERY_HIGH` and a loss outside `[0, 100]` answers `CATASTROPHIC`, neither
refused; the port refuses both.

## The PSV sizing

`process_psv_sizing.tsv` is `ReliefValveSizing`'s gas, liquid and two-phase required areas,
the API 520 orifice ladder, the Kb / Kw / Kv / Kp branches and the class's capacity helper,
over the choked and subcritical gas states, the balanced-bellows and conventional back
pressure branches, a rupture disk, an exhausted ladder, a low- and high-viscosity liquid,
a low-overpressure liquid, a back pressure above the relieving pressure and the inputs the
class does not guard.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe psv_sizing \
  > captures/process_psv_sizing.tsv
```

**The capacity helper is not the sizing inverse.** `calculateMassFlowCapacity` uses
`R_GAS = 8314.0` with a molar mass the javadoc calls kg/mol, while `calculateRequiredArea`
converts kg/mol to g/mol by ×1000: the round trip on the H orifice (`ps_gas_capacity_roundtrip`)
answers 0.0342 kg/s for a 1.0 kg/s sizing, √1000 low. **The two-phase method selects no
orifice**, and a back pressure above the relieving pressure answers zero area. A liquid back
pressure above the relieving pressure silently sets `dp = 1.0` psi and still sizes. `k = 1`
and a zero liquid density are accepted by the class and are evidence rows; the port refuses
both.

## The dynamic fire sizing

`process_psv_fire_sizing.tsv` is `ReliefValveSizing.dynamicFireSizing`'s 21 % overpressure
area, the class's peak-versus-average design flow, the blowdown pressure, the Cv relation
and the next-orifice lookup over a peak-dominated and an average-dominated state, the helper
states and two rows identical except `initialPressure` and `vesselVolume`.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe psv_fire_sizing \
  > captures/process_psv_fire_sizing.tsv
```

**`initialPressure` and `vesselVolume` are read by no formula** (`pf_unused_inputs_a` and
`pf_unused_inputs_b` are identical), and the computed `relievingPressure` is unused too.
A zero blowdown time is accepted: the average flow is infinite and the selected orifice is
still T / 26.0 in². The 50 K superheat is the class's constant.

## The fire case relief

`process_fire_case_relief.tsv` is `FireCaseRelief`'s API 521 Table 4 heat input and
`Q / latent` rate on a supplied area with and without drainage, a geometry-derived area,
no area, the default and a negative latent heat, and the firefighting flag.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe fire_case_relief \
  > captures/process_fire_case_relief.tsv
```

**`hasFireFighting` is read by no formula** — the environment factor is 1.0 on both
branches, so only drainage selects 21000 or 34500 BTU/hr·ft² (`fc_area_drainage` and
`fc_firefighting_unread` are identical). A negative latent heat is silently replaced by
350000 J/kg (`fc_negative_latent`); the port treats absence as the default and refuses a
negative value. The fluid-enriched property path is the thermo seam; `process.blocked_outlet_relief`
and its siblings below capture it.

## The blocked-outlet relief load

`process_blocked_outlet_relief.tsv` is `BlockedOutletRelief.calculate` over a gas, a liquid
and a two-phase fluid, the no-fluid branch, a zero inflow and a negative inflow, with the
raw `ReliefFluidState` readings printed beside each row.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe blocked_outlet_relief \
  > captures/process_blocked_outlet_relief.tsv
```

**The property the DTO calls `specificHeatRatio` is `getKappa`, the isentropic exponent.**
`getGamma` is the plain Cp/Cv; the probe prints both. On the gas row they are 1.27958 and
1.33194; on the liquid row 1255.27 and 1.26395; on the two-phase row 1965.17 and 1.34540.
**The DTO sets no density** - every row prints `density_kg_per_m3=NaN`, so the study's liquid
sizing never receives one from a load. `bo_no_fluid` is the class's other branch: k = 1.3,
Z = 1.0 and no molar mass, with its own warning. A zero or negative inflow is accepted and
answers zero with a warning; the port allows zero and refuses a negative one.

## The control-valve failure relief load

`process_control_valve_failure_relief.tsv` is `ControlValveFailureRelief.calculate` from an
explicit area, the default downstream pressure, a Cv, a Cv with an erosion margin, a
subcritical downstream pressure, no area and the no-fluid branch.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe control_valve_failure_relief \
  > captures/process_control_valve_failure_relief.tsv
```

The explicit 1.01325 bara downstream and the unset default answer identically. The erosion
margin multiplies the rate by itself (2.888 → 16.710 for 1.25 on 13.368). Subcritical flow
is 2.596 against the choked 2.888. Neither an area nor a Cv answers zero with a warning.

## The check-valve leak relief load

`process_check_valve_leak_relief.tsv` is `CheckValveLeakRelief.calculate` over the default
1 % leak fraction, a fraction that is clamped to 0.1 %, a subcritical downstream pressure, a
zero diameter and the no-fluid branch.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe check_valve_leak_relief \
  > captures/process_check_valve_leak_relief.tsv
```

The 0.0005 fraction is clamped to 0.001 and the rate is exactly a tenth of the default row's
(0.05269 against 0.52690), with the clamp warning appended last. A zero diameter answers
zero.

## The tube-rupture relief load

`process_tube_rupture_relief.tsv` is `TubeRuptureRelief.calculate` over two open ends, one
open end, a subcritical low-pressure side, zero open ends and the no-fluid branch.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe tube_rupture_relief \
  > captures/process_tube_rupture_relief.tsv
```

One open end is exactly half the two-end rate. **A count below one is silently reset to two**:
`tr_zero_ends` answers the two-end rate and appends the reset warning. The port refuses the
count rather than reproducing the factor-of-two reset.

## The overpressure protection study

`process_overpressure_protection_study.tsv` is `OverpressureProtectionStudy.evaluate` over a
governing gas case with a smaller second scenario, a liquid case with a stated density, a
two-phase case with the omega inputs, no credible scenario, a zero-rate governing case, a
capacity shortfall, an acceptance failure, a fire case and an empty study.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe overpressure_protection_study \
  > captures/process_overpressure_protection_study.tsv
```

**A zero-rate row still governs and the acceptance check still runs**: `study_zero_rate` has
no sizing (the areas are NaN) but a present acceptance. The empty and no-credible studies
share the one message and publish no acceptance. The selected capacity is
`rate * selected / required` (2.0 × 1.287 / 0.83214 = 3.0932 on the gas case). The basis
string uses the cause label, not the scenario name, and the liquid case takes its stated
600 kg/m³ because no load publishes a density.

## The overpressure acceptance

`process_overpressure_acceptance.tsv` is `OverpressureAcceptanceChecker`'s accumulation
factor, allowable pressure, margin and verdict over the fire, single non-fire, multiple
non-fire, equality and exceeded states.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe overpressure_acceptance \
  > captures/process_overpressure_acceptance.tsv
```

**Fire ignores `multipleDevices`** and takes 1.21, while non-fire takes 1.10 for one device
and 1.16 for several. Acceptance is `peak <= allowable`, so the equality row is accepted.

## The pipeline pressure protection

`process_pipeline_pressure_protection.tsv` is `PipelinePressureProtectionCalculator`'s
maximum incidental pressure, design margin, the three booleans and the three-verdict
screening.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pipeline_pressure_protection \
  > captures/process_pipeline_pressure_protection.tsv
```

The verdict is fully-rated first, then the two barriers, else insufficient; a source at the
design pressure is fully rated and a barrier at its limit is adequate.

## The relief disposal network

`process_relief_disposal_network.tsv` is `ReliefDisposalNetwork`'s simultaneous sum, peak
single contribution, governing contributor and the per-row kg/hr echoes over all-simultaneous,
mixed, tied, all-zero and empty networks and a negative rate.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe relief_disposal_network \
  > captures/process_relief_disposal_network.tsv
```

**The peak is over every contribution, simultaneous or not**, and a strict `>` makes the
first row win a tie. An empty network is a defined state (zeros and no governing
contributor); a negative rate is accepted and subtracted from the total. The port refuses
the negative rate.

## The TR3001 compliance

`process_tr3001_compliance.tsv` is `TR3001ComplianceChecker`'s six checks in order over a
fully compliant study, no credible scenario, an unsized governing case, a capacity failure,
an acceptance failure, the fire-basis review, a non-fire cause, a null acceptance and an
empty scenario list.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe tr3001_compliance \
  > captures/process_tr3001_compliance.tsv
```

**The capacity check is skipped only when no governing case exists**, the acceptance check
only when acceptance is null, the fire-basis check only for FIRE and the dynamic check only
for FIRE or blocked outlet. `isCompliant` ignores needs-review. The fire-basis needs-review
branch is reachable only through a directly constructed acceptance (the class's study
emits 1.10 / 1.16 / 1.21, all at or above 0.20), and the INFO status is never emitted. The
requirement ids, titles and details are prose and are not carried.

## The dense-gas dispersion

`process_heavy_gas_dispersion.tsv` is `HeavyGasDispersion`'s reduced gravity, Britter
parameter and downwind distance to a concentration ratio, over the identical state behind
`process_gas_dispersion.tsv`'s `pr_methane_forced_heavy`, the alpha floor, equal densities,
a source lighter than air, and the constructor and ratio guards.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe heavy_gas_dispersion \
  > captures/process_heavy_gas_dispersion.tsv
```

**The published `britterParameter` is unfloored while the distance floors it at 0.01**:
`alpha_floor` has `alpha = 0.007985206924768607` and `b = 0.5`. `reducedGravity` is signed
and the fit uses `|g0|`, so `buoyant_source` (lighter than air) still gives a finite
distance. `equal_density` has `g0 = alpha = 0` and the floor carries the 10.011865 m
answer. The two methane rows are the cross-check against the analyzer's dense arm:
0.044 → 9.76535507728693 m and 0.022 → 17.602061561927734 m, the analyzer's
`distance_to_lfl_m` and `distance_to_half_lfl_m`.

## The hazardous-area classification

`process_hazardous_area.tsv` is `HazardousAreaCalculator`'s effective source diameter, LFL
mass fraction, de-rated hazardous distance and zone over the class's documentation state,
the safety-factor and ambient-density overrides, a tenfold flow, both other release grades,
and the constructor and setter guards.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe hazardous_area \
  > captures/process_hazardous_area.tsv
```

The defaults are `ambient_density = 1.225 kg/m3`, `safety_factor = 0.5` and
`release_grade = SECONDARY`; the grade maps continuous → Zone 0, primary → Zone 1 and
secondary → Zone 2. The LFL is converted mole to mass with `M_air = 0.028964`, and the
target is the de-rated `k Y_LFL`. `summary()` is prose and is not captured.

## The toxic-threshold library

`process_toxic_library.tsv` is `ToxicLibrary`'s ten chemicals, five aliases, the measured
case-sensitivity states, three unknown names and the ppm → kg/m³ conversion at two
pressures plus the class's unguarded negative-ppm, zero-temperature, zero-pressure and
zero-molar-mass states.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe toxic_library \
  > captures/process_toxic_library.tsv
```

**The javadoc's case-insensitive lookup is narrower than the code**: `get` tries the exact
map key then `toLowerCase()`, so the eight formula keys and their mixed forms are
exact-case only — `h2s`, `H2s`, `hcn`, `Hcn`, `hf`, `hcl` answer unknown while `H2S` and
`HCN` answer their row — and only the five spelled-out aliases and the two lowercase names
are case-insensitive. The threshold outputs are ppm by mole. `ppmToKgPerM3` takes
**bara**, uses the class's own `R = 8.314` rather than the analyzer's `8.314462618`, and
does not guard a negative ppm or zero temperature, pressure or molar mass; those rows are
evidence and the port refuses them.

## The blowdown pressure profile

`process_blowdown_pressure_profile.tsv` is `BlowdownPressureProfile`'s step and linear
lookups over the workbook profile, the 87/80/74 bara linear profile, both endpoint clamps,
the absolute `1e-10` near-equality on both sides and the gauge offset.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe blowdown_pressure_profile \
  > captures/process_blowdown_pressure_profile.tsv
```

The workbook profile is the class's own `fromMinutesAndBara` grid (25 points, 5 s apart at
the class's nine-decimal minutes), so `pressureBaraAt(110.0)` finds the 33.0255 bara node
through the step rule even though `110` is not a grid time. **The near-equality is absolute
and `< 1e-10`**: at `5 - 5e-11` the step lookup snaps to the node (80.0 bara) while at
`5 - 2e-10` it returns the previous point (87.0); linear interpolates between them. The
gauge pressure is the absolute minus the offset, default 1 bara.

## The pipe fire-rupture material

`process_pipe_fire_rupture_material.tsv` is the six workbook material tables at 600 °C and
100 MPa, 22Cr at 800 °C, both endpoint clamps, a custom curve and its clamps, and the six
substring aliases.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pipe_fire_rupture_material \
  > captures/process_pipe_fire_rupture_material.tsv
```

**The selector is lowercased `contains`, in order**: `superduplex`/`25cr`, then
`22cr`/`duplex`, then `316`, then `360`/`x52`/`5l`, then `235`/`a106`, then `6mo`/`6 mo`;
`SUPERDUPLEX`, `25Cr`, `API 5L-X52`, `6 Mo`, `A106` and `316` resolve as the class does.
All six tables use the 0–1350 °C grid and density 7850, with the workbook's literal 1450 °C
and repeated 574.3566 °C entries. Interpolation clamps at both ends. The temperature
correction factor is exactly 1 above the 900 °C limit; the strain rate is
`strainEffect A sinh(alpha max(0, stress))^n exp(-corr activationT / T)` per minute, with
the class's `+273.0` absolute temperature.

## The pipe fire rupture

`process_pipe_fire_rupture.tsv` is `PipeFireRuptureStudy.run()` over the workbook Pipe 1
state with its full history, a 10 s no-rupture state, the built-in and explicit small-jet
pair, SS 316, a liquid state, the gas-thermal-mass pair, the pool fire, a PFP factor and the
constructor and builder refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pipe_fire_rupture \
  > captures/process_pipe_fire_rupture.tsv
```

**The workbook state ruptures at 115.0 s**, not 110 s: the class's own test allows
`110 ± 5`, and the state's accumulated strain crosses the limit at the 115 s step
(0.9826 against 0.4844). The captured release is 22.344 kg/s two-sided, against the test's
`21.9 ± 1`. The 115 s pressure is 32.0255 barg because the class's nine-decimal minute grid
puts 115 s just after a node and the step rule returns the previous one. **A no-rupture
result carries no release estimate at all** — the builder is handed null, so the class's
zero-filled `releaseEstimate(null)` branch is dead on that path. `spreadsheetGasThermalMass`
defaults to **true**; the pair shows its effect. The gas release uses the initial
temperature in its `sqrt(MW/max(1, T0+273))` denominator, and the gas mass uses
`max(0, barg) 1e5` as if it were absolute.

## The vessel rupture

`process_vessel_rupture.tsv` is `VesselRuptureAnalyzer.analyze` over the severe X65 ramp
(which ruptures at t = 0), the mild X65 state, the bare and insulated LPG cases, the
fourteen API 5L grades, X90 and the `L450` alias, and the constructor and history guards.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe vessel_rupture \
  > captures/process_vessel_rupture.tsv
```

**The jar's design database answers the grade query** (`dataSource` says
`MaterialPipeProperties`), and its values equal the built-in fallback for the grades
measured; X90 falls back to the explicit 620/695 MPa row. The retained-strength curve is the
generic carbon-steel grid (1.00, 0.95, 0.85, 0.72, 0.52, 0.32, 0.16, 0.07, 0.03 at
293.15…1073.15 K). Rupture is the first margin `<= 0` with the class's linear crossover;
a first-point crossover reports that point's time, so the severe X65 state ruptures at 0.
The class's javadoc says the times must be strictly increasing and the code does not check:
the non-monotonic evidence block is accepted, and the port refuses it.

## The self-heating family

`process_semenov_self_heating.tsv` is `SemenovSelfHeatingAnalyzer.analyze` on the class
test's V = 0.01 m3, S = 0.3 m2, h = 10 W/(m2 K), E = 110 kJ/mol and P = 5e13 W/m3 state at
400 K, at its reported critical temperature, 40 K below it, 10 K above it, a 0.2 m2 bulky
body, a marginal-ratio row and a state whose critical temperature cannot be bracketed.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe semenov_self_heating \
  > captures/process_semenov_self_heating.tsv
```

**`psi_crit` is `1/e` and the critical temperature is a bisection on [150, 2000] K with a
1e-4 K tolerance and a 200-iteration cap.** At the returned temperature `psi_ratio` is
`1.0000004`, not 1, so the class's own critical state screens as `self_ignition`; the
subcritical row is 40 K below it. The bracket test returns `NaN` when `psi(150)` is already
above critical or `psi(2000)` below it, and that row carries the class's bracket warning
ahead of the always-present uniformity warning.

`process_porous_media_self_heating.tsv` is `PorousMediaSelfHeatingAnalyzer.analyze` over the
five geometries at one state, the slab at its reported critical half-dimension, 0.25x,
0.95x and 2x that dimension, the pipe-insulation configuration, a not-bracketed state and
the `setKinetics` identity pair.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe porous_media_self_heating \
  > captures/process_porous_media_self_heating.tsv
```

The shape table is 0.878 slab, 2.000 infinite cylinder, 3.322 sphere, 2.520 cube, 2.760
equicylinder. **At the closed-form critical dimension `delta_ratio` is
`0.9999999999999952`, below one, so the verdict is `marginal`** - the class's own test
allows `1 ± 1e-6` - and the critical temperature on that row is `429.9999930` K, a residue
below the 430 K boundary. `forPipeInsulation(50 mm, 180 C)` sets the slab, uses the full
thickness as the half-dimension and prepends its conservative-bounding note; `setKinetics`
and the combined pre-factor produce bit-identical `delta`.

`process_self_heating_induction.tsv` is `SelfHeatingInductionSolver.solve` on the class
test's slab (r = 0.05 m, lambda = 0.09 W/(m K), rho c = 1.8e5 J/(m3 K), E = 110 kJ/mol,
P = 5e13 W/m3, 21 nodes, a 5-day cap) 20 K above and 10 K below the Frank-Kamenetskii
critical temperature, 60 K above, on the sphere, from a pre-heated start, and 0.5 K above
the critical point; the cube refusal closes it.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe self_heating_induction \
  > captures/process_self_heating_induction.tsv
```

The step is the smaller of the conduction limit `0.4 dx^2/(2 (j+1) alpha)` and a
reaction-limited `0.02 (R T^2/E) rho c / (P exp(-E/RT))`, clamped to the remaining time; the
run ends on ignition at the boundary plus 100 K, on the steady heuristic
`maxRate (maxTime - time) < 0.1` after a step, or at the maximum time. The +20 K case ignites
at 3631.288 s with a 100.147 K rise; the -10 K case reaches a steady 7.859 K rise. **At
+0.5 K the transient reaches a steady profile at 83837.5 s with a 21.877 K rise while
Frank-Kamenetskii predicts ignition** - the two models agree away from the critical point
(the class test's offsets are -40, -20, 25 and 50 K) and this row records where they part.
The retained history is decimated (365 and 340 samples here), so the capture prints its
count and its first and last three points rather than every row.

`process_basket_test_regression.tsv` is `BasketTestRegression.regress` on the four-point
cube set whose critical temperatures come from the porous model at lambda 0.09, a mixed
cube/sphere/cylinder set, a fit without a conductivity, a two-point fit and the two
refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe basket_test_regression \
  > captures/process_basket_test_regression.tsv
```

The four-point fit recovers E = 109999.99971 J/mol, P = 5.0000023e13 W/m3 and
`r^2 = 0.99999999999994`; without a conductivity P is `NaN` with the class's warning; a
two-point fit is exact with `r^2 = 1.0` and the recommendation warning. Fewer than two
points and equal critical temperatures are refused with the class's messages.

## The HAZID worksheets

`process_hazop_template.tsv` is `HAZOPTemplate.generateGrid` over two parameters, one
parameter and none, the manual row from the class test, and the seed table
`fromProcessSystem` applies, read off a flowsheet with one unit of each branch (a Stream,
a ThrottlingValve, a Separator, a Compressor, a Cooler, a Pump and a PipeBeggsAndBrills).

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe hazop_template \
  > captures/process_hazop_template.tsv
```

The grid runs **parameter by parameter, and inside each parameter the seven guide words in
enum order**: NO, MORE, LESS, REVERSE, AS_WELL_AS, PART_OF, OTHER_THAN. Two parameters give
fourteen rows; no parameters give an empty worksheet; every generated cell is `TBD` and the
recommendation is absent. The seed table is one row set per equipment branch - separator or
scrubber (five rows), compressor or expander (four), pump (three), valve (three), the
heat-exchanger words (three), pipe or pipeline (three), and everything else, including a
Stream, the four-row default. The match is a lower-case substring test in that order. The
last block seeds the separator and then appends the FLOW grid - **the seed rows first**,
which is the one order the class's own API produces.

`process_fmea_worksheet.tsv` is `FMEAWorksheet` on the class test's two entries, a tie, a
threshold equal to an RPN, an empty worksheet and the S/O/D refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe fmea_worksheet \
  > captures/process_fmea_worksheet.tsv
```

`RPN = S O D`: the class test ranks 120 ahead of 108 and a threshold of 110 keeps one. **Two
entries with the same RPN keep caller order** - `Collections.sort` is stable - and a
threshold equal to an RPN includes it. S, O or D outside `[1, 10]` is refused with
`S, O, D must each be in [1, 10]`.

`process_hazop_consequence_population.tsv` is `HazopConsequenceAutoPopulator`: the whole
catalogue, every equipment category against every flow guide word, a non-flow fallback, the
manual lookup, and six populated nodes (a manual node, a compressor, a separator, a valve, a
stream, a preserved row) plus an empty node.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe hazop_consequence_population \
  > captures/process_hazop_consequence_population.tsv
```

There are **eleven generic mappings and six equipment-specific ones**, seventeen in the
catalogue. A flow deviation with no equipment entry receives the neutral fallback - `"<GUIDE>
FLOW on <category> equipment has topology-dependent causes and consequences; facilitator
confirmation required"` - and its recommendation begins `Facilitator confirmation required:`;
a non-flow deviation falls back to the generic table. Only null, blank or `TBD` cells are
filled: a row with existing text is copied unchanged. The equipment category is a lower-case
substring test in the order stream, valve, pump, compressor or expander, separator or
scrubber, the heat-exchanger words, pipe, else other.

`process_mah_bow_tie_skeleton.tsv` is `MahBowTieBuilder.build` over all eleven ISO 17776 MAH
types, with the null-type refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe mah_bow_tie_skeleton \
  > captures/process_mah_bow_tie_skeleton.tsv
```

Each type carries its default threats, consequences and barrier classes with ids `T1...`,
`C1...` and `B1...`, a threat frequency of `0.001` per year, a consequence severity of `4`
and a barrier PFD of `0.01`. The counts run from two to five threats, two to four
consequences and three to eight barriers. The skeleton is the input to `process.bow_tie`;
it does not compute the risk.

## The safety-review worksheets

`process_api14c_safe_chart.tsv` is `Api14cSafeChartBuilder` over a flowsheet with one unit of
each classification branch (a Stream, a Separator, a GasScrubber, a Tank, a FiredHeater, a
PipeBeggsAndBrills, a Compressor, a Pump, a Cooler and a WellFlow), with `V-101` declared
present `PSH` and `PSV`, the assuming-complete build, and the empty chart.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe api14c_safe_chart \
  > captures/process_api14c_safe_chart.tsv
```

The class stores each required set in a **`HashSet`**, so the capture prints membership in
`Api14cSafetyAnalysisTable.deviceOrder()` - the device enum's declaration order - and never
the set's iteration order. The classification is a lower-case substring test on the Java
simple class name in the order scrubber/separator/flashdrum/knockout/(flash and drum), tank,
heater/furnace/reformer, pipe/flowline/riser, compressor/expander, pump, the heat-exchanger
words, well, else **skip the row**. The `Stream` is skipped; an undeclared equipment has an
empty present set; `buildAssumingComplete` ignores declarations.

`process_barrier_register_validation.tsv` is `BarrierRegister.validate` over a valid register
and one register per rule, plus the linked-twice, shared-standard and unlinked states.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe barrier_register_validation \
  > captures/process_barrier_register_validation.tsv
```

The findings are messages, not ids. **A linked barrier is validated once per SCE that
contains it** (the same invalid barrier appears twice when linked twice); **an unlinked
barrier gets only the not-linked finding**; and **a standard linked by two barriers is
validated twice**. Traceability is (`documentId` or `sourceReference`) and `excerpt`;
a barrier is also traceable through its linked standard, and an SCE through its barriers.

`process_s001_secondary_pressure_protection.tsv` is
`S001SecondaryPressureProtectionCriteria.evaluate` over the four pressure bands, a complete
pass, a missing basis, null and false leakage, an explicit target, proof-test intervals of 6,
13, -6 and 0, and the empty criteria.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe s001_secondary_pressure_protection \
  > captures/process_s001_secondary_pressure_protection.tsv
```

The bands are `event > 2 design -> 1e-5`, `> test -> 1e-4`, `> design -> 1e-3`, else `1e-2`.
**The class's `<= 12` proof-test test passes `-6` and `0`**, so both blocks answer
`acceptable=true` with a complete basis; the port refuses a non-positive interval and keeps
both rows as the evidence.

`process_s001_clause10_review.tsv` is `ProcessSafetySystemReviewEngine.evaluate` over the
class's four-item example, the three fail states, the empty input, an empty item, utility
false and missing, a gated item, an alias-only item, a duplicate function id, a first-alias
parse failure and the value-coercion block.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe s001_clause10_review \
  > captures/process_s001_clause10_review.tsv
```

**The synthetic `CLAUSE10-COVERAGE` result comes first**, then one result per item; the
empty input has the coverage result alone and answers `PASS_WITH_WARNINGS`. A boolean key is
tri-state: absent -> WARNING/HIGH, false -> FAIL/CRITICAL, true -> PASS/LOW. The coercion is
Java's: `Double.parseDouble` trims, accepts `NaN`, `Infinity` and a trailing `f`/`d` (so
`1.5f` is `1.5`), and a first-present alias with an unparseable value yields the default
rather than falling through. The class evaluates two items with the same `functionId`; the
port refuses them.

`process_gas_blowby.tsv` is `GasBlowbyAnalyzer.analyze` over a choked and adequate state, a
subcritical and inadequate state, the critical-ratio boundary, a zero margin, the no-capacity
state, the unit-string aliases and the restriction-diameter setter.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe gas_blowby \
  > captures/process_gas_blowby.tsv
```

**The standard state is 15 °C and 101325 Pa**, not 0 °C. Equality at the critical ratio is
choked and a zero margin is adequate. A missing capacity publishes `NO_RELIEF_DATA` with
`relief_adequate=false` and a NaN margin; the gas-derived `k` and molar mass are not carried,
so the capture states them explicitly.

`process_pump_deadhead.tsv` is `PumpDeadheadAnalyzer.analyze` over a within-rating state, an
exceeded rating, rating equality, no rating, an exceeded temperature rise, the absent
density/specific-heat path, the unit-string aliases and a changed minimum-flow efficiency.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pump_deadhead \
  > captures/process_pump_deadhead.tsv
```

The defaults are a shut-off ratio of 1.20 and a minimum-flow efficiency of 0.30; equality with
the rating is within it, while the temperature-rise test is strict. Without density or
specific heat the shut-off head and rise are absent and `temp_rise_exceeded` is false.

`process_vacuum_collapse.tsv` is `VacuumCollapseAnalyzer.analyze` over a pure-methane cool
with no vacuum, a methane/propane cool that condenses below atmospheric, a state below the
external rating, no rating (the class's 0-bara full-vacuum assumption), a make-up setpoint,
five cooling steps, the unit-string aliases and a cold end above the initial temperature.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe vacuum_collapse \
  > captures/process_vacuum_collapse.tsv
```

The fluid is a `SystemPrEos` on the classic mixing rule, so the port's databank PR is the
same state. The sweep holds the molar volume and runs a `TVflash` at every step; the capture
prints the final and minimum pressures and the make-up gas, not the cooling curve. An absent
rating is 0 bara and still yields a verdict; the cold-end refusal is the class's own message.

`process_settle_out_pressure.tsv` is `SettleOutPressureAnalyzer.analyze` over two and three
compartments, a within and an exceeded rating, rating equality, a stated settle temperature,
no rating, the unit-string aliases and the one-compartment refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe settle_out_pressure \
  > captures/process_settle_out_pressure.tsv
```

No gas is supplied, so every compartment's Z and the settle-out Z are exactly 1.0 - the
class's own no-gas basis. The settle temperature is the mole-weighted mean unless stated;
equality with the rating is within it; the class refuses fewer than two compartments.

`process_runaway_reaction.tsv` is `RunawayReactionAnalyzer.analyze` over the no-MAT bands at
5, 50 and 200 K, an acceptable and a marginal MAT state, an exceeded and gassy state, the
TMR pair and the unit-string aliases.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe runaway_reaction \
  > captures/process_runaway_reaction.tsv
```

Without a MAT the verdict is `RUNAWAY_RISK` at an adiabatic rise of 200 K and `MARGINAL` at
50 K, both inclusive; with a MAT the exceeded test is strict and a margin below the
acceptable 50 K is marginal. The enthalpy sign is ignored; the TMR needs both a positive
activation energy and a positive initial heat-release rate.

`process_mdmt.tsv` is `MDMTCalculator.getMDMT_C` and `isAcceptable` over the four curves at
25 mm, a 0.35 stress ratio, the 6 and 100 mm clamps and a 150 mm input outside them, and a
passing and a failing cold-service state.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe mdmt \
  > captures/process_mdmt.tsv
```

The four curves are the class's analytic approximations of ASME Fig. UCS-66, not the figure's
table. The thickness is silently clamped to `[6, 100]` mm; the stress-ratio reduction is 55 K
at or below 0.35, zero at or above 1.0, and linear between. The capture prints both °C and K.

`process_piping_fiv_gas.tsv` is `PipingFivScreening.screenGas` over a low state, the exact
0.3, 0.5 and 1.0 likelihood boundaries, a D/t factor above its 40 floor, a branch factor,
both ends of the pulsation and support-quality clamps, and each refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe piping_fiv_gas \
  > captures/process_piping_fiv_gas.tsv
```

The bands are exclusive upward: 0.3 is medium, 0.5 high and 1.0 very high. The pulsation
factor is clamped to `[1, 4]` and the support-quality factor to `[1, 3]`; the clamps are
silent in the class, and the port publishes the applied value. The D/t factor is floored at
1 for D/t at or below 40.

`process_piping_fiv_liquid.tsv` is `PipingFivScreening.screenLiquid` over the same boundaries
and clamps, with the liquid energy term `v/6` and the 0.10 branch coefficient.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe piping_fiv_liquid \
  > captures/process_piping_fiv_liquid.tsv
```

`process_acoustic_induced_vibration_screening.tsv` is
`AcousticInducedVibrationScreening.screen` over a low, a medium and a very-high state, a
zero downstream pressure, `bandFor` at the exact -10, 0 and +10 dB boundaries and just
below each, and every refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe aiv \
  > captures/process_acoustic_induced_vibration_screening.tsv
```

The class takes the molecular weight in g/mol and converts mass flow to lb/s and temperature
to °R inside the Carucci-Mueller correlation; the port declares kg/mol and converts before
the same expression. A downstream pressure at or above the upstream one is refused; zero is
legal. The bounds are exclusive upward: -10 dB is medium, 0 high and +10 very high.

`process_flow_induced_pulsation_screening.tsv` is `FlowInducedPulsationScreening.screen`
over closed and open terminations, locked and unlocked branches, an edge radius, a custom
Strouhal number, one-three-and-five-mode evaluations, all four likelihood bands, a locked
but negligible state, and each refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe pulsation \
  > captures/process_flow_induced_pulsation_screening.tsv
```

The lock-in envelope is `[0.8 f, 1.2 f]` inclusive, and only the strongest locked mode's
`1/(2n+1)` weight enters the severity. A branch with no locked mode, or with a severity below
0.05, is low; 0.3 and 1.0 are the upper bands. The effective width is `pi d/4 + r`, not an
area. The capture prints every mode's frequency, envelope and resonance velocity.

`process_norsok_p002_compliance.tsv` is `NorsokP002ComplianceChecker` over all seven
criteria passing, all seven failing, equality at each default limit, custom limits, the two
recorded checks and the empty checker.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe norsok_p002 \
  > captures/process_norsok_p002_compliance.tsv
```

Every comparison is inclusive (`value <= limit`); the defaults are 0.7 Mach, 200000 and
100000 kg/(m s²) momentum flux, 60 m/s and 1e-3 carry-over. The two recorded criteria carry
no value or limit (the class stores NaN). A passing report covers only the supplied point
checks, not conformity with the whole standard.

`process_sts0131_gate.tsv` is `Sts0131Gate` over the empty gate, each of the six checks
passing and failing, a mixed gate and the non-positive-area refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe sts0131 \
  > captures/process_sts0131_gate.tsv
```

The PSV margin is `(selected - required)/required` and passes at equality; the MDMT test is
`minimum wall >= design`, and the trapped-liquid test fails on a predicted rupture. The
declared `WARNING` severity is emitted by no builder. `TrappedLiquidFireRuptureResult.builder`
is package-private, so the trapped rows are built by reflection.

`process_inherent_safety.tsv` is `InherentSafetyEvaluator` over a mixed score set, the
zero-initialised evaluator, the 0 and 10 boundaries and both out-of-range refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe inherent \
  > captures/process_inherent_safety.tsv
```

An unset pillar is zero, so an empty evaluator answers an index of zero. The index is the
simple mean of the four pillars. Notes and the report are presentation.

`process_alarp_audit.tsv` is `ALARPAuditReport.evaluate` over an implemented and a rejected
measure, the exact threshold, zero risk (the class's +Infinity), zero cost, a custom VSL and
disproportion factor, the empty audit and both negative refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe alarp \
  > captures/process_alarp_audit.tsv
```

`ICAF = cost/risk`, or +Infinity at exactly zero risk; a measure is implemented at or below
`VSL * GDF`. The default VSL is 30 MNOK and the default disproportion factor 3.0. The currency
is NOKs in every case, and the class validates neither VSL nor the factor.

`process_escalation_graph.tsv` is `EscalationGraphAnalyzer` over a three-node chain, a
no-propagation state, threshold equality, a two-path cumulative load, a star, a cycle, a
duplicate item row and the unknown-initiator and unknown-exposure refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe escalation \
  > captures/process_escalation_graph.tsv
```

Failures propagate to a fixed point: each pass sums the load from every currently failed
source and fails every target at or above its threshold. The class's sets are unordered, so
the capture sorts them; a duplicate `addItem` keeps the last threshold, and no exposure
exists between the two calls to show the class's edge-clearing quirk.

## The PSV latch

`process_psv_valve.tsv` is `PsvValveModel` one step at a time: below the set pressure, at the
set pressure, latched above the reseat pressure, reseating below it, a second pop from a
closed two-cycle state, a subcritical discharge and the constructor and mass-flow refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe psv_valve \
  > captures/process_psv_valve.tsv
```

The valve opens when closed and `P >= Pset`, and closes only at `P <= Pset (1 - blowdown)`;
the cycle counter increments on the closed-to-open transition alone. The flow is the API 520
orifice form with `Kd = 0.975`, choked at the critical ratio and subcritical above it. The
capture prints the state **before** the update as `was_open`/`prior_cycle_count`, because
those are the model's one-step inputs; an open valve necessarily carries at least one pop.

## The blowdown simulator

`process_depressurization.tsv` is `DepressurizationSimulator` over a cold four-component gas,
the same gas for 900 s (the API 521 criteria), a wall-routed fire, the jet-fire preset, the
explicit flux overload, a two-phase inventory under vapour, bulk and auto withdrawal, a pure
supercritical gas and a pure two-phase liquid.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe depressurization \
  > captures/process_depressurization.tsv
```

The mole basis is aligned to the vessel volume before the first row, so `initialPressureBara`
(the pre-alignment flash) and `point_0` (the aligned state) can differ. AUTO and VAPOUR
discharge the **lightest** phase when the flash is multiphase and its density is at most
300 kg/m3; a step removes at most 25 % of that phase. The pressure is then set by a VU flash
at the vessel volume and the new internal energy: a pure feed whose energy lies between the
saturated values takes `VUflashSingleComp` (which reads the system pressure and never reads
the volume), everything else takes `OptimizedVUflash`. The catch is the fallback counter:
a flash failure replaces the state with `P = m R T/(MW V) Z` floored at the back pressure. The
900 s run is evidence, not a case: 901 points are decimated to 57 rows with `stride=16`. The
two-phase states show why withdrawal mode matters: vapour withdrawal leaves 10014 kg and
5.20 MPa, bulk drains to 9716 kg and 5.66 MPa.

## The depressurization acceptance

`process_depressurization_acceptance.tsv` is `STS0131AcceptanceCriteria.evaluate` over a
three-row synthetic trajectory: a passing state, one failing each of pressure, mass and fire
rate, no criteria at all, an escape-limited state, equality at every limit, a limit beyond
the last sample and the empty-trajectory refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe depressurization_acceptance \
  > captures/process_depressurization_acceptance.tsv
```

The limiting time is the last sample time, reduced by the positive escape and rupture times
and floored at zero; pressure and mass are linearly interpolated, and the peak discharge rate
is the maximum at or before that time, starting at 0. Each criterion passes when unconfigured
or at `value <= limit`. The class stores NaN for an unconfigured criterion, so the model
publishes the criterion absent and its `*_configured` flag false.

## The vessel filling

`process_vessel_filling.tsv` is `VesselFillingSimulator` over a mixture with no wall, pure
methane with no wall, a lumped wall, the Woodfield mixed-convection film coefficient, and a
liner-limited state that the charging heat violates.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe vessel_filling \
  > captures/process_vessel_filling.tsv
```

The inlet specific enthalpy is flashed once at the supply state on a separate fluid; the
vessel moles are then scaled to `density x volume`. Each step adds `mdot dt`, exchanges heat
with the lumped wall, scales the moles and VU-flashes; the fallback here is
`P = m R T/(MW V)` with neither Z nor a back-pressure floor. The 600 s runs keep 1201 points
and are decimated to 59 rows (`stride=21`). The default wall is 1 kg when none is set, and
the temperature clamps live in the class, not the caller.

## The blocked-outlet overpressure

`process_blocked_outlet_overpressure.tsv` is `BlockedOutletOverpressureAnalyzer` reaching the
relief set pressure in 71 s from a 2 kg/s feed, and not reaching it in a 20 s low-flow state.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe blocked_outlet \
  > captures/process_blocked_outlet_overpressure.tsv
```

The analyzer is a `VesselFillingSimulator` run with the relief set pressure as its target;
the time to demand is the first recorded sample at or above the set, with no interpolation.
`simulated_horizon` is the configured horizon, not the elapsed time.

## The non-equilibrium blowdown

`process_non_equilibrium_blowdown.tsv` is `NonEquilibriumBlowdownModel` on a rich methane/
propane/butane inventory, fire-exposed with the class's test parameters, with the default
parameters, and the single-phase-feed refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe non_equilibrium \
  > captures/process_non_equilibrium_blowdown.tsv
```

There is no fire-off switch: the default flame parameters act on `4 V^(2/3)` when no exposure
is set, and the default wall mass is 1 kg, which the default fire heats to the flame
temperature in one step; that second state is evidence of the default instability, not a
design case. The pressure is set by a TV flash of the gas zone at the gas volume, the wetted
wall drives Rohsenow boiling capped at `critical_heat_flux`, and a zone-flash failure breaks
the march and increments the counter.

## The multi-vessel blowdown study

`process_multi_vessel_blowdown_study.tsv` superimposes two hand-built linear-decay sources on
a common grid with no header, a 0.2 m header that exceeds Mach 0.7 and a 0.8 m header that
passes, plus the empty-study refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe multi_vessel \
  > captures/process_multi_vessel_blowdown_study.tsv
```

The source rows are printed as the `sample_<n>_*` lines, in first-appearance order, so a case
can replay them as the long-form input. A source returns its first flow at or before its
first sample and zero at or after its last; the peak is the first strictly positive total, so
ties select the earliest grid index. The model takes precomputed trajectories only: a
simulator instance is not a record row.

## The dynamic PSV sizing

`process_dynamic_psv_sizing.tsv` is `DynamicPsvSizingStudy` on a 50 bara gas and the
low-pressure small-vessel corner, plus the constructor and blowdown refusals.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe dynamic_psv_sizing \
  > captures/process_dynamic_psv_sizing.tsv
```

The steady area is the API 521 gas equation with `Kd = 0.975` and the conventional back-
pressure correction; the dynamic area is the bisection result that keeps the peak pressure at
the allowable accumulation. The dynamic march is an ideal-gas lumped vessel seeded from one
flash: `p_start = Pset x initial_pressure_fraction`, so the fluid's own stated pressure enters
only through the flash and Z. The two states give oversizing ratios of 2.50 and 3.19.

## The ESD response time

`process_esd_response_time.tsv` is `EsdResponseTimeSimulator` on the class's two tests, a
no-budget state, a zero-time detection against an equal budget and the empty-list refusal.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe esd_response_time \
  > captures/process_esd_response_time.tsv
```

The stage totals are plain sums, `within_budget` is inclusive, and a missing budget prints
`NaN` for the allowance and the margin. `addValve` is one final-element contribution of the
solenoid delay plus the stroke.

## The mass-balance leak sensitivity

`process_mass_balance_leak_detection.tsv` is `MassBalanceLeakDetector.calculateSensitivity` on
a methane/ethane inlet and outlet, with no linepack, a 100 m3 linepack at 0.1 bar and 0.5 K,
both flows zero, the negative setter clamps, and an SRK evidence row.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe mass_balance_leak_detection \
  > captures/process_mass_balance_leak_detection.tsv
```

The density printed beside each block is the inlet stream's bulk density, the quantity the
linepack term reads; a zero-flow stream reports 0. The setters clamp volume, fraction and the
uncertainties at zero and the window at one, and a zero reference flow prints `NaN` for the
fraction.

## The trapped inventory

`process_trapped_inventory.tsv` is `TrappedInventoryCalculator.calculate` on a two-phase
methane/ethane/n-butane state with equipment and pipe segments, a gas-only fallback, a
missing-evidence segment, a water-bearing multiphase state and an SRK evidence row.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe trapped_inventory \
  > captures/process_trapped_inventory.tsv
```

The densities are the flash's phases: the gas phase's, and the oil's, the aqueous's or the
class's 800 kg/m3 fallback. The warnings are the class's strings, in segment order before the
fallback. The SRK row is evidence: its liquid density is `1.06e-1` relative below the port's,
so it is declared uncased.

## The safety envelope

`process_safety_envelope.tsv` is `SafetyEnvelopeCalculator` on a methane/water fluid, the
wax feed and a methane/ethane binary, each with the five arms and an operating point.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe safety_envelope \
  > captures/process_safety_envelope.tsv
```

The hydrate fluid needs `setHydrateCheck(true)` and the wax feed needs its solid wax phase and
multiphase wax check; without them the arms write `NaN`. The class's phase curve is the last
arm: it is a failed all-zero curve on the hydrate fluid and a low-pressure branch on the other
two, so the port takes the curve as a supplied trace and its own generated branch is not
carried. The MDMT gamma is the port's EOS capacity ratio and runs up to `2.3e-1` below the
class's at the top of the hydrate range; the case says so.

## The trapped-liquid fire rupture

`process_trapped_liquid_fire_rupture.tsv` is `TrappedLiquidFireRuptureStudy.run` on a 50 bar
two-phase inventory and a 10 bar one, with the no-failure, flange, pipe, relief, passive-
protection and vapor-pocket states; the preamble prints the two inventories' masses.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe trapped_liquid_fire_rupture \
  > captures/process_trapped_liquid_fire_rupture.tsv
```

The wall is the class's explicit finite difference and the march records the point before the
events, so the failure step is the last row. The vapor-pocket state's event is at `0` s, where
the flashed inventory already carries gas; the pressure rise is `K beta dT` and the relief caps
it only when `reliefLimitsPressure` is true.

## The safety-system performance assessment

`process_safety_system_performance.tsv` is `SafetySystemPerformanceAnalyzer.analyze` on the
upstream test's deluge, fire-and-gas, PFP and quantitative-SIF registers, the
category-inference state, and the rule-coverage, instrumentation and element-fallback states.
Each assessment prints its metrics (a NaN skipped), its findings in the class's order with
message and severity, its instrument tags and its SIF names.

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ProcessProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe safety_system_performance \
  > captures/process_safety_system_performance.tsv
```

The class's `setPfd` also sets the effectiveness to `1 - PFD`, so the fire-and-gas barrier's
`0.99972` is the setter's arithmetic rather than a stored value. The finding messages are
presentation; the port carries one stable rule per check site in the same order.

### `process_cost_calculator.tsv`

`CostEstimationCalculator` at the pin: the pressure-factor steps, the nine material factors,
the eleven location factors, the six exchange rates, every correlation at and beyond its
validity range, the module stack and labour rates, the summary route and the vessel bill of
materials. Costs are USD magnitudes; the class's 2025 CEPCI of 840 against the correlations'
2019 reference of 607.5 is the ratio every correlation carries.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe cost_estimation \
  > captures/process_cost_calculator.tsv
```

The two deprecated weight-based vessel routes are printed as the class answers them; the
volume routes are the ones its subclasses reach. `summary_purchased` is unchanged at 50 000
because the calculator's material and location factors are at their defaults there.

### `process_cost_equipment.tsv`

The equipment estimators with no `ProcessSystem`: a trayed column with its reboiler and
condenser, the same column in SS316, a packed column, a zero-diameter column with its
auxiliaries off, two absorbers, and the separator whose sized vessel is built from the class's
own SRK feed. The separator block also prints the design's weight components and the base
class's bill of materials, so the port's weighted MTO can be held to it.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe equipment_cost \
  > captures/process_cost_equipment.tsv
```

The column and absorber estimators ignore their design object, so their states are stored
fields and their module stacks are zero - the class's `calculateCostEstimate` returns early
without a design. The separator's stack and labour are the class's own on the sized vessel.
The column's reboiler and condenser default on, so a state that wants neither states both
flags false.

### `process_cost_process.tsv`

`ProcessCostEstimate` on the class's own four-unit SRK flowsheet: the feed, the inlet
separator, the export compressor, the aftercooler and the JT valve. The capture prints each
unit's summary row, then the totals, the type and discipline splits, the project stack, the
nine operating-cost lines and the economics.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe process_cost \
  > captures/process_cost_process.tsv
```

The operating-cost walk reads `getDuty()` as kW although the cooler returns watts, so the
cooling-water line is the class's own thousand-fold duty; the case states the duty the walk
reads. The system weight and the weight-based capex are printed last.

### `process_cost_topsides.tsv`

`TopsidesFacilityCostEstimator` on the class's own four-unit gas train: a fixed-platform
North Sea estimate at a 1.35 location on a Class 3 basis, with a greenfield context. The
capture prints the process rows the estimator folds, then the ten capital lines, the two
summary lines, the module breakdown, the four project lines, the total topsides capex, the
weight basis, the nine MTO rows and the quality flags.

```bash
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ProcessProbe topsides_cost \
  > captures/process_cost_topsides.tsv
```

The electrical and HVAC allowance MTO weights are `NaN` in the class; the port publishes
`has_weight` false with a zero weight. The facility-type and context flags are the class's
own strings, and a Class 4 or coarser basis adds its not-detailed flag after them.

### The PVT laboratory captures

`PvtProbe` against the pin: twenty-three subcommands, one capture each, in the id's SI
units and with absent fields omitted. Compile once, then run each:

```bash
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar -d . PvtProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe saturation > captures/pvt_saturation.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe cce > captures/pvt_constant_mass_expansion.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe dle > captures/pvt_differential_liberation.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe cvd > captures/pvt_constant_volume_depletion.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe separator > captures/pvt_separator.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe swelling > captures/pvt_swelling.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe mmp > captures/pvt_mmp.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe property_sweep > captures/pvt_property_sweep.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe regression > captures/pvt_regression.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe tuning > captures/pvt_tune_to_saturation.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe aquifer > captures/pvt_van_everdingen_hurst.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe fetkovich > captures/pvt_fetkovich_aquifer.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe generalized_mb > captures/pvt_generalized_material_balance.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe relperm > captures/pvt_relative_permeability.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe cvd_mb > captures/pvt_cvd_material_balance.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe density_consistency > captures/pvt_gas_density_consistency.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PvtProbe separator_path > captures/pvt_separator_path.tsv
```

The evidence captures are the classes' own states. The CVD accounting is the analytic
binary and ternary paths, the published Whitson-Torp NS-1 Table 1 (seven rows, eleven
components), and the absent/unresolved/negative limits; `temperatureK` is a class field
no formula reads, so the capture does not state it as an input. The gas-density identity is
the Duvernay Table 18 nine-row set with the class's printed-precision bounds (eight
compatible, `Psat` not) plus the point, touching-interval, gap, dilute and sixteen-corner
cases. The separator path is the class test's PR mixture at one stage, two stages with
offgas condensation, three phases with water, and methane alone (whose gas/oil ratio is
absent). Its pressures are bara at the class boundary and Pa in the id's.

The four reservoir-property captures are the classes' own test states: the aquifer's
dimensionless-pressure kernel at the independent-reference times and its Carter-Tracy
recurrence, the Fetkovich march at the small-exposure boundary and both ramp directions, the
four generalized-balance fits with the refusals beside them, and every relative-permeability
table type. `exportAqutab` and `toEclipseKeyword` are reports, so only their arithmetic is
captured.

The probe reads a few private arrays by reflection, walking the superclass chain: that is
probe surface, not the class surface, and a field rename at a later pin breaks this file
rather than an id. Three blocks are evidence rather than expectations. The DLE capture's
350 K block records the class's phase-0 trace volume of 7e-10 m3, which makes its relative
volumes 2e5. The separator train's stage oil density is read before the carried phase's
physical properties are re-initialised, so it is the previous stage's density. The property
sweep has no wax block: the class's wax model refuses a databank n-alkane wax former, and
the TBP fluid the upstream wax tests use cannot be built from characterization rows.

The regression capture holds three one-parameter fits: the class's own CSP viscosity state
(n-heptane, 320 K, 1/5/15 bara, target 1.35), a CCE on a methane/n-decane/C15 TBP fluid
tuning the C7+ critical-temperature multiplier from a clone at 1.03, and a DLE tuning the
CO2-hydrocarbon BIP from a clone at 0.15. Each block prints its component rows, the
observations, the base-state values at the initial parameters, the fitted value, every
objective by `getObjectiveValue`, the chi-square, the simplified uncertainty, and the
optimizer's iterations and convergence reason from the same private sample builders the
class's weighting tests reach by reflection. `getTotalObjective` sums a `HashMap`, so only
the individual objectives are compared.

The tuning capture holds the class's own plus-molar-mass search on a methane/n-decane/C11
fluid at 350 K. Its early-return block targets 0.003 bar above the base saturation and
exits before any update; its loop block targets 0.02 bar above and runs seventeen
iterations. The loop's exit criterion is the *previous* run's error, so the last run can
sit above 1e-3 bar from the target; the tuned molar mass is read from the class's own
per-iteration line, which is the only place it is published.

The flash-breadth capture is the row at `0e34f48`: `PHflashSingleComp` and
`PSflashSingleComp` on Peng-Robinson and SRK, with in-span, outside-span and
above-critical targets; `SeawaterPHflash` over the whole 273.15-353 K bracket, with the
out-of-bracket, non-finite and empty-system prompts; the ionic aqueous search on a
CO2/water/ion feed, a methane/MEG/water/ion feed and two refusals; `VHflashQfunc` on its
own `main` state and on the 330 K/25 bar case, where at `0e34f48` the class answered
289.99 K and 23.486 bar and at `588eeac` it returns the 330 K/25 bar state; the VU
dispatcher on a supercritical and a gas state, with the operation class
read by reflection (`OptimizedVUflash` in both, which is the pre-filter's evidence); and
the six re-pointed classes round-tripping their own case states. Totals and molar values
are printed beside each other so the amount basis is visible.

The VH trace capture is `VHflashQfunc.run` on the 330 K/25 bar methane/n-butane state
asked back from its volume and enthalpy: the specification and its volume basis
(`getVolume()` is molar volume in m3/mol times moles times `1e5`, printed as
`molar_volume_si`), the solved pressure, temperature, volume and enthalpy, both residuals,
and the Q-derivative quartet at the answer. At `588eeac` the class closes the pair (volume
residual `8.5e-13`, enthalpy `8.5e-12`) and returns the state it was asked from; at
`0e34f48` its coupled loop stopped on its cap at 289.99 K and 23.486 bar, 33% and 19x from
the specified pair. It also holds the class's own `main` protocol on SRK and on
Peng-Robinson - methane/ethane/n-heptane at 55 C and 50 bara, 90 % of the volume and 110 %
of the enthalpy - each closing to `1e-15` or better, and the class's refusal of a
non-positive volume (`VH flash requires a finite positive volume and finite enthalpy`). The capture is the
evidence that the blocked row is portable.

```sh
../../tools/gated.sh java -cp .:neqsim-588eeac.jar \
  neqsim.thermodynamicoperations.flashops.VhQfuncTraceProbe > captures/vh_qfunc_trace.tsv
```

## The electrolyte phase boundary and the reactive loading curve

**`ElectrolytePhaseBoundaryProbe` is the tier-1 electrolyte-boundary row at `0e34f48`.**
Its Pitzer pressure boundary (methane 5 / n-heptane 2 / water 55.508 / Na+ 1 / Cl- 1, 313.15
K, target GAS, 200-400 bara, tolerance 0.25, 20 iterations) is the GAS-to-OIL swap at
386.03515625 bara: lower topology `[AQUEOUS, GAS]`, upper `[AQUEOUS, OIL]`, target fraction
0.10857203942472565, 10 iterations and 12 flash evaluations - `iterations + 2`, which is the
class's own cold count. A second system and a clone reproduce every getter exactly. The
four Pitzer temperature candidates (target OIL at 50 bara, target GAS at 450 and 500 bara,
target AQUEOUS at 50 bara, 313.15-600 K) all throw `IllegalStateException: Hybrid EOS-GE
TPflash did not produce an acceptable state`, with material residuals near 2e-3 and
log-fugacity residuals near 2e-2 at the failing evaluation; that is upstream's own TPflash
gate, and the class's warm and continuation fallbacks fail on it too. The electrolyte-CPA
temperature state throws on a negative dielectric constant at 656.575 K
(`calculated -15.707893659640707`). The reactive Pitzer pressure boundary answers
386.1328125 bara with an element residual of 2.68e-10 and a reaction-log residual of
3.70e-9, also in `iterations + 2` flashes. The unbracketed AQUEOUS bracket and the reversed
pressure bracket both refuse with the feed's T, P and moles unchanged.

**`PloadingCurveProbe` is the reactive loading-curve row.** The box is not headless, so the
constructor's `JFrame` is created and `calcPloadingCurve()` returns on its own example fluid
(Fürst electrolyte, 348.15 K, 1.3 bara, CO2 7.2865 / water 81.5035 / MDEA 11.21, with the
five reaction ions at 1e-10). The curve is 35 rows by 50 columns: columns 1-49 carry values,
column 0 is never written, 16 rows are null (the class allocates only `3 + 2 ncomp`), and
263 entries are NaN. The total-pressure row runs from 3.4e6 bara through 3.2e20 to 1.5e50
bara - the bubble-point flash diverges and the swallowed `IsNaNException` leaves the garbage
in place - while the loading row is smooth. `getPoints(0)` is `getPoints(99)`, and
`get(String)`, `getResultTable()` and `getJFreeChart()` are null. The mutated feed's five
reaction ions are floored at 1e-60, and the non-daemon Swing event thread keeps the JVM
alive after `main` returns, so the probe exits explicitly.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar ElectrolytePhaseBoundaryProbe.java
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar PloadingCurveProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar ElectrolytePhaseBoundaryProbe \
  > captures/electrolyte_phase_boundary_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar PloadingCurveProbe \
  > captures/ploading_curve_probe.tsv
```

## The wax row

**`WaxRowProbe` is the tier-3 wax row at `0e34f48`.** Its characterisation section is
`WaxModelProbe`'s own fluid (methane 6.78, a C19 TBP cut at 170 g/mol and 0.7814, a C20
plus at 381 g/mol and 0.850872) before `addTBPWax`, after it, after a second call and
after `removeWax`: the split moves `3.804798554880565` mol of a 10.13-mol C19 into
`waxPC1_PC` (a PC of `15.263869492515184` bara, `Tf = 260.290076470588` K,
`Hf = 26418.606350562084` J/mol), the second call changes nothing, and the removal restores
`10.13`. A named-former section puts `nC15`, `nC17` and `nC24` through the same call:
their `273.0` K / `6000` J/mol placeholders become `285.086756587571` /
`36152.216309095520`, `296.907376109091` / `42627.048362406990` and `323.798971652815` /
`65470.446885563724`.

**The four models run on the named feed `WaxAmountProbe` uses** (methane 70, n-heptane 10,
nC14 10, nC20 10 at 5 bara), each at a temperature it forms wax at: 265 K for Pedersen and
Won, 250 K for Wilson and 230 K for Coutinho. The installed class, the wax composition and
each former's `gamma` and `phi` are printed; **the non-former's `x` is the marker**, about
`1e-31` under Won and Wilson (`1e30`) and `1e-51` under Pedersen and Coutinho (`1e50`).
The WAT section is the same feed from a start above and below the onset, with the class's
private bracket and flash count: `269.1509246826172` K (Pedersen), `268.7098693847656`
(Won), `263.326416015625` (Wilson) and `233.7664031982422` (Coutinho); a start on either
side of the onset gives the same bracket, and a feed with no former refuses. The curve
section is `-10 ... 80 C` by `5 C`: its grid WAT is about `0 C` because the class
interpolates the `1e-8` threshold between two successful points rather than solving for it,
and the enforced and raw fractions are identical here, with no monotonicity violations.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar WaxRowProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar WaxRowProbe \
  > captures/wax_row_probe.tsv
```

**`WaxModelProbe` is the same row's characterised-feed oracle.** On `WaxProbe`'s fluid at
275 and 261 K it prints each model's installed class, the wax composition and the Won
model's volume and solubility parameter; the pin's fix is visible in the fractions
(`0.1453` / `0.1366` / `0.1236` / `0.0170` at 275 K). It reproduces byte-for-byte at the
pin.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar WaxModelProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar WaxModelProbe \
  > captures/wax_model_probe.tsv
```

**`WaxStabilityProbe` is the model phases' seed.** `TPmultiflashWAX.stabilityAnalysis` runs
before the flash and tests each candidate - the heaviest and lightest hydrocarbons and every
non-hydrocarbon - with a tangent-plane iteration; the first whose distance is below `-1e-8`
seeds the wax phase with that composition and the candidate's own feed fraction. The probe
replicates it outside the class: `d_i` from the feed's phase 0, each trial's iteration count,
distance and composition, and what the flash does with the seed. On the named feed at 230 K
under Coutinho the nC20 candidate is stable (`tm = 0.8827`) and the nC14 candidate is not
(`tm = -3.829`), so the seed is the second; at 250 K under Wilson the same candidate's
`tm = -0.0067`.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar WaxStabilityProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar WaxStabilityProbe \
  > captures/wax_stability_probe.tsv
```

**`EosCgPropertiesProbe`, `Aga8DetailProbe` and `GergWaterEosProbe` are the portable
GERG-row remainder.** The first prints `NeqSimEOSCG.propertiesEOSCG(double)` at four fixed
molar densities and both roots at four (T, P) states, in SI (`Pa`, `mol/m**3`, `J/mol`,
`J/(mol*K)`, `m/s`, `K/Pa`); the second prints `NeqSimAGA8Detail`'s density, molar mass and
fifteen-value vector at six states, then `DETAIL.PropertiesDetail` at three fixed densities
so the arithmetic is checked without the density solve; the third prints `SystemGERGwaterEos`
through `PhasePrEos`, including the installed `AttractiveTermGERG`, both alpha sets either
side of 273.16 K, `ln_phi`, the three residual properties and the molar volume. None of the
three reads a package-private member.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar \
  EosCgPropertiesProbe.java Aga8DetailProbe.java GergWaterEosProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar EosCgPropertiesProbe \
  > captures/eos_cg_properties_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar Aga8DetailProbe \
  > captures/aga8_detail_probe.tsv
../../tools/gated.sh java -cp .:neqsim-588eeac.jar GergWaterEosProbe \
  > captures/gerg_water_eos_probe.tsv
```

**`CpaWaterBoundaryProbe` is the CPA water phase boundary.** It builds the states of the
pin's own `CpaWaterPhaseBoundaryCalculatorTest` - the documented propane-bearing gas, the
lean and rich gases at 20/50/80 bara, the MEG and methanol inhibited fluids (with and
without the test's `CH4/nC7 = 0.02` pair), and pure water - and prints the calculator's
`WaterPhaseBoundaryResult` by boundary (`status`, Celsius and Kelvin temperature, residual,
water activity, diagnostic, phase reference) beside the state's model name, mixing rule,
attractive term, TPflash phase inventory and the arithmetic under each boundary: the
mixed-liquid `waterDewPointTemperatureFlash(true)`, the `FreezingPointTemperatureFlash` with
the water solid check, and the `HydrateFormationTemperatureFlash` with
`PhaseHydrate.hydrateModelFor`. The three constructor refusals and the tabulated water/methane
solid state come last. The documented gas pins the test's own `-6.73048`, `-5.99035` and
`-2.79076` C.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-588eeac.jar CpaWaterBoundaryProbe.java
../../tools/gated.sh java -cp .:neqsim-588eeac.jar CpaWaterBoundaryProbe \
  > captures/cpa_water_boundary_probe.tsv
```

**`AmineTreatingProbe` is the simple amine absorber and regenerator pair.** It drives
`SimpleAmineAbsorber` and `SimpleAmineRegenerator` at the pin: their defaults, setter clamps
(including the NaN-propagating Java arithmetic), every screening calculation and its
guard/stale rows, the design-check map and its conditional keys, and the stream runs. SRK rows
reproduce the classes' own test states; PR rows use the port's cubic (PR, mixing rule 2) with
SI mol/s flows and are the port's oracle. It also records the zero-removal edge, missing
components in the lean amine, an amine-free and an acid-free regenerator, every amine heat
family, and the inherited getters that refuse.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineTreatingProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineTreatingProbe \
  > captures/amine_treating_probe.tsv
```

**`CO2CaptureTemplateProbe` is the amine capture template's screening surface.** It records the
`AmineType` table and its kelvin conversion, `parseAmineType` (null, blank, padding, mixed
case, `MDEA+PZ` and unknown), `isApplicable`, the private circulation estimate for every amine
with and without CO2, the carbon-dioxide name match, target/flow/concentration variants and
the zero-concentration infinity, the specific reboiler duty at typical, normal, small and
negative loading deltas, the loss estimate at three gas flows (the argument is unread), and
the `create` unit list and null-basis refusal.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar CO2CaptureTemplateProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar CO2CaptureTemplateProbe \
  > captures/co2_capture_template_probe.tsv
```

**`AmineElectrolyteProbe` pins `AmineSystem`'s electrolyte-CPA flash contracts.** It records
the four reaction rows `chemicalReactionInit` enables for the MDEA/CO2/water slate
(`CO2water`, `waterreac`, `carbonate`, `MDEAprot`, with their references, validation
status, species, stoichiometry, four `ln K` coefficients, reference temperature, rate
factor and activation energy), the pre-flash component slate and phase inventory, and after
`runTPflash` every phase's type, beta, composition, fugacity coefficient, density, molar
volume, enthalpy, entropy, Gibbs and internal energy, Helmholtz/residual terms, pH by all
four methods, activity coefficient and reaction/charge/element residuals. The bubble-point
and rigorous CO2 partial-pressure accessors are recorded on separately constructed fluids,
before and after a flash, because the class reads the state a previous call left: the
50 wt % MDEA loading-0.4 fluid's bubble-point flash fails with `IsNaNException` from the
created state, while loading 0.2 converges to `13.793427274615881` bara from the created
state and `13.722617294016123` from the flashed state. A raw eight-component slate is
recorded separately from `AmineSystem.createSystem`'s order.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineElectrolyteProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineElectrolyteProbe \
  > captures/amine_electrolyte_probe.tsv
```

**`SimpleAbsorberFixedPointProbe` records the fixed-point loading controller.** It builds
the upstream test's 353.15 K / 50 bara `SystemFurstElectrolyteEos` methane/CO2 feed (120 and
20 mol) and the `SimpleAbsorber` constructor's internally added solvent
(`0.5 * mol_CO2` MDEA and five times that water), then prints the two outlets before and
after `run` for target loadings 0.75, 0.50 and 0.00: component and phase inventories, the
controller's iteration count, residual, convergence flag and exit reason, the final loading,
and the raw phase-1 state the loop and loading formula still read after `getNumberOfPhases()`
has dropped to one. All three targets hit `MAX_ITERATIONS` at 30 passes rather than
converging: the final residuals against the `1e-4` tolerance are `-7233.4415` at target
0.75, `-4369.2876` at target 0.50 and `-0.01809` at target 0.00. At targets 0.75 and 0.50
the aqueous phase is lost (`after_run.outlet1.phase_count` 1, the remaining phase gas), and
`getPhase(1)` still returns a stale gas phase (`beta` `1e-12`, `1.4e-10` mol) whose CO2 and
MDEA moles give loadings 7234.19 and 4369.79; at target 0.00 both phases remain and the
loading is 0.01809 against a target of 0.00. **No converged fixed-point state is captured**,
so the fixed-point block is not built and `unit_ops.simple_absorber` stays refused on this
class failure, with this capture named in its `[unported]` row. A second run of the probe
reproduces the capture byte for byte.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar SimpleAbsorberFixedPointProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar SimpleAbsorberFixedPointProbe \
  > captures/simple_absorber_fixed_point_probe.tsv
```

**`AmineFlashConsistencyProbe` records the phase-equilibrium residual `runTPflash` leaves.**
For three MDEA/CO2/water states it prints per component the stored `K`, the final
`phi1/phi0`, `y/x`, and the log residual: on the 50 wt % loading-0.4 and 0.2 states and the
30 wt % loading-0.1 state, `K` matches `phi1/phi0` (2735.6 against 2735.5) while `y/x` is
`381084.8`, a neutral CO2 residual of 4.94 natural-log units. The cause is in the pin's
`TPflash.runInternal`: its final post-ordering `solveChemEq` rewrites the aqueous CO2 amount
without re-running the vapour-liquid substitution, so the captured flash state satisfies
chemical equilibrium (`max_reaction_log_residual` ~1e-10) but not phase-fugacity equality.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar AmineFlashConsistencyProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar AmineFlashConsistencyProbe \
  > captures/amine_flash_consistency_probe.tsv
```

**`CoupledAmineFlashProbe` records the coupled phase/chemistry refinement of issue #5950.**
It applies the alternating loop of PR #5951 (`ReactiveAmineFlash.solve` and
`TPflash.refineIonicGasAqueousEndpoint`, commit `2644bcd`) on the pinned jar's own phase
and chemistry arithmetic: the ionic Rachford-Rice projection alternates with
`solveChemEq(1,1)` and the bounded vector extrapolation until both the phase-fugacity and
reaction gates pass. For the 50 wt % loading-0.4, 50 wt % loading-0.2 and 30 wt %
loading-0.1 feeds at 313.15 K and 1.01325 bara it prints the feed amounts and the coupled
phase split, compositions, phase amounts, molar enthalpy, aqueous activity pH, CO2 partial
pressure and residuals.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar CoupledAmineFlashProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar CoupledAmineFlashProbe \
  > captures/coupled_amine_flash_probe.tsv
```

**`CO2CaptureTemplateCreateProbe` records `CO2CaptureTemplate.create`'s topology and defaults.**
Three scenarios cover an explicit basis (1.1 bara, 313.15 K, 100000 kg/hr), the class
fallbacks (1.5 bara, 313.15 K, 100000 kg/hr), and a custom basis (MEA 30 wt %, 2 bara,
300 K, 50000 kg/hr, 130 C reboiler, 50 C lean amine, 0.80 removal, 12 absorber stages):
the ten units `create` adds, every stream getter on each unit with stream name, molar and
mass flow, T, P and component moles/z, the absorber stage count, the valve outlet pressure,
the declared heater/cooler outlet temperatures (`getSpecifiedOutletTemperature` and the
`temperatureOut` field), and the pump's declared outlet pressure and isentropic efficiency.
`getOutletPressure`/`getOutletTemperature` on the two-port units report the un-run outlet
stream's cloned state (3 bara, the feed's temperature) rather than the setpoint, so the
declared fields are recorded beside them. The two input `Stream` units are the two boundary
inputs of the flowsheet plan; the absorber's outlets feed the valve and the treated-gas
boundary, and the cooler's outlet is open because `create` declares no lean-amine recycle.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar CO2CaptureTemplateCreateProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar CO2CaptureTemplateCreateProbe \
  > captures/co2_capture_template_create_probe.tsv
```

**`TegPhaseOpsProbe` records the phase-state calls `SimpleTEGAbsorber` makes.** It flashes
a two-phase Statoil-CPA methane/ethane/propane/CO2/N2/water/TEG state at 303.15 K and 70
bara and prints every phase's type, beta, moles, temperature, pressure, enthalpy, entropy,
component x/moles/fugacity coefficient before and after `init(0)`, `init(2)`, `init(3)`,
`initBeta`, `init_x_y`, a signed water transfer with `addComponent(name, delta, phaseIndex)`,
and `phaseToSystem` extraction. `init(0)` resets both phases to the overall composition and
beta 1; `init_2` restores the flashed compositions and properties; `init_x_y` recomputes
phase compositions after the water transfer without re-equilibrating; `init(2)` recomputes
phase enthalpies while keeping the edited compositions; extraction preserves the parent
phase enthalpy (`-189.67001650918735` J against `-189.67001650918712` J for the gas phase)
and leaves the source unchanged.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar TegPhaseOpsProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar TegPhaseOpsProbe \
  > captures/teg_phase_ops_probe.tsv
```

**`TegFluidPackageProbe` separates classic SRK from Statoil CPA.** On the same
methane/ethane/propane/CO2/N2/water/TEG composition at 303.15 K and 70 bara it records the
pre-flash and flashed states for `SystemSrkEos` with classic mixing and
`SystemSrkCPAstatoil` with mixing rule 10: class, mixing-rule name, phase types, amounts,
compositions, enthalpies and fugacity coefficients. The flashed total enthalpies differ
(`-14021.953431652011` J against `-9727.1313006709550` J) and the aqueous TEG mole fraction
differs (`0.9432522790759966` against `0.9200246685911256`), so the template's classic-SRK
streams and the absorber tests' Statoil-CPA streams are distinct packages.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar TegFluidPackageProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar TegFluidPackageProbe \
  > captures/teg_fluid_package_probe.tsv
```

**`SimpleTEGAbsorberProbe` records the contactor's upstream cases.** Ten Statoil-CPA
cases cover the default different-slate feed, dry-gas target `30e-6`, low-pressure/high-water
feed, the low-water non-NaN case, hydrocarbon-liquid routing to gas and to rich solvent,
stability check disabled, the lean no-hydrocarbon case, and the 14.4/21.6 MSm3/day
m-xylene phase-diagnostics pair. The capture prints each inlet and outlet stream, every
phase's composition and properties, the mixed stream, hydrocarbon-liquid reporting,
`kwater`, absorption factor/efficiency, theoretical stages, NTU, Fs factor and
diameter helpers, the lean-TEG equilibrium water dew point, and the active-phase component
balance. The
gas outlet is one phase unless a separate hydrocarbon liquid is routed to it (two phases in
the gas-routed cases); the rich-solvent outlet is one aqueous phase or two phases (oil +
aqueous) when hydrocarbon liquid is routed there.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar SimpleTEGAbsorberProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar SimpleTEGAbsorberProbe \
  > captures/simple_teg_absorber_probe.tsv
```

**`SimpleTEGAbsorberClassicProbe` records a standalone classic-SRK contactor fluid.** It runs
1 MSm3/day of methane/ethane/propane/CO2/nitrogen/water gas at 303.15 K and 70 bara with
100 kg/hr of TEG/water solvent at 308.15 K, 6 stages at 0.25 efficiency and a 2 m diameter
through `SimpleTEGAbsorber` from a `ProcessSystem`, printing
both inlets, the mixed stream, both outlets, the diagnostics and the private phase indices.
The gas inlet is two-phase (gas and aqueous), the mixed PH flash settles at 303.545 K, and
the outlets are single-phase gas and aqueous with `kwater = 0.00041553303299846355` and
absorption factor `2.670609060005284`.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar SimpleTEGAbsorberClassicProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar SimpleTEGAbsorberClassicProbe \
  > captures/simple_teg_absorber_classic_probe.tsv
```

**`TegCombinedFlashProbe` records the exact rich-solvent + hydrocarbon recombination state.**
At the captured temperature and composition it runs both `TPflash` with multiphase check and a
two-phase-seeded `TPmultiflash`, recording the phase types, fractions, compositions and
component balances. Both return the two-phase oil/aqueous split
(`oil 0.8273824586136`, `aqueous 0.1726175413864`).

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar TegCombinedFlashProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar TegCombinedFlashProbe \
  > captures/teg_combined_flash_probe.tsv
```

**`TegAbsorberTraceProbe` records the states inside `SimpleTEGAbsorber.run`.** It repeats
the default and dry-gas-target cases step by step on the protected mixed stream: after
mixing, after `TPflash`, after the two-phase `PHflash` (and the three-phase fallback test),
after `classifyPhases`, after phase extraction, after the Kremser water transfer, and after
`initBeta`, `init_x_y`, `init(2)`. The trace reproduces the run's diagnostics
(`A = 1.1651681554731073`, absorption efficiency `0.64514439127144350`, `y0 =
3.5016424573840945e-6`; target mode sets the theoretical stages to `2.0`), the gas outlet
totals `489.62464820900385` mol (default) and `489.50288542107836` mol (target), and the
phase-extraction enthalpy identity.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar TegAbsorberTraceProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar TegAbsorberTraceProbe \
  > captures/teg_absorber_trace_probe.tsv
```

**`WaterStripperProbe` records the legacy stripper shortcut.** It runs the upstream
`TEGstripperProcess` gas and hot water/TEG feeds at 1.21 bara plus single-gas and
single-aqueous branch attempts. The two-phase case flashes to gas and aqueous phases, computes
`kwater = 9.71255523804105`, applies the reverse water transfer (aqueous to gas), and reports
the dew-point defaults `263.15` K / `70` bara; the single-phase attempts show the pin's
empty-system routing (`solvent_out` has zero phases in the gas-only branch and `gas_out` has
zero phases in the aqueous-only branch).

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar WaterStripperProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar WaterStripperProbe \
  > captures/water_stripper_probe.tsv
```

**`DehydrationTemplateProbe` records the TEG dehydration template and its static
correlations.** It evaluates `calculateTEGRate` and `estimateEquilibriumWater` at several
inputs (including the purity-1.0 infinite water-content answer) and records `create` for an
explicit basis, the class fallback basis and a custom basis: the ten units, their stream
getters and states, stage count, stage efficiency, and the declared valve/heater/pump fields.
The topology is the wet-gas and lean-TEG streams, `SimpleTEGAbsorber`, rich-glycol valve,
flash-drum separator, rich-glycol heater, regeneration reboiler heater, regeneration still
separator, lean-glycol pump and cooler.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar DehydrationTemplateProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar DehydrationTemplateProbe \
  > captures/dehydration_template_probe.tsv
```

**`UmrCpaVolcorProbe` measures the translated UMR-CPA phase beside the untranslated
system.** It flashes a hydrocarbon gas and liquid, a methane/water gas, a TEG/water liquid,
a methanol/water liquid and a two-phase methane/water feed through `SystemUMRCPAvolcor` and
`SystemUMRCPAEoS`, printing each phase's `C`, `CT`, `c`, per-component `c`/`cT`/`Ci`/`Cij`,
root, volume, `lnPhi` and departures. The associating mixtures exercise both translation
branches: water has a non-zero `UMRCPA_racketZ`, TEG falls back to `racketZCPA`, and
methanol has both zero so its shift is zero. `CT` and `cT` are zero at every state.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar UmrCpaVolcorProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar UmrCpaVolcorProbe \
  > captures/umr_cpa_volcor_probe.tsv
```

**`UmrPruMcNewProbe` flashes the term-19 UMR-PRU-MC fluid beside term 13 and term 1.** It
records `attractiveTermNumber`, the phase split, compositions, `Z`, `lnPhi`, departures and
the per-component volume correction at nitrogen/ethane, methane/ethane and water/methane
states. The term-19 system's `PhasePrEosvolcor` carries a non-zero `C` and `c` despite
`useVolumeCorrection(false)`, and its root and fugacity differ from term 13 at every state.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar UmrPruMcNewProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar UmrPruMcNewProbe \
  > captures/umr_pru_mc_new_probe.tsv
```

**`SolidHelmholtzRemainderProbe` records the solid Helmholtz row around the already-ported
equations.** It builds `SystemSolidHelmholtzEos` with `ArgonSolidHelmholtzEquation` at
70 K / 10 bara and 20 K / 0.01 bara and with `ParaHydrogenSolidHelmholtzEquation` at
4.2 K / 0.07042 bara and 20 K / 1000 bara, printing the phase type, canonical component,
internal and SI molar volume, phase `z_factor` (`R = 8.3144621`), density, all nine
`SolidHelmholtzState` fields, the component `a`/`b`, `fugcoef`, log fugacity, chemical
potential and the raw equation state beside the phase. It also records the solid
physical-property `Density.calcDensity` with `useVolumeCorrection` off and on with a set
`0.50` correction and `0.01` T derivative (the `288.15` reference), the asphaltene early
return, the empty-component/null-equation/other-component refusals, and the
`PhaseSolidComplex` label. The reachability grep at this pin is: `PhaseSolidComplex` has one
construction site in `src/main`, `SystemThermo.java:925` in the non-`"wax"` branch of
`addSolidComplexPhase`; every production call passes `"wax"` (`SystemThermo.java:5935`,
`WaxFractionSim.java:155`, `TestWaxTuning.java:49`), which constructs `PhaseWax`, and the
only non-wax mention is the commented `HydrateFlash.java:71`.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar SolidHelmholtzRemainderProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar SolidHelmholtzRemainderProbe \
  > captures/solid_helmholtz_remainder_probe.tsv
```

**`PHsolidFlashProbe` records the PH flash with a solid check.** It reproduces NeqSim's
`VLSolidTPFLash` example (PR feed of nitrogen/CO2/methane/ethane/propane/i-butane/
n-butane/i-pentane/n-pentane/n-hexane/n-heptane at 208.2 K and 18.34 bara, mixing rule 2,
`setSolidPhaseCheck("CO2")`, `TPflash`, `PHsolidFlash(enthalpy - 1000 J)`) and repeats the
same composition scaled to one mole. The output records `Hspec` total and molar, the final
temperature, phase count, every phase's type/fraction/composition/enthalpy and solid
fugacity, the warm-start flag before and after, and the state before and after the
trailing `init(3)`.

```bash
cd validation/neqsim
../../tools/gated.sh /tmp/jdk21/bin/javac -proc:none -cp neqsim-588eeac.jar PHsolidFlashProbe.java
../../tools/gated.sh /tmp/jdk21/bin/java -cp .:neqsim-588eeac.jar PHsolidFlashProbe \
  > captures/ph_solid_flash_probe.tsv
```

**`ClassicTMixingProbe` records the classic-T interaction rule.** It builds `SystemSrkEos`
and `SystemPrEos` with `setMixingRule(8)` and `setMixingRule(12)` and prints the
`ClassicSRKT` interaction parameter and its temperature derivatives at 250, 300 and 400 K
for every non-zero `KIJTSRK`/`KIJTPR` pair, a zero-slope control, forward and reverse
order, the diagonal, and phase states (`Z`, molar volume, residual enthalpy, entropy and
heat capacity, fugacity coefficients) for both cubics and both forms.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-d9957c3.jar ClassicTMixingProbe.java
../../tools/gated.sh java -cp .:neqsim-d9957c3.jar ClassicTMixingProbe \
  > captures/classic_t_mixing_probe.tsv
```

**`ViscosityMixingProbe` records the viscosity mixing rule's temperature decay.** It
prints `PhysicalPropertyMixingRule.getViscosityGij(i, j)` and the 3-argument
`getViscosityGij(i, j, T)` at 250, 298.15, 300, 350 and 400 K for the water/methanol,
water/MEG and water/TEG pairs in both component orders, showing the `GIJVISCT` decay
from the 298.15 K reference and the zero-decay control.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-d9957c3.jar ViscosityMixingProbe.java
../../tools/gated.sh java -cp .:neqsim-d9957c3.jar ViscosityMixingProbe \
  > captures/viscosity_mixing_probe.tsv
```

## Reference-equation phase wrappers and flashes

**`ReferenceEosProbe` records the system and phase wrappers over the CO2 Span-Wagner,
helium Vega, EOS-CG and methane BWR32 equations.** For each phase wrapper it prints the
requested and published phase type, density and molar volume, pressure, the thermodynamic
property set, the pressure derivatives, the component fugacity coefficient and the volume
correction; for the Vega flashes it prints the reference and target phases, the target
enthalpy or entropy and the final temperature and closure, and for the EOS-CG VU flash it
prints the single-phase and two-phase answers with their volume and energy residuals.
The probe uses the v3.32.0 jar and the component databank's triple and critical points.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-3.32.0.jar -d /tmp/azoth-ref-probes \
  ReferenceEosProbe.java
../../tools/gated.sh java -cp /tmp/azoth-ref-probes:neqsim-3.32.0.jar ReferenceEosProbe \
  > captures/reference_eos_probe.tsv
```

## SAFT-VR-Mie association

**`SaftVrMieAssociationProbe` records the association state of a SAFT-VR-Mie phase.**
For each phase it prints the class and phase type, compressibility and molar volume,
residual enthalpy and entropy, association toggle, site count, `hcpatot`, the Dufal
reference integral, association Helmholtz energy, per-component Mie and association
parameters, site fractions, fugacity coefficients and the non-zero association strength
entries. It uses the v3.32.0 jar.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-3.32.0.jar -d /tmp/azoth-saft-assoc-probes \
  SaftVrMieAssociationProbe.java
../../tools/gated.sh java -cp /tmp/azoth-saft-assoc-probes:neqsim-3.32.0.jar \
  SaftVrMieAssociationProbe 500 10 water 1 \
  > captures/saft_vr_mie_association_water_500_10.tsv
../../tools/gated.sh java -cp /tmp/azoth-saft-assoc-probes:neqsim-3.32.0.jar \
  SaftVrMieAssociationProbe 500 50 methane 0.9 water 0.1 \
  > captures/saft_vr_mie_association_methane_water_500_50.tsv
../../tools/gated.sh java -cp /tmp/azoth-saft-assoc-probes:neqsim-3.32.0.jar \
  SaftVrMieAssociationProbe 300 10 CO2 1 \
  > captures/saft_vr_mie_association_co2_300_10.tsv
```

## Simplified CPA and Statoil alpha

**`SrkCpaSimplifiedProbe` records the two systems and the base control.** It prints the
system, phase and component classes, model name, attractive-term number and class, the
radial distribution and its derivatives, association energy and pressure term,
compressibility, volume, residual enthalpy and entropy, and each component's alpha, site
count and fractions. One run covers water/methanol at both roots, pure water, TEG in all
three systems and the non-associating methane/butane control. It uses the CPA-pin jar.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-d9957c3.jar SrkCpaSimplifiedProbe.java
../../tools/gated.sh java -cp .:neqsim-d9957c3.jar SrkCpaSimplifiedProbe \
  > captures/srk_cpa_simplified_probe.tsv
```

## CPA base classes

**`CpaBaseClassesProbe` records the construction paths of the CPA models.** It prints
the system, phase and component classes, the association mixing-rule class, site schemes
and fractions, and the state for `SystemSrkCPA` and `SystemUMRCPAEoS`. It uses the
CPA-pin jar.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-d9957c3.jar CpaBaseClassesProbe.java
../../tools/gated.sh java -cp .:neqsim-d9957c3.jar CpaBaseClassesProbe \
  > captures/cpa_base_classes_probe.tsv
```

## CPA Anderson solver

**`CpaAndersonProbe` compares `SystemSrkCPAstatoil` with
`SystemSrkCPAstatoilAndersonMixing` at the same states.** It prints the classes,
mixing rule, site fractions, volume, `Z`, `h_res`, `s_res`, fugacity coefficients
and the Anderson solver's profiling counters. It uses the CPA-pin jar.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-d9957c3.jar CpaAndersonProbe.java
../../tools/gated.sh java -cp .:neqsim-d9957c3.jar CpaAndersonProbe \
  > captures/cpa_anderson_probe.tsv
```

## CPA Anderson reduced solver

**`CpaAndersonReducedProbe` compares `SystemSrkCPAstatoil` with
`SystemSrkCPAstatoilAndersonReduced` at the same states, plus pure methanol as the
no-reduction control.** It prints the classes, mixing rule, site fractions, volume, `Z`,
`h_res`, `s_res`, fugacity coefficients and the reduced solver's profiling counters.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-d9957c3.jar CpaAndersonReducedProbe.java
../../tools/gated.sh java -cp .:neqsim-d9957c3.jar CpaAndersonReducedProbe \
  > captures/cpa_anderson_reduced_probe.tsv
```

## CPA coupled solvers

**`CpaCoupledSolversProbe` compares `SystemSrkCPAstatoil` with the four coupled
systems at the same states.** It prints the classes, mixing rule, site fractions, volume,
`Z`, `h_res`, `s_res`, the public `FCPA` and volume-derivative getters, and each solver's
profiling counters.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-d9957c3.jar CpaCoupledSolversProbe.java
../../tools/gated.sh java -cp .:neqsim-d9957c3.jar CpaCoupledSolversProbe \
  > captures/cpa_coupled_solvers_probe.tsv
```

## SystemPrCPA at the pin

**`PrCpaSystemProbe` reads `SystemPrCPA` as a direct phase state** with CPA mixing rule
10: its classes, the phase's site count, the fitted state, the association fields and the
site fractions. At `d9957c3` the repaired PR-CPA association runs and matches
`eos.pr_cpa_phase`.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-d9957c3.jar PrCpaSystemProbe.java
../../tools/gated.sh java -cp .:neqsim-d9957c3.jar PrCpaSystemProbe \
  > captures/pr_cpa_system_probe.tsv
```

## Reactive flash family

**`ReactiveFamilyProbe` covers the charged, entropy-specified and `NR = 0` branches of
`ReactiveMultiphaseTPflash` and `ReactiveMultiphasePHflash`.** It prints the electrolyte
species set, the solver's ionic facts and reference fugacities, both phase roots, the
reactive PS and PH round trips, and the delegated `NR = 0` PH/PS states. The electrolyte
fluid is the `SystemElectrolyteCPAstatoil` brine the class's own state-consistency test
uses.

```bash
cd validation/neqsim
../../tools/gated.sh javac -proc:none -cp neqsim-c34cfa4.jar ReactiveFamilyProbe.java
../../tools/gated.sh java -cp .:neqsim-c34cfa4.jar ReactiveFamilyProbe \
  > captures/reactive_family_probe.tsv
```
