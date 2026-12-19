//! `eos.cpa_water_phase_boundary` - the three water-phase boundaries of a Statoil-CPA fluid.
//!
//! NeqSim's `CpaWaterPhaseBoundaryCalculator`: on detached copies of a `SystemSrkCPAstatoil`
//! with mixing rule 10, one liquid-water gas dew point (the mixed-liquid route), one ice
//! point (the tabulated solid with the pin's water branch), and one hydrate formation
//! temperature (Guo-Finch, the model NeqSim selects for a `SystemSrkCPA`). Each boundary is
//! independent: one failure cannot remove another.
//!
//! Spec: `specs/models/eos/cpa_water_phase_boundary.toml`. Oracle:
//! `validation/neqsim/captures/cpa_water_boundary_probe.tsv`.
//!
//! **The fluid is the port's Statoil-CPA construction** - `associating_mixture_of` plus the
//! Chapman distribution `saturate_with_water` already uses. The id has no model input
//! because the class itself refuses anything but `SystemSrkCPAstatoil` with rule 10.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::Cubic;
use crate::alpha_term::CpaAlpha;
use crate::association::RdfForm;
use crate::databank::{associating_mixture_of, entry, pure_reference_mixture_of};
use crate::freezing_point::freezing_point_on;
use crate::hydrate::{self, HydrateModel};
use crate::hydrate_formation_temperature::hydrate_formation_temperature_class;
use crate::hydrate_inhibitor_wt::{PhaseLabel, label};
use crate::mixture::{Mixture, RootSide};
use crate::model_gen;
use crate::results::{CpaWaterBoundaryRow, CpaWaterPhaseBoundaryResult, TpMultiflashResult};
use crate::tp_multiflash::{Inventory, tp_multiflash};
use crate::water_dew_point_temperature::mixed_liquid_water_dew_point;

/// `SystemSrkCPAstatoil`'s `modelName`.
const MODEL: &str = "CPAs-SRK-EOS-statoil";

/// The CPA mixing rule the class requires.
const MIXING_RULE: f64 = 10.0;

/// The calculator's dew acceptance, `CpaWaterPhaseBoundaryCalculator.converged`.
const DEW_TOLERANCE: f64 = 1.0e-7;

/// The calculator's ice acceptance.
const ICE_TOLERANCE: f64 = 1.0e-8;

/// The calculator's hydrate acceptance.
const HYDRATE_TOLERANCE: f64 = 1.0e-6;

/// The class's fixed explanation, `WaterPhaseBoundaryResult.getExplanation`.
const EXPLANATION: &str = "Separate equilibrium calculations on the same initial inventory: liquid water is metastable below freezing; ice is a pure solid-water reference; hydrate is a water/guest clathrate. Ice and hydrate use the actual coexisting fluid split, including oil and inhibitors. These are not a sequential cooling path: precipitation changes the remaining water inventory. Equilibrium convergence does not establish nucleation kinetics or experimental accuracy.";

/// The dew boundary's condensed reference.
const DEW_REFERENCE: &str = "incipient water-rich liquid";

/// The dew applicability check's condensed reference, `phaseBasis(trial, ...)`.
const DEW_GAS_REFERENCE: &str = "liquid-water gas dew point";

/// The ice boundary's condensed reference.
const ICE_REFERENCE: &str = "pure water ice";

/// The hydrate boundary's condensed reference.
const HYDRATE_REFERENCE: &str = "water/guest hydrate";

/// The dew boundary's success diagnostic, verbatim from the class.
const DEW_DIAGNOSTIC: &str = "Fixed-feed gas against an incipient water-rich liquid (>50 mol% water), including dissolved components. Metastable liquid below freezing; other liquid branches are not globally stability-tested.";

/// The dew boundary's applicability diagnostic, verbatim from the class.
const DEW_NOT_APPLICABLE: &str = "A gas dew point is not defined from the overall composition of an already liquid/multiphase fluid. Use a defined gas-phase sample or a dedicated multiphase water-phase boundary calculation.";

/// The ice boundary's success diagnostic, verbatim from the class.
const ICE_DIAGNOSTIC: &str = "Ice equilibrium against the complete coexisting fluid, retaining inhibitors and oil. The fusion/heat-capacity reference is an approximation, not the full IAPWS ice EOS.";

