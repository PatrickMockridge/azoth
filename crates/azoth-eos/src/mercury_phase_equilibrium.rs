//! `eos.mercury_phase_equilibrium` - mercury distributed between the fluid phases and a
//! separate liquid or solid mercury phase.
//!
//! Spec: `specs/models/eos/mercury_phase_equilibrium.toml`. NeqSim's
//! `MercuryPhaseEquilibrium` treats mercury as a dilute solute: the split of the other
//! components comes from a trace-mercury flash, and the mercury content of each phase is
//! then solved so that mercury has the same fugacity in all fluid phases, limited by the
//! pure condensed mercury fugacity. The pure reference is a one-component phase of the
//! fluid's own cubic and alpha; below 234.321 K it is corrected for the enthalpy of fusion
//! and the solid molar volume.
//!
//! The algorithm is three steps, in upstream's order: a trace-mercury reference flash
//! with the 12-attempt halving loop, a Henry-law estimate of the all-dissolved fugacity,
//! and up to 50 equal-fugacity redistribution steps with one saturation-mode flip.
//!
//! The result carries no warnings: the class's public result has no warning getter, and
//! the reference flash's caveats belong to the flash rather than to this model.

use azoth_core::units::{
    MolarMass, Pressure, ThermodynamicTemperature, kilograms_per_mole, pascals,
};
use azoth_core::{AzothError, Result};

use crate::RootSide;
use crate::cpa_phase::phase_state_of;
use crate::cubic::Cubic;
use crate::databank::{
    mixture_of, pr_matcop_mixture_of, srk_twucoon_statoil_mixture_of, umr_pru_mc_mixture_of,
};
use crate::hydrate_inhibitor_wt::{PhaseLabel, label};
use crate::mixture::Mixture;
use crate::results::{MercuryPhaseEquilibriumResult, TpMultiflashResult};
use crate::tp_multiflash::tp_multiflash;

/// Melting point of mercury, in kelvin.
pub const MELTING_TEMPERATURE: f64 = 234.321;
/// Enthalpy of fusion of mercury, in J/mol.
const HEAT_OF_FUSION: f64 = 2.29e3;
/// Molar volume of solid mercury, in cm3/mol.
const SOLID_MOLAR_VOLUME: f64 = 14.142;
/// Enthalpy of sublimation of mercury, in J/mol.
const HEAT_OF_SUBLIMATION: f64 = 61.39e3;
/// Sublimation pressure of mercury at [`SUBLIMATION_REFERENCE_TEMPERATURE`], in bara.
const SUBLIMATION_REFERENCE_PRESSURE: f64 = 1.65e-9;
/// Reference temperature of the sublimation pressure, in kelvin.
const SUBLIMATION_REFERENCE_TEMPERATURE: f64 = 234.22;
/// Gas constant, in J/(mol K), exactly as the class uses it.
const GAS_CONSTANT: f64 = 8.314;
/// Gas constant, in cm3 bar/(mol K), exactly as the class uses it.
const GAS_CONSTANT_CM3_BAR: f64 = 83.14;
/// Mercury mole fraction of the reference flash.
const TRACE_MOLE_FRACTION: f64 = 1.0e-10;
/// Moles of ideal gas in one standard cubic metre at 15 C and 1.01325 bara.
const MOLES_PER_SM3: f64 = 42.29255785;
/// Moles of ideal gas in one normal cubic metre at 0 C and 1.01325 bara.
const MOLES_PER_NM3: f64 = 44.61503;
/// The name of elemental mercury.
const MERCURY: &str = "mercury";

/// One working fluid phase during the redistribution.
struct WorkPhase {
    /// Moles of the components other than mercury, per mole of feed.
    other: Vec<f64>,
    /// Moles of mercury, per mole of feed.
    mercury: f64,
    /// The phase label from the reference flash.
    kind: PhaseLabel,
    /// The cubic root the phase sits on.
    side: RootSide,
}

impl WorkPhase {
    /// The phase's total moles, per mole of feed.
    fn total(&self) -> f64 {
        self.other.iter().sum::<f64>() + self.mercury
    }

