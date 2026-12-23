//! Equations of state.
//!
//! The cubic equation of state, decomposed into constitutive coefficients rather than
//! into one calculation per equation: each coefficient has its own spec and worked
//! example under `specs/calcs/eos/`, and the models that compose them - procedures
//! rather than equations, with a scheme, a tolerance and an iteration cap - are under
//! `specs/models/eos/`. `tools/gen_models.py` generates those into [`model_gen`], the
//! calculations into `spec_gen`.
//!
//! Everything here works in reduced variables, which is why no `uom` type appears in
//! this crate: the dimensional conversion belongs at the boundary, in one place.

use azoth_core::{AzothError, ModelAlgorithm, ModelSpec, Result};

/// The algorithm a model's spec fixes, which its `kind` says it has.
///
/// The schema requires an `algorithm` block for a `procedure` and forbids one for a
/// `direct` model, so a missing one where a procedure is expected means the generated
/// table and the schema disagree - a generator defect rather than a caller error.
/// Returned rather than panicked, per this crate's no-panic rule.
///
/// Here rather than in each of the models that need it, and `pub` because it is part
/// of the model layer's contract rather than of any one model.
/// The start temperature a spec's algorithm falls back to, in K, where it states none.
///
/// **The port's own number, and not the class's.** NeqSim's flashes begin at the *system's*
/// temperature (`system.getTemperature()`), and its flash algorithms carry no `300` in their
/// bytecode at the pin - so a spec that states no `algorithm.initial_temperature` is a state
/// those classes do not have, and this is the choice made here. It is a *start* rather than an
/// answer: every path that reads it iterates, and the state it lands on is what the result
/// reports. `freezing_point`'s `14.0` is its own datum, not this.
pub(crate) const DEFAULT_START_TEMPERATURE: f64 = 300.0;

pub fn algorithm_of(spec: &ModelSpec) -> Result<&'static ModelAlgorithm> {
    spec.algorithm.ok_or_else(|| AzothError::InvalidInput {
        field: "algorithm".to_string(),
        reason: format!(
            "model `{}` is declared `{}` but its spec carries no algorithm, so there is \
             no procedure to run",
            spec.id, spec.kind
        ),
    })
}

