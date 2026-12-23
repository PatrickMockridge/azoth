//! The reactive flash as a model: `reactions.reactive_tp_flash`.
//!
//! Everything the driver does is in [`crate::reactive_flash`], which takes its phase model and
//! its reactive solve as closures. This module is what wires those closures to the databank and
//! a cubic, which is why this crate depends on `azoth-eos` after all: the driver needs a
//! fugacity coefficient at a trial composition, and the model is where the equation of state is
//! chosen.
//!
//! # The cubic, and the root every phase takes
//!
//! **`srk` is the default and every captured row is it** - the oracle's systems are
//! `SystemSrkEos` - and the caller states it: `pr` is the cubic the process layer's streams
//! carry, which is why a reactive tray needs the choice at all. And **every phase takes the
//! cubic's vapour root**, which is not a shortcut: NeqSim's reactive flash clones phase 0 - a
//! `gas` phase - for the new phase it adds, so both phases of a VLE-initialised split are
//! solved that way. The measurement is in the capture: rooting the water-rich phase liquid
//! collapses the 300 K split to a single phase, where the vapour root reproduces it.
//!
//! # What the phases are called
//!
//! **`phase_type` names the vapour where the driver built a vapour/liquid pair, and says
//! nothing where it did not.** The `NR = 0` delegation and the VLE initialisation index their
//! phases by vapour and liquid, so the label there is the driver's own index; a *reacting*
//! solve's phases come out of the RAND loop as two copies of the feed, identical on every
//! captured state, and naming one of two identical rows the vapour would be picking a row.
//! NeqSim's own `gas`/`oil`/`aqueous` come from `init(1)`'s assignment - the capture records
//! that the VLE-initialised liquid of the 300 K state is `oil` while the constructor's pair are
//! both `gas` - and are its system bookkeeping, which this model does not carry and does not
//! claim to.
//!
//! # The one closure that is not the class's
//!
//! The stability analysis brings its reference and its trials to equilibrium through the
//! caller's solve, and NeqSim's own does that on a **clone of phase 0**, whose element
//! inventory is that phase's current `A n` rather than the driver's frozen one. A composition
//! is all this closure is handed, so it uses the driver's frozen inventory - and the two agree
//! on the first call, where phase 0 holds the feed, and differ where a recheck runs.

use azoth_core::units::{kelvins, pascals};
use azoth_core::warning::Warning;
use azoth_core::{AzothError, CalcResult, Result, apply_checks};
use azoth_eos::databank::mixture_of;
use azoth_eos::furst_dielectric::MixingRule as FurstMixingRule;
use azoth_eos::furst_electrolyte::furst_mixture_of;
use azoth_eos::furst_electrolyte_phase::furst_electrolyte_phase;
use azoth_eos::{Cubic, RootSide};

use crate::databank::{formation_properties, ionic_charge};
use crate::formula_matrix::FormulaMatrix;
use crate::model_gen;
use crate::rand_solver::{
    IonicPhase, PhaseFeed, ThermoData, solve_single_phase, standard_potentials,
};
use crate::reactive_flash::{DriverState, gibbs_energy as phase_gibbs_energy, run};
use crate::reactive_stability::CriticalConstants;

/// The cubic this model flashes with **when the caller states none**, from the oracle's
/// `SystemSrkEos`.
///
/// It is the default at the boundary rather than a constant the kernel reads: the class is
/// handed the caller's own `SystemInterface`, so the fluid is the caller's choice, and every
/// captured row is this one.
pub const DEFAULT_CUBIC: Cubic = Cubic::Srk;

