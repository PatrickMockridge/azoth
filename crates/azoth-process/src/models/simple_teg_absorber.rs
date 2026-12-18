//! `process.simple_teg_absorber` - the three-phase TEG contactor as a registered id.
//!
//! Spec: `specs/models/process/simple_teg_absorber.toml`. The run arithmetic is
//! NeqSim's `SimpleTEGAbsorber.run` over [`MaterialState`] phases and the declared
//! [`FluidPackage`].

use azoth_core::units::{
    MolarEnergy, Pressure, ThermodynamicTemperature, joules_per_mole, kelvins,
};
use azoth_core::{AzothError, Result, Warning, WarningCode, apply_checks};
use azoth_eos::hydrate_inhibitor_wt::{PhaseLabel, label};
use azoth_eos::results::{PhFlashResult, PtFlashResult};
use azoth_eos::water_dew_point_temperature_for_mixture;
use azoth_eos::{
    FluidPackage, IdealGasModel, MOLAR_GAS_CONSTANT, Mixture, Phase, ReducedParameters,
    multiphase_ph_flash, ph_flash, pt_flash, tp_multiflash,
};
use serde::Serialize;

use crate::executor::json::{optional_scalar, scalar, warnings as wire_warnings};
use crate::material_state::{MaterialState, PhaseInventory, PhaseKind, PhaseStatus};
use crate::model_gen;

const COMPONENT_INVENTORY_RELATIVE_TOLERANCE: f64 = 1.0e-10;
const GLYCOL_RICH_TEG_WEIGHT_FRACTION: f64 = 0.5;
const DEFAULT_NUMBER_OF_STAGES: f64 = 5.0;
const DEFAULT_STAGE_EFFICIENCY: f64 = 0.25;
const DEFAULT_INTERNAL_DIAMETER: f64 = 1.0;
const MAX_ALLOWABLE_FS_FACTOR: f64 = 3.0;
const CLASS_GAS_CONSTANT: f64 = 8.3144621;

/// Result of `process.simple_teg_absorber`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SimpleTegAbsorberResult {
    pub gas_out_n: f64,
    pub gas_out_z: Vec<f64>,
    #[serde(serialize_with = "scalar")]
    pub gas_out_p: Pressure,
    #[serde(serialize_with = "scalar")]
    pub gas_out_t: ThermodynamicTemperature,
    #[serde(serialize_with = "scalar")]
    pub gas_out_h: MolarEnergy,
    pub gas_out_phase_count: f64,
    pub solvent_out_n: f64,
    pub solvent_out_z: Vec<f64>,
    #[serde(serialize_with = "scalar")]
    pub solvent_out_p: Pressure,
    #[serde(serialize_with = "scalar")]
    pub solvent_out_t: ThermodynamicTemperature,
    #[serde(serialize_with = "scalar")]
    pub solvent_out_h: MolarEnergy,
    pub solvent_out_phase_count: f64,
    pub hydrocarbon_liquid_n: Option<f64>,
    pub hydrocarbon_liquid_z: Option<Vec<f64>>,
    #[serde(serialize_with = "optional_scalar")]
    pub hydrocarbon_liquid_p: Option<Pressure>,
    #[serde(serialize_with = "optional_scalar")]
    pub hydrocarbon_liquid_t: Option<ThermodynamicTemperature>,
    #[serde(serialize_with = "optional_scalar")]
    pub hydrocarbon_liquid_h: Option<MolarEnergy>,
    pub kwater: f64,
    pub absorption_factor: f64,
    pub absorption_efficiency: f64,
    pub number_of_theoretical_stages: f64,
    pub ntu: f64,
    pub equilibrium_liquid_teg_weight_fraction: Option<f64>,
    pub equilibrium_liquid_glycol_rich: bool,
    pub has_hydrocarbon_liquid: bool,
    pub hydrocarbon_liquid_mole_fraction: f64,
    #[serde(serialize_with = "optional_scalar")]
    pub lean_teg_equilibrium_water_dew_point: Option<ThermodynamicTemperature>,
    pub gas_load_factor: f64,
    pub fs_factor: f64,
    pub max_allowable_fs_factor: f64,
    pub fs_factor_utilization: f64,
    pub fs_factor_within_design_limit: bool,
    pub minimum_diameter_for_fs_limit: f64,
    pub adequate_teg_quality_margin: Option<bool>,
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Routing {
    GasOutlet,
    RichSolventOutlet,
}