pub mod add_ion_to_scale_saturation;
pub mod adsorption_parameters;
mod aga8_detail;
mod aga8_detail_data;
pub mod aga8_detail_phase;
pub mod alpha_term;
mod amine_absorption;
pub mod amine_alkaline_reserve;
pub mod amine_buffered_ph;
pub mod amine_co2_heat_of_absorption;
pub mod amine_co2_partial_pressure;
pub mod amine_diffusivity;
pub mod amine_h2s_heat_of_absorption;
pub mod amine_molarity;
pub mod amine_physical_properties;
pub mod amine_system;
pub mod amine_total_heat_released;
pub mod amine_viscosity;
pub mod ammonia;
pub mod ammonia_phase;
pub mod antoine_vapor_pressure;
pub mod aqueous_viscosity;
pub mod argon_solid;
pub mod argon_solid_phase;
pub mod asphaltene_method_comparison;
pub mod asphaltene_multi_method_benchmark;
pub mod asphaltene_onset_function;
pub mod asphaltene_onset_pressure;
pub mod asphaltene_onset_temperature;
pub mod asphaltene_solid;
pub mod asphaltene_solid_calibration;
pub mod asphaltene_solid_model;
pub mod asphaltene_solid_onset;
pub mod asphaltene_stability;
pub mod association;
pub mod barite_celestite_solid_solution;
pub mod beggs_brill_segment;
pub mod bet_adsorption;
pub mod bns_lbc_viscosity;
pub mod bns_phase;
pub mod brine_mass_fraction;
pub mod brine_mixing_scale_evaluator;
pub mod brine_salinity_correction;
pub mod bubble_pressure;
pub mod bubble_pressure_der;
pub mod bubble_temperature;
pub mod bubble_temperature_no_der;
pub mod bukacek_water_dew_point;
pub mod bukacek_water_in_gas;
pub mod bwrs;
pub mod bwrs_mixture;
pub mod bwrs_phase;
pub mod calc_ionic_composition;
pub mod calcium_sulfate_phase_boundary_qualification;
pub mod capillary_dew_point;
pub mod card;
pub mod cdft_surface_tension;
pub mod chapman_enskog_diffusivity;
pub mod chueh_prausnitz_bip;
pub mod chung_conductivity;
pub mod chung_dense_conductivity;
pub mod chung_viscosity;
pub mod classic_t_phase;
pub mod closed_loop_deposition_solver;
pub mod co2_brine_phase_equilibrium;
pub mod co2_conductivity;
pub mod co2_phase;
pub mod co2_viscosity;
pub mod co2_water_diffusivity;
pub mod cooling_water_transport;
pub mod corresponding_states_diffusivity;
pub mod costald_molar_volume;
pub mod coutinho_wax_fugacity;
pub mod cpa_water_caloric_alpha;
pub mod cpa_water_phase_boundary;
pub mod cricondenbar_refinement;
pub mod cricondentherm_refinement;
pub mod critical_point;
pub mod cubic;
pub mod databank;
mod de_boer;
pub mod de_boer_asphaltene_screening;
pub mod de_boer_boundaries;
pub mod de_waard_milliams_corrosion;
pub mod desmukh_mather_phase;
pub mod dew_pressure;
pub mod dew_temperature;
pub mod dew_temperature_der;
pub mod dual;
pub mod effective_diffusion;
pub mod electrolyte;
pub mod electrolyte_activity;
pub mod electrolyte_cpa_statoil_phase;
pub mod electrolyte_phase_boundary_pressure;
pub mod electrolyte_scale_calculator;
pub mod emulsion_viscosity;
pub mod entropy_state;
mod envelope_extremum;
pub mod eos_cg;
mod eos_cg_data;
pub mod eos_cg_eos_phase;
pub mod eos_cg_phase;
pub mod eos_cg_properties;
pub mod eos_cg_vu_flash;
pub mod equilibrium_sound_speed;
pub mod erosion_prediction;
pub mod filippov_conductivity;
pub mod firozabadi_ramley_interface_tension;
pub mod flash_iteration;
pub mod flash_newton;
pub mod flash_property;
pub(crate) mod flory_huggins;
pub mod flory_huggins_asphaltene;
pub mod flory_huggins_asphaltene_onset;
pub mod flowline_scale_profile;
pub mod fluid_package;
pub mod freezing_point;
pub mod freundlich_adsorption;
pub mod friction_theory_conductivity;
pub mod friction_theory_viscosity;
pub mod fuller_schettler_giddings_diffusivity;
pub mod furst_dielectric;
pub mod furst_electrolyte;
pub mod furst_electrolyte_mod2004_phase;
pub mod furst_electrolyte_phase;
pub mod furst_mixing;
pub mod furst_terms;
pub mod ge_flash;
pub mod ge_nrtl_flash;
pub mod ge_nrtl_phase;
pub mod ge_phase;
pub mod ge_unifac_phase;
pub mod ge_unifac_psrk_phase;
pub mod ge_unifac_umrpru_phase;
pub mod ge_uniquac_phase;
pub mod ge_van_laar_acid_phase;
pub mod ge_wilson_phase;
pub mod genrtl_modified_activity_coefficients;
pub mod genrtl_modified_phase;
pub mod gerg2008;
mod gerg2008_data;
pub mod gerg2008_eos_phase;
mod gerg2008_h2_data;
pub mod gerg2008_h2_phase;
mod gerg2008_nh3;
mod gerg2008_nh3_data;
pub mod gerg2008_nh3_phase;
pub mod gerg2008_ph_flash;
pub mod gerg2008_phase;
pub mod gerg2008_ps_flash;
pub mod gerg_water_alpha;
pub mod gt_surface_tension;
pub mod gt_surface_tension_simple;
pub mod hayduk_minhas_diffusivity;
pub mod hc_dew_pressure;
pub mod heat_capacity;
pub mod heat_of_vaporization;
pub mod helium_phase;
pub mod henry;
pub mod high_pressure_diffusivity;
pub mod humid_air_dew_point;
pub mod humid_air_enthalpy;
pub mod humid_air_humidity_ratio;
pub mod humid_air_relative_humidity;
pub mod humid_air_saturated_heat_capacity;
mod humid_air_saturation;
pub mod humid_air_saturation_pressure;
pub mod hv_ge;
pub mod hybrid_eos_ge_flash;
pub mod hydrate;
pub mod hydrate_equilibrium_line;
pub mod hydrate_formation_pressure;
pub mod hydrate_formation_temperature;
pub mod hydrate_fraction;
pub mod hydrate_inhibitor_concentration;
pub mod hydrate_inhibitor_wt;
pub mod hydrate_risk_map;
pub mod hydride_desorption_gibbs_energy;
pub mod hydride_equilibrium_fugacity;
pub mod hydride_equilibrium_temperature;
pub mod hydride_gravimetric_capacity;
mod hydride_screening;
pub mod hydride_volumetric_capacity;
pub mod hydrogen_conductivity;
pub mod hydrogen_phase;
mod hydrogen_rotational;
pub mod iapws_henry_law;
pub mod iapws_if97;
pub mod iapws_saturation_pressure;
pub mod ideal_gas_cp;
pub mod interface_properties;
pub mod ionic_aqueous_phase_equilibrium;
pub mod katz_firoozabadi_bip;
pub mod kent_eisenberg_phase;
pub mod kta_mod_viscosity;
pub mod kta_viscosity;
pub mod langmuir_adsorption;
pub mod lbc_viscosity;
pub mod leachman;
pub mod leachman_eos_phase;
pub mod leachman_ph_flash;
pub mod leachman_ps_flash;
pub mod letsou_stiel_viscosity;
pub mod lgt_surface_tension;
pub mod liquid_conductivity_polynom;
pub mod liquid_heat_capacity;
pub mod liquid_viscosity_pure;
pub mod mason_saxena_conductivity;
pub mod matcop5_prumr_alpha;
pub mod matcop_alpha;
pub mod matcop_pr_alpha;
pub mod matcop_prumr_alpha;
pub mod matcop_prumr_new_alpha;
pub mod mercury_fluid;
pub mod mercury_fluid_converter;
pub mod mercury_hydrocarbon_bip;
pub mod mercury_phase_equilibrium;
pub mod methane_bwr32_phase;
pub mod methane_viscosity;
pub(crate) mod mineral_gas_solve;
pub mod mineral_h2s_buffer;
pub mod mineral_mercury_buffer;
pub mod mineral_thermo;
pub mod mixing_rule;
pub mod mixture;
pub mod model_gen;
pub mod molar_enthalpy_entropy;
pub mod mollerup_alpha;
pub mod multi_mineral_scale_equilibrium;
pub mod multiflash_stability_test;
pub mod multiphase;
pub mod multiphase_ph_flash;
pub mod muzny_mod_viscosity;
pub mod muzny_viscosity;
mod naphthenate;
pub mod naphthenate_model_fitting;
pub mod naphthenate_precipitation_model;
pub mod nitric_sulfuric_acid_vapor_pressure;
pub mod nrtl_activity_coefficients;
pub mod parachor_mixture_surface_tension;
pub mod parachor_surface_tension;
pub mod parahydrogen_conductivity_factor;
pub mod parahydrogen_conversion_heat;
pub mod parahydrogen_cp_correction;
pub mod parahydrogen_equilibration_time;
pub mod parahydrogen_equilibrium_fraction;
pub mod parahydrogen_equilibrium_rotational_cp;
pub mod parahydrogen_frozen_rotational_cp;
pub mod parahydrogen_normal_conversion_heat;
pub mod parahydrogen_solid;
pub mod parahydrogen_solid_phase;
pub mod pcsaft;
pub mod pcsaft_phase;
pub mod pcsaft_rahmat_phase;
pub mod pcsafta;
pub mod pcsafta_phase;
pub mod pfct_mod86_viscosity;
pub mod ph_flash;
pub mod ph_flash_single_comp;
pub mod ph_flash_vega;
pub mod ph_solid_flash;
pub mod phase_boundary;
pub mod phase_transport;
pub mod pipe_beggs_and_brills;
pub mod pipeline_cooldown;
pub mod pitzer_catalog;
pub mod pitzer_electrostatic;
pub mod pitzer_hydrate;
pub mod pitzer_hydrate_formation_pressure;
pub mod pitzer_hydrate_formation_temperature;
pub mod pitzer_phase;
pub mod pitzer_scale_activity;
pub mod pr78_kappa;
pub mod pr_alpha_ab;
pub mod pr_danesh_alpha;
pub mod pr_delft1998_alpha;
pub mod pr_departure;
pub mod pr_gassem2001_alpha;
pub mod pr_kappa;
pub mod pr_lee_kesler_alpha;
pub mod pr_mass_density;
pub mod pr_molar_volume;
pub mod pr_peneloux_shift;
pub mod pr_z_factor;
pub mod production_chemical_scale_scenario;
pub mod ps_flash;
pub mod ps_flash_single_comp;
pub mod ps_flash_vega;
pub mod pt_flash;
pub mod pt_phase_envelope;
pub mod pt_phase_envelope_grid;
pub mod pu_flash;
pub mod pure_component_heat_of_vaporization;
pub mod pure_saturation;
mod pure_saturation_pressure;
mod pure_saturation_temperature;
pub mod pv_flash;
pub mod pv_reflux_flash;
pub mod pvf_flash;
pub mod rachford_rice;
pub mod rachford_rice_binary;
pub mod rackett_molar_volume;
mod reference_eos_liquid_density;
mod refractive_index;
pub mod refractive_index_from_density;
pub mod refractive_index_onset_from_sara;
pub mod refractive_index_stability;
pub mod reservoir_h2s_equilibration_temperature;
pub mod reservoir_h2s_estimator;
pub mod reservoir_mercury_estimator;
pub mod reservoir_mercury_saturation_temperature;
pub mod results;
pub mod rk_alpha_ab;
pub mod rk_departure;
pub mod saft_vr_mie;
pub mod saft_vr_mie_association;
pub mod saft_vr_mie_phase;
mod salt_equilibrium;
pub mod salt_precipitation;
pub mod saturate_with_water;
pub mod saturation_temperature;
mod saturation_variant;
pub mod scale_control_assessor;
pub mod scale_deposition_accumulator;
pub mod scale_inhibitor_performance;
pub mod scale_kinetics;
pub mod scale_mass;
pub mod scale_prediction;
pub mod scale_remediation_advisor;
pub mod scale_saturation_ratio;
pub mod schwartzentruber_alpha;
pub mod seawater_ph_flash;
pub mod seawater_phase;
pub mod seawater_properties;
pub mod siddiqi_lucas_diffusivity;
pub mod silica_dissolution_constant;
pub mod silica_scale_saturation;
pub mod single_phase_flash;
pub mod sips_adsorption;
pub mod solid_density;
pub mod solid_fugacity;
pub mod solid_helmholtz_phase;
pub mod soreide_whitson_2026_aqueous_kij;
pub mod soreide_whitson_2026_non_aqueous_kij;
pub mod soreide_whitson_alpha;
pub mod soreide_whitson_phase;
pub mod sound_speed;
pub mod span_wagner_eos_phase;
pub mod spanwagner;
pub mod spec_gen;
pub mod srk_alpha_ab;
pub mod srk_cpa_phase;
pub mod srk_cpa_simplified_phase;
pub mod srk_cpa_statoil_anderson_phase;
pub mod srk_cpa_statoil_anderson_reduced_phase;
pub mod srk_cpa_statoil_broyden_implicit_phase;
pub mod srk_cpa_statoil_fully_implicit_phase;
pub mod srk_cpa_statoil_fully_implicit_reduced_phase;
pub mod srk_cpa_statoil_phase;
pub mod srk_cpa_statoil_reduced_phase;
pub mod srk_departure;
pub mod standard_state_species;
pub mod sulfur_allotrope_distribution;
mod sulfur_data;
pub mod sulfur_dew_point;
pub mod sulfur_s8_heat_capacity;
pub mod sulfur_species_data;
pub mod sulfur_vapor_pressure;
pub mod tbp_fraction_properties;
pub mod transient_pipe;
pub mod water_conductivity;
pub mod wilke_lee_diffusivity;
// The CPA phase state's shared arithmetic, private: the two models that use it are
// `srk_cpa_phase` and `pr_cpa_phase`, which name the family and the result type.
pub mod acid_solubility_in_co2_ppm;
pub mod bns_characterization;
pub mod co2_nitric_acid_kij;
pub mod co2_nitric_acid_kij_from_density;
pub mod co2_srk_density;
pub mod co2_sulfuric_acid_kij;
pub mod component_solubility_in_co2_ppm;
mod coupled_site_solver;
mod cpa_phase;
pub mod csp_phase;
pub mod cubic_component_constants;
pub mod gerg_water_phase;
pub mod pr78_phase;
pub mod pr_cpa_phase;
pub mod pr_danesh_phase;
pub mod pr_delft1998_phase;
pub mod pr_gassem_phase;
pub mod pr_lee_kesler_phase;
pub mod pr_matcop_phase;
pub mod pr_volcor_phase;
pub mod psrk_phase;
pub mod rk_phase;
mod selector_phase;
pub mod srk_kappa;
pub mod srk_matcop_phase;
pub mod srk_peneloux_phase;
pub mod srk_peneloux_shift;
pub mod srk_phase;
pub mod srk_schwartzentruber_phase;
pub mod srk_surface_tension_influence;
pub mod srk_twucoon_param_phase;
pub mod srk_twucoon_phase;
pub mod srk_twucoon_statoil_phase;
pub mod srk_volcor_phase;
pub mod srk_z_factor;
pub mod stability_test;
pub mod stream_scale_analyzer;
pub mod surf_cooldown;
pub mod th_flash;
pub mod thermal_conductivity;
pub mod tp_flash_saft;
pub mod tp_multiflash;
pub mod tp_multiflash_wax;
pub mod tp_solid_flash;
pub mod ts_flash;
pub mod tst_phase;
pub mod tu_flash;
pub mod tv_flash;
pub mod tv_fraction_flash;
pub mod twu_kappa;
pub mod twucoon_alpha;
pub mod twucoon_param_alpha;
pub mod twucoon_statoil_alpha;
pub mod tyn_calus_diffusivity;
pub mod umr_cpa_phase;
pub mod umr_cpa_volcor_phase;
pub mod umr_pru_flash;
pub mod umr_pru_mc_flash;
pub mod umr_pru_mc_new_flash;
pub mod umrpr_alpha;
pub mod unifac_activity_coefficients;
pub mod unifac_psrk_activity_coefficients;
pub mod unifac_umrpru_activity_coefficients;
pub mod uniquac_activity_coefficients;
pub mod valve_scale_drift;
pub mod van_laar_acid_activity_coefficients;
pub mod van_laar_co2;
pub mod vdw1f_mix_binary;
pub mod vega;
pub mod vega_eos_phase;
pub mod vh_flash;
pub mod vh_flash_qfunc;
pub mod viscosity;
mod volcor_phase;
pub mod volume_solve;
pub mod vs_flash;
pub mod vu_flash;
pub mod vu_flash_single_comp;
pub mod water_compatibility;
pub mod water_dew_point_line;
pub mod water_dew_point_multiphase;
pub mod water_dew_point_temperature;
pub mod water_phase;
pub mod wax_appearance_temperature;
pub mod wax_fraction_curve;
pub mod wax_model;
pub mod wax_solid_fugacity;
pub mod wilke_chang_diffusivity;
pub mod wilke_viscosity;
pub mod wilson_activity_coefficients;
pub mod wilson_wax_fugacity;
pub mod won_wax_fugacity;