    /// The phase's composition.
    fn composition(&self, mercury_index: usize) -> Vec<f64> {
        let total = self.total();
        (0..self.other.len())
            .map(|index| {
                if index == mercury_index {
                    self.mercury / total
                } else {
                    self.other[index] / total
                }
            })
            .collect()
    }
}

/// The mixture a fluid model names; the pure reference's builder is separate.
///
/// Shared with the reservoir estimators, whose mineral gas solve floats the same fluids.
pub(crate) fn fluid_mixture(eos: &str, names: &[&str]) -> Result<Mixture> {
    match eos {
        "umr_pru_mc" => Ok(umr_pru_mc_mixture_of(names)?.0),
        "srk" => Ok(mixture_of(names, Cubic::Srk, None)?.0),
        "pr" => Ok(mixture_of(names, Cubic::Pr, None)?.0),
        "srk_twucoon_statoil" => Ok(srk_twucoon_statoil_mixture_of(names, None)?.0),
        other => Err(AzothError::invalid_input(
            "eos",
            format!(
                "{other:?} is not a fluid this model has; use 'umr_pru_mc', 'srk', 'pr' or \
                 'srk_twucoon_statoil'"
            ),
        )),
    }
}

/// The pure-mercury reference phase's mixture: the fluid's cubic and alpha, classic
/// mixing, one component.
fn pure_mercury_mixture(eos: &str) -> Result<Mixture> {
    match eos {
        "umr_pru_mc" => Ok(pr_matcop_mixture_of(&[MERCURY], None)?.0),
        "srk" => Ok(mixture_of(&[MERCURY], Cubic::Srk, None)?.0),
        "pr" => Ok(mixture_of(&[MERCURY], Cubic::Pr, None)?.0),
        "srk_twucoon_statoil" => Ok(srk_twucoon_statoil_mixture_of(&[MERCURY], None)?.0),
        other => Err(AzothError::invalid_input(
            "eos",
            format!("{other:?} has no pure-mercury reference"),
        )),
    }
}

/// The fugacity of pure condensed mercury at a state, in pascals.
///
/// The reference is the fluid's own phase class and attractive term at the liquid root;
/// below the melting point the fusion and solid-volume corrections are added.
fn pure_mercury_fugacity(
    eos: &str,
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
) -> Result<f64> {
    let mixture = pure_mercury_mixture(eos)?;
    let state = phase_state_of(&mixture, temperature, pressure, &[1.0], RootSide::Liquid)?;
    let mut log_fugacity_coefficient = state.ln_phi[0];
    if temperature.value < MELTING_TEMPERATURE {
        // NeqSim's own scale: `getMolarVolume()` is m3/mol times 1e5, and the class
        // multiplies by 10 for cm3/mol. The equivalent here is the state's m3/mol times
        // 1e6, which is the same number.
        let liquid_molar_volume_cm3 = state.molar_volume * 1.0e6;
        let pressure_bar = pressure.value / 1.0e5;
        let sublimation_pressure_bar = SUBLIMATION_REFERENCE_PRESSURE
            * (HEAT_OF_SUBLIMATION / GAS_CONSTANT / SUBLIMATION_REFERENCE_TEMPERATURE
                * (1.0 - SUBLIMATION_REFERENCE_TEMPERATURE / temperature.value))
                .exp();
        log_fugacity_coefficient += -HEAT_OF_FUSION / GAS_CONSTANT / MELTING_TEMPERATURE
            * (MELTING_TEMPERATURE / temperature.value - 1.0)
            + (SOLID_MOLAR_VOLUME - liquid_molar_volume_cm3)
                * (pressure_bar - sublimation_pressure_bar)
                / GAS_CONSTANT_CM3_BAR
                / temperature.value;
    }
    Ok(log_fugacity_coefficient.exp() * pressure.value)
}