/// The hydrate boundary's success diagnostic, verbatim from the class.
const HYDRATE_DIAGNOSTIC: &str = "Hydrate-water equilibrium uses the actual aqueous water fugacity, or gas water fugacity when no aqueous phase exists. Oil, dissolved guests and inhibitors remain in the fluid calculation; no free water is added.";

/// The hydrate boundary's applicability diagnostic, verbatim from the class.
const HYDRATE_NOT_APPLICABLE: &str = "No positive hydrate-former inventory is present; a guest-free water reference is not a gas-hydrate onset.";

/// The class's non-convergence diagnostic.
const CONVERGED_FAILURE: &str = "Boundary did not meet finite-temperature and residual criteria";

/// One phase of a boundary's reference state, as the class's `phaseBasis` reads it.
struct PhaseView {
    label: PhaseLabel,
    composition: Vec<f64>,
    ln_phi: Vec<f64>,
}

/// A phase label's NeqSim `PhaseType` spelling.
fn label_name(label: PhaseLabel) -> &'static str {
    match label {
        PhaseLabel::Gas => "GAS",
        PhaseLabel::Oil => "OIL",
        PhaseLabel::Aqueous => "AQUEOUS",
    }
}

/// The canonical order the port prints phases in: gas, oil, aqueous.
fn phase_rank(label: PhaseLabel) -> u8 {
    match label {
        PhaseLabel::Gas => 0,
        PhaseLabel::Oil => 1,
        PhaseLabel::Aqueous => 2,
    }
}

/// The three water-phase boundaries of a Statoil-CPA fluid.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `components` and `z` do not match, a mole fraction is
///   negative or the set does not sum to one, water is absent or carries no inventory, or the
///   fluid cannot be built.
/// * [`AzothError::OutOfRange`] if `temperature` or `pressure` is not positive.
///
/// A boundary that fails numerically is a **row with status `failed`**, not an error: the
/// class catches each boundary's exception so one failure cannot remove another.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn cpa_water_phase_boundary(
    components: &[String],
    z: &[f64],
    T: ThermodynamicTemperature,
    P: Pressure,
) -> Result<CpaWaterPhaseBoundaryResult> {
    let spec = &model_gen::CPA_WATER_PHASE_BOUNDARY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            _ => None,
        },
        &mut warnings,
    )?;

    if components.len() != z.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "{} component(s) and {} mole fraction(s)",
                components.len(),
                z.len()
            ),
        ));
    }
    if let Some(bad) = z
        .iter()
        .position(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "z[{bad}] is {} but a mole fraction cannot be negative or non-finite",
                z[bad]
            ),
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-09 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the mole fractions sum to {sum}, not to one. Renormalising them here would \
                 make a composition error invisible in every number downstream, so it is \
                 refused instead"
            ),
        ));
    }
    let water = components
        .iter()
        .position(|name| name.eq_ignore_ascii_case("water"))
        .ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                "CPA water boundaries require positive finite water content".to_owned(),
            )
        })?;
    if z[water] <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            "CPA water boundaries require positive finite water content".to_owned(),
        ));
    }

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (base, _) = associating_mixture_of(&names, Cubic::Srk, None)?;
    let fluid = base
        .with_rdf_form(RdfForm::Chapman)
        .with_cpa_alpha(CpaAlpha::Statoil);
    if fluid.index_of("water") != Some(water) {
        return Err(AzothError::invalid_input(
            "components",
            "the fluid's component order does not match the caller's".to_owned(),
        ));
    }

    // The class's hydrate applicability is the positive inventory of a hydrate former,
    // checked before any clone or flash.
    let mut has_former = false;
    for (name, fraction) in components.iter().zip(z) {
        if *fraction > 0.0 && entry(name, None)?.hydrate_former {
            has_former = true;
            break;
        }
    }

    // The dew's applicability is the input state's own phase inventory, flashed with the
    // multiphase check the class turns on.
    let initial = views_at(&fluid, T.value, P, z);
    // **A single-gas input's ice sub-solve uses the two-phase flash.** The class sets
    // `multiPhaseCheck(true)`, but at the ice states the capture pins for a gas feed the
    // fluid is still one gas (the probe's layer blocks show it), and the two-phase flash
    // carries the same phase. The hydrate keeps the multiphase flash: its water activity is
    // sensitive to the aqueous phase's split, which the two-phase flash merges with an oil.
    let boundary_inventory = match &initial {
        Ok(views) if views.len() == 1 && views[0].label == PhaseLabel::Gas => Inventory::TwoPhase,
        _ => Inventory::Multiflash,
    };

    let liquid_water = match &initial {
        Ok(views) if views.len() == 1 && views[0].label == PhaseLabel::Gas => {
            dew_boundary(&fluid, P, z, water)
        }
        Ok(views) => not_applicable_row(
            "liquid_water",
            DEW_NOT_APPLICABLE,
            phase_reference(DEW_GAS_REFERENCE, views),
        ),
        Err(error) => failed_row("liquid_water", error, DEW_REFERENCE),
    };

    let ice = ice_boundary(&fluid, T.value, P, z, water, boundary_inventory);

    let hydrate = if has_former {
        hydrate_boundary(&fluid, &names, P, z, water, T.value)
    } else {
        not_applicable_row(
            "hydrate",
            HYDRATE_NOT_APPLICABLE,
            HYDRATE_REFERENCE.to_owned(),
        )
    };

    let boundaries = vec![liquid_water, ice, hydrate];
    let complete = boundaries.iter().all(|row| row.status == "converged");

    Ok(CpaWaterPhaseBoundaryResult {
        pressure: P,
        model: MODEL.to_owned(),
        mixing_rule: MIXING_RULE,
        water_mole_fraction: z[water],
        mole_fractions: z.to_vec(),
        boundaries,
        complete,
        explanation: EXPLANATION.to_owned(),
        warnings,
    })
}