pub use acid_solubility_in_co2_ppm::acid_solubility_in_co2_ppm;
pub use add_ion_to_scale_saturation::add_ion_to_scale_saturation;
pub use aga8_detail_phase::aga8_detail_phase;
pub use alpha_term::Alpha;
pub use amine_alkaline_reserve::amine_alkaline_reserve;
pub use amine_buffered_ph::amine_buffered_ph;
pub use amine_co2_heat_of_absorption::amine_co2_heat_of_absorption;
pub use amine_co2_partial_pressure::amine_co2_partial_pressure;
pub use amine_diffusivity::amine_diffusivity;
pub use amine_h2s_heat_of_absorption::amine_h2s_heat_of_absorption;
pub use amine_molarity::amine_molarity;
pub use amine_physical_properties::amine_physical_properties;
pub use amine_system::{KentEisenbergAmineType, amine_system};
pub use amine_total_heat_released::amine_total_heat_released;
pub use amine_viscosity::amine_viscosity;
pub use ammonia_phase::ammonia_phase;
pub use antoine_vapor_pressure::{AntoineForm, antoine_vapor_pressure, form_from_type};
pub use aqueous_viscosity::aqueous_viscosity;
pub use argon_solid_phase::argon_solid_phase;
pub use asphaltene_method_comparison::asphaltene_method_comparison;
pub use asphaltene_multi_method_benchmark::asphaltene_multi_method_benchmark;
pub use asphaltene_onset_function::asphaltene_onset_function;
pub use asphaltene_onset_pressure::asphaltene_onset_pressure;
pub use asphaltene_onset_temperature::asphaltene_onset_temperature;
pub use asphaltene_solid_calibration::asphaltene_solid_calibration;
pub use asphaltene_solid_model::asphaltene_solid_model;
pub use asphaltene_solid_onset::asphaltene_solid_onset;
pub use asphaltene_stability::asphaltene_stability;
pub use barite_celestite_solid_solution::barite_celestite_solid_solution;
pub use bet_adsorption::bet_adsorption;
pub use bns_characterization::bns_characterization;
pub use bns_lbc_viscosity::bns_lbc_viscosity;
pub use bns_phase::bns_phase;
pub use brine_mass_fraction::brine_mass_fraction;
pub use brine_salinity_correction::brine_salinity_correction;
pub use bubble_pressure::bubble_pressure;
pub use bubble_pressure_der::bubble_pressure_der;
pub use bubble_temperature::bubble_temperature;
pub use bubble_temperature_no_der::bubble_temperature_no_der;
pub use bukacek_water_dew_point::bukacek_water_dew_point;
pub use bukacek_water_in_gas::bukacek_water_in_gas;
pub use bwrs_phase::bwrs_phase;
pub use calc_ionic_composition::calc_ionic_composition;
pub use calcium_sulfate_phase_boundary_qualification::calcium_sulfate_phase_boundary_qualification;
pub use capillary_dew_point::capillary_dew_point;
pub use cdft_surface_tension::cdft_surface_tension;
pub use chapman_enskog_diffusivity::chapman_enskog_diffusivity;
pub use chueh_prausnitz_bip::chueh_prausnitz_bip;
pub use chung_conductivity::chung_conductivity;
pub use chung_dense_conductivity::chung_dense_conductivity;
pub use chung_viscosity::chung_viscosity;
pub use classic_t_phase::classic_t_phase;
pub use closed_loop_deposition_solver::closed_loop_deposition_solver;
pub use co2_brine_phase_equilibrium::co2_brine_phase_equilibrium;
pub use co2_conductivity::co2_conductivity;
pub use co2_nitric_acid_kij::co2_nitric_acid_kij;
pub use co2_nitric_acid_kij_from_density::co2_nitric_acid_kij_from_density;
pub use co2_phase::co2_phase;
pub use co2_srk_density::co2_srk_density;
pub use co2_sulfuric_acid_kij::co2_sulfuric_acid_kij;
pub use co2_viscosity::co2_viscosity;
pub use co2_water_diffusivity::co2_water_diffusivity;
pub use component_solubility_in_co2_ppm::component_solubility_in_co2_ppm;
pub use cooling_water_transport::cooling_water_transport;
pub use corresponding_states_diffusivity::corresponding_states_diffusivity;
pub use costald_molar_volume::costald_molar_volume;
pub use coutinho_wax_fugacity::coutinho_wax_fugacity;
pub use cpa_water_caloric_alpha::cpa_water_caloric_alpha;
pub use cpa_water_phase_boundary::cpa_water_phase_boundary;
pub use cricondenbar_refinement::cricondenbar_refinement;
pub use cricondentherm_refinement::cricondentherm_refinement;
pub use critical_point::critical_point;
pub use csp_phase::csp_phase;
pub use cubic::Cubic;
pub use cubic_component_constants::cubic_component_constants;
pub use de_boer_asphaltene_screening::de_boer_asphaltene_screening;
pub use de_boer_boundaries::de_boer_boundaries;
pub use de_waard_milliams_corrosion::de_waard_milliams_corrosion;
pub use desmukh_mather_phase::desmukh_mather_phase;
pub use dew_pressure::dew_pressure;
pub use dew_temperature::dew_temperature;
pub use dew_temperature_der::dew_temperature_der;
pub use effective_diffusion::effective_diffusion;
pub use electrolyte_cpa_statoil_phase::electrolyte_cpa_statoil_phase;
pub use electrolyte_phase_boundary_pressure::electrolyte_phase_boundary_pressure;
pub use emulsion_viscosity::emulsion_viscosity;
pub use eos_cg_eos_phase::eos_cg_eos_phase;
pub use eos_cg_phase::eos_cg_phase;
pub use eos_cg_properties::eos_cg_properties;
pub use eos_cg_vu_flash::eos_cg_vu_flash;
pub use erosion_prediction::erosion_prediction;
pub use filippov_conductivity::filippov_conductivity;
pub use firozabadi_ramley_interface_tension::firozabadi_ramley_interface_tension;
pub use flory_huggins_asphaltene::flory_huggins_asphaltene;
pub use flory_huggins_asphaltene_onset::flory_huggins_asphaltene_onset;
pub use fluid_package::FluidPackage;
pub use freezing_point::freezing_point;
pub use freundlich_adsorption::freundlich_adsorption;
pub use friction_theory_conductivity::friction_theory_conductivity;
pub use friction_theory_viscosity::friction_theory_viscosity;
pub use fuller_schettler_giddings_diffusivity::fuller_schettler_giddings_diffusivity;
pub use furst_electrolyte_mod2004_phase::furst_electrolyte_mod2004_phase;
pub use furst_electrolyte_phase::{furst_electrolyte_full_state, furst_electrolyte_phase};
pub use ge_nrtl_phase::ge_nrtl_phase;
pub use ge_unifac_phase::ge_unifac_phase;
pub use ge_unifac_psrk_phase::ge_unifac_psrk_phase;
pub use ge_unifac_umrpru_phase::ge_unifac_umrpru_phase;
pub use ge_uniquac_phase::ge_uniquac_phase;
pub use ge_van_laar_acid_phase::ge_van_laar_acid_phase;
pub use ge_wilson_phase::ge_wilson_phase;
pub use genrtl_modified_activity_coefficients::{
    GenrtlRule, genrtl_modified_activity_coefficients,
};
pub use genrtl_modified_phase::genrtl_modified_phase;
pub use gerg_water_alpha::gerg_water_alpha;
pub use gerg_water_phase::gerg_water_phase;
pub use gerg2008_eos_phase::gerg2008_eos_phase;
pub use gerg2008_h2_phase::gerg2008_h2_phase;
pub use gerg2008_nh3_phase::gerg2008_nh3_phase;
pub use gerg2008_ph_flash::gerg2008_ph_flash;
pub use gerg2008_phase::gerg2008_phase;
pub use gerg2008_ps_flash::gerg2008_ps_flash;
pub use gt_surface_tension::gt_surface_tension;
pub use gt_surface_tension_simple::gt_surface_tension_simple;
pub use hayduk_minhas_diffusivity::{HaydukMinhasForm, hayduk_minhas_diffusivity};
pub use hc_dew_pressure::hc_dew_pressure;
pub use heat_of_vaporization::heat_of_vaporization;
pub use helium_phase::helium_phase;
pub use high_pressure_diffusivity::high_pressure_diffusivity;
pub use humid_air_dew_point::humid_air_dew_point;
pub use humid_air_enthalpy::humid_air_enthalpy;
pub use humid_air_humidity_ratio::humid_air_humidity_ratio;
pub use humid_air_relative_humidity::humid_air_relative_humidity;
pub use humid_air_saturated_heat_capacity::humid_air_saturated_heat_capacity;
pub use humid_air_saturation_pressure::humid_air_saturation_pressure;
pub use hybrid_eos_ge_flash::hybrid_eos_ge_flash;
pub use hydrate::hydrate_mixture_of;
pub use hydrate_equilibrium_line::hydrate_equilibrium_line;
pub use hydrate_formation_pressure::hydrate_formation_pressure;
pub use hydrate_formation_temperature::hydrate_formation_temperature;
pub use hydrate_fraction::hydrate_fraction;
pub use hydrate_inhibitor_concentration::hydrate_inhibitor_concentration;
pub use hydrate_inhibitor_wt::hydrate_inhibitor_wt;
pub use hydride_desorption_gibbs_energy::hydride_desorption_gibbs_energy;
pub use hydride_equilibrium_fugacity::hydride_equilibrium_fugacity;
pub use hydride_equilibrium_temperature::hydride_equilibrium_temperature;
pub use hydride_gravimetric_capacity::hydride_gravimetric_capacity;
pub use hydride_volumetric_capacity::hydride_volumetric_capacity;
pub use hydrogen_conductivity::hydrogen_conductivity;
pub use hydrogen_phase::hydrogen_phase;
pub use iapws_henry_law::{Gas, gas_by_name, gas_from_name, iapws_henry_law};
pub use iapws_saturation_pressure::iapws_saturation_pressure;
pub use ideal_gas_cp::ideal_gas_cp;
pub use interface_properties::interface_properties;
pub use ionic_aqueous_phase_equilibrium::ionic_aqueous_phase_equilibrium;
pub use katz_firoozabadi_bip::katz_firoozabadi_bip;
pub use kent_eisenberg_phase::kent_eisenberg_phase;
pub use kta_mod_viscosity::kta_mod_viscosity;
pub use kta_viscosity::kta_viscosity;
pub use langmuir_adsorption::langmuir_adsorption;
pub use lbc_viscosity::lbc_viscosity;
pub use leachman_eos_phase::leachman_eos_phase;
pub use leachman_ph_flash::leachman_ph_flash;
pub use leachman_ps_flash::leachman_ps_flash;
pub use letsou_stiel_viscosity::letsou_stiel_viscosity;
pub use lgt_surface_tension::lgt_surface_tension;
pub use liquid_conductivity_polynom::liquid_conductivity_polynom;
pub use liquid_heat_capacity::liquid_heat_capacity;
pub use liquid_viscosity_pure::liquid_viscosity_pure;
pub use mason_saxena_conductivity::mason_saxena_conductivity;
pub use matcop_alpha::matcop_alpha;
pub use matcop_pr_alpha::matcop_pr_alpha;
pub use matcop_prumr_alpha::matcop_prumr_alpha;
pub use matcop_prumr_new_alpha::matcop_prumr_new_alpha;
pub use matcop5_prumr_alpha::matcop5_prumr_alpha;
pub use mercury_fluid::{MercuryFluidComponent, MercuryFluidComponentRow};
pub use mercury_fluid_converter::mercury_fluid_converter;
pub use mercury_hydrocarbon_bip::{CubicSet, HydrocarbonType, mercury_hydrocarbon_bip};
pub use mercury_phase_equilibrium::mercury_phase_equilibrium;
pub use methane_bwr32_phase::methane_bwr32_phase;
pub use methane_viscosity::methane_viscosity;
pub use mineral_h2s_buffer::mineral_h2s_buffer;
pub use mineral_mercury_buffer::mineral_mercury_buffer;
pub use mineral_thermo::{SpeciesPhase, SpeciesPressureModel};
pub use mixing_rule::{MixingRule, SoreideWhitsonRole};
pub use mixture::{Component, Mixture, PhaseState, ReducedParameters, RootSide};
pub use molar_enthalpy_entropy::{IdealGasModel, molar_enthalpy_entropy};
pub use mollerup_alpha::mollerup_alpha;
pub use multiflash_stability_test::multiflash_stability_test;
pub use multiphase_ph_flash::{multiphase_ph_flash, multiphase_ph_temperature};
pub use muzny_mod_viscosity::muzny_mod_viscosity;
pub use muzny_viscosity::muzny_viscosity;
pub use naphthenate_model_fitting::naphthenate_model_fitting;
pub use naphthenate_precipitation_model::naphthenate_precipitation_model;
pub use nitric_sulfuric_acid_vapor_pressure::nitric_sulfuric_acid_vapor_pressure;
pub use nrtl_activity_coefficients::nrtl_activity_coefficients;
pub use parachor_mixture_surface_tension::parachor_mixture_surface_tension;
pub use parachor_surface_tension::parachor_surface_tension;
pub use parahydrogen_conductivity_factor::parahydrogen_conductivity_factor;
pub use parahydrogen_conversion_heat::parahydrogen_conversion_heat;
pub use parahydrogen_cp_correction::parahydrogen_cp_correction;
pub use parahydrogen_equilibration_time::parahydrogen_equilibration_time;
pub use parahydrogen_equilibrium_fraction::parahydrogen_equilibrium_fraction;
pub use parahydrogen_equilibrium_rotational_cp::parahydrogen_equilibrium_rotational_cp;
pub use parahydrogen_frozen_rotational_cp::parahydrogen_frozen_rotational_cp;
pub use parahydrogen_normal_conversion_heat::parahydrogen_normal_conversion_heat;
pub use parahydrogen_solid_phase::parahydrogen_solid_phase;
pub use pcsaft_rahmat_phase::pcsaft_rahmat_phase;
pub use pcsafta_phase::pcsafta_phase;
pub use pfct_mod86_viscosity::pfct_mod86_viscosity;
pub use ph_flash::ph_flash;
pub use ph_flash_vega::ph_flash_vega;
pub use ph_solid_flash::ph_solid_flash;
pub use phase_boundary::{Incipient, PhaseBoundary, phase_boundary_pressure};
pub use phase_transport::phase_transport;
pub use pitzer_phase::pitzer_phase;
pub use pitzer_scale_activity::pitzer_scale_activity;
pub use pr_alpha_ab::{OMEGA_A, OMEGA_B, pr_alpha_ab};
pub use pr_cpa_phase::{pr_cpa_phase, pr_cpa_phase_of};
pub use pr_danesh_alpha::pr_danesh_alpha;
pub use pr_danesh_phase::pr_danesh_phase;
pub use pr_delft1998_alpha::pr_delft1998_alpha;
pub use pr_delft1998_phase::pr_delft1998_phase;
pub use pr_departure::pr_departure;
pub use pr_gassem_phase::pr_gassem_phase;
pub use pr_gassem2001_alpha::pr_gassem2001_alpha;
pub use pr_kappa::pr_kappa;
pub use pr_lee_kesler_alpha::pr_lee_kesler_alpha;
pub use pr_lee_kesler_phase::pr_lee_kesler_phase;
pub use pr_mass_density::pr_mass_density;
pub use pr_matcop_phase::pr_matcop_phase;
pub use pr_molar_volume::{MOLAR_GAS_CONSTANT, pr_molar_volume};
pub use pr_peneloux_shift::pr_peneloux_shift;
pub use pr_volcor_phase::pr_volcor_phase;
pub use pr_z_factor::pr_z_factor;
pub use pr78_kappa::pr78_kappa;
pub use pr78_phase::pr78_phase;
pub use ps_flash::ps_flash;
pub use ps_flash_vega::ps_flash_vega;
pub use psrk_phase::psrk_phase;
pub use pt_flash::pt_flash;
pub use pt_phase_envelope::pt_phase_envelope;
pub use pt_phase_envelope_grid::pt_phase_envelope_grid;
pub use pu_flash::pu_flash;
pub use pure_component_heat_of_vaporization::pure_component_heat_of_vaporization;
pub use pure_saturation::pure_saturation;
pub use pv_flash::pv_flash;
pub use rachford_rice_binary::rachford_rice_binary;
pub use rackett_molar_volume::rackett_molar_volume;
pub use refractive_index_from_density::refractive_index_from_density;
pub use refractive_index_onset_from_sara::refractive_index_onset_from_sara;
pub use refractive_index_stability::refractive_index_stability;
pub use results::{
    AcidSolubilityInCo2PpmResult, AlkalineMarginVerdict, AmineAlkalineReserveResult,
    AmineBufferedPhResult, AmineCo2HeatOfAbsorptionResult, AmineCo2PartialPressureResult,
    AmineDiffusivityResult, AmineH2sHeatOfAbsorptionResult, AmineMolarityResult,
    AminePhysicalPropertiesResult, AmineSystemResult, AmineTotalHeatReleasedResult,
    AmineViscosityResult, AmmoniaPhaseResult, AntoineVaporPressureResult, ArgonSolidPhaseResult,
    AsphalteneOnsetTemperatureResult, AsphalteneSolidCalibrationResult, AsphalteneSolidModelResult,
    AsphalteneSolidOnsetResult, BeggsBrillSegmentResult, BetAdsorptionResult,
    BnsCharacterizationResult, BnsLbcViscosityResult, BnsPhaseResult, BrineMassFractionResult,
    BrineMixingPointRow, BrineMixingScaleEvaluatorResult, BrineSalinityCorrectionResult,
    BubblePressureDerResult, BubblePressureResult, BubbleTemperatureNoDerResult,
    BubbleTemperatureResult, BukacekWaterDewPointResult, BukacekWaterInGasResult, BwrsPhaseResult,
    CalcIonicCompositionResult, CalciumSulfatePhaseBoundaryQualificationResult,
    CdftSurfaceTensionResult, ChapmanEnskogDiffusivityResult, ChemicalWarningRow,
    ChuehPrausnitzBipResult, ChungConductivityResult, ChungDenseConductivityResult,
    ChungViscosityResult, ClassicTPhaseResult, ClosedLoopDepositionSolverResult,
    Co2BrinePhaseEquilibriumResult, Co2ConductivityResult, Co2NitricAcidKijFromDensityResult,
    Co2NitricAcidKijResult, Co2PhaseResult, Co2SrkDensityResult, Co2SulfuricAcidKijResult,
    Co2ViscosityResult, Co2WaterDiffusivityResult, ComponentSolubilityInCo2PpmResult,
    CooldownVerdict, CoolingWaterTransportResult, CorrespondingStatesDiffusivityResult,
    CorrosionSeverity, CostaldMolarVolumeResult, CpaWaterBoundaryRow, CpaWaterCaloricAlphaResult,
    CpaWaterPhaseBoundaryResult, CriticalPointResult, CspPhaseResult,
    CubicComponentConstantsResult, DeBoerAsphalteneScreeningResult, DeBoerBoundariesResult,
    DeBoerRisk, DeWaardMilliamsCorrosionResult, DepositionSegmentRow, DesmukhMatherPhaseResult,
    DewPressureResult, DewTemperatureDerResult, DewTemperatureResult, EffectiveDiffusionResult,
    ElectrolyteCpaStatoilPhaseResult, ElectrolytePhaseBoundaryPressureResult,
    ElectrolyteScaleCalculatorResult, EmulsionType, EmulsionViscosityResult, EosCgPhaseResult,
    FeSMorphology, FilippovConductivityResult, FirozabadiRamleyInterfaceTensionResult,
    FloryHugginsAsphalteneOnsetResult, FloryHugginsAsphalteneResult, FreezingPointResult,
    FreundlichAdsorptionResult, FrictionTheoryConductivityResult, FrictionTheoryViscosityResult,
    FullerSchettlerGiddingsDiffusivityResult, FurstElectrolyteMod2004PhaseResult,
    FurstElectrolytePhaseResult, GeFlashResult, GeNrtlFlashResult, GeNrtlPhaseResult,
    GeUnifacPhaseResult, GeUnifacPsrkPhaseResult, GeUnifacUmrpruPhaseResult, GeUniquacPhaseResult,
    GeVanLaarAcidPhaseResult, GeWilsonPhaseResult, GenrtlModifiedActivityCoefficientsResult,
    GenrtlModifiedPhaseResult, Gerg2008PhFlashResult, Gerg2008PhaseResult, Gerg2008PsFlashResult,
    GergWaterAlphaResult, GtSurfaceTensionResult, GtSurfaceTensionSimpleResult,
    HaydukMinhasDiffusivityResult, HeatOfVaporizationResult, HeliumPhaseResult, HenryStatus,
    HighPressureDiffusivityResult, HumidAirDewPointResult, HumidAirEnthalpyResult,
    HumidAirHumidityRatioResult, HumidAirRelativeHumidityResult,
    HumidAirSaturatedHeatCapacityResult, HumidAirSaturationPressureResult, HybridEosGeFlashResult,
    HydrateFormationTemperatureResult, HydrateFractionResult, HydrateRiskLevel,
    HydrateRiskMapResult, HydrateRiskPoint, HydrateStructure, HydrideDesorptionGibbsEnergyResult,
    HydrideEquilibriumFugacityResult, HydrideEquilibriumTemperatureResult,
    HydrideGravimetricCapacityResult, HydrideVolumetricCapacityResult, HydrogenConductivityResult,
    HydrogenPhaseResult, IapwsHenryLawResult, IapwsSaturationPressureResult, IdealGasCpResult,
    InterfacePropertiesResult, IonicAqueousPhaseEquilibriumResult, KatzFiroozabadiBipResult,
    KentEisenbergPhaseResult, KtaModViscosityResult, KtaViscosityResult, LangmuirAdsorptionResult,
    LbcViscosityResult, LeachmanEosPhaseResult, LeachmanPhFlashResult, LeachmanPsFlashResult,
    LetsouStielViscosityResult, LgtSurfaceTensionResult, LiquidConductivityPolynomResult,
    LiquidHeatCapacityResult, LiquidViscosityPureResult, MasonSaxenaConductivityResult,
    Matcop5PrumrAlphaResult, MatcopAlphaResult, MatcopPrAlphaResult, MatcopPrumrAlphaResult,
    MatcopPrumrNewAlphaResult, MercuryFluidConverterResult, MercuryHydrocarbonBipResult,
    MercuryPhaseEquilibriumResult, MethaneViscosityResult, MineralH2sBufferResult,
    MineralMercuryBufferResult, MolarEnthalpyEntropyResult, MollerupAlphaResult,
    MuznyModViscosityResult, MuznyViscosityResult, NaphthenateFitParameterRow,
    NaphthenateModelFittingResult, NaphthenatePrecipitationModelResult, NaphthenateRisk,
    NitricSulfuricAcidVaporPressureResult, NrtlActivityCoefficientsResult,
    ParachorMixtureSurfaceTensionResult, ParachorSurfaceTensionResult,
    ParahydrogenConductivityFactorResult, ParahydrogenConversionHeatResult,
    ParahydrogenCpCorrectionResult, ParahydrogenEquilibrationTimeResult,
    ParahydrogenEquilibriumFractionResult, ParahydrogenEquilibriumRotationalCpResult,
    ParahydrogenFrozenRotationalCpResult, ParahydrogenNormalConversionHeatResult,
    ParahydrogenSolidPhaseResult, PfctMod86ViscosityResult, PhFlashSingleCompResult,
    PhSolidFlashResult, Phase, PhaseTransportResult, PipeBeggsAndBrillsResult,
    PipelineCooldownResult, PitzerDataset, PitzerPhaseResult, Pr78KappaResult, Pr78PhaseResult,
    PrAlphaAbResult, PrDaneshAlphaResult, PrDaneshPhaseResult, PrDelft1998AlphaResult,
    PrDelft1998PhaseResult, PrDepartureResult, PrGassem2001AlphaResult, PrGassemPhaseResult,
    PrKappaResult, PrLeeKeslerAlphaResult, PrLeeKeslerPhaseResult, PrMassDensityResult,
    PrMatcopPhaseResult, PrMolarVolumeResult, PrPenelouxShiftResult, PrVolcorPhaseResult,
    PrZFactorResult, ProductionChemicalScaleScenarioResult, PsFlashResult, PsFlashSingleCompResult,
    PsrkPhaseResult, PtFlashResult, PtPhaseEnvelopeGridResult, PtPhaseEnvelopeResult,
    PuFlashResult, PureSaturationResult, PvRefluxFlashResult, PvfFlashResult,
    RachfordRiceBinaryResult, RachfordRiceResult, RackettMolarVolumeResult,
    RefractiveIndexFromDensityResult, RefractiveIndexOnsetFromSaraResult,
    RefractiveIndexStabilityResult, RemediationOptionRow,
    ReservoirH2sEquilibrationTemperatureResult, ReservoirH2sEstimatorResult,
    ReservoirMercuryEstimatorResult, ReservoirMercurySaturationTemperatureResult, RiStability,
    RkAlphaAbResult, RkDepartureResult, RkPhaseResult, RootStructure, ScaleControlAssessorResult,
    ScaleControlRiskRow, ScaleControlRow, ScaleDepositionAccumulatorResult,
    ScaleInhibitorPerformanceResult, ScaleKineticsResult, ScaleRemediationAdvisorResult,
    ScenarioChangeRow, ScenarioIndexRow, SchwartzentruberAlphaResult, SeawaterPhFlashResult,
    SeawaterPhaseResult, SeawaterPropertiesResult, SiddiqiLucasDiffusivityResult,
    SilicaDissolutionConstantResult, SilicaScaleSaturationResult, SipsAdsorptionResult,
    SolidDensityResult, SolidHelmholtzPhaseResult, SoreideWhitson2026AqueousKijResult,
    SoreideWhitson2026NonAqueousKijResult, SoreideWhitsonAlphaResult, SoreideWhitsonPhaseResult,
    SoundSpeedResult, SrkAlphaAbResult, SrkDepartureResult, SrkKappaResult, SrkMatcopPhaseResult,
    SrkPenelouxPhaseResult, SrkPenelouxShiftResult, SrkPhaseResult, SrkSchwartzentruberPhaseResult,
    SrkSurfaceTensionInfluenceResult, SrkTwuCoonPhaseResult, SrkTwucoonParamPhaseResult,
    SrkTwucoonStatoilPhaseResult, SrkVolcorPhaseResult, SrkZFactorResult, StabilityTestResult,
    StabilityVerdict, StandardStateSpeciesResult, StreamScaleAnalyzerResult, StreamScaleMineralRow,
    SulfurAllotropeDistributionResult, SulfurDewPointResult, SulfurS8HeatCapacityResult,
    SulfurSpeciesDataResult, SulfurVaporPressureResult, SurfCooldownResult, ThFlashResult,
    ThermalConductivityResult, TransientPipeResult, TsFlashResult, TstPhaseResult, TuFlashResult,
    TwuKappaResult, TwucoonAlphaResult, TwucoonParamAlphaResult, TwucoonStatoilAlphaResult,
    TynCalusDiffusivityResult, UmrCpaPhaseResult, UmrCpaVolcorPhaseResult, UmrPruFlashResult,
    UmrPruMcFlashResult, UmrPruMcNewFlashResult, UmrprAlphaResult,
    UnifacActivityCoefficientsResult, UnifacPsrkActivityCoefficientsResult,
    UnifacUmrpruActivityCoefficientsResult, UniquacActivityCoefficientsResult,
    ValveScaleDriftResult, VanLaarAcidActivityCoefficientsResult, Vdw1fMixBinaryResult,
    VhFlashQfuncResult, VhFlashResult, ViscosityResult, VuFlashResult, VuFlashSingleCompResult,
    WaterConductivityResult, WaterPhaseResult, WilkeChangDiffusivityResult,
    WilkeLeeDiffusivityResult, WilkeViscosityResult, WilsonActivityCoefficientsResult,
};
pub use rk_alpha_ab::rk_alpha_ab;
pub use rk_departure::rk_departure;
pub use rk_phase::rk_phase;
pub use salt_precipitation::salt_precipitation;
pub use saturate_with_water::saturate_with_water;
pub use scale_mass::scale_mass;
pub use scale_prediction::scale_prediction;
pub use scale_saturation_ratio::scale_saturation_ratio;
pub use schwartzentruber_alpha::schwartzentruber_alpha;
pub use seawater_phase::seawater_phase;
pub use seawater_properties::seawater_properties;
pub use siddiqi_lucas_diffusivity::{SiddiqiLucasForm, siddiqi_lucas_diffusivity};
pub use silica_dissolution_constant::silica_dissolution_constant;
pub use silica_scale_saturation::silica_scale_saturation;
pub use sips_adsorption::sips_adsorption;
pub use solid_density::solid_density;
pub use solid_fugacity::solid_fugacity;
pub use solid_helmholtz_phase::solid_helmholtz_phase;
pub use soreide_whitson_2026_aqueous_kij::soreide_whitson_2026_aqueous_kij;
pub use soreide_whitson_2026_non_aqueous_kij::soreide_whitson_2026_non_aqueous_kij;
pub use soreide_whitson_alpha::soreide_whitson_alpha;
pub use soreide_whitson_phase::soreide_whitson_phase;
pub use sound_speed::sound_speed;
pub use span_wagner_eos_phase::span_wagner_eos_phase;
pub use srk_alpha_ab::srk_alpha_ab;
pub use srk_cpa_phase::{srk_cpa_phase, srk_cpa_phase_of};
pub use srk_cpa_simplified_phase::srk_cpa_simplified_phase;
pub use srk_cpa_statoil_anderson_phase::srk_cpa_statoil_anderson_phase;
pub use srk_cpa_statoil_anderson_reduced_phase::srk_cpa_statoil_anderson_reduced_phase;
pub use srk_cpa_statoil_broyden_implicit_phase::srk_cpa_statoil_broyden_implicit_phase;
pub use srk_cpa_statoil_fully_implicit_phase::srk_cpa_statoil_fully_implicit_phase;
pub use srk_cpa_statoil_fully_implicit_reduced_phase::srk_cpa_statoil_fully_implicit_reduced_phase;
pub use srk_cpa_statoil_phase::srk_cpa_statoil_phase;
pub use srk_cpa_statoil_reduced_phase::srk_cpa_statoil_reduced_phase;
pub use srk_departure::srk_departure;
pub use srk_kappa::srk_kappa;
pub use srk_matcop_phase::srk_matcop_phase;
pub use srk_peneloux_phase::srk_peneloux_phase;
pub use srk_peneloux_shift::srk_peneloux_shift;
pub use srk_phase::srk_phase;
pub use srk_schwartzentruber_phase::srk_schwartzentruber_phase;
pub use srk_surface_tension_influence::srk_surface_tension_influence;
pub use srk_twucoon_param_phase::srk_twucoon_param_phase;
pub use srk_twucoon_phase::srk_twucoon_phase;
pub use srk_twucoon_statoil_phase::srk_twucoon_statoil_phase;
pub use srk_volcor_phase::srk_volcor_phase;
pub use srk_z_factor::srk_z_factor;
pub use stability_test::stability_test;
pub use standard_state_species::standard_state_species;
pub use sulfur_allotrope_distribution::sulfur_allotrope_distribution;
pub use sulfur_dew_point::sulfur_dew_point;
pub use sulfur_s8_heat_capacity::sulfur_s8_heat_capacity;
pub use sulfur_species_data::sulfur_species_data;
pub use sulfur_vapor_pressure::sulfur_vapor_pressure;
pub use tbp_fraction_properties::tbp_fraction_properties;
pub use th_flash::th_flash;
pub use thermal_conductivity::thermal_conductivity;
pub use tp_multiflash::tp_multiflash;
pub use tp_multiflash_wax::tp_multiflash_wax;
pub use tp_solid_flash::tp_solid_flash;
pub use transient_pipe::transient_pipe;
pub use ts_flash::ts_flash;
pub use tst_phase::tst_phase;
pub use tu_flash::tu_flash;
pub use tv_flash::tv_flash;
pub use twu_kappa::twu_kappa;
pub use twucoon_alpha::twucoon_alpha;
pub use twucoon_param_alpha::twucoon_param_alpha;
pub use twucoon_statoil_alpha::twucoon_statoil_alpha;
pub use tyn_calus_diffusivity::tyn_calus_diffusivity;
pub use umr_cpa_phase::umr_cpa_phase;
pub use umr_cpa_volcor_phase::umr_cpa_volcor_phase;
pub use umr_pru_mc_flash::{umr_pru_mc_flash, umr_pru_mc_mixture_of_records};
pub use umr_pru_mc_new_flash::umr_pru_mc_new_flash;
pub use umrpr_alpha::umrpr_alpha;
pub use unifac_activity_coefficients::unifac_activity_coefficients;
pub use unifac_psrk_activity_coefficients::unifac_psrk_activity_coefficients;
pub use unifac_umrpru_activity_coefficients::unifac_umrpru_activity_coefficients;
pub use uniquac_activity_coefficients::uniquac_activity_coefficients;
pub use van_laar_acid_activity_coefficients::van_laar_acid_activity_coefficients;
pub use vdw1f_mix_binary::vdw1f_mix_binary;
pub use vega_eos_phase::vega_eos_phase;
pub use viscosity::{viscosity, viscosity_with_csp};
pub use vu_flash::vu_flash;
pub use water_conductivity::water_conductivity;
pub use water_dew_point_line::water_dew_point_line;
pub use water_dew_point_multiphase::water_dew_point_multiphase;
pub use water_dew_point_temperature::{
    water_dew_point_temperature, water_dew_point_temperature_for_mixture,
};
pub use water_phase::water_phase;
pub use wax_appearance_temperature::wax_appearance_temperature;
pub use wax_fraction_curve::wax_fraction_curve;
pub use wax_solid_fugacity::wax_solid_fugacity;
pub use wilke_chang_diffusivity::wilke_chang_diffusivity;
pub use wilke_lee_diffusivity::wilke_lee_diffusivity;
pub use wilke_viscosity::wilke_viscosity;
pub use wilson_activity_coefficients::wilson_activity_coefficients;
pub use wilson_wax_fugacity::wilson_wax_fugacity;
pub use won_wax_fugacity::won_wax_fugacity;