/// Run the three-phase TEG contactor.
///
/// # Errors
/// Any invalid input, unevaluable flash or component-inventory failure.
#[allow(clippy::too_many_arguments)]
pub fn simple_teg_absorber(
    fluid_package: &str,
    gas_in_components: &[String],
    gas_in_n: f64,
    gas_in_z: &[f64],
    gas_in_p: Pressure,
    gas_in_t: ThermodynamicTemperature,
    solvent_in_components: &[String],
    solvent_in_n: f64,
    solvent_in_z: &[f64],
    solvent_in_p: Pressure,
    solvent_in_t: ThermodynamicTemperature,
    number_of_stages: Option<f64>,
    stage_efficiency: Option<f64>,
    water_in_dry_gas: Option<f64>,
    hydrocarbon_liquid_routing: Option<&str>,
    hydrocarbon_liquid_check: Option<bool>,
    internal_diameter: Option<f64>,
    target_dew_point: Option<ThermodynamicTemperature>,
    quality_margin: Option<ThermodynamicTemperature>,
) -> Result<SimpleTegAbsorberResult> {
    let spec = &model_gen::SIMPLE_TEG_ABSORBER_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "gas_in_n" => Some(gas_in_n),
            "gas_in_p" => Some(gas_in_p.value),
            "gas_in_t" => Some(gas_in_t.value),
            "solvent_in_n" => Some(solvent_in_n),
            "solvent_in_p" => Some(solvent_in_p.value),
            "solvent_in_t" => Some(solvent_in_t.value),
            "number_of_stages" => number_of_stages,
            _ => None,
        },
        &mut warnings,
    )?;
    if target_dew_point.is_some() != quality_margin.is_some() {
        return Err(AzothError::invalid_input(
            "target_dew_point",
            "the quality-margin test needs both target_dew_point and quality_margin, or neither",
        ));
    }

    let package = FluidPackage::parse(fluid_package)?;
    let routing = match hydrocarbon_liquid_routing.unwrap_or("gas_outlet") {
        "gas_outlet" => Routing::GasOutlet,
        "rich_solvent_outlet" => Routing::RichSolventOutlet,
        other => {
            return Err(AzothError::invalid_input(
                "hydrocarbon_liquid_routing",
                format!("{other:?} is not a route; use 'gas_outlet' or 'rich_solvent_outlet'"),
            ));
        }
    };
    let hydrocarbon_liquid_check = hydrocarbon_liquid_check.unwrap_or(true);

    validate_stream(
        "gas_in",
        gas_in_components,
        gas_in_n,
        gas_in_z,
        gas_in_p.value,
        gas_in_t.value,
    )?;
    validate_stream(
        "solvent_in",
        solvent_in_components,
        solvent_in_n,
        solvent_in_z,
        solvent_in_p.value,
        solvent_in_t.value,
    )?;

    let (components, gas_local, solvent_local) =
        merge_components(gas_in_components, solvent_in_components)?;
    let mut feed_inventory = vec![0.0; components.len()];
    for (component, &index) in gas_local.iter().enumerate() {
        feed_inventory[index] += gas_in_n * gas_in_z[component];
    }
    for (component, &index) in solvent_local.iter().enumerate() {
        feed_inventory[index] += solvent_in_n * solvent_in_z[component];
    }
    let total_feed: f64 = feed_inventory.iter().sum();
    if !total_feed.is_finite() || total_feed <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            "the combined feed carries no positive finite moles",
        ));
    }
    let mixed_z: Vec<f64> = feed_inventory.iter().map(|v| v / total_feed).collect();
    let water = find_component(&components, "water").ok_or_else(|| {
        AzothError::invalid_input("components", "the absorber needs the water component")
    })?;

    let (gas_in_state, gas_sub) = flash_inlet(
        package,
        gas_in_components,
        gas_in_z,
        gas_in_t,
        gas_in_p,
        gas_in_n,
    )?;
    let (solvent_in_state, solvent_sub) = flash_inlet(
        package,
        solvent_in_components,
        solvent_in_z,
        solvent_in_t,
        solvent_in_p,
        solvent_in_n,
    )?;

    let gas_in_enthalpy = gas_in_state.total_enthalpy()?;
    let solvent_in_enthalpy = solvent_in_state.total_enthalpy()?;
    let mixed_enthalpy = gas_in_enthalpy + solvent_in_enthalpy;
    let mixed_molar_enthalpy = mixed_enthalpy / total_feed;
    let guess_temperature =
        (gas_in_t.value * gas_in_n + solvent_in_t.value * solvent_in_n) / total_feed;

    let initial_tp = if hydrocarbon_liquid_check {
        flash_tp_multiphase(
            package,
            &components,
            kelvins(guess_temperature),
            gas_in_p,
            total_feed,
            &mixed_z,
        )?
    } else {
        flash_tp_two_phase(
            package,
            &components,
            kelvins(guess_temperature),
            gas_in_p,
            total_feed,
            &mixed_z,
        )?
    };
    require_inventory(&initial_tp, &feed_inventory, "TP flash")?;

    let mixed = if initial_tp.phases.len() <= 2 {
        let two_phase = flash_ph_two_phase(
            package,
            &components,
            gas_in_p,
            joules_per_mole(mixed_molar_enthalpy),
            total_feed,
            &mixed_z,
        )?;
        let liquid_teg = if two_phase.phases.len() > 1 {
            phase_teg_weight_fraction(&components, &two_phase, 1)?
        } else {
            None
        };
        let consistent = active_phase_sum_consistent(&two_phase, &feed_inventory);
        let glycol_lumped = liquid_teg.is_some_and(|value| value < GLYCOL_RICH_TEG_WEIGHT_FRACTION);
        if consistent && !glycol_lumped {
            two_phase
        } else {
            flash_ph_multiphase(
                package,
                &components,
                gas_in_p,
                joules_per_mole(mixed_molar_enthalpy),
                total_feed,
                &mixed_z,
                Some(&initial_tp),
            )?
        }
    } else {
        flash_ph_multiphase(
            package,
            &components,
            gas_in_p,
            joules_per_mole(mixed_molar_enthalpy),
            total_feed,
            &mixed_z,
            Some(&initial_tp),
        )?
    };
    require_inventory(&mixed, &feed_inventory, "PH flash")?;

    let classification = classify_phases(&components, &mixed)?;
    let gas_index = classification.gas;
    let solvent_index = classification.solvent;
    let x_water_liquid = mixed.phase_composition(solvent_index)?[water];
    let y_water_gas = mixed.phase_composition(gas_index)?[water];
    let equilibrium_teg = phase_teg_weight_fraction(&components, &mixed, solvent_index)?;
    let glycol_rich = equilibrium_teg.is_none_or(|value| value >= GLYCOL_RICH_TEG_WEIGHT_FRACTION);
    let kwater = if x_water_liquid > 1.0e-10 {
        y_water_gas / x_water_liquid
    } else {
        1.0e-5
    };

    let stages = number_of_stages.unwrap_or(DEFAULT_NUMBER_OF_STAGES);
    let efficiency = stage_efficiency.unwrap_or(DEFAULT_STAGE_EFFICIENCY);
    let theoretical_initial = stages * efficiency;
    let n_solvent = mixed.phase_moles(solvent_index)?;
    let n_gas = mixed.phase_moles(gas_index)?;
    let absorption_factor = n_solvent / n_gas / kwater;
    let power = absorption_factor.powf(theoretical_initial + 1.0);
    let absorption_efficiency = (power - absorption_factor) / (power - 1.0);

    let solvent_phase0 = phase_zero_index(&solvent_in_state)?;
    let solvent_water_index = find_component(&solvent_sub, "water").ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "the solvent inlet needs a positive water component",
        )
    })?;
    let solvent_in_water = solvent_in_state.phase_composition(solvent_phase0)?[solvent_water_index];
    let phi_solvent = mixed.phase_fugacity_coefficients(solvent_index)?[water];
    let phi_gas = mixed.phase_fugacity_coefficients(gas_index)?[water];
    let y0 = solvent_in_water * phi_solvent / phi_gas;

    let gas_phase0 = phase_zero_index(&gas_in_state)?;
    let y_inlet = match find_component(&gas_sub, "water") {
        Some(index) => gas_in_state.phase_composition(gas_phase0)?[index],
        None => 0.0,
    };
    let (y1, theoretical_stages) = match water_in_dry_gas {
        Some(target) => (target, 2.0),
        None => (
            y_inlet - absorption_efficiency * (y_inlet - y0),
            theoretical_initial,
        ),
    };
    let y_mean = y_water_gas;
    let water_to_move = (y_mean - y1) * n_gas;

    let mut transferred = mixed.clone();
    transferred.add_component_to_phase(gas_index, water, -water_to_move)?;
    transferred.add_component_to_phase(solvent_index, water, water_to_move)?;
    require_inventory(
        &transferred,
        &feed_inventory,
        "phase-to-phase water transfer",
    )?;
    transferred.recompute_phase_fractions()?;
    transferred.recompute_compositions()?;
    transferred.recompute_phase_fractions()?;
    require_inventory(
        &transferred,
        &feed_inventory,
        "water-transfer reinitialization",
    )?;

    let mut gas_out = transferred.extract_phase(gas_index)?;
    let mut solvent_out = transferred.extract_phase(solvent_index)?;
    let mut hydrocarbon = None;
    for &index in &classification.hydrocarbon {
        let extracted = transferred.extract_phase(index)?;
        hydrocarbon = Some(match hydrocarbon {
            None => extracted,
            Some(existing) => combine_material_states(&existing, &extracted)?,
        });
    }

    if let Some(hc) = &hydrocarbon {
        let target = match routing {
            Routing::GasOutlet => &gas_out,
            Routing::RichSolventOutlet => &solvent_out,
        };
        let combined = combine_for_reflash(target, hc)?;
        let expected: Vec<f64> = (0..components.len())
            .map(|component| target.phases[0].amounts[component] + hc.phases[0].amounts[component])
            .collect();
        require_inventory(&combined, &expected, "hydrocarbon recombination")?;
        match routing {
            Routing::GasOutlet => gas_out = combined,
            Routing::RichSolventOutlet => solvent_out = combined,
        }
    }
    require_combined_inventory(&gas_out, &solvent_out, &feed_inventory)?;

    let gas = summarize_outlet(&gas_out)?;
    let solvent = summarize_outlet(&solvent_out)?;
    let hc_summary = match &hydrocarbon {
        Some(state) => Some(summarize_outlet(state)?),
        None => None,
    };

    let hydraulics = compute_hydraulics(
        &components,
        &gas_out,
        &solvent_out,
        internal_diameter.unwrap_or(DEFAULT_INTERNAL_DIAMETER),
    )?;
    let lean_dew_point = compute_lean_dew_point(&mixed, gas_index, water, y0, &mut warnings)?;
    let adequate_teg_quality_margin = match (target_dew_point, quality_margin) {
        (Some(target), Some(margin)) => Some(
            lean_dew_point.is_some_and(|dew_point| dew_point.value <= target.value - margin.value),
        ),
        _ => None,
    };

    let ntu = ((y_inlet - y_mean) / (y1 - y0)).ln();

    Ok(SimpleTegAbsorberResult {
        gas_out_n: gas.n,
        gas_out_z: gas.z,
        gas_out_p: gas.p,
        gas_out_t: gas.t,
        gas_out_h: gas.h,
        gas_out_phase_count: gas.phase_count,
        solvent_out_n: solvent.n,
        solvent_out_z: solvent.z,
        solvent_out_p: solvent.p,
        solvent_out_t: solvent.t,
        solvent_out_h: solvent.h,
        solvent_out_phase_count: solvent.phase_count,
        hydrocarbon_liquid_n: hc_summary.as_ref().map(|value| value.n),
        hydrocarbon_liquid_z: hc_summary.as_ref().map(|value| value.z.clone()),
        hydrocarbon_liquid_p: hc_summary.as_ref().map(|value| value.p),
        hydrocarbon_liquid_t: hc_summary.as_ref().map(|value| value.t),
        hydrocarbon_liquid_h: hc_summary.as_ref().map(|value| value.h),
        kwater,
        absorption_factor,
        absorption_efficiency,
        number_of_theoretical_stages: theoretical_stages,
        ntu,
        equilibrium_liquid_teg_weight_fraction: equilibrium_teg,
        equilibrium_liquid_glycol_rich: glycol_rich,
        has_hydrocarbon_liquid: hydrocarbon.is_some(),
        hydrocarbon_liquid_mole_fraction: classification.hydrocarbon_mole_fraction,
        lean_teg_equilibrium_water_dew_point: lean_dew_point,
        gas_load_factor: hydraulics.gas_load_factor,
        fs_factor: hydraulics.fs_factor,
        max_allowable_fs_factor: MAX_ALLOWABLE_FS_FACTOR,
        fs_factor_utilization: hydraulics.fs_factor_utilization,
        fs_factor_within_design_limit: hydraulics.fs_factor_within_design_limit,
        minimum_diameter_for_fs_limit: hydraulics.minimum_diameter_for_fs_limit,
        adequate_teg_quality_margin,
        warnings,
    })
}