/// The mixed-liquid dew boundary.
fn dew_boundary(fluid: &Mixture, p: Pressure, z: &[f64], water: usize) -> CpaWaterBoundaryRow {
    let dew = match mixed_liquid_water_dew_point(fluid, p, z) {
        Ok(dew) => dew,
        Err(error) => return failed_row("liquid_water", &error, DEW_REFERENCE),
    };
    let gas = match state_view(fluid, dew.temperature, p, z, RootSide::Vapour) {
        Ok(view) => view,
        Err(error) => return failed_row("liquid_water", &error, DEW_REFERENCE),
    };
    let liquid = match state_view(
        fluid,
        dew.temperature,
        p,
        &dew.liquid_composition,
        RootSide::Liquid,
    ) {
        Ok(view) => view,
        Err(error) => return failed_row("liquid_water", &error, DEW_REFERENCE),
    };
    let views = [gas, liquid];
    if !dew.residual.is_finite() || dew.residual.abs() > DEW_TOLERANCE {
        return failed_message_row("liquid_water", CONVERGED_FAILURE, DEW_REFERENCE);
    }
    let activity = match activity_phase(&views) {
        Some(view) => water_activity(fluid, view, water, dew.temperature, p),
        None => Ok(None),
    };
    match activity {
        Ok(activity) => converged_row(
            "liquid_water",
            dew.temperature,
            dew.residual,
            activity,
            DEW_DIAGNOSTIC,
            phase_reference(DEW_REFERENCE, &views),
        ),
        Err(error) => failed_row("liquid_water", &error, DEW_REFERENCE),
    }
}