/// What the flash answers with.
///
/// **Flat, because the transport layer's field names are**: a matrix and a vector rather than a
/// list of phase objects, so that `phase_moles[j][i]` crosses to Python as the spec's matrix
/// output and the three-way name agreement can be asserted.
#[derive(Debug, Clone, PartialEq)]
pub struct ReactiveTpFlashResult {
    /// How many phases the driver stopped on.
    pub phase_count: usize,
    /// **Which row is the vapour, where the driver built a vapour/liquid pair**, in this port's
    /// two words - and **empty where it did not.**
    ///
    /// The `NR = 0` delegation and the VLE initialisation index their phases by vapour and
    /// liquid, and there the label is the driver's own; a *reacting* solve's phases come out of
    /// the RAND loop as two copies of the feed, identical on every captured state, and NeqSim's
    /// `gas`/`oil` there is its `init(1)` bookkeeping over a cloned phase rather than a state
    /// this model computes. Labelling one of two identical rows the vapour would be picking a
    /// row, so this reports nothing instead - which is what tells a caller forming two outlets
    /// that the split is not one it may trust.
    pub phase_type: Vec<String>,
    /// Each phase's moles, one row per phase and one column per component, in the driver's own
    /// phase order - **and no phase type is promised**, because a type is NeqSim's system
    /// bookkeeping and not a state this model computes.
    pub phase_moles: Vec<Vec<f64>>,
    /// Each phase's share of the fluid, the fraction the driver weighs it by.
    pub phase_fraction: Vec<f64>,
    /// `isConverged`. True on the branches that accept an answer without a converged solve,
    /// which is the class's own overwriting.
    pub converged: bool,
    /// Every solve's passes, summed. **Zero on the `NR = 0` fallback**, which the driver never
    /// counts.
    pub total_iterations: u32,
    /// The last solve's total moles, which one mole of feed does not fix: a reaction that
    /// splits one species into two moves it.
    pub equilibrium_total_moles: f64,
    /// `computeGibbsEnergy`, dimensionless - and weighed by the fractions the driver's phase
    /// list carries, which on a neutral fluid are the ones its own bookkeeping left.
    pub gibbs_energy: f64,
    /// `getFinalResidual`: the worst potential error against the element balance, which is what
    /// the solve stopped on. **The answer is only as tight as this**, and on a relaxed
    /// multiphase stop it is `1e-4` rather than `1e-9`.
    pub residual: f64,
    /// `getFinalElementResidual`, the scaled root-mean-square element deviation on its own.
    pub element_residual: f64,
    /// Caveats. This model has no range check of its own, so it is empty wherever the
    /// caller's state was accepted.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ReactiveTpFlashResult {
    const CALC_ID: &'static str = "reactions.reactive_tp_flash";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "phase_type",
        "phase_moles",
        "phase_fraction",
        "converged",
        "total_iterations",
        "equilibrium_total_moles",
        "gibbs_energy",
        "residual",
        "element_residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// `reactions.reactive_tp_flash`: simultaneous chemical and phase equilibrium at fixed
/// temperature and pressure.
///
/// `moles` is the **overall component amounts and not a composition**, which is what the
/// driver's `getOverallMoles` reads and what its frozen element inventory is built from.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a length disagreement, a component the databank does not
/// carry, or a charged feed with no water solvent for the infinite-dilution reference.
pub fn reactive_tp_flash(
    components: &[String],
    cubic: Cubic,
    temperature: f64,
    pressure: f64,
    moles: &[f64],
    max_phases: usize,
) -> Result<ReactiveTpFlashResult> {
    // **The spec's own bounds, which the Python reference has always applied.** Without
    // this a zero temperature reaches the alpha term and is refused there as `Tr`, so the
    // same input names `T` on one backend and `Tr` on the other.
    let mut warnings = Vec::new();
    apply_checks(
        model_gen::REACTIVE_TP_FLASH_SPEC.input_checks(),
        |quantity| match quantity {
            "T" => Some(temperature),
            "P" => Some(pressure),
            "max_phases" => Some(max_phases as f64),
            _ => None,
        },
        &mut warnings,
    )?;

    if components.len() != moles.len() {
        return Err(AzothError::InvalidInput {
            field: "moles".to_string(),
            reason: format!(
                "{} entry(ies) against {} component(s)",
                moles.len(),
                components.len()
            ),
        });
    }
    if components.is_empty() || max_phases == 0 {
        return Err(AzothError::InvalidInput {
            field: "components".to_string(),
            reason: "a fluid with no component, or a phase ceiling of zero".to_string(),
        });
    }
    let total_moles: f64 = moles.iter().sum();
    if total_moles <= 0.0 {
        return Err(AzothError::InvalidInput {
            field: "moles".to_string(),
            reason: "the feed holds no moles".to_string(),
        });
    }

    let mut charges = Vec::with_capacity(components.len());
    for component in components {
        let charge = ionic_charge(component)?.ok_or_else(|| AzothError::InvalidInput {
            field: "components".to_string(),
            reason: format!("the component databank has no row for `{component}`"),
        })?;
        charges.push(charge);
    }
    let ionic = charges.iter().any(|charge| *charge != 0.0);

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, ideal) = if ionic {
        furst_mixture_of(&names, FurstMixingRule::default_for_the_model(), None)?
    } else {
        mixture_of(&names, cubic, None)?
    };