struct Hydraulics {
    gas_load_factor: f64,
    fs_factor: f64,
    fs_factor_utilization: f64,
    fs_factor_within_design_limit: bool,
    minimum_diameter_for_fs_limit: f64,
}

fn compute_hydraulics(
    components: &[String],
    gas_out: &MaterialState,
    solvent_out: &MaterialState,
    internal_diameter: f64,
) -> Result<Hydraulics> {
    let gas_phase = gas_out
        .phases
        .iter()
        .position(|phase| phase.kind == PhaseKind::Gas);
    let (gas_capacity_term, gas_density) = match gas_phase {
        Some(index) => {
            let (density, molar_volume) = corrected_density_and_volume(gas_out, index)?;
            let volume_flow = gas_out.phase_moles(index)? * molar_volume;
            (volume_flow * density.sqrt(), density)
        }
        None => (0.0, 0.0),
    };
    let area = std::f64::consts::PI * internal_diameter * internal_diameter / 4.0;
    let fs_factor = if area > 0.0 && area.is_finite() {
        gas_capacity_term / area
    } else {
        0.0
    };
    let fs_factor_utilization = if MAX_ALLOWABLE_FS_FACTOR > 0.0 {
        fs_factor / MAX_ALLOWABLE_FS_FACTOR
    } else {
        0.0
    };
    let minimum_diameter_for_fs_limit = if MAX_ALLOWABLE_FS_FACTOR > 0.0 {
        (4.0 * gas_capacity_term / (std::f64::consts::PI * MAX_ALLOWABLE_FS_FACTOR)).sqrt()
    } else {
        0.0
    };
    let gas_load_factor = match richest_solvent_phase(components, solvent_out)? {
        Some(index) if gas_phase.is_some() => {
            let (liquid_density, _) = corrected_density_and_volume(solvent_out, index)?;
            let difference = liquid_density - gas_density;
            if difference > 0.0 && difference.is_finite() {
                fs_factor / difference.sqrt()
            } else {
                0.0
            }
        }
        _ => 0.0,
    };
    Ok(Hydraulics {
        gas_load_factor,
        fs_factor,
        fs_factor_utilization,
        fs_factor_within_design_limit: fs_factor <= MAX_ALLOWABLE_FS_FACTOR,
        minimum_diameter_for_fs_limit,
    })
}