/// The mean mercury fugacity over the reference phases, weighted by the mercury moles.
fn mean_mercury_fugacity(
    result: &TpMultiflashResult,
    reference_total: f64,
    mercury_index: usize,
    pressure: Pressure,
) -> Result<f64> {
    let mut sum = 0.0;
    let mut total = 0.0;
    for phase in 0..result.phase_count as usize {
        let x = result.x[phase][mercury_index];
        let phi = result.ln_phi[phase][mercury_index].exp();
        let fugacity = x * phi * pressure.value;
        if fugacity <= 0.0 || !fugacity.is_finite() {
            return Err(AzothError::invalid_input(
                "components",
                format!(
                    "the reference flash gives phase {phase} a mercury fugacity of {fugacity}; \
                     a trace reference needs a positive finite one"
                ),
            ));
        }
        // NeqSim weights by the **mercury moles in the phase**, not by the phase's share of
        // the reference mercury: `getNumberOfMolesInPhase` is `n_phase * x_mercury`.
        let moles = result.phase_fractions[phase] * reference_total * x;
        sum += moles / fugacity;
        total += moles;
    }
    if total <= 0.0 || !total.is_finite() {
        return Err(AzothError::invalid_input(
            "components",
            "the reference flash holds no mercury to weight the mean fugacity",
        ));
    }
    Ok(total / sum)
}

/// The label and root side of a reference phase.
fn phase_kind(
    mixture: &Mixture,
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
    composition: &[f64],
    z_factor: f64,
) -> Result<PhaseLabel> {
    let reduced = mixture.reduced_parameters(temperature, pressure)?;
    label(mixture, &reduced, composition, z_factor)
}

/// A phase's molar mass, in kg/mol.
fn phase_molar_mass(mixture: &Mixture, composition: &[f64]) -> MolarMass {
    let value = mixture
        .components()
        .iter()
        .zip(composition)
        .map(|(component, fraction)| fraction * component.molar_mass.unwrap_or(0.0))
        .sum();
    kilograms_per_mole(value)
}

