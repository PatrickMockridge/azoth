//! `reactions.amine_electrolyte_speciation` - closed MDEA/CO2/water aqueous speciation.
//!
//! Spec: `specs/models/reactions/amine_electrolyte_speciation.toml`. The supported slate is the
//! eight components `AmineSystem.createSystem` builds for MDEA: CO2, water, MDEA, MDEA+, H3O+,
//! OH-, HCO3- and CO3--. The chemistry is NeqSim's standard reaction set (`CO2water`,
//! `waterreac`, `carbonate`, and the enabled `Huttenhuis2005` `MDEAprot` row) on the
//! electrolyte-CPA liquid root.
//!
//! # The iteration
//!
//! NeqSim's `TPflash` alternates `system.init(1)` with `solveChemEq`; `ChemicalEquilibrium`
//! itself refreshes the activity coefficients inside its Newton loop. Here the same
//! alternating map is explicit: evaluate the electrolyte-CPA phase state and its reference
//! fugacities, hand the resulting `ln gamma` to `reactive_phase_equilibrium`, and repeat
//! until the reaction residual and the two balance residuals meet NeqSim's certification
//! thresholds. There is no derivative of `ln phi` with respect to composition.

use std::collections::HashMap;

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins};
use azoth_core::{AzothError, CalcResult, Result, Warning, apply_checks};
use azoth_eos::databank::{SOLVENT, entry};
use azoth_eos::electrolyte_activity::{infinite_dilute_log_fugacity, pure_log_fugacity};
use azoth_eos::furst_electrolyte::electrolyte_cpa_statoil_mixture_of;
use azoth_eos::mixture::{Mixture, PhaseState, ReducedParameters, RootSide};
use azoth_eos::molar_enthalpy_entropy::IdealGasModel;

use crate::chemical_equilibrium::{ConcentrationBasis, MIN_MOLES};
use crate::databank::{ReactionDataSource, ReactionRow, ionic_charge, reactions, stoichiometry};
use crate::equilibrium_constant::ln_k_of;
use crate::linalg::compensated_sum;
use crate::reactive_phase_equilibrium::{
    ELEMENT_BALANCE_RESIDUAL_TOLERANCE_MOLES, REACTION_LOG_RESIDUAL_TOLERANCE,
    REACTIVE_PHASE_CHARGE_TOLERANCE_MOLES, ReactionSeed, reactive_phase_equilibrium,
};

/// The closed chemistry this first slice carries, in `AmineSystem`'s MDEA slate order.
pub(crate) const SUPPORTED_COMPONENTS: [&str; 8] = [
    "CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--",
];

/// NeqSim's `ChemicalEquilibrium` default pass cap.
pub(crate) const MAX_OUTER_ITERATIONS: u32 = 100;

/// NeqSim's `ChemicalEquilibrium` default relative-mole tolerance.
pub(crate) const CHEMICAL_TOLERANCE: f64 = 1.0e-8;