fn cpa_volume_correction(component: &azoth_eos::Component, temperature: f64) -> f64 {
    let Some(association) = &component.association else {
        return 0.0;
    };
    if association.racket_z.abs() < 1.0e-10 {
        return 0.0;
    }
    let constant =
        0.40768 * (0.29441 - association.racket_z) * CLASS_GAS_CONSTANT * component.tc.value
            / component.pc.value;
    constant + association.volume_correction * 1.0e-5 * (temperature - 288.15)
}

fn corrected_density_and_volume(state: &MaterialState, phase_index: usize) -> Result<(f64, f64)> {
    let phase = state.phases.get(phase_index).ok_or_else(|| {
        AzothError::invalid_input("phase", format!("phase {phase_index} does not exist"))
    })?;
    let (mixture, _) = state.mixture()?;
    let reduced = mixture.reduced_parameters(state.temperature, state.pressure)?;
    let phase_state = mixture.phase_state(&reduced, &phase.composition, phase.kind.root())?;
    let untranslated =
        phase_state.z * CLASS_GAS_CONSTANT * state.temperature.value / state.pressure.value;
    let shift: f64 = match state.package {
        FluidPackage::ClassicSrk => phase
            .composition
            .iter()
            .zip(mixture.components())
            .map(|(fraction, component)| {
                fraction * component.volume_shift_srk * (CLASS_GAS_CONSTANT / MOLAR_GAS_CONSTANT)
            })
            .sum(),
        FluidPackage::StatoilCpa => phase
            .composition
            .iter()
            .zip(mixture.components())
            .map(|(fraction, component)| {
                fraction * cpa_volume_correction(component, state.temperature.value)
            })
            .sum(),
    };
    let molar_volume = untranslated - shift;
    if !molar_volume.is_finite() || molar_volume <= 0.0 {
        return Err(AzothError::out_of_range(
            "molar_volume",
            molar_volume,
            "the corrected phase molar volume is not positive",
        ));
    }
    let mass: f64 = phase
        .composition
        .iter()
        .zip(mixture.components())
        .map(|(fraction, component)| {
            component
                .molar_mass
                .ok_or_else(|| {
                    AzothError::property_unavailable(
                        "phase",
                        "molar_mass",
                        "a hydraulic density needs each component's molar mass",
                    )
                })
                .map(|mass| fraction * mass)
        })
        .collect::<Result<Vec<f64>>>()?
        .into_iter()
        .sum();
    Ok((mass / molar_volume, molar_volume))
}