    let constants: Vec<CriticalConstants> = mixture
        .components()
        .iter()
        .map(|component| CriticalConstants {
            tc: component.tc.value,
            pc: component.pc.value / 1.0e5,
            omega: component.omega,
        })
        .collect();

    let matrix = FormulaMatrix::build(components)?;
    let b: Vec<f64> = matrix
        .matrix
        .iter()
        .map(|row| row.iter().zip(moles).map(|(a, n)| a * n).sum())
        .collect();

    let mut data = Vec::with_capacity(components.len());
    for (index, component) in components.iter().enumerate() {
        let formation =
            formation_properties(component)?.ok_or_else(|| AzothError::InvalidInput {
                field: "components".to_string(),
                reason: format!(
                    "the component databank carries no formation row for `{component}`"
                ),
            })?;
        data.push(ThermoData {
            enthalpy_of_formation: formation.enthalpy_of_formation,
            absolute_entropy: formation.absolute_entropy,
            gibbs_energy_of_formation: formation.gibbs_energy_of_formation,
            cp: [
                ideal.cp_a[index],
                ideal.cp_b[index],
                ideal.cp_c[index],
                ideal.cp_d[index],
                ideal.cp_e[index],
            ],
        });
    }

    // NeqSim's `getPressure()` is in bara, which is the unit its `ln(P/P_ref)` term is taken
    // against; the model's pressure is in Pa and is converted here and nowhere else.
    let pressure_bar = pressure / 1.0e5;
    let is_ion: Vec<bool> = charges.iter().map(|charge| *charge != 0.0).collect();
    let ln_phi_ref = if ionic {
        furst_references(components, &is_ion, temperature, pressure)?
    } else {
        vec![0.0; components.len()]
    };
    let g0 = standard_potentials(&data, temperature, pressure_bar, &is_ion, &ln_phi_ref);
    let reduced = if ionic {
        None
    } else {
        Some(mixture.reduced_parameters(kelvins(temperature), pascals(pressure))?)
    };

    let feed_fractions: Vec<f64> = moles.iter().map(|moles| moles / total_moles).collect();
    let initial = vec![
        PhaseFeed {
            fractions: feed_fractions.clone(),
            beta: 1.0,
        },
        PhaseFeed {
            fractions: feed_fractions,
            beta: 1.0,
        },
    ];