/// The result of `reactions.amine_electrolyte_speciation`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineElectrolyteSpeciationResult {
    /// Equilibrium species amounts, in mol, in the caller's component order.
    pub amounts: Vec<f64>,
    /// Equilibrium mole fractions, one per component, summing to one.
    pub mole_fractions: Vec<f64>,
    /// `gamma_i = exp(ln phi_i - ln phi_i^reference)` at the answer.
    pub activity_coefficients: Vec<f64>,
    /// `-log10(x_H3O+ * gamma_H3O+)`, NeqSim's activity-based pH.
    pub ph: f64,
    /// `sum(z_i n_i)` over the species, in mol of elementary charge.
    pub net_charge_moles: f64,
    /// The largest element-balance residual over the non-charge rows, in mol.
    pub max_element_residual: f64,
    /// The largest `|ln Q - ln K|` over the active reactions, at the answer.
    pub max_reaction_log_residual: f64,
    /// Outer passes taken.
    pub iterations: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineElectrolyteSpeciationResult {
    const CALC_ID: &'static str = "reactions.amine_electrolyte_speciation";
    const FIELDS: &'static [&'static str] = &[
        "amounts",
        "mole_fractions",
        "activity_coefficients",
        "ph",
        "net_charge_moles",
        "max_element_residual",
        "max_reaction_log_residual",
        "iterations",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

pub(crate) struct ActiveReaction {
    row: ReactionRow,
    species: Vec<(String, f64)>,
}

/// One composition's chemistry and balance residuals.
#[derive(Debug, Clone)]
pub(crate) struct Diagnostics {
    pub(crate) x: Vec<f64>,
    pub(crate) ln_gamma: Vec<f64>,
    pub(crate) net_charge_moles: f64,
    pub(crate) max_element_residual: f64,
    pub(crate) max_reaction_log_residual: f64,
}

/// The fixed-slate electrolyte phase context at one `(T, P)`.
///
/// The mixture, reduced parameters, reference fugacities, charges, element matrix and active
/// reactions depend on the slate and `(T, P)` alone, not on the composition. A coupled solve
/// evaluates many compositions at one state, so building them once is both faster and the one
/// definition of the reference state the chemistry and the phase split share.
pub(crate) struct ElectrolyteContext {
    components: Vec<String>,
    mixture: Mixture,
    ideal_gas: IdealGasModel,
    reduced: ReducedParameters,
    references: Vec<f64>,
    charges: Vec<f64>,
    a_matrix: Vec<Vec<f64>>,
    active: Vec<ActiveReaction>,
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
    pub(crate) preflight_warnings: Vec<Warning>,
}

impl ElectrolyteContext {
    #[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
    pub(crate) fn new(
        components: &[String],
        T: ThermodynamicTemperature,
        P: Pressure,
    ) -> Result<Self> {
        validate_slate(components)?;
        let names: Vec<&str> = components.iter().map(String::as_str).collect();
        let (mixture, ideal_gas) = electrolyte_cpa_statoil_mixture_of(&names, None)?;
        let reduced = mixture.reduced_parameters(T, P)?;
        let preflight_warnings = reduced.warnings.clone();

        let entries = names
            .iter()
            .map(|name| entry(name, None))
            .collect::<Result<Vec<_>>>()?;
        let mut references = Vec::with_capacity(names.len());
        for (name, component_entry) in names.iter().zip(&entries) {
            let reference = if component_entry.reference_state == SOLVENT {
                pure_log_fugacity(name, T, P)?
            } else {
                infinite_dilute_log_fugacity(name, "water", T, P)?
            };
            references.push(reference);
        }

        let charges = components
            .iter()
            .map(|name| {
                ionic_charge(name)?.ok_or_else(|| {
                    AzothError::invalid_input(
                        "components",
                        format!("`{name}` has no ionic-charge row in the component databank"),
                    )
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let a_matrix = crate::reactive_phase_equilibrium::element_matrix(components)?;
        let active = active_reactions(components)?;

        Ok(Self {
            components: components.to_vec(),
            mixture,
            ideal_gas,
            reduced,
            references,
            charges,
            a_matrix,
            active,
            temperature: T,
            pressure: P,
            preflight_warnings,
        })
    }

    pub(crate) fn components(&self) -> &[String] {
        &self.components
    }

    pub(crate) fn mixture(&self) -> &Mixture {
        &self.mixture
    }

    pub(crate) fn ideal_gas(&self) -> &IdealGasModel {
        &self.ideal_gas
    }

    pub(crate) fn charges(&self) -> &[f64] {
        &self.charges
    }

    pub(crate) fn a_matrix(&self) -> &[Vec<f64>] {
        &self.a_matrix
    }

    pub(crate) fn temperature(&self) -> ThermodynamicTemperature {
        self.temperature
    }

    pub(crate) fn pressure(&self) -> Pressure {
        self.pressure
    }

    pub(crate) fn phase_state(&self, x: &[f64], side: RootSide) -> Result<PhaseState> {
        self.mixture.phase_state(&self.reduced, x, side)
    }

    pub(crate) fn ln_gamma(&self, ln_phi: &[f64]) -> Vec<f64> {
        ln_phi
            .iter()
            .zip(&self.references)
            .map(|(ln_phi, reference)| ln_phi - reference)
            .collect()
    }

    pub(crate) fn evaluate(&self, moles: &[f64], initial: &[f64]) -> Result<Diagnostics> {
        let total = compensated_sum(moles.iter().copied());
        if total <= 0.0 {
            return Err(AzothError::invalid_input(
                "moles",
                "the equilibrium composition has no positive total amount",
            ));
        }
        let x: Vec<f64> = moles.iter().map(|m| m / total).collect();
        let state = self
            .mixture
            .phase_state(&self.reduced, &x, RootSide::Liquid)?;
        let ln_gamma = self.ln_gamma(&state.ln_phi);
        self.evaluate_with_ln_gamma(moles, initial, &x, &ln_gamma)
    }

    pub(crate) fn evaluate_with_ln_gamma(
        &self,
        moles: &[f64],
        initial: &[f64],
        x: &[f64],
        ln_gamma: &[f64],
    ) -> Result<Diagnostics> {
        let net_charge_moles = compensated_sum(
            self.charges
                .iter()
                .zip(moles)
                .map(|(charge, moles)| charge * moles),
        );

        let charge_row = self.a_matrix.len() - 1;
        let mut max_element_residual = 0.0_f64;
        for row in 0..charge_row {
            let now = compensated_sum(
                self.a_matrix[row]
                    .iter()
                    .zip(moles)
                    .map(|(coefficient, moles)| coefficient * moles),
            );
            let before = compensated_sum(
                self.a_matrix[row]
                    .iter()
                    .zip(initial)
                    .map(|(coefficient, moles)| coefficient * moles),
            );
            max_element_residual = max_element_residual.max((now - before).abs());
        }

        let mut max_reaction_log_residual = 0.0_f64;
        for reaction in &self.active {
            let ln_k = ln_k_of(&reaction.row, kelvins(self.temperature.value));
            let mut ln_q = 0.0_f64;
            for (name, coefficient) in &reaction.species {
                let index = self
                    .components
                    .iter()
                    .position(|candidate| candidate == name)
                    .ok_or_else(|| {
                        AzothError::invalid_input(
                            "components",
                            format!(
                                "the reaction `{}` names {name}, which this fluid does not carry",
                                reaction.row.name
                            ),
                        )
                    })?;
                ln_q += coefficient * (x[index].max(MIN_MOLES).ln() + ln_gamma[index]);
            }
            max_reaction_log_residual = max_reaction_log_residual.max((ln_q - ln_k).abs());
        }

        Ok(Diagnostics {
            x: x.to_vec(),
            ln_gamma: ln_gamma.to_vec(),
            net_charge_moles,
            max_element_residual,
            max_reaction_log_residual,
        })
    }

    /// One fixed-activity reaction solve on a phase, as the coupled loop's chemistry step.
    pub(crate) fn reaction_step(&self, current: &[f64], ln_gamma: &[f64]) -> Result<Vec<f64>> {
        let total = compensated_sum(current.iter().copied());
        let phase_charge = compensated_sum(
            self.charges
                .iter()
                .zip(current)
                .map(|(charge, moles)| charge * moles),
        );
        let solved = reactive_phase_equilibrium(
            &self.components,
            ReactionDataSource::Standard,
            "aqueous",
            current,
            phase_charge,
            total,
            true,
            ln_gamma,
            self.temperature.value,
            MAX_OUTER_ITERATIONS,
            CHEMICAL_TOLERANCE,
            ReactionSeed::None,
            ConcentrationBasis::MoleFraction,
        )?;
        if solved.skipped {
            return Err(AzothError::property_unavailable(
                "amine electrolyte",
                "a reactive aqueous phase",
                "the phase operation skipped the solve",
            ));
        }
        Ok(solved.moles.clone())
    }

    pub(crate) fn solve_certified(
        &self,
        initial: &[f64],
    ) -> Result<(Vec<f64>, Diagnostics, u32, Vec<Warning>)> {
        self.solve_certified_from(initial, initial)
    }

    pub(crate) fn solve_certified_from(
        &self,
        initial: &[f64],
        start: &[f64],
    ) -> Result<(Vec<f64>, Diagnostics, u32, Vec<Warning>)> {
        let mut current = start.to_vec();
        let mut last_diagnostics: Option<Diagnostics> = None;
        let mut iterations = 0_u32;
        let mut last_warnings = Vec::new();
        for outer in 0..MAX_OUTER_ITERATIONS {
            iterations = outer + 1;
            let total = compensated_sum(current.iter().copied());
            let x_start: Vec<f64> = current.iter().map(|m| m / total).collect();
            let state = self
                .mixture
                .phase_state(&self.reduced, &x_start, RootSide::Liquid)?;
            let ln_gamma = self.ln_gamma(&state.ln_phi);
            let phase_charge = compensated_sum(
                self.charges
                    .iter()
                    .zip(&current)
                    .map(|(charge, moles)| charge * moles),
            );
            let solved = reactive_phase_equilibrium(
                &self.components,
                ReactionDataSource::Standard,
                "aqueous",
                &current,
                phase_charge,
                total,
                true,
                &ln_gamma,
                self.temperature.value,
                MAX_OUTER_ITERATIONS,
                CHEMICAL_TOLERANCE,
                ReactionSeed::None,
                ConcentrationBasis::MoleFraction,
            )?;
            if solved.skipped {
                return Err(AzothError::property_unavailable(
                    "amine electrolyte",
                    "a reactive aqueous phase",
                    "the phase operation skipped the solve",
                ));
            }
            current = solved.moles.clone();
            last_warnings = solved.warnings.clone();
            let diagnostics = self.evaluate(&current, initial)?;
            let certified = diagnostics.max_reaction_log_residual
                <= REACTION_LOG_RESIDUAL_TOLERANCE
                && diagnostics.net_charge_moles.abs() <= REACTIVE_PHASE_CHARGE_TOLERANCE_MOLES
                && diagnostics.max_element_residual <= ELEMENT_BALANCE_RESIDUAL_TOLERANCE_MOLES;
            last_diagnostics = Some(diagnostics);
            if certified {
                break;
            }
            if outer + 1 == MAX_OUTER_ITERATIONS {
                let residual = last_diagnostics
                    .as_ref()
                    .map_or(f64::NAN, |d| d.max_reaction_log_residual);
                return Err(AzothError::property_unavailable(
                    "amine electrolyte",
                    "a converged chemical equilibrium",
                    format!(
                        "no certification within {MAX_OUTER_ITERATIONS} outer passes; the \
                         remaining reaction residual is {residual}"
                    ),
                ));
            }
        }
        let diagnostics = last_diagnostics.ok_or_else(|| {
            AzothError::property_unavailable(
                "amine electrolyte",
                "a converged chemical equilibrium",
                "the solve produced no state",
            )
        })?;
        let certified = diagnostics.max_reaction_log_residual <= REACTION_LOG_RESIDUAL_TOLERANCE
            && diagnostics.net_charge_moles.abs() <= REACTIVE_PHASE_CHARGE_TOLERANCE_MOLES
            && diagnostics.max_element_residual <= ELEMENT_BALANCE_RESIDUAL_TOLERANCE_MOLES;
        if !certified {
            return Err(AzothError::property_unavailable(
                "amine electrolyte",
                "a converged chemical equilibrium",
                format!(
                    "reaction residual {}, charge {} mol, element residual {} mol",
                    diagnostics.max_reaction_log_residual,
                    diagnostics.net_charge_moles,
                    diagnostics.max_element_residual
                ),
            ));
        }
        Ok((current, diagnostics, iterations, last_warnings))
    }

    pub(crate) fn activity_ph(&self, x: &[f64], ln_gamma: &[f64]) -> Result<f64> {
        let h3o = self
            .components
            .iter()
            .position(|name| name == "H3O+")
            .expect("the supported slate carries H3O+");
        let activity = x[h3o] * ln_gamma[h3o].exp();
        if !activity.is_finite() || activity <= 1.0e-20 {
            return Err(AzothError::property_unavailable(
                "H3O+",
                "an activity-based pH",
                format!("the H3O+ activity is {activity}, below the class's 1e-20 branch"),
            ));
        }
        let ph = -activity.log10();
        if !(-2.0..=16.0).contains(&ph) {
            return Err(AzothError::property_unavailable(
                "H3O+",
                "an activity-based pH",
                format!("pH {ph} is outside the class's -2 to 16 band"),
            ));
        }
        Ok(ph)
    }
}

pub(crate) fn validate_slate(components: &[String]) -> Result<()> {
    let mut seen: Vec<&str> = components.iter().map(String::as_str).collect();
    seen.sort_unstable();
    let mut wanted = SUPPORTED_COMPONENTS.to_vec();
    wanted.sort_unstable();
    if seen != wanted {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "only the closed MDEA/CO2/water slate is supported: {}. The supplied slate \
                 is {}",
                SUPPORTED_COMPONENTS.join(", "),
                if components.is_empty() {
                    "<empty>".to_string()
                } else {
                    components.join(", ")
                }
            ),
        ));
    }
    Ok(())
}

fn active_reactions(components: &[String]) -> Result<Vec<ActiveReaction>> {
    let present: HashMap<&str, usize> = components
        .iter()
        .enumerate()
        .map(|(i, name)| (name.as_str(), i))
        .collect();
    let mut out = Vec::new();
    for row in reactions(ReactionDataSource::Standard)? {
        if !row.use_reaction {
            continue;
        }
        let species = stoichiometry(&row.name)?;
        if species.is_empty() {
            continue;
        }
        if !crate::reference_potentials::side_is_present(&species, &present, true)
            && !crate::reference_potentials::side_is_present(&species, &present, false)
        {
            continue;
        }
        out.push(ActiveReaction { row, species });
    }
    Ok(out)
}

/// Closed MDEA/CO2/water aqueous speciation.
///
/// # Errors
/// * [`AzothError::InvalidInput`] for a slate other than the supported eight components, a
///   shape disagreement, or a non-positive or non-finite amount.
/// * [`AzothError::PropertyUnavailable`] when the chemical equilibrium does not meet the
///   residual and balance thresholds, or when the H3O+ activity leaves the activity-pH
///   branch.
/// * [`AzothError::OutOfRange`] from the declared `T` and `P` bounds.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn amine_electrolyte_speciation(
    components: &[String],
    moles: &[f64],
    T: ThermodynamicTemperature,
    P: Pressure,
) -> Result<AmineElectrolyteSpeciationResult> {
    let spec = &crate::model_gen::AMINE_ELECTROLYTE_SPECIATION_SPEC;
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

    validate_slate(components)?;
    if moles.len() != components.len() {
        return Err(AzothError::invalid_input(
            "moles",
            format!(
                "{} component(s) and {} mole amount(s)",
                components.len(),
                moles.len()
            ),
        ));
    }
    for (index, amount) in moles.iter().enumerate() {
        if !amount.is_finite() || *amount <= 0.0 {
            return Err(AzothError::invalid_input(
                "moles",
                format!(
                    "amount {index} ({}) is {amount}; every species starts positive and finite",
                    components[index]
                ),
            ));
        }
    }

    let context = ElectrolyteContext::new(components, T, P)?;
    warnings.extend(context.preflight_warnings.iter().cloned());
    let (current, diagnostics, iterations, last_warnings) = context.solve_certified(moles)?;
    let ph = context.activity_ph(&diagnostics.x, &diagnostics.ln_gamma)?;
    let activity_coefficients = diagnostics.ln_gamma.iter().map(|ln| ln.exp()).collect();
    warnings.extend(last_warnings);
    Ok(AmineElectrolyteSpeciationResult {
        amounts: current,
        mole_fractions: diagnostics.x,
        activity_coefficients,
        ph,
        net_charge_moles: diagnostics.net_charge_moles,
        max_element_residual: diagnostics.max_element_residual,
        max_reaction_log_residual: diagnostics.max_reaction_log_residual,
        iterations,
        warnings,
    })
}