fn richest_solvent_phase(components: &[String], state: &MaterialState) -> Result<Option<usize>> {
    let (mixture, _) = state.mixture()?;
    let masses = molar_masses(&mixture)?;
    let mut best_score = f64::NEG_INFINITY;
    let mut selected = None;
    for (index, phase) in state.phases.iter().enumerate() {
        if phase.kind == PhaseKind::Gas {
            continue;
        }
        let score = match find_component(components, "TEG") {
            Some(teg) => phase_weight_fraction(&masses, &phase.composition, teg)?,
            None => phase_polar_weight_fraction(components, &masses, &phase.composition)?,
        };
        if score > best_score {
            best_score = score;
            selected = Some(index);
        }
    }
    Ok(selected)
}

fn compute_lean_dew_point(
    mixed: &MaterialState,
    gas_index: usize,
    water: usize,
    y0: f64,
    warnings: &mut Vec<Warning>,
) -> Result<Option<ThermodynamicTemperature>> {
    if !y0.is_finite() || y0 <= 0.0 || y0 >= 1.0 {
        return Ok(None);
    }
    let base = mixed.phase_composition(gas_index)?;
    let dry = 1.0 - base[water];
    if !dry.is_finite() || dry <= 0.0 {
        warnings.push(Warning::new(
            WarningCode::SolverNotConverged,
            "the lean-TEG equilibrium dew point has no positive dry-gas fraction",
        ));
        return Ok(None);
    }
    let scale = (1.0 - y0) / dry;
    let mut composition: Vec<f64> = base.iter().map(|value| value * scale).collect();
    composition[water] = y0;
    let (mixture, _) = mixed.mixture()?;
    match water_dew_point_temperature_for_mixture(
        &mixture,
        &mixed.components,
        &composition,
        mixed.pressure,
    ) {
        Ok(dew_point) => Ok(Some(dew_point.temperature)),
        Err(error) => {
            warnings.push(Warning::new(
                WarningCode::SolverNotConverged,
                format!("the lean-TEG equilibrium water dew point failed: {error}"),
            ));
            Ok(None)
        }
    }
}

fn validate_stream(
    prefix: &str,
    components: &[String],
    n: f64,
    z: &[f64],
    p: f64,
    t: f64,
) -> Result<()> {
    if components.is_empty() {
        return Err(AzothError::invalid_input(
            format!("{prefix}_components"),
            "a stream needs at least one component",
        ));
    }
    if z.len() != components.len() {
        return Err(AzothError::invalid_input(
            format!("{prefix}_z"),
            format!(
                "the composition has {} entries against {} components",
                z.len(),
                components.len()
            ),
        ));
    }
    if !n.is_finite() || !p.is_finite() || !t.is_finite() {
        return Err(AzothError::invalid_input(
            prefix,
            "a stream state must be finite",
        ));
    }
    if z.iter().any(|value| !value.is_finite() || *value < 0.0) {
        return Err(AzothError::invalid_input(
            format!("{prefix}_z"),
            "a mole fraction must be finite and non-negative",
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            format!("{prefix}_z"),
            format!("the mole fractions sum to {sum}, not to one"),
        ));
    }
    Ok(())
}

/// Merge the two slates: gas order first, then solvent-only components.
fn merge_components(
    gas: &[String],
    solvent: &[String],
) -> Result<(Vec<String>, Vec<usize>, Vec<usize>)> {
    let mut merged = Vec::new();
    let mut gas_map = Vec::with_capacity(gas.len());
    for name in gas {
        let index = match find_component(&merged, name) {
            Some(index) => index,
            None => {
                merged.push(name.clone());
                merged.len() - 1
            }
        };
        gas_map.push(index);
    }
    let mut solvent_map = Vec::with_capacity(solvent.len());
    for name in solvent {
        let index = match find_component(&merged, name) {
            Some(index) => index,
            None => {
                merged.push(name.clone());
                merged.len() - 1
            }
        };
        solvent_map.push(index);
    }
    Ok((merged, gas_map, solvent_map))
}

fn find_component(components: &[String], name: &str) -> Option<usize> {
    let key = name.trim().to_lowercase();
    components
        .iter()
        .position(|candidate| candidate.trim().to_lowercase() == key)
}