/// The mercury equilibrium at a temperature and pressure.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is not a composition, the fluid has no mercury or
///   has only mercury, or the EOS name is unknown.
/// * [`AzothError::SolverNotConverged`] if the trace reference or the redistribution does
///   not converge.
/// * Whatever the databank, the cubic and the flash raise for a state they refuse.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn mercury_phase_equilibrium(
    components: &[&str],
    eos: &str,
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    total_moles: Option<f64>,
) -> Result<MercuryPhaseEquilibriumResult> {
    if !(T.value.is_finite() && T.value > 0.0) {
        return Err(AzothError::out_of_range(
            "T",
            T.value,
            "an absolute temperature; zero and below are not states",
        ));
    }
    if !(P.value.is_finite() && P.value > 0.0) {
        return Err(AzothError::out_of_range(
            "P",
            P.value,
            "an absolute pressure; zero and below are not states",
        ));
    }
    let names: Vec<String> = components.iter().map(|name| name.to_string()).collect();
    if z.len() != names.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a feed for {} components has {} entries",
                names.len(),
                z.len()
            ),
        ));
    }
    if z.iter().any(|value| *value < 0.0) {
        return Err(AzothError::invalid_input(
            "z",
            "a mole fraction cannot be negative",
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the mole fractions sum to {sum}, not to one. Renormalising them here would \
                 make a composition error invisible in every number downstream, so it is \
                 refused instead"
            ),
        ));
    }
    let mercury_index = names
        .iter()
        .position(|name| name.trim().eq_ignore_ascii_case(MERCURY))
        .ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                format!("the fluid has no component named {MERCURY}"),
            )
        })?;
    if names.len() < 2 {
        return Err(AzothError::invalid_input(
            "components",
            "the fluid needs at least one component in addition to mercury",
        ));
    }
    let feed_moles = total_moles.unwrap_or(1.0);
    if feed_moles <= 0.0 || !feed_moles.is_finite() {
        return Err(AzothError::invalid_input(
            "total_moles",
            "the feed moles must be positive",
        ));
    }
    let mixture = fluid_mixture(eos, components)?;
    let hg_fraction = z[mercury_index];
    let feed_mercury_moles = hg_fraction * feed_moles;
    if feed_mercury_moles <= 0.0 || !feed_mercury_moles.is_finite() {
        return Err(AzothError::invalid_input(
            "z",
            "the fluid holds no mercury to distribute",
        ));
    }
    let other_moles = (1.0 - hg_fraction) * feed_moles;
    let pure_fugacity = pure_mercury_fugacity(eos, T, P)?;
    if pure_fugacity <= 0.0 || !pure_fugacity.is_finite() {
        return Err(AzothError::invalid_input(
            "P",
            format!("the pure mercury fugacity is {pure_fugacity}; a state needs a positive one"),
        ));
    }

    // The reference flash, with its 12-attempt halving loop.
    let mut reference_moles = feed_mercury_moles.min(TRACE_MOLE_FRACTION * other_moles);
    let mut reference_attempts = 0;
    let mut reference: Option<(TpMultiflashResult, f64)> = None;
    for attempt in 0..12 {
        reference_attempts = attempt + 1;
        let reference_total = other_moles + reference_moles;
        let z_reference: Vec<f64> = z
            .iter()
            .enumerate()
            .map(|(index, value)| {
                if index == mercury_index {
                    reference_moles / reference_total
                } else {
                    value * feed_moles / reference_total
                }
            })
            .collect();
        let result = tp_multiflash(&mixture, T, P, &z_reference)?;
        let reference_fugacity = mean_mercury_fugacity(&result, reference_total, mercury_index, P)?;
        let rich = result
            .x
            .iter()
            .any(|composition| composition[mercury_index] > 0.01);
        let reference_saturation = reference_fugacity / pure_fugacity;
        if !rich && reference_saturation <= 0.1 {
            reference = Some((result, reference_fugacity));
            break;
        }
        if attempt == 11 {
            return Err(AzothError::SolverNotConverged {
                iterations: 12,
                residual: reference_saturation,
                tolerance: 0.1,
            });
        }
        reference_moles *= if rich {
            1.0e-3
        } else {
            0.01 / reference_saturation
        };
    }
    let (reference_result, reference_fugacity) =
        reference.ok_or(AzothError::SolverNotConverged {
            iterations: 12,
            residual: f64::NAN,
            tolerance: 0.1,
        })?;

    // Henry-law estimate of the all-dissolved fugacity.
    let mut saturation_ratio =
        reference_fugacity * feed_mercury_moles / reference_moles / pure_fugacity;
    let mut saturated = saturation_ratio > 1.0;
    let mut mode_changed = false;
    let target_moles = if saturated {
        reference_moles * pure_fugacity / reference_fugacity
    } else {
        feed_mercury_moles
    };

    let reference_total = other_moles + reference_moles;
    let scale = target_moles / reference_moles;
    let mut phases: Vec<WorkPhase> = Vec::with_capacity(reference_result.phase_count as usize);
    for phase in 0..reference_result.phase_count as usize {
        let phase_total = reference_result.phase_fractions[phase] * reference_total;
        let composition = &reference_result.x[phase];
        let mut other: Vec<f64> = composition
            .iter()
            .map(|value| value * phase_total)
            .collect();
        other[mercury_index] = 0.0;
        let reference_mercury = phase_total * composition[mercury_index];
        let kind = phase_kind(
            &mixture,
            T,
            P,
            composition,
            reference_result.z_factor[phase],
        )?;
        phases.push(WorkPhase {
            other,
            mercury: reference_mercury * scale,
            kind,
            side: if kind == PhaseLabel::Gas {
                RootSide::Vapour
            } else {
                RootSide::Liquid
            },
        });
    }

    // Equal-fugacity redistribution. **The result carries no warnings.** The class's public
    // result has no warning getter: its solvers log and the redistribution raises rather
    // than returning a caveat, and the reference flash's own caveats belong to the flash.
    for _ in 0..50 {
        let mut fugacities = Vec::with_capacity(phases.len());
        let mut sum = 0.0;
        let mut total_mercury = 0.0;
        for phase in &phases {
            let composition = phase.composition(mercury_index);
            let state = phase_state_of(&mixture, T, P, &composition, phase.side)?;
            let fugacity = composition[mercury_index] * state.ln_phi[mercury_index].exp() * P.value;
            if fugacity <= 0.0 || !fugacity.is_finite() {
                return Err(AzothError::invalid_input(
                    "components",
                    format!(
                        "a phase's mercury fugacity is {fugacity}; the redistribution needs a \
                         positive finite one"
                    ),
                ));
            }
            fugacities.push(fugacity);
            sum += phase.mercury / fugacity;
            total_mercury += phase.mercury;
        }
        let target = if saturated {
            pure_fugacity
        } else {
            total_mercury / sum
        };
        let error = fugacities
            .iter()
            .map(|fugacity| (fugacity / target - 1.0).abs())
            .fold(0.0, f64::max);
        if error < 1.0e-10 {
            if !mode_changed && saturated && total_mercury > feed_mercury_moles {
                let factor = feed_mercury_moles / total_mercury;
                for phase in &mut phases {
                    phase.mercury *= factor;
                }
                saturated = false;
                mode_changed = true;
                continue;
            }
            if !mode_changed && !saturated && target > pure_fugacity {
                saturated = true;
                mode_changed = true;
                continue;
            }
            let free_mercury_moles = if saturated {
                (feed_mercury_moles - total_mercury).max(0.0)
            } else {
                saturation_ratio = target / pure_fugacity;
                0.0
            };
            let dissolved_mercury_moles = feed_mercury_moles - free_mercury_moles;
            let free_mercury_state = if free_mercury_moles > 0.0 {
                if T.value < MELTING_TEMPERATURE {
                    "solid".to_string()
                } else {
                    "liquid".to_string()
                }
            } else {
                "none".to_string()
            };
            let mercury_molar_mass = mixture.components()[mercury_index]
                .molar_mass
                .unwrap_or(0.20059);
            let mut phase_fractions = Vec::with_capacity(phases.len());
            let mut phase_kinds = Vec::with_capacity(phases.len());
            let mut phase_molar_masses = Vec::with_capacity(phases.len());
            let mut phase_mercury_moles = Vec::with_capacity(phases.len());
            let mut phase_mercury_mole_fractions = Vec::with_capacity(phases.len());
            let mut phase_mercury_ug_sm3 = Vec::with_capacity(phases.len());
            let mut phase_mercury_ug_nm3 = Vec::with_capacity(phases.len());
            let mut phase_mercury_ug_per_kg = Vec::with_capacity(phases.len());
            let mut phase_mercury_ppb = Vec::with_capacity(phases.len());
            for phase in &phases {
                let composition = phase.composition(mercury_index);
                let phase_total = phase.total();
                let molar_mass = phase_molar_mass(&mixture, &composition);
                let x_mercury = composition[mercury_index];
                phase_fractions.push(phase_total / feed_moles);
                phase_kinds.push(match phase.kind {
                    PhaseLabel::Gas => "gas".to_string(),
                    PhaseLabel::Oil => "oil".to_string(),
                    PhaseLabel::Aqueous => "aqueous".to_string(),
                });
                phase_molar_masses.push(molar_mass);
                phase_mercury_moles.push(phase.mercury);
                phase_mercury_mole_fractions.push(x_mercury);
                phase_mercury_ug_sm3.push(x_mercury * mercury_molar_mass * 1.0e9 * MOLES_PER_SM3);
                phase_mercury_ug_nm3.push(x_mercury * mercury_molar_mass * 1.0e9 * MOLES_PER_NM3);
                phase_mercury_ug_per_kg
                    .push(x_mercury * mercury_molar_mass / molar_mass.value * 1.0e9);
                phase_mercury_ppb.push(x_mercury * 1.0e9);
            }
            return Ok(MercuryPhaseEquilibriumResult {
                phase_count: phases.len() as u32,
                reference_attempts,
                mode_changed,
                feed_moles,
                feed_mercury_moles,
                free_mercury_moles,
                dissolved_mercury_moles,
                free_mercury_fraction: free_mercury_moles / feed_moles,
                free_mercury_state,
                saturation_ratio,
                pure_mercury_fugacity: pascals(pure_fugacity),
                phase_fractions,
                phase_kinds,
                phase_molar_masses,
                phase_mercury_moles,
                phase_mercury_mole_fractions,
                phase_mercury_ug_sm3,
                phase_mercury_ug_nm3,
                phase_mercury_ug_per_kg,
                phase_mercury_ppb,
                warnings: Vec::new(),
            });
        }
        for (phase, fugacity) in phases.iter_mut().zip(&fugacities) {
            phase.mercury *= target / fugacity;
        }
    }
    Err(AzothError::SolverNotConverged {
        iterations: 50,
        residual: f64::NAN,
        tolerance: 1.0e-10,
    })
}