/// The ice boundary on the tabulated solid, through the multiphase inventory.
fn ice_boundary(
    fluid: &Mixture,
    start_temperature: f64,
    p: Pressure,
    z: &[f64],
    water: usize,
    inventory: Inventory,
) -> CpaWaterBoundaryRow {
    // **The two-phase fast path with a multiphase fallback.** A single-gas input's ice states
    // are one gas, and the two-phase flash carries the same phase; when it cannot bracket or
    // its residual misses the acceptance, the multiphase flash is the answer the class's
    // `setMultiPhaseCheck(true)` reaches.
    let result = match freezing_point_on(fluid, z, water, "water", p, start_temperature, inventory)
    {
        Ok(result) if result.residual.is_finite() && result.residual.abs() <= ICE_TOLERANCE => {
            result
        }
        _first if inventory == Inventory::TwoPhase => {
            match freezing_point_on(
                fluid,
                z,
                water,
                "water",
                p,
                start_temperature,
                Inventory::Multiflash,
            ) {
                Ok(result) => result,
                Err(error) => return failed_row("ice", &error, ICE_REFERENCE),
            }
        }
        Ok(result) => result,
        Err(error) => return failed_row("ice", &error, ICE_REFERENCE),
    };
    let temperature = result.temperature.value;
    if !result.residual.is_finite() || result.residual.abs() > ICE_TOLERANCE {
        return failed_message_row("ice", CONVERGED_FAILURE, ICE_REFERENCE);
    }
    let views = match views_at(fluid, temperature, p, z) {
        Ok(views) => views,
        Err(error) => return failed_row("ice", &error, ICE_REFERENCE),
    };
    let activity = match activity_phase(&views) {
        Some(view) => water_activity(fluid, view, water, temperature, p),
        None => Ok(None),
    };
    match activity {
        Ok(activity) => converged_row(
            "ice",
            temperature,
            result.residual,
            activity,
            ICE_DIAGNOSTIC,
            phase_reference(ICE_REFERENCE, &views),
        ),
        Err(error) => failed_row("ice", &error, ICE_REFERENCE),
    }
}

/// The hydrate boundary with Guo-Finch, the model NeqSim selects for a `SystemSrkCPA`.
fn hydrate_boundary(
    fluid: &Mixture,
    names: &[&str],
    p: Pressure,
    z: &[f64],
    water: usize,
    start_temperature: f64,
) -> CpaWaterBoundaryRow {
    let hydration = match hydrate::hydration_of(names, None, HydrateModel::GuoFinch) {
        Ok(hydration) => hydration,
        Err(error) => return failed_row("hydrate", &error, HYDRATE_REFERENCE),
    };
    let hydrate_fluid = fluid.clone().with_hydration(hydration);
    let result = match hydrate_formation_temperature_class(
        &hydrate_fluid,
        p,
        z,
        start_temperature,
        Inventory::Multiflash,
    ) {
        Ok(result) => result,
        Err(error) => return failed_row("hydrate", &error, HYDRATE_REFERENCE),
    };
    let temperature = result.temperature.value;
    // **The class's secant returns `1 - f_hyd/f_fluid`**, which is the residual the
    // calculator checks; it is already in the class's sign.
    let residual = result.residual;
    if !residual.is_finite() || residual.abs() > HYDRATE_TOLERANCE {
        return failed_message_row("hydrate", CONVERGED_FAILURE, HYDRATE_REFERENCE);
    }
    let views = match views_at(fluid, temperature, p, z) {
        Ok(views) => views,
        Err(error) => return failed_row("hydrate", &error, HYDRATE_REFERENCE),
    };
    let activity = match activity_phase(&views) {
        Some(view) => water_activity(fluid, view, water, temperature, p),
        None => Ok(None),
    };
    match activity {
        Ok(activity) => converged_row(
            "hydrate",
            temperature,
            residual,
            activity,
            HYDRATE_DIAGNOSTIC,
            phase_reference(HYDRATE_REFERENCE, &views),
        ),
        Err(error) => failed_row("hydrate", &error, HYDRATE_REFERENCE),
    }
}

/// A phase's view at a stated composition and root.
fn state_view(
    mixture: &Mixture,
    temperature: f64,
    p: Pressure,
    composition: &[f64],
    side: RootSide,
) -> Result<PhaseView> {
    let reduced = mixture.reduced_parameters(kelvins(temperature), p)?;
    let state = mixture.phase_state(&reduced, composition, side)?;
    let label = label(mixture, &reduced, composition, state.z)?;
    Ok(PhaseView {
        label,
        composition: composition.to_vec(),
        ln_phi: state.ln_phi,
    })
}

/// The fluid phases at a state, from the multiphase flash, in canonical order.
fn views_at(mixture: &Mixture, temperature: f64, p: Pressure, z: &[f64]) -> Result<Vec<PhaseView>> {
    let flash = tp_multiflash(mixture, kelvins(temperature), p, z)?;
    views_from_flash(mixture, temperature, p, &flash)
}