fn kind_of(label: PhaseLabel) -> PhaseKind {
    match label {
        PhaseLabel::Gas => PhaseKind::Gas,
        PhaseLabel::Oil => PhaseKind::Oil,
        PhaseLabel::Aqueous => PhaseKind::Aqueous,
    }
}

fn mixture_of(package: FluidPackage, components: &[String]) -> Result<(Mixture, IdealGasModel)> {
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    package.mixture_of(&names, None)
}

fn flash_inlet(
    package: FluidPackage,
    components: &[String],
    z: &[f64],
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
    total_moles: f64,
) -> Result<(MaterialState, Vec<String>)> {
    let keep: Vec<usize> = (0..components.len())
        .filter(|&index| z[index] > 0.0)
        .collect();
    if keep.is_empty() {
        return Err(AzothError::invalid_input(
            "components",
            "a stream needs at least one positive mole fraction",
        ));
    }
    let sub_components: Vec<String> = keep
        .iter()
        .map(|&index| components[index].clone())
        .collect();
    let sub_z: Vec<f64> = keep.iter().map(|&index| z[index]).collect();
    let state = flash_tp_two_phase(
        package,
        &sub_components,
        temperature,
        pressure,
        total_moles,
        &sub_z,
    )?;
    Ok((state, sub_components))
}

fn flash_tp_multiphase(
    package: FluidPackage,
    components: &[String],
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
    total_moles: f64,
    z: &[f64],
) -> Result<MaterialState> {
    let (mixture, _) = mixture_of(package, components)?;
    let reduced = mixture.reduced_parameters(temperature, pressure)?;
    let result = tp_multiflash(&mixture, temperature, pressure, z)?;
    let mut kinds = Vec::with_capacity(result.phase_count as usize);
    for index in 0..result.phase_count as usize {
        kinds.push(kind_of(label(
            &mixture,
            &reduced,
            &result.x[index],
            result.z_factor[index],
        )?));
    }
    MaterialState::from_flash_result(
        package,
        components.to_vec(),
        temperature,
        pressure,
        total_moles,
        &result,
        &kinds,
    )
}

#[allow(clippy::too_many_arguments)]
fn single_state_from(
    package: FluidPackage,
    components: &[String],
    mixture: &Mixture,
    reduced: &ReducedParameters,
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
    total_moles: f64,
    composition: &[f64],
    compressibility: f64,
) -> Result<MaterialState> {
    let kind = kind_of(label(mixture, reduced, composition, compressibility)?);
    let phase = PhaseInventory {
        amounts: composition
            .iter()
            .map(|value| value * total_moles)
            .collect(),
        composition: composition.to_vec(),
        beta: 1.0,
        kind,
        root: kind.root(),
        status: PhaseStatus::Equilibrium,
        compressibility: Some(compressibility),
    };
    MaterialState::new(
        package,
        components.to_vec(),
        temperature,
        pressure,
        vec![phase],
    )
}

#[allow(clippy::too_many_arguments)]
fn two_phase_state_from(
    package: FluidPackage,
    components: &[String],
    mixture: &Mixture,
    reduced: &ReducedParameters,
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
    total_moles: f64,
    phase: Phase,
    x: &[f64],
    y: &[f64],
    vapour_fraction: Option<f64>,
    z_liquid: f64,
    z_vapour: f64,
    feed_z: &[f64],
) -> Result<Option<MaterialState>> {
    match phase {
        Phase::TwoPhase => {
            let beta = vapour_fraction.ok_or_else(|| {
                AzothError::invalid_input("flash", "a two-phase split reported no vapour fraction")
            })?;
            let vapour_kind = kind_of(label(mixture, reduced, y, z_vapour)?);
            let liquid_kind = kind_of(label(mixture, reduced, x, z_liquid)?);
            let phases = vec![
                PhaseInventory {
                    amounts: y.iter().map(|value| value * beta * total_moles).collect(),
                    composition: y.to_vec(),
                    beta,
                    kind: vapour_kind,
                    root: vapour_kind.root(),
                    status: PhaseStatus::Equilibrium,
                    compressibility: Some(z_vapour),
                },
                PhaseInventory {
                    amounts: x
                        .iter()
                        .map(|value| value * (1.0 - beta) * total_moles)
                        .collect(),
                    composition: x.to_vec(),
                    beta: 1.0 - beta,
                    kind: liquid_kind,
                    root: liquid_kind.root(),
                    status: PhaseStatus::Equilibrium,
                    compressibility: Some(z_liquid),
                },
            ];
            Ok(Some(MaterialState::new(
                package,
                components.to_vec(),
                temperature,
                pressure,
                phases,
            )?))
        }
        Phase::AllVapour => {
            let state = mixture.phase_state(reduced, feed_z, azoth_eos::RootSide::Vapour)?;
            Ok(Some(single_state_from(
                package,
                components,
                mixture,
                reduced,
                temperature,
                pressure,
                total_moles,
                feed_z,
                state.z,
            )?))
        }
        Phase::AllLiquid => {
            let state = mixture.phase_state(reduced, feed_z, azoth_eos::RootSide::Liquid)?;
            Ok(Some(single_state_from(
                package,
                components,
                mixture,
                reduced,
                temperature,
                pressure,
                total_moles,
                feed_z,
                state.z,
            )?))
        }
        Phase::Trivial => Ok(None),
    }
}

