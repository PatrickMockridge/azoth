# azoth

This book is the **human entry point** for azoth: how to use the editor, pick a calculation,
read its page, and call it. The **agentic entry point** is
[the agentic section](./agentic/index.md) and, at the repository root, `CLAUDE.md` and
`AGENTS.md`.

**Use it in the browser:** [the editor](https://patrickmockridge.github.io/azoth/) for the
flowsheet, its calculation book and its safety study, then
[calculation sheets](./using/calculations.md), [safety studies](./using/safety.md) and
[reading a calculation page](./using/reading-a-calculation.md) for the guide.

Start here: [install it](https://github.com/PatrickMockridge/azoth#install) - `azoth-engine`
is on PyPI - pick a calculation from
[What is implemented](#what-is-implemented), read its page for the equation, range and
worked example, then call it as the page shows or over arrays with
[the batch API](#the-batch-api).

Every calculation in this book ships with a statement of what it is for, its equation, where
the equation came from, the range in which it is validated, the conditions it does not check, a
worked example, and the tests that exercise it. Nothing here is prose written alongside code: every
page under [Equations of state](./eos/index.md), [Hydraulics](./hydraulics/index.md),
[Unit operations](./process/index.md), [Reactions](./reactions/index.md) and
[Heat transfer](./thermal/index.md) is **generated from the same specification files
the code is generated from**, so they cannot drift from it. CI regenerates them and
fails on any difference.

**[Architecture](./architecture/index.md)** is the structure: the pipeline from a
spec to the Rust, Python and Lean that are made from it, and what is true of azoth and
where that truth is written.

**[The specification](./architecture/specification.md)** is the port: why Rust rather
than Java, what it owes a reader, and what a contribution costs. It is normative — where
a page here disagrees with it, that page is wrong.

## The two ideas this library is built around

**Warnings are not errors.** A value outside the range in which a correlation was
validated is still a value. Refusing to return it would be less useful than
returning it with a warning. What the library must never do is return it
*silently*.

**A check that could not run is not a check that passed.** When an optional input
is missing, the range check that depends on it reports `RANGE_CHECK_SKIPPED`
rather than quietly succeeding. "Checked and fine" and "never checked" are
different states, and the API keeps them different.

Both are visible in every result: each carries its warnings, and each can be
asked whether it is clean.

Both are consequences of one design choice, which [Inherent safety](./safety.md) argues:
the library may be wrong, but it may not be wrong *quietly*.

## Reading a calculation page

Each page has the same shape, and the order is deliberate:

| Section | Why it is there |
|---|---|
| What this is for | What the calculation computes and the decision it supports |
| Equation | In LaTeX for a reader, and in the form the library evaluates, so you can check one against the other |
| Source | Where the equation came from, and what about that attribution is not confirmed |
| Notes | The reasoning you need in order to judge a number: where this implementation departs from its source, why a constant takes the value it does, which claims are unconfirmed |
| Inputs and outputs | Names, units, and what they mean |
| Valid range | The bounds, what happens when one is violated, and why each exists |
| Conditions for a valid result | What is **not** checked at runtime, and is therefore your responsibility |
| Worked example | A fully specified case you can reproduce by hand |
| Tests | What is actually exercised, including what is deliberately skipped and why |

## What is implemented

Five sections, and the difference between them is the point:

- **Equations of state** — where the model stops being a correlation: an equation of
  state is implicit, mixture-valued, and written in reduced variables rather than in
  quantities with units.
- **Hydraulics** — a kernel of correlations over a geometry, through Darcy-Weisbach
  pressure drop.
- **Unit operations** — the palette and the flowsheet: 33 unit operations declared on
  typed channels, 31 of them with kernels, and the checker that holds a flowsheet to the
  calculus's rules. **The executor that runs one is built** — it converges the shipped
  flowsheet's recycle, against a NeqSim `ProcessSystem` capture.
- **Reactions** — chemical equilibrium, the reactive flashes, and the kinetics rate law
  behind them.
- **Heat transfer** — steady conduction through a plane wall: a domain with no pipe in
  it, running through the same specs, generators, tests and documentation as the rest.

<!-- BEGIN GENERATED: implemented -->
**Petroleum fraction characterisation** - [`characterization/index.md`](./characterization/index.md):

- [`characterization.tbp_cut_properties`](./characterization/tbp_cut_properties.md)

*Models* — whose specs fix a procedure rather than an equation:

- [`characterization.assay_mass_fractions`](./characterization/assay_mass_fractions.md) — An oil assay's declared fractions resolved to a mass basis
- [`characterization.characterise_plus_fraction`](./characterization/characterise_plus_fraction.md) — A C7+ end characterised end to end: model, split and lumps
- [`characterization.characterize_to_common_slate`](./characterization/characterize_to_common_slate.md) — Several fluids re-characterized onto one shared pseudo-component slate
- [`characterization.characterize_to_reference`](./characterization/characterize_to_reference.md) — A fluid's pseudo-components re-cut onto another fluid's slate
- [`characterization.combine_reservoir_fluids`](./characterization/combine_reservoir_fluids.md) — Several reservoir fluids blended onto one pseudo-component slate
- [`characterization.delumping`](./characterization/delumping.md) — A lumped pseudo-component table split into a finer grid
- [`characterization.lumping`](./characterization/lumping.md) — A cut table grouped into equal-mass lumps
- [`characterization.oil_assay_derivation`](./characterization/oil_assay_derivation.md) — An assay's cuts derived to molar masses and moles, one component each
- [`characterization.pedersen_plus_split`](./characterization/pedersen_plus_split.md) — A plus fraction split into carbon-number cuts, by Pedersen's two Newton solves
- [`characterization.refinery_assay_blend`](./characterization/refinery_assay_blend.md) — A refinery mass blend's ideal-volume gravity and linear qualities
- [`characterization.refinery_binary_blend_envelope`](./characterization/refinery_binary_blend_envelope.md) — The feasible mass-fraction interval of a quality-constrained binary blend
- [`characterization.refinery_binary_blend_plan`](./characterization/refinery_binary_blend_plan.md) — A point or a minimum-cost endpoint of a binary blend envelope
- [`characterization.refinery_blend_batch`](./characterization/refinery_blend_batch.md) — A normalized refinery recipe scaled to a batch receipt
- [`characterization.refinery_blend_source_ledger`](./characterization/refinery_blend_source_ledger.md) — A batch's source receipts under caller labels
- [`characterization.refinery_linear_blend_optimizer`](./characterization/refinery_linear_blend_optimizer.md) — The minimum-cost refinery blend under quality constraints
- [`characterization.refinery_viscosity_binary_target`](./characterization/refinery_viscosity_binary_target.md) — The unique binary mass blend that reaches a target viscosity
- [`characterization.refinery_viscosity_blend`](./characterization/refinery_viscosity_blend.md) — A refinery mass blend's Refutas kinematic viscosity
- [`characterization.set_heavy_tbp_to_plus`](./characterization/set_heavy_tbp_to_plus.md) — The TBP row a fluid's plus end begins at, chosen by the carbon number in its name
- [`characterization.tbp_closure`](./characterization/tbp_closure.md) — TBP cut molar mass from its normal boiling point and specific gravity
- [`characterization.tbp_cut_boundaries`](./characterization/tbp_cut_boundaries.md) — A cumulative TBP curve cut into an assay, one row per interval
- [`characterization.tbp_density`](./characterization/tbp_density.md) — TBP cut specific gravity from its boiling point and molar mass
- [`characterization.tbp_fraction_component`](./characterization/tbp_fraction_component.md) — The component card NeqSim builds from a TBP cut
- [`characterization.tbp_grouping`](./characterization/tbp_grouping.md) — A fluid's components grouped into boiling-point bins
- [`characterization.transfer_binary_interaction_parameters`](./characterization/transfer_binary_interaction_parameters.md) — A fluid's interaction table written onto another fluid's slate
- [`characterization.wax_characterise`](./characterization/wax_characterise.md) — The wax-forming split of the TBP and plus fractions
- [`characterization.whitson_gamma_split`](./characterization/whitson_gamma_split.md) — A plus fraction split into carbon-number cuts by Whitson's three-parameter gamma

**Equations of state** - [`eos/index.md`](./eos/index.md):

- [`eos.amine_co2_heat_of_absorption`](./eos/amine_co2_heat_of_absorption.md)
- [`eos.amine_co2_partial_pressure`](./eos/amine_co2_partial_pressure.md)
- [`eos.amine_h2s_heat_of_absorption`](./eos/amine_h2s_heat_of_absorption.md)
- [`eos.amine_molarity`](./eos/amine_molarity.md)
- [`eos.amine_total_heat_released`](./eos/amine_total_heat_released.md)
- [`eos.antoine_vapor_pressure`](./eos/antoine_vapor_pressure.md)
- [`eos.beggs_brill_segment`](./eos/beggs_brill_segment.md)
- [`eos.bet_adsorption`](./eos/bet_adsorption.md)
- [`eos.brine_mass_fraction`](./eos/brine_mass_fraction.md)
- [`eos.brine_salinity_correction`](./eos/brine_salinity_correction.md)
- [`eos.bukacek_water_dew_point`](./eos/bukacek_water_dew_point.md)
- [`eos.bukacek_water_in_gas`](./eos/bukacek_water_in_gas.md)
- [`eos.chapman_enskog_diffusivity`](./eos/chapman_enskog_diffusivity.md)
- [`eos.chueh_prausnitz_bip`](./eos/chueh_prausnitz_bip.md)
- [`eos.chung_conductivity`](./eos/chung_conductivity.md)
- [`eos.chung_viscosity`](./eos/chung_viscosity.md)
- [`eos.co2_conductivity`](./eos/co2_conductivity.md)
- [`eos.co2_nitric_acid_kij`](./eos/co2_nitric_acid_kij.md)
- [`eos.co2_nitric_acid_kij_from_density`](./eos/co2_nitric_acid_kij_from_density.md)
- [`eos.co2_srk_density`](./eos/co2_srk_density.md)
- [`eos.co2_sulfuric_acid_kij`](./eos/co2_sulfuric_acid_kij.md)
- [`eos.co2_viscosity`](./eos/co2_viscosity.md)
- [`eos.co2_water_diffusivity`](./eos/co2_water_diffusivity.md)
- [`eos.cooling_water_transport`](./eos/cooling_water_transport.md)
- [`eos.corresponding_states_diffusivity`](./eos/corresponding_states_diffusivity.md)
- [`eos.costald_molar_volume`](./eos/costald_molar_volume.md)
- [`eos.cpa_water_caloric_alpha`](./eos/cpa_water_caloric_alpha.md)
- [`eos.cubic_component_constants`](./eos/cubic_component_constants.md)
- [`eos.de_waard_milliams_corrosion`](./eos/de_waard_milliams_corrosion.md)
- [`eos.electrolyte_scale_calculator`](./eos/electrolyte_scale_calculator.md)
- [`eos.emulsion_viscosity`](./eos/emulsion_viscosity.md)
- [`eos.erosion_prediction`](./eos/erosion_prediction.md)
- [`eos.firozabadi_ramley_interface_tension`](./eos/firozabadi_ramley_interface_tension.md)
- [`eos.freundlich_adsorption`](./eos/freundlich_adsorption.md)
- [`eos.fuller_schettler_giddings_diffusivity`](./eos/fuller_schettler_giddings_diffusivity.md)
- [`eos.gerg_water_alpha`](./eos/gerg_water_alpha.md)
- [`eos.hayduk_minhas_diffusivity`](./eos/hayduk_minhas_diffusivity.md)
- [`eos.heat_of_vaporization`](./eos/heat_of_vaporization.md)
- [`eos.humid_air_dew_point`](./eos/humid_air_dew_point.md)
- [`eos.humid_air_enthalpy`](./eos/humid_air_enthalpy.md)
- [`eos.humid_air_humidity_ratio`](./eos/humid_air_humidity_ratio.md)
- [`eos.humid_air_relative_humidity`](./eos/humid_air_relative_humidity.md)
- [`eos.humid_air_saturated_heat_capacity`](./eos/humid_air_saturated_heat_capacity.md)
- [`eos.humid_air_saturation_pressure`](./eos/humid_air_saturation_pressure.md)
- [`eos.hydride_desorption_gibbs_energy`](./eos/hydride_desorption_gibbs_energy.md)
- [`eos.hydride_equilibrium_fugacity`](./eos/hydride_equilibrium_fugacity.md)
- [`eos.hydride_equilibrium_temperature`](./eos/hydride_equilibrium_temperature.md)
- [`eos.hydride_gravimetric_capacity`](./eos/hydride_gravimetric_capacity.md)
- [`eos.hydride_volumetric_capacity`](./eos/hydride_volumetric_capacity.md)
- [`eos.hydrogen_conductivity`](./eos/hydrogen_conductivity.md)
- [`eos.iapws_henry_law`](./eos/iapws_henry_law.md)
- [`eos.iapws_saturation_pressure`](./eos/iapws_saturation_pressure.md)
- [`eos.ideal_gas_cp`](./eos/ideal_gas_cp.md)
- [`eos.katz_firoozabadi_bip`](./eos/katz_firoozabadi_bip.md)
- [`eos.kta_mod_viscosity`](./eos/kta_mod_viscosity.md)
- [`eos.kta_viscosity`](./eos/kta_viscosity.md)
- [`eos.langmuir_adsorption`](./eos/langmuir_adsorption.md)
- [`eos.letsou_stiel_viscosity`](./eos/letsou_stiel_viscosity.md)
- [`eos.liquid_heat_capacity`](./eos/liquid_heat_capacity.md)
- [`eos.liquid_viscosity_pure`](./eos/liquid_viscosity_pure.md)
- [`eos.matcop5_prumr_alpha`](./eos/matcop5_prumr_alpha.md)
- [`eos.matcop_alpha`](./eos/matcop_alpha.md)
- [`eos.matcop_pr_alpha`](./eos/matcop_pr_alpha.md)
- [`eos.matcop_prumr_alpha`](./eos/matcop_prumr_alpha.md)
- [`eos.matcop_prumr_new_alpha`](./eos/matcop_prumr_new_alpha.md)
- [`eos.mercury_hydrocarbon_bip`](./eos/mercury_hydrocarbon_bip.md)
- [`eos.methane_viscosity`](./eos/methane_viscosity.md)
- [`eos.mineral_h2s_buffer`](./eos/mineral_h2s_buffer.md)
- [`eos.mineral_mercury_buffer`](./eos/mineral_mercury_buffer.md)
- [`eos.mollerup_alpha`](./eos/mollerup_alpha.md)
- [`eos.muzny_mod_viscosity`](./eos/muzny_mod_viscosity.md)
- [`eos.muzny_viscosity`](./eos/muzny_viscosity.md)
- [`eos.nitric_sulfuric_acid_vapor_pressure`](./eos/nitric_sulfuric_acid_vapor_pressure.md)
- [`eos.parachor_surface_tension`](./eos/parachor_surface_tension.md)
- [`eos.parahydrogen_conductivity_factor`](./eos/parahydrogen_conductivity_factor.md)
- [`eos.parahydrogen_conversion_heat`](./eos/parahydrogen_conversion_heat.md)
- [`eos.parahydrogen_cp_correction`](./eos/parahydrogen_cp_correction.md)
- [`eos.parahydrogen_equilibration_time`](./eos/parahydrogen_equilibration_time.md)
- [`eos.parahydrogen_equilibrium_fraction`](./eos/parahydrogen_equilibrium_fraction.md)
- [`eos.parahydrogen_equilibrium_rotational_cp`](./eos/parahydrogen_equilibrium_rotational_cp.md)
- [`eos.parahydrogen_frozen_rotational_cp`](./eos/parahydrogen_frozen_rotational_cp.md)
- [`eos.parahydrogen_normal_conversion_heat`](./eos/parahydrogen_normal_conversion_heat.md)
- [`eos.pitzer_scale_activity`](./eos/pitzer_scale_activity.md)
- [`eos.pr78_kappa`](./eos/pr78_kappa.md)
- [`eos.pr_alpha_ab`](./eos/pr_alpha_ab.md)
- [`eos.pr_danesh_alpha`](./eos/pr_danesh_alpha.md)
- [`eos.pr_delft1998_alpha`](./eos/pr_delft1998_alpha.md)
- [`eos.pr_departure`](./eos/pr_departure.md)
- [`eos.pr_gassem2001_alpha`](./eos/pr_gassem2001_alpha.md)
- [`eos.pr_kappa`](./eos/pr_kappa.md)
- [`eos.pr_lee_kesler_alpha`](./eos/pr_lee_kesler_alpha.md)
- [`eos.pr_mass_density`](./eos/pr_mass_density.md)
- [`eos.pr_molar_volume`](./eos/pr_molar_volume.md)
- [`eos.pr_peneloux_shift`](./eos/pr_peneloux_shift.md)
- [`eos.pr_z_factor`](./eos/pr_z_factor.md)
- [`eos.rachford_rice_binary`](./eos/rachford_rice_binary.md)
- [`eos.rackett_molar_volume`](./eos/rackett_molar_volume.md)
- [`eos.rk_alpha_ab`](./eos/rk_alpha_ab.md)
- [`eos.rk_departure`](./eos/rk_departure.md)
- [`eos.scale_inhibitor_performance`](./eos/scale_inhibitor_performance.md)
- [`eos.scale_kinetics`](./eos/scale_kinetics.md)
- [`eos.scale_mass`](./eos/scale_mass.md)
- [`eos.scale_prediction`](./eos/scale_prediction.md)
- [`eos.scale_saturation_ratio`](./eos/scale_saturation_ratio.md)
- [`eos.schwartzentruber_alpha`](./eos/schwartzentruber_alpha.md)
- [`eos.seawater_properties`](./eos/seawater_properties.md)
- [`eos.siddiqi_lucas_diffusivity`](./eos/siddiqi_lucas_diffusivity.md)
- [`eos.sips_adsorption`](./eos/sips_adsorption.md)
- [`eos.solid_fugacity`](./eos/solid_fugacity.md)
- [`eos.soreide_whitson_2026_aqueous_kij`](./eos/soreide_whitson_2026_aqueous_kij.md)
- [`eos.soreide_whitson_2026_non_aqueous_kij`](./eos/soreide_whitson_2026_non_aqueous_kij.md)
- [`eos.soreide_whitson_alpha`](./eos/soreide_whitson_alpha.md)
- [`eos.srk_alpha_ab`](./eos/srk_alpha_ab.md)
- [`eos.srk_departure`](./eos/srk_departure.md)
- [`eos.srk_kappa`](./eos/srk_kappa.md)
- [`eos.srk_peneloux_shift`](./eos/srk_peneloux_shift.md)
- [`eos.srk_surface_tension_influence`](./eos/srk_surface_tension_influence.md)
- [`eos.srk_z_factor`](./eos/srk_z_factor.md)
- [`eos.standard_state_species`](./eos/standard_state_species.md)
- [`eos.sulfur_allotrope_distribution`](./eos/sulfur_allotrope_distribution.md)
- [`eos.sulfur_dew_point`](./eos/sulfur_dew_point.md)
- [`eos.sulfur_s8_heat_capacity`](./eos/sulfur_s8_heat_capacity.md)
- [`eos.sulfur_species_data`](./eos/sulfur_species_data.md)
- [`eos.sulfur_vapor_pressure`](./eos/sulfur_vapor_pressure.md)
- [`eos.tbp_fraction_properties`](./eos/tbp_fraction_properties.md)
- [`eos.twu_kappa`](./eos/twu_kappa.md)
- [`eos.twucoon_alpha`](./eos/twucoon_alpha.md)
- [`eos.twucoon_param_alpha`](./eos/twucoon_param_alpha.md)
- [`eos.twucoon_statoil_alpha`](./eos/twucoon_statoil_alpha.md)
- [`eos.tyn_calus_diffusivity`](./eos/tyn_calus_diffusivity.md)
- [`eos.umrpr_alpha`](./eos/umrpr_alpha.md)
- [`eos.vdw1f_mix_binary`](./eos/vdw1f_mix_binary.md)
- [`eos.water_conductivity`](./eos/water_conductivity.md)
- [`eos.wax_solid_fugacity`](./eos/wax_solid_fugacity.md)
- [`eos.wilke_chang_diffusivity`](./eos/wilke_chang_diffusivity.md)
- [`eos.wilke_lee_diffusivity`](./eos/wilke_lee_diffusivity.md)

*Models* — whose specs fix a procedure rather than an equation:

- [`eos.acid_solubility_in_co2_ppm`](./eos/acid_solubility_in_co2_ppm.md) — Acid solubility in a CO2 carrier
- [`eos.add_ion_to_scale_saturation`](./eos/add_ion_to_scale_saturation.md) — Ion dosing to scale saturation
- [`eos.aga8_detail_phase`](./eos/aga8_detail_phase.md) — AGA8-DETAIL phase state
- [`eos.amine_alkaline_reserve`](./eos/amine_alkaline_reserve.md) — Alkaline reserve of an amine-buffered aqueous fluid
- [`eos.amine_buffered_ph`](./eos/amine_buffered_ph.md) — Buffered pH of an amine solution at operating temperature
- [`eos.amine_diffusivity`](./eos/amine_diffusivity.md) — Aqueous amine effective diffusivities
- [`eos.amine_physical_properties`](./eos/amine_physical_properties.md) — An amine phase's physical properties by NeqSim's AMINE model
- [`eos.amine_system`](./eos/amine_system.md) — An amine solvent's system slate and screening accessors
- [`eos.amine_viscosity`](./eos/amine_viscosity.md) — Aqueous amine viscosity from the Weiland and Teng correlations
- [`eos.ammonia_phase`](./eos/ammonia_phase.md) — Ammonia reference phase state
- [`eos.aqueous_viscosity`](./eos/aqueous_viscosity.md) — Liquid viscosity of an aqueous phase
- [`eos.argon_solid_phase`](./eos/argon_solid_phase.md) — Solid argon reference phase state
- [`eos.asphaltene_method_comparison`](./eos/asphaltene_method_comparison.md) — Asphaltene method comparison
- [`eos.asphaltene_multi_method_benchmark`](./eos/asphaltene_multi_method_benchmark.md) — Asphaltene multi-method benchmark
- [`eos.asphaltene_onset_function`](./eos/asphaltene_onset_function.md) — Asphaltene onset function at a temperature
- [`eos.asphaltene_onset_pressure`](./eos/asphaltene_onset_pressure.md) — Asphaltene onset pressure
- [`eos.asphaltene_onset_temperature`](./eos/asphaltene_onset_temperature.md) — Asphaltene onset temperature
- [`eos.asphaltene_solid_calibration`](./eos/asphaltene_solid_calibration.md) — Calibration of the solid asphaltene model from measured onsets
- [`eos.asphaltene_solid_model`](./eos/asphaltene_solid_model.md) — The calibrated solid asphaltene model at a state
- [`eos.asphaltene_solid_onset`](./eos/asphaltene_solid_onset.md) — Upper and lower asphaltene onset pressures
- [`eos.asphaltene_stability`](./eos/asphaltene_stability.md) — Asphaltene stability analysis
- [`eos.barite_celestite_solid_solution`](./eos/barite_celestite_solid_solution.md) — Barite-celestite solid-solution composition and saturation
- [`eos.bns_characterization`](./eos/bns_characterization.md) — BNS fluid characterisation
- [`eos.bns_lbc_viscosity`](./eos/bns_lbc_viscosity.md) — BNS gas viscosity from the fitted LBC parameters
- [`eos.bns_phase`](./eos/bns_phase.md) — BNS phase state
- [`eos.brine_mixing_scale_evaluator`](./eos/brine_mixing_scale_evaluator.md) — Mineral-scale risk of mixing two incompatible brines
- [`eos.bubble_pressure`](./eos/bubble_pressure.md) — Bubble-point pressure
- [`eos.bubble_pressure_der`](./eos/bubble_pressure_der.md) — Bubble-point pressure, derivative
- [`eos.bubble_temperature`](./eos/bubble_temperature.md) — Bubble-point temperature
- [`eos.bubble_temperature_no_der`](./eos/bubble_temperature_no_der.md) — Bubble-point temperature, derivative-free
- [`eos.bwrs_phase`](./eos/bwrs_phase.md) — BWRS (MBWR-32) phase state
- [`eos.calc_ionic_composition`](./eos/calc_ionic_composition.md) — Molalities and activity coefficients of a phase
- [`eos.calcium_sulfate_phase_boundary_qualification`](./eos/calcium_sulfate_phase_boundary_qualification.md) — Calcium-sulfate phase-boundary qualification
- [`eos.capillary_dew_point`](./eos/capillary_dew_point.md) — Capillary dew point
- [`eos.cdft_surface_tension`](./eos/cdft_surface_tension.md) — Surface tension from the classical density functional theory
- [`eos.chung_dense_conductivity`](./eos/chung_dense_conductivity.md) — Dense-fluid thermal conductivity from the Chung correlation
- [`eos.classic_t_phase`](./eos/classic_t_phase.md) — Classic temperature-dependent mixing-rule phase state
- [`eos.closed_loop_deposition_solver`](./eos/closed_loop_deposition_solver.md) — Closed-loop deposition and flow solver over a Beggs-and-Brills line
- [`eos.co2_brine_phase_equilibrium`](./eos/co2_brine_phase_equilibrium.md) — Constrained CO2/brine phase selection
- [`eos.co2_phase`](./eos/co2_phase.md) — CO2 reference phase state
- [`eos.component_solubility_in_co2_ppm`](./eos/component_solubility_in_co2_ppm.md) — Water or acid solubility in a CO2 carrier
- [`eos.coutinho_wax_fugacity`](./eos/coutinho_wax_fugacity.md) — The Coutinho predictive-UNIQUAC wax fugacity coefficients
- [`eos.cpa_water_phase_boundary`](./eos/cpa_water_phase_boundary.md) — CPA water phase boundaries
- [`eos.cricondenbar_refinement`](./eos/cricondenbar_refinement.md) — Cricondenbar refinement
- [`eos.cricondentherm_refinement`](./eos/cricondentherm_refinement.md) — Cricondentherm refinement
- [`eos.critical_point`](./eos/critical_point.md) — Mixture critical point
- [`eos.csp_phase`](./eos/csp_phase.md) — CSP-SRK phase state against a methane BWRS reference
- [`eos.de_boer_asphaltene_screening`](./eos/de_boer_asphaltene_screening.md) — The De Boer plot's screening of a crude
- [`eos.de_boer_boundaries`](./eos/de_boer_boundaries.md) — The De Boer plot's undersaturation boundaries
- [`eos.desmukh_mather_phase`](./eos/desmukh_mather_phase.md) — Activity coefficients of a Desmukh-Mather electrolyte phase
- [`eos.dew_pressure`](./eos/dew_pressure.md) — Dew-point pressure
- [`eos.dew_temperature`](./eos/dew_temperature.md) — Dew-point temperature
- [`eos.dew_temperature_der`](./eos/dew_temperature_der.md) — Dew-point temperature, derivative
- [`eos.effective_diffusion`](./eos/effective_diffusion.md) — Effective diffusion coefficients from a binary matrix
- [`eos.electrolyte_cpa_statoil_phase`](./eos/electrolyte_cpa_statoil_phase.md) — Phase state of an electrolyte-CPA fluid
- [`eos.electrolyte_phase_boundary_pressure`](./eos/electrolyte_phase_boundary_pressure.md) — Electrolyte phase boundary, bisected on pressure
- [`eos.eos_cg_eos_phase`](./eos/eos_cg_eos_phase.md) — EOS-CG phase state on the caller's root
- [`eos.eos_cg_phase`](./eos/eos_cg_phase.md) — EOS-CG phase state
- [`eos.eos_cg_properties`](./eos/eos_cg_properties.md) — EOS-CG property vector at a molar density
- [`eos.eos_cg_vu_flash`](./eos/eos_cg_vu_flash.md) — Pure-component EOS-CG volume-internal-energy flash
- [`eos.equilibrium_sound_speed`](./eos/equilibrium_sound_speed.md) — Homogeneous-equilibrium speed of sound
- [`eos.filippov_conductivity`](./eos/filippov_conductivity.md) — Liquid thermal conductivity from the Filippov mixing rule
- [`eos.flory_huggins_asphaltene`](./eos/flory_huggins_asphaltene.md) — Flory-Huggins asphaltene precipitation at a state
- [`eos.flory_huggins_asphaltene_onset`](./eos/flory_huggins_asphaltene_onset.md) — Flory-Huggins asphaltene onset pressures
- [`eos.flowline_scale_profile`](./eos/flowline_scale_profile.md) — Mineral-scale saturation indices along a flowline's temperature and pressure profile
- [`eos.freezing_point`](./eos/freezing_point.md) — Freezing-point temperature
- [`eos.friction_theory_conductivity`](./eos/friction_theory_conductivity.md) — Thermal conductivity from the friction-theory residual
- [`eos.friction_theory_viscosity`](./eos/friction_theory_viscosity.md) — Viscosity from the friction theory of Quinones-Cisneros and Firoozabadi
- [`eos.furst_electrolyte_mod2004_phase`](./eos/furst_electrolyte_mod2004_phase.md) — Phase state of a Furst electrolyte fluid, 2004 revision
- [`eos.furst_electrolyte_phase`](./eos/furst_electrolyte_phase.md) — Phase state of a Furst electrolyte fluid
- [`eos.ge_flash`](./eos/ge_flash.md) — Gamma-phi flash with a named activity-coefficient liquid
- [`eos.ge_nrtl_flash`](./eos/ge_nrtl_flash.md) — Gamma-phi flash with an NRTL liquid
- [`eos.ge_nrtl_phase`](./eos/ge_nrtl_phase.md) — Fugacity coefficients of an NRTL activity-coefficient liquid
- [`eos.ge_unifac_phase`](./eos/ge_unifac_phase.md) — Fugacity coefficients of a UNIFAC activity-coefficient liquid
- [`eos.ge_unifac_psrk_phase`](./eos/ge_unifac_psrk_phase.md) — Fugacity coefficients of a UNIFAC-PSRK activity-coefficient liquid
- [`eos.ge_unifac_umrpru_phase`](./eos/ge_unifac_umrpru_phase.md) — Fugacity coefficients of a UNIFAC-UMR-PRU activity-coefficient liquid
- [`eos.ge_uniquac_phase`](./eos/ge_uniquac_phase.md) — Fugacity coefficients of a UNIQUAC activity-coefficient liquid
- [`eos.ge_van_laar_acid_phase`](./eos/ge_van_laar_acid_phase.md) — Fugacity coefficients of the water-nitric-sulfuric acid liquid
- [`eos.ge_wilson_phase`](./eos/ge_wilson_phase.md) — Fugacity coefficients of a Wilson activity-coefficient liquid
- [`eos.genrtl_modified_activity_coefficients`](./eos/genrtl_modified_activity_coefficients.md) — The modified NRTL activity coefficients of a GE-to-EOS mixing rule
- [`eos.genrtl_modified_phase`](./eos/genrtl_modified_phase.md) — Fugacity coefficients of a modified-NRTL activity-coefficient liquid
- [`eos.gerg2008_eos_phase`](./eos/gerg2008_eos_phase.md) — GERG-2008 phase state with fugacity coefficients
- [`eos.gerg2008_h2_phase`](./eos/gerg2008_h2_phase.md) — GERG-2008-H2 phase state
- [`eos.gerg2008_nh3_phase`](./eos/gerg2008_nh3_phase.md) — GERG-2008-NH3 phase state
- [`eos.gerg2008_ph_flash`](./eos/gerg2008_ph_flash.md) — GERG-2008 single-phase pressure-enthalpy flash
- [`eos.gerg2008_phase`](./eos/gerg2008_phase.md) — GERG-2008 phase state
- [`eos.gerg2008_ps_flash`](./eos/gerg2008_ps_flash.md) — GERG-2008 single-phase pressure-entropy flash
- [`eos.gerg_water_phase`](./eos/gerg_water_phase.md) — GERG-water Peng-Robinson phase state
- [`eos.gt_surface_tension`](./eos/gt_surface_tension.md) — Surface tension from the full gradient theory
- [`eos.gt_surface_tension_simple`](./eos/gt_surface_tension_simple.md) — Surface tension from the simplified gradient theory
- [`eos.hc_dew_pressure`](./eos/hc_dew_pressure.md) — HC dew-point pressure
- [`eos.helium_phase`](./eos/helium_phase.md) — Helium reference phase state
- [`eos.high_pressure_diffusivity`](./eos/high_pressure_diffusivity.md) — Liquid diffusivity with the Riazi-Whitson pressure correction
- [`eos.hybrid_eos_ge_flash`](./eos/hybrid_eos_ge_flash.md) — Isothermal flash of a fixed gas-oil-brine topology
- [`eos.hydrate_equilibrium_line`](./eos/hydrate_equilibrium_line.md) — Hydrate equilibrium line
- [`eos.hydrate_formation_pressure`](./eos/hydrate_formation_pressure.md) — Hydrate formation pressure
- [`eos.hydrate_formation_temperature`](./eos/hydrate_formation_temperature.md) — Hydrate formation temperature
- [`eos.hydrate_fraction`](./eos/hydrate_fraction.md) — Hydrate fraction
- [`eos.hydrate_inhibitor_concentration`](./eos/hydrate_inhibitor_concentration.md) — Hydrate inhibitor concentration
- [`eos.hydrate_inhibitor_wt`](./eos/hydrate_inhibitor_wt.md) — Hydrate inhibitor weight fraction
- [`eos.hydrate_risk_map`](./eos/hydrate_risk_map.md) — Hydrate risk map along a pipeline profile
- [`eos.hydrogen_phase`](./eos/hydrogen_phase.md) — Hydrogen reference phase state
- [`eos.interface_properties`](./eos/interface_properties.md) — Interface tension by NeqSim's phase-pair dispatch
- [`eos.ionic_aqueous_phase_equilibrium`](./eos/ionic_aqueous_phase_equilibrium.md) — Ionic aqueous phase selection
- [`eos.kent_eisenberg_phase`](./eos/kent_eisenberg_phase.md) — Fugacity coefficients of a Kent-Eisenberg phase
- [`eos.lbc_viscosity`](./eos/lbc_viscosity.md) — Liquid viscosity from the Lohrenz-Bray-Clark correlation
- [`eos.leachman_eos_phase`](./eos/leachman_eos_phase.md) — Leachman hydrogen phase state with the analytic fugacity coefficient
- [`eos.leachman_ph_flash`](./eos/leachman_ph_flash.md) — Leachman single-phase pressure-enthalpy flash
- [`eos.leachman_ps_flash`](./eos/leachman_ps_flash.md) — Leachman single-phase pressure-entropy flash
- [`eos.lgt_surface_tension`](./eos/lgt_surface_tension.md) — Surface tension from the linear-gradient theory
- [`eos.liquid_conductivity_polynom`](./eos/liquid_conductivity_polynom.md) — Liquid thermal conductivity from the LIQCOND polynomial
- [`eos.mason_saxena_conductivity`](./eos/mason_saxena_conductivity.md) — Gas mixture conductivity by Mason-Saxena mixing over Chung pure-component conductivities
- [`eos.mercury_fluid_converter`](./eos/mercury_fluid_converter.md) — A characterized fluid converted to UMR-PRU-MC
- [`eos.mercury_phase_equilibrium`](./eos/mercury_phase_equilibrium.md) — Mercury phase equilibrium with a separate condensed mercury phase
- [`eos.methane_bwr32_phase`](./eos/methane_bwr32_phase.md) — Methane BWR32 pressure-density state
- [`eos.molar_enthalpy_entropy`](./eos/molar_enthalpy_entropy.md) — Molar enthalpy and entropy of a mixture
- [`eos.multi_mineral_scale_equilibrium`](./eos/multi_mineral_scale_equilibrium.md) — Coupled multi-mineral scale equilibrium of a water analysis
- [`eos.multiflash_stability_test`](./eos/multiflash_stability_test.md) — Multiflash seeding stability test
- [`eos.naphthenate_model_fitting`](./eos/naphthenate_model_fitting.md) — Weighted least-squares regression of the naphthenate scenario parameters
- [`eos.naphthenate_precipitation_model`](./eos/naphthenate_precipitation_model.md) — Naphthenate and calcium soap precipitation in an oil/water system
- [`eos.nrtl_activity_coefficients`](./eos/nrtl_activity_coefficients.md) — Activity coefficients from the NRTL local-composition model
- [`eos.parachor_mixture_surface_tension`](./eos/parachor_mixture_surface_tension.md) — Interface surface tension from the parachor (Weinaug-Katz)
- [`eos.parahydrogen_solid_phase`](./eos/parahydrogen_solid_phase.md) — Solid para-hydrogen reference phase state
- [`eos.pcsaft_rahmat_phase`](./eos/pcsaft_rahmat_phase.md) — PC-SAFT (Rahmat) phase state
- [`eos.pcsafta_phase`](./eos/pcsafta_phase.md) — Associating PC-SAFT phase state
- [`eos.pfct_mod86_viscosity`](./eos/pfct_mod86_viscosity.md) — Liquid viscosity from the Pedersen 1986 (PFCT Mod86) correlation
- [`eos.ph_flash`](./eos/ph_flash.md) — Pressure-enthalpy flash
- [`eos.ph_flash_single_comp`](./eos/ph_flash_single_comp.md) — Pressure-enthalpy state of a pure component
- [`eos.ph_flash_vega`](./eos/ph_flash_vega.md) — Vega single-phase pressure-enthalpy flash
- [`eos.ph_solid_flash`](./eos/ph_solid_flash.md) — PH flash with a solid check
- [`eos.phase_transport`](./eos/phase_transport.md) — A phase's transport properties, by NeqSim's phase-type dispatch
- [`eos.pipe_beggs_and_brills`](./eos/pipe_beggs_and_brills.md) — Segmented pipeline pressure and temperature profile by Beggs and Brill
- [`eos.pipeline_cooldown`](./eos/pipeline_cooldown.md) — Lumped pipeline cooldown after shutdown
- [`eos.pitzer_hydrate_formation_pressure`](./eos/pitzer_hydrate_formation_pressure.md) — Hydrate formation pressure of a Pitzer brine
- [`eos.pitzer_hydrate_formation_temperature`](./eos/pitzer_hydrate_formation_temperature.md) — Hydrate formation temperature of a Pitzer brine
- [`eos.pitzer_phase`](./eos/pitzer_phase.md) — Activity coefficients of a Pitzer electrolyte phase
- [`eos.pr78_phase`](./eos/pr78_phase.md) — Peng-Robinson 1978 phase state
- [`eos.pr_cpa_phase`](./eos/pr_cpa_phase.md) — Peng-Robinson CPA phase state
- [`eos.pr_danesh_phase`](./eos/pr_danesh_phase.md) — Peng-Robinson Danesh phase state
- [`eos.pr_delft1998_phase`](./eos/pr_delft1998_phase.md) — Peng-Robinson Delft (1998) phase state
- [`eos.pr_gassem_phase`](./eos/pr_gassem_phase.md) — Peng-Robinson Gassem (2001) phase state
- [`eos.pr_lee_kesler_phase`](./eos/pr_lee_kesler_phase.md) — Peng-Robinson Lee-Kesler phase state
- [`eos.pr_matcop_phase`](./eos/pr_matcop_phase.md) — Peng-Robinson Mathias-Copeman phase state
- [`eos.pr_volcor_phase`](./eos/pr_volcor_phase.md) — Peng-Robinson volume-translated phase state
- [`eos.production_chemical_scale_scenario`](./eos/production_chemical_scale_scenario.md) — Treatment-aware mineral-scale scenario for a produced water
- [`eos.ps_flash`](./eos/ps_flash.md) — Pressure-entropy flash
- [`eos.ps_flash_single_comp`](./eos/ps_flash_single_comp.md) — Pressure-entropy state of a pure component
- [`eos.ps_flash_vega`](./eos/ps_flash_vega.md) — Vega single-phase pressure-entropy flash
- [`eos.psrk_phase`](./eos/psrk_phase.md) — SRK phase state with Mathias-Copeman alpha
- [`eos.pt_flash`](./eos/pt_flash.md) — Pressure-temperature flash
- [`eos.pt_phase_envelope`](./eos/pt_phase_envelope.md) — PT phase envelope
- [`eos.pt_phase_envelope_grid`](./eos/pt_phase_envelope_grid.md) — PT phase envelope by a beta grid
- [`eos.pu_flash`](./eos/pu_flash.md) — Pressure-internal-energy flash
- [`eos.pure_component_heat_of_vaporization`](./eos/pure_component_heat_of_vaporization.md) — Pure-component heat of vaporisation from the component databank
- [`eos.pure_saturation`](./eos/pure_saturation.md) — Pure-component saturation pressure
- [`eos.pv_flash`](./eos/pv_flash.md) — Pressure-volume flash
- [`eos.pv_reflux_flash`](./eos/pv_reflux_flash.md) — Pressure and reflux-ratio flash
- [`eos.pvf_flash`](./eos/pvf_flash.md) — Pressure and vapour-fraction flash
- [`eos.rachford_rice`](./eos/rachford_rice.md) — Vapour fraction from the Rachford-Rice equation
- [`eos.refractive_index_from_density`](./eos/refractive_index_from_density.md) — The refractive index estimated from oil density
- [`eos.refractive_index_onset_from_sara`](./eos/refractive_index_onset_from_sara.md) — The onset refractive index estimated from SARA fractions
- [`eos.refractive_index_stability`](./eos/refractive_index_stability.md) — The refractive-index stability screen
- [`eos.reservoir_h2s_equilibration_temperature`](./eos/reservoir_h2s_equilibration_temperature.md) — Temperature at which the buffered H2S equals a measured H2S
- [`eos.reservoir_h2s_estimator`](./eos/reservoir_h2s_estimator.md) — Reservoir H2S from the pyrite-siderite buffer
- [`eos.reservoir_mercury_estimator`](./eos/reservoir_mercury_estimator.md) — Reservoir mercury limits from sulfide and liquid-mercury equilibrium
- [`eos.reservoir_mercury_saturation_temperature`](./eos/reservoir_mercury_saturation_temperature.md) — Temperature at which a mercury content equals the sulfide limit
- [`eos.rk_phase`](./eos/rk_phase.md) — Redlich-Kwong phase state
- [`eos.saft_vr_mie_phase`](./eos/saft_vr_mie_phase.md) — SAFT-VR-Mie phase state
- [`eos.salt_precipitation`](./eos/salt_precipitation.md) — Scale precipitation of one mineral
- [`eos.saturate_with_water`](./eos/saturate_with_water.md) — Water saturation of a fluid
- [`eos.scale_control_assessor`](./eos/scale_control_assessor.md) — Residual scaling risk after threshold inhibition
- [`eos.scale_deposition_accumulator`](./eos/scale_deposition_accumulator.md) — Segmented pipeline scale deposition from a temperature and pressure profile
- [`eos.scale_remediation_advisor`](./eos/scale_remediation_advisor.md) — Dissolver and solvent recommendations for a scaled or fouled deposit
- [`eos.seawater_ph_flash`](./eos/seawater_ph_flash.md) — Seawater pressure-enthalpy state
- [`eos.seawater_phase`](./eos/seawater_phase.md) — Seawater utility phase state
- [`eos.silica_dissolution_constant`](./eos/silica_dissolution_constant.md) — Silica dissolution constant at one atmosphere
- [`eos.silica_scale_saturation`](./eos/silica_scale_saturation.md) — Silica scale saturation index
- [`eos.solid_density`](./eos/solid_density.md) — Solid phase density
- [`eos.solid_helmholtz_phase`](./eos/solid_helmholtz_phase.md) — Solid Helmholtz phase state
- [`eos.soreide_whitson_phase`](./eos/soreide_whitson_phase.md) — Phase state of a Soreide-Whitson fluid
- [`eos.sound_speed`](./eos/sound_speed.md) — Speed of sound of a mixture
- [`eos.span_wagner_eos_phase`](./eos/span_wagner_eos_phase.md) — Span-Wagner CO2 phase state on the requested root
- [`eos.srk_cpa_phase`](./eos/srk_cpa_phase.md) — Soave-Redlich-Kwong CPA phase state
- [`eos.srk_cpa_simplified_phase`](./eos/srk_cpa_simplified_phase.md) — Simplified SRK-CPA phase state
- [`eos.srk_cpa_statoil_anderson_phase`](./eos/srk_cpa_statoil_anderson_phase.md) — Statoil SRK-CPA phase state (Anderson site fractions)
- [`eos.srk_cpa_statoil_anderson_reduced_phase`](./eos/srk_cpa_statoil_anderson_reduced_phase.md) — Statoil SRK-CPA phase state (site-reduced Anderson site fractions)
- [`eos.srk_cpa_statoil_broyden_implicit_phase`](./eos/srk_cpa_statoil_broyden_implicit_phase.md) — Statoil SRK-CPA phase state (Broyden implicit coupled solve)
- [`eos.srk_cpa_statoil_fully_implicit_phase`](./eos/srk_cpa_statoil_fully_implicit_phase.md) — Statoil SRK-CPA phase state (fully implicit coupled solve)
- [`eos.srk_cpa_statoil_fully_implicit_reduced_phase`](./eos/srk_cpa_statoil_fully_implicit_reduced_phase.md) — Statoil SRK-CPA phase state (site-reduced implicit coupled solve)
- [`eos.srk_cpa_statoil_phase`](./eos/srk_cpa_statoil_phase.md) — Statoil SRK-CPA phase state
- [`eos.srk_cpa_statoil_reduced_phase`](./eos/srk_cpa_statoil_reduced_phase.md) — Statoil SRK-CPA phase state (site-reduced Broyden coupled solve)
- [`eos.srk_matcop_phase`](./eos/srk_matcop_phase.md) — SRK Mathias-Copeman phase state
- [`eos.srk_peneloux_phase`](./eos/srk_peneloux_phase.md) — SRK Peneloux phase state
- [`eos.srk_phase`](./eos/srk_phase.md) — Soave-Redlich-Kwong phase state
- [`eos.srk_schwartzentruber_phase`](./eos/srk_schwartzentruber_phase.md) — SRK Schwartzentruber phase state
- [`eos.srk_twucoon_param_phase`](./eos/srk_twucoon_param_phase.md) — Phase state of an SRK Twu-Coon parameter fluid
- [`eos.srk_twucoon_phase`](./eos/srk_twucoon_phase.md) — SRK Twu-Coon phase state
- [`eos.srk_twucoon_statoil_phase`](./eos/srk_twucoon_statoil_phase.md) — Phase state of an SRK Twu-Coon Statoil fluid
- [`eos.srk_volcor_phase`](./eos/srk_volcor_phase.md) — SRK volume-translated phase state
- [`eos.stability_test`](./eos/stability_test.md) — Tangent-plane stability test
- [`eos.stream_scale_analyzer`](./eos/stream_scale_analyzer.md) — Scale mass rates of an aqueous stream from its coupled mineral equilibrium
- [`eos.surf_cooldown`](./eos/surf_cooldown.md) — Surface flowline cooldown and no-touch time
- [`eos.th_flash`](./eos/th_flash.md) — Temperature-enthalpy flash
- [`eos.thermal_conductivity`](./eos/thermal_conductivity.md) — Liquid thermal conductivity from the Pedersen (PFCT) correlation
- [`eos.tp_flash_saft`](./eos/tp_flash_saft.md) — SAFT-VR-Mie flash
- [`eos.tp_multiflash`](./eos/tp_multiflash.md) — Multiphase flash at fixed temperature and pressure
- [`eos.tp_multiflash_wax`](./eos/tp_multiflash_wax.md) — Wax multiphase flash at fixed temperature and pressure
- [`eos.tp_solid_flash`](./eos/tp_solid_flash.md) — Solid flash at fixed temperature and pressure
- [`eos.transient_pipe`](./eos/transient_pipe.md) — Transient drift-flux pipeline march
- [`eos.ts_flash`](./eos/ts_flash.md) — Temperature-entropy flash
- [`eos.tst_phase`](./eos/tst_phase.md) — TST phase state
- [`eos.tu_flash`](./eos/tu_flash.md) — Temperature-internal-energy flash
- [`eos.tv_flash`](./eos/tv_flash.md) — Temperature-volume flash
- [`eos.tv_fraction_flash`](./eos/tv_fraction_flash.md) — Temperature and vapour-volume-fraction flash
- [`eos.umr_cpa_phase`](./eos/umr_cpa_phase.md) — UMR-CPA phase state
- [`eos.umr_cpa_volcor_phase`](./eos/umr_cpa_volcor_phase.md) — Volume-translated UMR-CPA phase state
- [`eos.umr_pru_flash`](./eos/umr_pru_flash.md) — UMR-PRU pressure-temperature flash
- [`eos.umr_pru_mc_flash`](./eos/umr_pru_mc_flash.md) — UMR-PRU-MC multiphase flash at fixed temperature and pressure
- [`eos.umr_pru_mc_new_flash`](./eos/umr_pru_mc_new_flash.md) — Term-19 UMR-PRU-MC multiphase flash at fixed temperature and pressure
- [`eos.unifac_activity_coefficients`](./eos/unifac_activity_coefficients.md) — Activity coefficients from the UNIFAC group-contribution model
- [`eos.unifac_psrk_activity_coefficients`](./eos/unifac_psrk_activity_coefficients.md) — Activity coefficients from UNIFAC with PSRK temperature-dependent interaction parameters
- [`eos.unifac_umrpru_activity_coefficients`](./eos/unifac_umrpru_activity_coefficients.md) — Activity coefficients from UNIFAC with UMR-PRU group-interaction parameters
- [`eos.uniquac_activity_coefficients`](./eos/uniquac_activity_coefficients.md) — Activity coefficients from the UNIQUAC model
- [`eos.valve_scale_drift`](./eos/valve_scale_drift.md) — Valve trim fouling from a deposit growth rate
- [`eos.van_laar_acid_activity_coefficients`](./eos/van_laar_acid_activity_coefficients.md) — Activity coefficients from the Van Laar model for the water-nitric-sulfuric acid system
- [`eos.vega_eos_phase`](./eos/vega_eos_phase.md) — Vega helium phase state on the requested root
- [`eos.vh_flash`](./eos/vh_flash.md) — Volume-enthalpy flash
- [`eos.vh_flash_qfunc`](./eos/vh_flash_qfunc.md) — NeqSim's coupled volume-enthalpy flash
- [`eos.viscosity`](./eos/viscosity.md) — Liquid viscosity from the Pedersen (PFCT) heavy-oil correlation
- [`eos.vs_flash`](./eos/vs_flash.md) — Volume-entropy flash
- [`eos.vu_flash`](./eos/vu_flash.md) — Volume-internal-energy flash
- [`eos.vu_flash_single_comp`](./eos/vu_flash_single_comp.md) — Volume-internal-energy flash of a pure component
- [`eos.water_compatibility`](./eos/water_compatibility.md) — Scale risk of mixing a formation water with an injection water
- [`eos.water_dew_point_line`](./eos/water_dew_point_line.md) — Water dew-point line against pressure
- [`eos.water_dew_point_multiphase`](./eos/water_dew_point_multiphase.md) — Water dew-point temperature, bracketed on a multiphase flash
- [`eos.water_dew_point_temperature`](./eos/water_dew_point_temperature.md) — Water dew-point temperature
- [`eos.water_phase`](./eos/water_phase.md) — Water reference phase state
- [`eos.wax_appearance_temperature`](./eos/wax_appearance_temperature.md) — Wax appearance temperature from a bracket of flashes
- [`eos.wax_fraction_curve`](./eos/wax_fraction_curve.md) — Wax mass fraction against temperature
- [`eos.wilke_viscosity`](./eos/wilke_viscosity.md) — Gas mixture viscosity by Wilke's rule over Chung pure-component viscosities
- [`eos.wilson_activity_coefficients`](./eos/wilson_activity_coefficients.md) — Activity coefficients from the paraffin-wax Wilson model
- [`eos.wilson_wax_fugacity`](./eos/wilson_wax_fugacity.md) — The Wilson wax solid-solution fugacity coefficients
- [`eos.won_wax_fugacity`](./eos/won_wax_fugacity.md) — The Won wax solid-solution fugacity coefficients

**Hydraulics** - [`hydraulics/index.md`](./hydraulics/index.md):

- [`hydraulics.choked_flow_area`](./hydraulics/choked_flow_area.md)
- [`hydraulics.control_valve_cv`](./hydraulics/control_valve_cv.md)
- [`hydraulics.crane_k_factors`](./hydraulics/crane_k_factors.md)
- [`hydraulics.darcy_weisbach`](./hydraulics/darcy_weisbach.md)
- [`hydraulics.friction_factor_colebrook`](./hydraulics/friction_factor_colebrook.md)
- [`hydraulics.friction_factor_haaland`](./hydraulics/friction_factor_haaland.md)
- [`hydraulics.friction_factor_swamee_jain`](./hydraulics/friction_factor_swamee_jain.md)
- [`hydraulics.orifice_flow`](./hydraulics/orifice_flow.md)
- [`hydraulics.packing_hydraulics`](./hydraulics/packing_hydraulics.md)
- [`hydraulics.packing_sizing`](./hydraulics/packing_sizing.md)
- [`hydraulics.pump_power`](./hydraulics/pump_power.md)
- [`hydraulics.reynolds_number`](./hydraulics/reynolds_number.md)
- [`hydraulics.tray_hydraulics`](./hydraulics/tray_hydraulics.md)

**Unit operations** - [`process/index.md`](./process/index.md):


*Models* — whose specs fix a procedure rather than an equation:

- [`process.absorption_column`](./process/absorption_column.md) — Absorption column
- [`process.acoustic_induced_vibration_screening`](./process/acoustic_induced_vibration_screening.md) — Acoustic-induced vibration screening
- [`process.active_fire_protection_screening`](./process/active_fire_protection_screening.md) — Active fire protection screening
- [`process.alarp_audit`](./process/alarp_audit.md) — ALARP measure audit
- [`process.anti_surge_recycle`](./process/anti_surge_recycle.md) — Anti-surge recycle calculator
- [`process.api14c_safe_chart`](./process/api14c_safe_chart.md) — API 14C SAFE chart
- [`process.api537_flare_flame_model`](./process/api537_flare_flame_model.md) — API 537 flare flame model
- [`process.barrier_register_validation`](./process/barrier_register_validation.md) — Barrier register validation
- [`process.basket_test_regression`](./process/basket_test_regression.md) — Basket-test regression
- [`process.bleve`](./process/bleve.md) — BLEVE fireball radiation
- [`process.blocked_outlet_overpressure`](./process/blocked_outlet_overpressure.md) — Blocked-outlet overpressure
- [`process.blocked_outlet_relief`](./process/blocked_outlet_relief.md) — Blocked outlet relief
- [`process.blowdown_pressure_profile`](./process/blowdown_pressure_profile.md) — Blowdown pressure profile
- [`process.bow_tie`](./process/bow_tie.md) — Bow-tie risk
- [`process.bubble_transfer_zone_release`](./process/bubble_transfer_zone_release.md) — Predictive bubble transfer-zone orifice release
- [`process.check_valve_leak_relief`](./process/check_valve_leak_relief.md) — Check valve leak relief
- [`process.chemical_compatibility_assessor`](./process/chemical_compatibility_assessor.md) — Production-chemical compatibility assessor
- [`process.co2_capture_template`](./process/co2_capture_template.md) — CO2 capture template screening
- [`process.co2_tax_schedule`](./process/co2_tax_schedule.md) — Norwegian CO2 tax plus EU ETS cost by calendar year
- [`process.component_selective_release`](./process/component_selective_release.md) — Component-selective drift-flux orifice release
- [`process.component_splitter`](./process/component_splitter.md) — Component splitter
- [`process.compressor`](./process/compressor.md) — Compressor
- [`process.consequence_analysis`](./process/consequence_analysis.md) — Consequence analysis
- [`process.control_valve_failure_relief`](./process/control_valve_failure_relief.md) — Control valve failure relief
- [`process.cooler`](./process/cooler.md) — Cooler
- [`process.cost_estimation`](./process/cost_estimation.md) — Cost-estimation calculator
- [`process.deluge_nozzle_layout`](./process/deluge_nozzle_layout.md) — Deluge nozzle layout
- [`process.depressurization`](./process/depressurization.md) — Vessel depressurization
- [`process.depressurization_acceptance`](./process/depressurization_acceptance.md) — Depressurization acceptance
- [`process.distillation_column`](./process/distillation_column.md) — Distillation column
- [`process.drift_flux_release`](./process/drift_flux_release.md) — Vertical drift-flux orifice release
- [`process.dynamic_psv_sizing`](./process/dynamic_psv_sizing.md) — Dynamic PSV sizing
- [`process.ejector`](./process/ejector.md) — Ejector
- [`process.equipment_cost_estimate`](./process/equipment_cost_estimate.md) — Equipment cost estimate
- [`process.escalation_graph`](./process/escalation_graph.md) — Escalation graph analysis
- [`process.esd_response_time`](./process/esd_response_time.md) — ESD response time
- [`process.event_tree`](./process/event_tree.md) — Event tree
- [`process.expander`](./process/expander.md) — Expander
- [`process.fault_tree`](./process/fault_tree.md) — Fault tree
- [`process.filter`](./process/filter.md) — Filter
- [`process.finite_rate_release`](./process/finite_rate_release.md) — Finite-rate drift-flux orifice release
- [`process.fire_case_relief`](./process/fire_case_relief.md) — Fire case relief
- [`process.fire_monitor_coverage`](./process/fire_monitor_coverage.md) — Fire monitor coverage
- [`process.fire_water_coverage_assessment`](./process/fire_water_coverage_assessment.md) — Fire-water coverage assessment
- [`process.fire_water_demand`](./process/fire_water_demand.md) — Fire-water demand
- [`process.flare`](./process/flare.md) — Flare
- [`process.flow_induced_pulsation_screening`](./process/flow_induced_pulsation_screening.md) — Flow-induced pulsation screening
- [`process.fmea_worksheet`](./process/fmea_worksheet.md) — FMEA worksheet
- [`process.gas_blowby`](./process/gas_blowby.md) — Gas blowby through a restriction
- [`process.gas_dispersion`](./process/gas_dispersion.md) — Gas dispersion screening
- [`process.gas_scrubber`](./process/gas_scrubber.md) — Gas scrubber
- [`process.gas_turbine_best_fit`](./process/gas_turbine_best_fit.md) — Smallest gas turbine catalog unit covering a power demand
- [`process.gas_turbine_catalog`](./process/gas_turbine_catalog.md) — Gas turbine catalog entry by model name
- [`process.gaussian_plume`](./process/gaussian_plume.md) — Gaussian plume dispersion
- [`process.gibbs_reactor`](./process/gibbs_reactor.md) — Gibbs reactor
- [`process.hazardous_area`](./process/hazardous_area.md) — Hazardous-area classification
- [`process.hazop_consequence_population`](./process/hazop_consequence_population.md) — HAZOP consequence population
- [`process.hazop_template`](./process/hazop_template.md) — HAZOP template
- [`process.heat_exchanger`](./process/heat_exchanger.md) — Heat exchanger
- [`process.heater`](./process/heater.md) — Heater
- [`process.heavy_gas_dispersion`](./process/heavy_gas_dispersion.md) — Heavy-gas dispersion
- [`process.hem_release`](./process/hem_release.md) — Homogeneous-equilibrium orifice release
- [`process.ideal_gas_fanno_release`](./process/ideal_gas_fanno_release.md) — Ideal-gas Fanno pipe release
- [`process.ideal_gas_release`](./process/ideal_gas_release.md) — Ideal-gas isentropic orifice release
- [`process.inherent_safety`](./process/inherent_safety.md) — Inherent-safety index
- [`process.jet_fire`](./process/jet_fire.md) — Jet fire radiation
- [`process.leak_blowdown`](./process/leak_blowdown.md) — Vessel leak blowdown
- [`process.legacy_screening_release`](./process/legacy_screening_release.md) — Legacy orifice screening release
- [`process.lng_heat_exchanger`](./process/lng_heat_exchanger.md) — LNG heat exchanger
- [`process.lopa`](./process/lopa.md) — Layer of protection analysis
- [`process.mah_bow_tie_skeleton`](./process/mah_bow_tie_skeleton.md) — MAH bow-tie skeleton
- [`process.manifold`](./process/manifold.md) — Manifold
- [`process.map_turbo_expander_compressor`](./process/map_turbo_expander_compressor.md) — Map turbo-expander compressor
- [`process.mass_balance_leak_detection`](./process/mass_balance_leak_detection.md) — Mass-balance leak sensitivity
- [`process.mdmt`](./process/mdmt.md) — Minimum design metal temperature
- [`process.mercury_process_analysis`](./process/mercury_process_analysis.md) — Mercury through a process
- [`process.mercury_removal_bed`](./process/mercury_removal_bed.md) — Mercury removal bed
- [`process.mixer`](./process/mixer.md) — Mixer
- [`process.multi_vessel_blowdown_study`](./process/multi_vessel_blowdown_study.md) — Multi-vessel blowdown study
- [`process.nog070_sil_determination`](./process/nog070_sil_determination.md) — NOG 070 SIL determination
- [`process.non_equilibrium_blowdown`](./process/non_equilibrium_blowdown.md) — Non-equilibrium blowdown
- [`process.norsok_p002_compliance`](./process/norsok_p002_compliance.md) — NORSOK P-002 point-check compliance
- [`process.open_drain_review`](./process/open_drain_review.md) — NORSOK S-001 open-drain review
- [`process.overpressure_acceptance`](./process/overpressure_acceptance.md) — Overpressure acceptance
- [`process.overpressure_protection_study`](./process/overpressure_protection_study.md) — Overpressure protection study
- [`process.packed_column`](./process/packed_column.md) — Packed column
- [`process.pfp_demand`](./process/pfp_demand.md) — Passive fire protection demand
- [`process.pipe`](./process/pipe.md) — Pipe
- [`process.pipe_fire_rupture`](./process/pipe_fire_rupture.md) — Pipe fire rupture
- [`process.pipe_fire_rupture_material`](./process/pipe_fire_rupture_material.md) — Pipe fire-rupture material
- [`process.pipe_specification`](./process/pipe_specification.md) — Pipe inside diameter and wall thickness from a nominal size and schedule
- [`process.pipeline_pressure_protection`](./process/pipeline_pressure_protection.md) — Pipeline pressure protection
- [`process.piping_fiv_gas`](./process/piping_fiv_gas.md) — Gas-line flow-induced vibration screening
- [`process.piping_fiv_liquid`](./process/piping_fiv_liquid.md) — Liquid-line flow-induced vibration screening
- [`process.plug_flow_reactor`](./process/plug_flow_reactor.md) — Plug-flow reactor
- [`process.pool_fire`](./process/pool_fire.md) — Pool fire radiation
- [`process.porous_media_self_heating`](./process/porous_media_self_heating.md) — Porous media self-heating
- [`process.prescribed_slip_release`](./process/prescribed_slip_release.md) — Prescribed-slip orifice release
- [`process.probit`](./process/probit.md) — Probit dose-response
- [`process.process_cost_estimate`](./process/process_cost_estimate.md) — Process cost estimate
- [`process.psv_fire_sizing`](./process/psv_fire_sizing.md) — PSV fire sizing
- [`process.psv_sizing`](./process/psv_sizing.md) — PSV sizing
- [`process.psv_valve`](./process/psv_valve.md) — PSV latch and relief flow
- [`process.pump`](./process/pump.md) — Pump
- [`process.pump_deadhead`](./process/pump_deadhead.md) — Pump deadhead and minimum-flow temperature rise
- [`process.ranz_marshall_release`](./process/ranz_marshall_release.md) — Ranz-Marshall component-transfer orifice release
- [`process.rate_based_packed_column`](./process/rate_based_packed_column.md) — Rate-based packed column
- [`process.real_gas_fanno_release`](./process/real_gas_fanno_release.md) — Real-gas Fanno pipe release
- [`process.relief_disposal_network`](./process/relief_disposal_network.md) — Relief disposal network
- [`process.risk_matrix`](./process/risk_matrix.md) — Risk matrix
- [`process.runaway_reaction`](./process/runaway_reaction.md) — Runaway reaction screening
- [`process.s001_clause10_review`](./process/s001_clause10_review.md) — NORSOK S-001 Clause 10 review
- [`process.s001_secondary_pressure_protection`](./process/s001_secondary_pressure_protection.md) — NORSOK S-001 secondary pressure protection
- [`process.safety_envelope`](./process/safety_envelope.md) — Safety envelope
- [`process.safety_instrumented_function`](./process/safety_instrumented_function.md) — Safety instrumented function
- [`process.safety_system_performance`](./process/safety_system_performance.md) — Safety-system performance assessment
- [`process.self_heating_induction`](./process/self_heating_induction.md) — Self-heating induction time
- [`process.semenov_self_heating`](./process/semenov_self_heating.md) — Semenov self-heating
- [`process.separator`](./process/separator.md) — Separator
- [`process.separator_capacity_assessment`](./process/separator_capacity_assessment.md) — Separator capacity assessment
- [`process.separator_performance`](./process/separator_performance.md) — Separator performance calculator
- [`process.settle_out_pressure`](./process/settle_out_pressure.md) — Settle-out pressure of connected gas volumes
- [`process.shortcut_distillation_column`](./process/shortcut_distillation_column.md) — Shortcut distillation column
- [`process.sil_verification`](./process/sil_verification.md) — SIL verification
- [`process.simple_amine_absorber`](./process/simple_amine_absorber.md) — Simple amine absorber
- [`process.simple_amine_regenerator`](./process/simple_amine_regenerator.md) — Simple amine regenerator
- [`process.simple_teg_absorber`](./process/simple_teg_absorber.md) — Simple TEG absorber
- [`process.splitter`](./process/splitter.md) — Splitter
- [`process.stirred_tank_reactor`](./process/stirred_tank_reactor.md) — Stirred-tank reactor
- [`process.stripping_column`](./process/stripping_column.md) — Stripping column
- [`process.sts0131_gate`](./process/sts0131_gate.md) — STS-0131 acceptance gate
- [`process.tank`](./process/tank.md) — Tank
- [`process.three_phase_separator`](./process/three_phase_separator.md) — Three-phase separator
- [`process.throttling_valve`](./process/throttling_valve.md) — Throttling valve
- [`process.topsides_facility_cost`](./process/topsides_facility_cost.md) — Topsides facility cost
- [`process.toxic_library`](./process/toxic_library.md) — Toxic-exposure thresholds
- [`process.tr3001_compliance`](./process/tr3001_compliance.md) — TR3001 compliance
- [`process.trapped_inventory`](./process/trapped_inventory.md) — Trapped inventory
- [`process.trapped_liquid_fire_rupture`](./process/trapped_liquid_fire_rupture.md) — Trapped-liquid fire rupture
- [`process.tube_rupture_relief`](./process/tube_rupture_relief.md) — Tube rupture relief
- [`process.turbo_expander_compressor`](./process/turbo_expander_compressor.md) — Turbo-expander compressor
- [`process.vacuum_collapse`](./process/vacuum_collapse.md) — Vacuum collapse screening
- [`process.vce`](./process/vce.md) — Vapour-cloud explosion overpressure
- [`process.vessel_filling`](./process/vessel_filling.md) — Vessel filling
- [`process.vessel_rupture`](./process/vessel_rupture.md) — Vessel rupture

**PVT simulation** - [`pvt/index.md`](./pvt/index.md):


*Models* — whose specs fix a procedure rather than an equation:

- [`pvt.asphaltene_onset_fitting`](./pvt/asphaltene_onset_fitting.md) — Asphaltene onset parameter fitting
- [`pvt.black_oil_correlations`](./pvt/black_oil_correlations.md) — Black-oil correlation table
- [`pvt.constant_mass_expansion`](./pvt/constant_mass_expansion.md) — Constant mass expansion
- [`pvt.constant_volume_depletion`](./pvt/constant_volume_depletion.md) — Constant volume depletion
- [`pvt.cvd_material_balance`](./pvt/cvd_material_balance.md) — CVD material balance
- [`pvt.decline_curve`](./pvt/decline_curve.md) — Decline-curve analysis
- [`pvt.differential_liberation`](./pvt/differential_liberation.md) — Differential liberation
- [`pvt.fetkovich_aquifer`](./pvt/fetkovich_aquifer.md) — Fetkovich aquifer
- [`pvt.gas_correlations`](./pvt/gas_correlations.md) — Gas correlation table
- [`pvt.gas_density_consistency`](./pvt/gas_density_consistency.md) — Gas-density consistency
- [`pvt.gas_material_balance`](./pvt/gas_material_balance.md) — Gas material balance
- [`pvt.generalized_material_balance`](./pvt/generalized_material_balance.md) — Generalized material balance
- [`pvt.mmp`](./pvt/mmp.md) — Minimum miscibility pressure
- [`pvt.oil_material_balance`](./pvt/oil_material_balance.md) — Oil material balance
- [`pvt.property_sweep`](./pvt/property_sweep.md) — Property sweep
- [`pvt.regression`](./pvt/regression.md) — PVT multi-target regression
- [`pvt.relative_permeability`](./pvt/relative_permeability.md) — Relative permeability
- [`pvt.saturation_test`](./pvt/saturation_test.md) — Saturation test
- [`pvt.separator_path`](./pvt/separator_path.md) — Separator path
- [`pvt.separator_test`](./pvt/separator_test.md) — Separator test
- [`pvt.swelling_test`](./pvt/swelling_test.md) — Swelling test
- [`pvt.tune_to_saturation`](./pvt/tune_to_saturation.md) — Plus-molar-mass saturation tuning
- [`pvt.van_everdingen_hurst_aquifer`](./pvt/van_everdingen_hurst_aquifer.md) — Van Everdingen-Hurst aquifer
- [`pvt.water_correlations`](./pvt/water_correlations.md) — Water and brine correlation table

**Reactions** - [`reactions/index.md`](./reactions/index.md):

- [`reactions.equilibrium_constant`](./reactions/equilibrium_constant.md)

*Models* — whose specs fix a procedure rather than an equation:

- [`reactions.amine_electrolyte_bubble_pressure`](./reactions/amine_electrolyte_bubble_pressure.md) — MDEA/CO2/water electrolyte bubble-point pressure
- [`reactions.amine_electrolyte_speciation`](./reactions/amine_electrolyte_speciation.md) — Closed MDEA/CO2/water aqueous electrolyte speciation
- [`reactions.amine_electrolyte_tp_flash`](./reactions/amine_electrolyte_tp_flash.md) — Coupled MDEA/CO2/water electrolyte TP flash
- [`reactions.amine_system_bubble_point`](./reactions/amine_system_bubble_point.md) — AmineSystem bubble point and rigorous CO2 partial pressure
- [`reactions.amine_system_flash`](./reactions/amine_system_flash.md) — AmineSystem runTPflash on the coupled electrolyte slate
- [`reactions.chemical_equilibrium`](./reactions/chemical_equilibrium.md) — Reactive chemical equilibrium by the Smith-Missen method
- [`reactions.kinetic_rate_law`](./reactions/kinetic_rate_law.md) — A reaction's kinetic rate factor
- [`reactions.kinetics`](./reactions/kinetics.md) — The Krishna-Standart mass-transfer rate matrix
- [`reactions.reactive_co2_brine_phase_equilibrium`](./reactions/reactive_co2_brine_phase_equilibrium.md) — Reactive CO2/brine phase equilibrium
- [`reactions.reactive_hybrid_eos_ge_flash`](./reactions/reactive_hybrid_eos_ge_flash.md) — Reactive fixed-role gas-oil-brine flash
- [`reactions.reactive_ph_flash`](./reactions/reactive_ph_flash.md) — Reactive flash at fixed pressure and enthalpy
- [`reactions.reactive_phase_equilibrium`](./reactions/reactive_phase_equilibrium.md) — Reactive equilibrium as an operation on one phase
- [`reactions.reactive_ps_flash`](./reactions/reactive_ps_flash.md) — Reactive flash at fixed pressure and entropy
- [`reactions.reactive_tp_flash`](./reactions/reactive_tp_flash.md) — Reactive flash at fixed temperature and pressure
- [`reactions.reference_potentials`](./reactions/reference_potentials.md) — Reference potentials from an independent reaction basis

**Standards** - [`standards/index.md`](./standards/index.md):


*Models* — whose specs fix a procedure rather than an equation:

- [`standards.iso6976`](./standards/iso6976.md) — Calorific values and density of a natural gas (ISO 6976)
- [`standards.iso6976_2016`](./standards/iso6976_2016.md) — Calorific values and density of a natural gas (ISO 6976:2016)

**Heat transfer** - [`thermal/index.md`](./thermal/index.md):

- [`thermal.boiling_heat_transfer`](./thermal/boiling_heat_transfer.md)
- [`thermal.conduction_plane_wall`](./thermal/conduction_plane_wall.md)
- [`thermal.fouling_model`](./thermal/fouling_model.md)
- [`thermal.incremental_zone_analysis`](./thermal/incremental_zone_analysis.md)
- [`thermal.lmtd_correction_factor`](./thermal/lmtd_correction_factor.md)
- [`thermal.shah_condensation`](./thermal/shah_condensation.md)
- [`thermal.shell_and_tube_design`](./thermal/shell_and_tube_design.md)
- [`thermal.shell_and_tube_rating`](./thermal/shell_and_tube_rating.md)
- [`thermal.shell_and_tube_vibration`](./thermal/shell_and_tube_vibration.md)
- [`thermal.tema_standard`](./thermal/tema_standard.md)
- [`thermal.tube_insert_model`](./thermal/tube_insert_model.md)
- [`thermal.two_phase_pressure_drop`](./thermal/two_phase_pressure_drop.md)
- [`thermal.zone_rating`](./thermal/zone_rating.md)
<!-- END GENERATED: implemented -->

Relief valve *sizing* to a standard is not implemented; `hydraulics.choked_flow_area`
is the isentropic basis, with the standard's de-rating coefficients left to the caller.

## How the pieces fit together

Each calculation is independent, and the composition is done by the caller. That is
still true of every id in the list above, and it is why each one has a worked example a
reader can retrace by hand. A **unit-operation tier** and the **flowsheets** that
compose them sit above this, and they compose for you; what that gives up in exchange,
and what replaces the guarantee, is set out in [the specification](./architecture/specification.md) rather
than left to be discovered. The tier is built - the palette, the checker, the kernels and
the executor that runs a flowsheet, which is P12's and is landed.

The `azoth pipe` command performs the composition shown here, and reports the two
pressure drop contributions separately rather than only their sum - they come from
different methods, and seeing which one dominates is part of judging the answer.

```mermaid
graph LR
    F["fluid properties<br/>density, viscosity"] --> V["velocity<br/>from flow and bore"]
    V --> RE["reynolds_number<br/>Re and regime"]
    V --> K
    R["roughness, diameter"] --> RR["relative roughness"]
    RR --> FF
    RE --> FF["friction factor<br/>colebrook or swamee-jain"]
    FF --> DW["darcy_weisbach<br/>straight pipe"]
    FF --> K["crane_k_factors<br/>fittings"]
    DW --> T["total pressure drop"]
    K --> T
```

Note the two arrows leaving the friction factor. The straight-pipe loss uses
`f * L/D`, and the fitting loss uses each fitting's equivalent length ratio
scaled by the *same* `f`. Feeding the fitting calculation with anything other
than the friction factor actually used for the pipe would make the two
contributions inconsistent with each other.

<a id="not-for-design-work-yet"></a>

## Use at your own risk

azoth is in beta. The fitting coefficients in `data/fittings/crane_k_factors.csv`
are **NeqSim's 23 equivalent-length defaults**, R/D-qualified as upstream names
them, cited but not verified against a licensed copy of Crane TP-410. NeqSim
itself states that its values are engineering defaults, not a verified
transcription of the standard. A pressure drop computed from them can be wrong by
a factor of two while looking entirely reasonable. The `verify_status` column
records that, and the [`crane_k_factors`](./hydraulics/crane_k_factors.md) page
says so at the top. No row is verified: use them at your own risk, and size
equipment only from a licensed copy of TP-410 or manufacturer data.

Water and air properties are a different case: real published values, marked
`unverified` because they have not been checked against a primary formulation.

That column exists on the data *this repository ships*, and not on the rows of a
keycard you supply — a deliberate asymmetry rather than a leftover. The shipped data
is the library's own statement about itself, and it is what makes disclosure concrete;
a keycard is yours, and the library does not ask. [What the library owes instead of a
status field](./architecture/specification.md#what-the-library-owes-instead-of-a-status-field) has the
reasoning.

## How a calculation is added

1. Write a spec under `specs/calcs/<namespace>/<name>.toml`.
2. Write one function in Python and one in Rust.
3. Declare the tests in the spec.

The documentation, the range checks both implementations enforce, the test cases
both implementations run, and the list of what exists on this page are all derived
from that one file. What the spec does not write is the arithmetic, or the glue that
names it in each language.

Nothing is registered. There is no id-to-function table to add a calculation to, no
result-type table, no PyO3 declaration list, no type-stub entry and no line on this
page: each is either derived from the calculation's own id or emitted by a generator.
What is left is the boilerplate that attaches a Rust function to a Python name, plus
**a batch arm in each language**, which is hand-written because a wrapper's signature
and result class carry judgement the spec does not. The
[PR template](../../.github/PULL_REQUEST_TEMPLATE.md) is the checklist for that
remaining boilerplate.

[the specification](./architecture/specification.md) carries the same decision table for the
other kinds of addition — a component or a fluid, which is a keycard and no code at all,
and a whole new domain, which is a new crate.

## The batch API

`azoth.batch` evaluates almost all of these calculations over arrays, with one call
crossing into the Rust core instead of N. It is a loop over the same scalar kernels, not
a second implementation, so the cross-language claim is unchanged — and it deliberately
gives up one thing the scalar API provides, which is unit checking: inputs are plain
numbers in the spec's canonical unit, and outputs are SI base magnitudes with a unit map.
`orifice_flow` is the live example, whose `d` is in **millimetres**, so `d=[50.0]` means
50 mm. [Python scripting and Jupyter](./using/python.md) has a worked sweep, the notebook
install, and the rules this section states in one place.

## Licence

The code is **AGPL-3.0-or-later**. The documentation and the reference data are
**CC-BY-4.0** - attribution only, no copyleft. See `LICENSE` and
`LICENSE-CC-BY-4.0` in the repository root.

The split is deliberate. A validated calculation library is only worth what its
validation is worth, and validation that cannot be read cannot be checked, so the
code carries the copyleft. The equations and coefficients are the part most
people want to reuse or cite, and those should not require adopting a copyleft
obligation to do it.