    let outcome = if ionic {
        let furst_components = components.to_vec();
        let furst_t = kelvins(temperature);
        let furst_p = pascals(pressure);
        let ion_flags = is_ion.clone();
        let mut phase_ln_phi = |phase: usize, x: &[f64]| -> Result<Vec<f64>> {
            let root = if phase == 0 { "vapour" } else { "liquid" };
            let mut composition = x.to_vec();
            // The gas phase's ions are the solver's floor, and an electrolyte evaluation at
            // mole fractions of 1e-30 adds their round-off to the gas fugacities. The
            // aqueous balance is unchanged by removing them from a phase that cannot hold
            // them.
            if phase == 0 {
                for (index, ion) in ion_flags.iter().enumerate() {
                    if *ion {
                        composition[index] = 0.0;
                    }
                }
                let total: f64 = composition.iter().sum();
                if total > 0.0 {
                    for value in &mut composition {
                        *value /= total;
                    }
                }
            }
            Ok(
                furst_electrolyte_phase(&furst_components, furst_t, furst_p, &composition, root)?
                    .ln_phi,
            )
        };
        let mut single_ln_phi = |x: &[f64]| -> Result<Vec<f64>> {
            Ok(furst_electrolyte_phase(&furst_components, furst_t, furst_p, x, "liquid")?.ln_phi)
        };
        let mut ce = |x: &[f64]| -> Result<Vec<f64>> {
            let mut model = |y: &[f64]| -> Result<Vec<f64>> {
                Ok(
                    furst_electrolyte_phase(&furst_components, furst_t, furst_p, y, "liquid")?
                        .ln_phi,
                )
            };
            solve_composition(&matrix.matrix, &g0, &b, x, &mut model)
        };
        let constraints = IonicPhase {
            is_ion: is_ion.clone(),
            is_gas: vec![true, false],
            ln_phi_ref: ln_phi_ref.clone(),
        };
        run(
            DriverState {
                feed_moles: moles,
                a_matrix: &matrix.matrix,
                g0: &g0,
                b: &b,
                total_moles,
                constants: &constants,
                charges: &charges,
                temperature,
                pressure: pressure_bar,
                max_phases,
                phases: initial,
            },
            &mut phase_ln_phi,
            &mut single_ln_phi,
            &mut ce,
            Some(&constraints),
        )?
    } else {
        let reduced = reduced
            .clone()
            .expect("a neutral feed has its reduced parameters");
        let mut phase_ln_phi = |_phase: usize, x: &[f64]| -> Result<Vec<f64>> {
            Ok(mixture
                .phase_state(&reduced, x, RootSide::Vapour)?
                .ln_phi
                .clone())
        };
        let mut single_ln_phi = |x: &[f64]| -> Result<Vec<f64>> {
            Ok(mixture
                .phase_state(&reduced, x, RootSide::Vapour)?
                .ln_phi
                .clone())
        };
        let mut ce = |x: &[f64]| -> Result<Vec<f64>> {
            let mut model = |y: &[f64]| -> Result<Vec<f64>> {
                Ok(mixture
                    .phase_state(&reduced, y, RootSide::Vapour)?
                    .ln_phi
                    .clone())
            };
            solve_composition(&matrix.matrix, &g0, &b, x, &mut model)
        };
        run(
            DriverState {
                feed_moles: moles,
                a_matrix: &matrix.matrix,
                g0: &g0,
                b: &b,
                total_moles,
                constants: &constants,
                charges: &charges,
                temperature,
                pressure: pressure_bar,
                max_phases,
                phases: initial,
            },
            &mut phase_ln_phi,
            &mut single_ln_phi,
            &mut ce,
            None,
        )?
    };

    // The moles per phase are the solve's own `n[j][i]`; the phases the *single-phase* branch
    // returns have a solve too, so the two branches are read the same way.
    let mut phases: Vec<Vec<f64>> = outcome
        .phases
        .iter()
        .enumerate()
        .map(|(index, phase)| {
            outcome
                .solution
                .as_ref()
                .and_then(|solution| solution.phase_moles.get(index).cloned())
                .unwrap_or_else(|| {
                    phase
                        .fractions
                        .iter()
                        .map(|x| x * total_moles * phase.beta)
                        .collect()
                })
        })
        .collect();
    let mut phase_fraction: Vec<f64> = outcome.phases.iter().map(|phase| phase.beta).collect();
    let mut gibbs_energy = outcome.gibbs_energy;