fn flash_tp_two_phase(
    package: FluidPackage,
    components: &[String],
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
    total_moles: f64,
    z: &[f64],
) -> Result<MaterialState> {
    let (mixture, _) = mixture_of(package, components)?;
    let reduced = mixture.reduced_parameters(temperature, pressure)?;
    let result: PtFlashResult = pt_flash(&mixture, temperature, pressure, z)?;
    let state = two_phase_state_from(
        package,
        components,
        &mixture,
        &reduced,
        temperature,
        pressure,
        total_moles,
        result.phase,
        &result.x,
        &result.y,
        result.vapour_fraction,
        result.z_liquid,
        result.z_vapour,
        z,
    )?;
    match state {
        Some(state) => Ok(state),
        None => flash_tp_multiphase(package, components, temperature, pressure, total_moles, z),
    }
}

fn flash_ph_two_phase(
    package: FluidPackage,
    components: &[String],
    pressure: Pressure,
    target: MolarEnergy,
    total_moles: f64,
    z: &[f64],
) -> Result<MaterialState> {
    let (mixture, ideal_gas) = mixture_of(package, components)?;
    let result: PhFlashResult = ph_flash(&mixture, &ideal_gas, pressure, target, z)?;
    let temperature = result.temperature;
    let reduced = mixture.reduced_parameters(temperature, pressure)?;
    let state = two_phase_state_from(
        package,
        components,
        &mixture,
        &reduced,
        temperature,
        pressure,
        total_moles,
        result.phase,
        &result.x,
        &result.y,
        result.vapour_fraction,
        result.z_liquid,
        result.z_vapour,
        z,
    )?;
    match state {
        Some(state) => Ok(state),
        None => flash_tp_multiphase(package, components, temperature, pressure, total_moles, z),
    }
}

fn flash_ph_multiphase(
    package: FluidPackage,
    components: &[String],
    pressure: Pressure,
    target: MolarEnergy,
    total_moles: f64,
    z: &[f64],
    start_state: Option<&MaterialState>,
) -> Result<MaterialState> {
    let (mixture, ideal_gas) = mixture_of(package, components)?;
    let start = match start_state {
        Some(state) => {
            let total = state.total_moles();
            (
                Some(state.temperature.value),
                Some(state.total_enthalpy()? / total),
                Some(state.total_heat_capacity()? / total),
            )
        }
        None => (None, None, None),
    };
    let (temperature, result) = multiphase_ph_flash(
        &mixture, &ideal_gas, pressure, target, z, start.0, start.1, start.2,
    )?;
    let temperature = kelvins(temperature);
    let reduced = mixture.reduced_parameters(temperature, pressure)?;
    let mut kinds = Vec::with_capacity(result.phase_count as usize);
    for index in 0..result.phase_count as usize {
        kinds.push(kind_of(label(
            &mixture,
            &reduced,
            &result.x[index],
            result.z_factor[index],
        )?));
    }
    MaterialState::from_flash_result(
        package,
        components.to_vec(),
        temperature,
        pressure,
        total_moles,
        &result,
        &kinds,
    )
}

fn phase_zero_index(state: &MaterialState) -> Result<usize> {
    if let Some(index) = state
        .phases
        .iter()
        .position(|phase| phase.kind == PhaseKind::Gas)
    {
        return Ok(index);
    }
    if state.phases.len() == 1 {
        return Ok(0);
    }
    Err(AzothError::invalid_input(
        "phases",
        "an inlet with several phases and no gas phase has no phase zero for its water composition",
    ))
}

fn molar_masses(mixture: &Mixture) -> Result<Vec<f64>> {
    mixture
        .components()
        .iter()
        .enumerate()
        .map(|(index, component)| {
            component.molar_mass.ok_or_else(|| {
                AzothError::property_unavailable(
                    format!("component {index}"),
                    "molar_mass",
                    "a weight fraction needs the component molar mass",
                )
            })
        })
        .collect()
}

fn phase_weight_fraction(masses: &[f64], composition: &[f64], component: usize) -> Result<f64> {
    let total: f64 = composition
        .iter()
        .zip(masses)
        .map(|(value, mass)| value * mass)
        .sum();
    if !total.is_finite() || total <= 0.0 {
        return Err(AzothError::invalid_input(
            "composition",
            "a phase weight fraction needs a positive molar mass",
        ));
    }
    Ok(composition[component] * masses[component] / total)
}

fn phase_teg_weight_fraction(
    components: &[String],
    state: &MaterialState,
    phase_index: usize,
) -> Result<Option<f64>> {
    let teg = match find_component(components, "TEG") {
        Some(index) => index,
        None => return Ok(None),
    };
    let (mixture, _) = state.mixture()?;
    let masses = molar_masses(&mixture)?;
    let composition = state.phase_composition(phase_index)?;
    Ok(Some(phase_weight_fraction(&masses, composition, teg)?))
}

fn phase_polar_weight_fraction(
    components: &[String],
    masses: &[f64],
    composition: &[f64],
) -> Result<f64> {
    let mut fraction = 0.0;
    for name in ["water", "TEG", "DEG", "MEG", "methanol"] {
        if let Some(index) = find_component(components, name) {
            fraction += phase_weight_fraction(masses, composition, index)?;
        }
    }
    Ok(fraction)
}