/// The flash's phases, labelled and canonically ordered.
fn views_from_flash(
    mixture: &Mixture,
    temperature: f64,
    p: Pressure,
    flash: &TpMultiflashResult,
) -> Result<Vec<PhaseView>> {
    let reduced = mixture.reduced_parameters(kelvins(temperature), p)?;
    let mut views = Vec::with_capacity(flash.x.len());
    for index in 0..flash.x.len() {
        views.push(PhaseView {
            label: label(mixture, &reduced, &flash.x[index], flash.z_factor[index])?,
            composition: flash.x[index].clone(),
            ln_phi: flash.ln_phi[index].clone(),
        });
    }
    views.sort_by_key(|view| phase_rank(view.label));
    Ok(views)
}

/// The phase the class's `waterActivity` reads: the first aqueous, else the last gas.
fn activity_phase(views: &[PhaseView]) -> Option<&PhaseView> {
    views
        .iter()
        .find(|view| view.label == PhaseLabel::Aqueous)
        .or_else(|| {
            views
                .iter()
                .rev()
                .find(|view| view.label == PhaseLabel::Gas)
        })
}

/// Water's fugacity in a phase over pure same-CPA liquid water at the boundary state.
fn water_activity(
    fluid: &Mixture,
    view: &PhaseView,
    water: usize,
    temperature: f64,
    p: Pressure,
) -> Result<Option<f64>> {
    if view.composition.len() <= water || view.ln_phi.len() <= water {
        return Ok(None);
    }
    let phase = view.composition[water] * view.ln_phi[water].exp() * p.value;
    let reference = pure_reference_mixture_of("water", fluid)?;
    let reduced = reference.reduced_parameters(kelvins(temperature), p)?;
    let state = reference.phase_state(&reduced, &[1.0], RootSide::Liquid)?;
    let pure = state.ln_phi[0].exp() * p.value;
    let activity = phase / pure;
    Ok((activity.is_finite() && activity > 0.0).then_some(activity))
}

/// `<condensed reference> against <phase types>`.
///
/// **The class prints each phase's water and inhibitor mole fractions; this port prints the
/// phase types only.** The fractions are the flash's, and the two implementations' flashes
/// differ below the case tolerance, so a numeric rendering could not be both languages'
/// string. The activity output carries the water-side number.
fn phase_reference(condensed: &str, views: &[PhaseView]) -> String {
    let phases = views
        .iter()
        .map(|view| label_name(view.label))
        .collect::<Vec<_>>()
        .join("; ");
    format!("{condensed} against {phases}")
}

/// A converged boundary row.
fn converged_row(
    boundary: &str,
    temperature: f64,
    residual: f64,
    water_activity: Option<f64>,
    diagnostic: &str,
    phase_reference: String,
) -> CpaWaterBoundaryRow {
    CpaWaterBoundaryRow {
        boundary: boundary.to_owned(),
        status: "converged".to_owned(),
        temperature: Some(kelvins(temperature)),
        residual: Some(residual),
        water_activity,
        diagnostic: diagnostic.to_owned(),
        phase_reference,
    }
}

/// A failed boundary row: no temperature, residual or activity, as the class's `NaN`.
fn failed_row(boundary: &str, error: &AzothError, phase_reference: &str) -> CpaWaterBoundaryRow {
    failed_message_row(boundary, &error.to_string(), phase_reference)
}

/// A failed row that carries a fixed diagnostic rather than an error's text.
fn failed_message_row(
    boundary: &str,
    diagnostic: &str,
    phase_reference: &str,
) -> CpaWaterBoundaryRow {
    CpaWaterBoundaryRow {
        boundary: boundary.to_owned(),
        status: "failed".to_owned(),
        temperature: None,
        residual: None,
        water_activity: None,
        diagnostic: diagnostic.to_owned(),
        phase_reference: phase_reference.to_owned(),
    }
}

/// A not-applicable boundary row.
fn not_applicable_row(
    boundary: &str,
    diagnostic: &str,
    phase_reference: String,
) -> CpaWaterBoundaryRow {
    CpaWaterBoundaryRow {
        boundary: boundary.to_owned(),
        status: "not_applicable".to_owned(),
        temperature: None,
        residual: None,
        water_activity: None,
        diagnostic: diagnostic.to_owned(),
        phase_reference,
    }
}