    // Two neutral phases with the same composition and compressibility are one physical root.
    // NeqSim's `publishNeutralInventory` coalesces them after a converged outer loop, and the
    // coalesced state has one phase with the overall composition and one phase's Gibbs energy.
    if phases.len() == 2 {
        let totals: Vec<f64> = phases.iter().map(|row| row.iter().sum()).collect();
        if totals.iter().all(|total| *total > 0.0) {
            let first: Vec<f64> = phases[0].iter().map(|moles| moles / totals[0]).collect();
            let second: Vec<f64> = phases[1].iter().map(|moles| moles / totals[1]).collect();
            if first
                .iter()
                .zip(&second)
                .all(|(a, b)| (a - b).abs() <= 1.0e-8)
            {
                let combined: Vec<f64> = phases[0]
                    .iter()
                    .zip(&phases[1])
                    .map(|(a, b)| a + b)
                    .collect();
                let total: f64 = combined.iter().sum();
                let fractions: Vec<f64> = combined.iter().map(|moles| moles / total).collect();
                let ln_phi = if ionic {
                    furst_electrolyte_phase(
                        components,
                        kelvins(temperature),
                        pascals(pressure),
                        &fractions,
                        "liquid",
                    )?
                    .ln_phi
                } else {
                    mixture
                        .phase_state(
                            reduced
                                .as_ref()
                                .expect("a neutral feed has reduced parameters"),
                            &fractions,
                            RootSide::Vapour,
                        )?
                        .ln_phi
                        .clone()
                };
                gibbs_energy = phase_gibbs_energy(&fractions, &ln_phi);
                phases = vec![combined];
                phase_fraction = vec![1.0];
            }
        }
    }

    let phase_type: Vec<String> = match outcome.gas_index {
        Some(gas) => (0..phases.len())
            .map(|index| if index == gas { "vapour" } else { "liquid" }.to_string())
            .collect(),
        None => Vec::new(),
    };

    let (residual, element_residual) = outcome
        .solution
        .as_ref()
        .map(|solution| (solution.final_residual, solution.element_residual))
        .unwrap_or((0.0, 0.0));

    Ok(ReactiveTpFlashResult {
        phase_count: phases.len(),
        phase_type,
        phase_moles: phases,
        phase_fraction,
        converged: outcome.converged,
        total_iterations: outcome.total_iterations,
        equilibrium_total_moles: outcome.equilibrium_total_moles,
        gibbs_energy,
        residual,
        element_residual,
        warnings,
    })
}

/// One reactive equilibrium correction on a supplied phase model.
fn solve_composition(
    a_matrix: &[Vec<f64>],
    g0: &[f64],
    b: &[f64],
    x: &[f64],
    model: &mut dyn FnMut(&[f64]) -> Result<Vec<f64>>,
) -> Result<Vec<f64>> {
    let solved = solve_single_phase(a_matrix, g0, b, x, model)?;
    if !solved.converged {
        // The class's own behaviour with a failed solve: the composition it was given.
        return Ok(x.to_vec());
    }
    let total: f64 = solved.moles.iter().sum();
    Ok(solved.moles.iter().map(|moles| moles / total).collect())
}

/// The ions' infinite-dilution reference, at the class's binary of `1e-10` mol against
/// `10` mol of water.
fn furst_references(
    components: &[String],
    is_ion: &[bool],
    temperature: f64,
    pressure: f64,
) -> Result<Vec<f64>> {
    let solvent = components
        .iter()
        .position(|name| name.eq_ignore_ascii_case("water"))
        .ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                "a charged feed needs a water solvent for the infinite-dilution reference",
            )
        })?;
    const DILUTE_MOLES: f64 = 1.0e-10;
    const SOLVENT_MOLES: f64 = 10.0;
    let total = DILUTE_MOLES + SOLVENT_MOLES;
    let mut references = vec![0.0; components.len()];
    for (index, component) in components.iter().enumerate() {
        if !is_ion[index] {
            continue;
        }
        let pair = [component.clone(), components[solvent].clone()];
        let fractions = [DILUTE_MOLES / total, SOLVENT_MOLES / total];
        let state = furst_electrolyte_phase(
            &pair,
            kelvins(temperature),
            pascals(pressure),
            &fractions,
            "liquid",
        )?;
        references[index] = state.ln_phi[0];
    }
    Ok(references)
}