struct Classification {
    gas: usize,
    solvent: usize,
    hydrocarbon: Vec<usize>,
    hydrocarbon_mole_fraction: f64,
}

fn classify_phases(components: &[String], state: &MaterialState) -> Result<Classification> {
    if state.phases.len() < 2 {
        return Err(AzothError::invalid_input(
            "flash",
            "the contactor flash produced fewer than two phases",
        ));
    }
    let mut gas = 0usize;
    for (index, phase) in state.phases.iter().enumerate() {
        if phase.kind == PhaseKind::Gas {
            gas = index;
            break;
        }
    }
    let solvent = richest_solvent_phase(components, state)?.ok_or_else(|| {
        AzothError::invalid_input(
            "flash",
            "the contactor flash has no liquid solvent phase to classify",
        )
    })?;
    let mut hydrocarbon = Vec::new();
    let mut hydrocarbon_mole_fraction = 0.0;
    for (index, phase) in state.phases.iter().enumerate() {
        if index != gas && index != solvent {
            hydrocarbon.push(index);
            hydrocarbon_mole_fraction += phase.beta;
        }
    }
    Ok(Classification {
        gas,
        solvent,
        hydrocarbon,
        hydrocarbon_mole_fraction,
    })
}

fn active_phase_moles(state: &MaterialState, component: usize) -> f64 {
    state
        .phases
        .iter()
        .map(|phase| phase.amounts[component])
        .sum()
}

fn close(expected: f64, actual: f64) -> bool {
    let tolerance = COMPONENT_INVENTORY_RELATIVE_TOLERANCE * expected.abs().max(1.0);
    actual.is_finite() && (expected - actual).abs() <= tolerance
}

fn active_phase_sum_consistent(state: &MaterialState, inventory: &[f64]) -> bool {
    inventory
        .iter()
        .enumerate()
        .all(|(component, &expected)| close(expected, active_phase_moles(state, component)))
}

fn require_inventory(state: &MaterialState, inventory: &[f64], step: &str) -> Result<()> {
    for (component, &expected) in inventory.iter().enumerate() {
        let actual = active_phase_moles(state, component);
        if !close(expected, actual) {
            return Err(AzothError::invalid_input(
                "inventory",
                format!(
                    "component {component} inventory changed during {step}: expected {expected} mol, found {actual} mol"
                ),
            ));
        }
    }
    Ok(())
}

fn require_combined_inventory(
    first: &MaterialState,
    second: &MaterialState,
    inventory: &[f64],
) -> Result<()> {
    for (component, &expected) in inventory.iter().enumerate() {
        let actual = active_phase_moles(first, component) + active_phase_moles(second, component);
        if !close(expected, actual) {
            return Err(AzothError::invalid_input(
                "inventory",
                format!(
                    "combined outlet component {component} inventory changed: expected {expected} mol, found {actual} mol"
                ),
            ));
        }
    }
    Ok(())
}

fn combine_material_states(first: &MaterialState, second: &MaterialState) -> Result<MaterialState> {
    if first.components != second.components {
        return Err(AzothError::invalid_input(
            "phases",
            "hydrocarbon liquid states carry different component slates",
        ));
    }
    let mut phase = first.phases[0].clone();
    for (index, amount) in phase.amounts.iter_mut().enumerate() {
        *amount += second.phases[0].amounts[index];
    }
    phase.beta = 1.0;
    let total: f64 = phase.amounts.iter().sum();
    phase.composition = if total > 0.0 {
        phase.amounts.iter().map(|value| value / total).collect()
    } else {
        vec![0.0; first.components.len()]
    };
    phase.compressibility = None;
    MaterialState::new(
        first.package,
        first.components.clone(),
        first.temperature,
        first.pressure,
        vec![phase],
    )
}

fn combine_for_reflash(target: &MaterialState, addition: &MaterialState) -> Result<MaterialState> {
    let mut amounts = target.phases[0].amounts.clone();
    for (index, value) in amounts.iter_mut().enumerate() {
        *value += addition.phases[0].amounts[index];
    }
    let total: f64 = amounts.iter().sum();
    if !total.is_finite() || total <= 0.0 {
        return Err(AzothError::invalid_input(
            "inventory",
            "a recombination carries no positive finite moles",
        ));
    }
    let z: Vec<f64> = amounts.iter().map(|value| value / total).collect();
    flash_tp_multiphase(
        target.package,
        &target.components,
        target.temperature,
        target.pressure,
        total,
        &z,
    )
}

struct OutletSummary {
    n: f64,
    z: Vec<f64>,
    p: Pressure,
    t: ThermodynamicTemperature,
    h: MolarEnergy,
    phase_count: f64,
}

fn summarize_outlet(state: &MaterialState) -> Result<OutletSummary> {
    let n = state.total_moles();
    if !n.is_finite() || n <= 0.0 {
        return Err(AzothError::invalid_input(
            "outlet",
            "an outlet carries no positive finite moles",
        ));
    }
    let z: Vec<f64> = (0..state.components.len())
        .map(|component| active_phase_moles(state, component) / n)
        .collect();
    let h = state.total_enthalpy()? / n;
    Ok(OutletSummary {
        n,
        z,
        p: state.pressure,
        t: state.temperature,
        h: joules_per_mole(h),
        phase_count: state.phases.len() as f64,
    })
}
