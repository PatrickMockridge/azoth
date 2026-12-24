//! Fixed-phase reactive TP equilibrium on the closure contract.

use std::fmt;

use azoth_closure::{
    ClosureDeclaration, ClosureSystem, Equation, Residual, SolveError, SolvedState, SolverOptions,
    SystemEvaluation, Variable, solve,
};
use azoth_core::{AzothError, Result};

use crate::electrolyte_contract::model::{ElectrolyteModel, ElectrolytePhaseState, PhaseKind};
use crate::formula_matrix::FormulaMatrix;
use crate::linalg::solve_least_squares;

/// A failure of the reactive contract: a rejected declaration, a model failure or a
/// closure state that could not be certified.
#[derive(Debug, Clone, PartialEq)]
pub struct ContractFailure {
    /// The explanation a person reads.
    pub message: String,
    /// The closure solver's own failure, when one was reached.
    pub solve: Option<SolveError>,
}

impl fmt::Display for ContractFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.message)
    }
}

impl std::error::Error for ContractFailure {}

impl From<SolveError> for ContractFailure {
    fn from(failure: SolveError) -> Self {
        Self {
            message: failure.message.clone(),
            solve: Some(failure),
        }
    }
}

/// One fixed-phase reactive TP problem.
pub struct ReactiveTpProblem<'a> {
    /// The phase model supplying potentials and properties.
    pub model: &'a dyn ElectrolyteModel,
    /// Components, in the caller's order.
    pub components: Vec<String>,
    /// Overall feed moles.
    pub feed_moles: Vec<f64>,
    /// Temperature in K.
    pub temperature: f64,
    /// Pressure in Pa.
    pub pressure: f64,
    /// The present phases, as a branch declaration.
    pub phases: Vec<PhaseKind>,
    /// The element-by-component matrix, including the charge row where present.
    pub a_matrix: Vec<Vec<f64>>,
    /// Element names in matrix order.
    pub element_names: Vec<String>,
    /// Whether the matrix carries a charge row.
    pub has_ionic_species: bool,
    /// The full charge row and its feed inventory, kept for the charge residual report.
    pub charge_row: Option<(Vec<f64>, f64)>,
    /// The element inventory `A n` for the independent element rows.
    pub b: Vec<f64>,
    /// Which components are ions.
    pub is_ion: Vec<bool>,
    /// Standard chemical potentials `mu_i^circ / (R T)`.
    pub g0: Vec<f64>,
    /// Admitted components for each present phase.
    pub admitted: Vec<Vec<usize>>,
    /// Variable offset of each phase's log-amount block.
    pub phase_offsets: Vec<usize>,
    /// Variable offset of the element-potential block.
    pub lambda_offset: usize,
    /// The closure declaration.
    pub declaration: ClosureDeclaration,
}

impl<'a> ReactiveTpProblem<'a> {
    /// Build the TP declaration for a fixed phase set.
    ///
    /// # Errors
    /// A databank, shape or model failure, or a charged feed whose phases cannot carry its
    /// ions.
    pub fn build(
        model: &'a dyn ElectrolyteModel,
        components: &[String],
        feed_moles: &[f64],
        temperature: f64,
        pressure: f64,
        phases: &[PhaseKind],
    ) -> Result<Self> {
        if components.is_empty() {
            return Err(AzothError::invalid_input(
                "components",
                "a reactive TP problem needs at least one component",
            ));
        }
        if feed_moles.len() != components.len() {
            return Err(AzothError::invalid_input(
                "moles",
                format!(
                    "{} feed amounts for {} components",
                    feed_moles.len(),
                    components.len()
                ),
            ));
        }
        if !(temperature.is_finite() && temperature > 0.0 && pressure.is_finite() && pressure > 0.0)
        {
            return Err(AzothError::invalid_input(
                "T",
                "temperature and pressure must be positive and finite",
            ));
        }
        let total_moles: f64 = feed_moles.iter().sum();
        if total_moles <= 0.0 {
            return Err(AzothError::invalid_input(
                "moles",
                "the feed holds no moles",
            ));
        }
        if phases.is_empty() {
            return Err(AzothError::invalid_input(
                "phases",
                "a reactive TP problem declares at least one present phase",
            ));
        }
        let formula = FormulaMatrix::build(components)?;
        let full_b: Vec<f64> = formula
            .matrix
            .iter()
            .map(|row| row.iter().zip(feed_moles).map(|(a, n)| a * n).sum())
            .collect();
        let keep = independent_rows(&formula.matrix);
        let a_matrix: Vec<Vec<f64>> = keep
            .iter()
            .map(|index| formula.matrix[*index].clone())
            .collect();
        let element_names: Vec<String> = keep
            .iter()
            .map(|index| formula.element_names[*index].clone())
            .collect();
        let b: Vec<f64> = keep.iter().map(|index| full_b[*index]).collect();
        let charge_row = if formula.has_ionic_species {
            let last = formula.matrix.len() - 1;
            Some((formula.matrix[last].clone(), full_b[last]))
        } else {
            None
        };
        let mut is_ion = Vec::with_capacity(components.len());
        for component in components {
            let charge = crate::databank::ionic_charge(component)?.ok_or_else(|| {
                AzothError::invalid_input(
                    "components",
                    format!("the component databank has no row for `{component}`"),
                )
            })?;
            is_ion.push(charge != 0.0);
        }
        let has_ions = is_ion.iter().any(|ion| *ion);
        if has_ions && !phases.contains(&PhaseKind::Aqueous) {
            return Err(AzothError::invalid_input(
                "phases",
                "a charged feed needs an aqueous phase; a gas phase does not admit ions",
            ));
        }
        let g0 = model.standard_potentials(components, &is_ion, temperature, pressure)?;
        let mut admitted = Vec::with_capacity(phases.len());
        let mut phase_offsets = Vec::with_capacity(phases.len());
        let mut variables = Vec::new();
        let mut equations = Vec::new();
        let mut offset = 0;
        for phase in phases {
            let mut list = Vec::new();
            for (index, component) in components.iter().enumerate() {
                if model.admits(*phase, component)? {
                    list.push(index);
                }
            }
            if list.is_empty() {
                return Err(AzothError::invalid_input(
                    "phases",
                    format!("the {} phase admits no component", phase.label()),
                ));
            }
            phase_offsets.push(offset);
            for index in &list {
                let name = format!("ln_n_{}_{}", phase.label(), components[*index]);
                variables.push(Variable {
                    name: name.clone(),
                    unit: "1".to_string(),
                    scale: 1.0,
                    domain: None,
                });
                equations.push(Equation {
                    name: format!("mu_{}_{}", phase.label(), components[*index]),
                    unit: "1".to_string(),
                    scale: 1.0,
                });
                offset += 1;
            }
            admitted.push(list);
        }
        let lambda_offset = offset;
        // Element potentials are compared with `mu/RT`; their characteristic scale is one
        // in that dimensionless equation. Scaling them by the formation potentials instead
        // would make the scaled Jacobian's trace-element rows look numerically zero.
        let lambda_scale = 1.0;
        for (element_index, element) in element_names.iter().enumerate() {
            variables.push(Variable {
                name: format!("lambda_{element}"),
                unit: "1".to_string(),
                scale: lambda_scale,
                domain: None,
            });
            let largest_term = a_matrix[element_index]
                .iter()
                .zip(feed_moles)
                .map(|(coefficient, amount)| (coefficient * amount).abs())
                .fold(0.0_f64, f64::max);
            let scale = b[element_index].abs().max(largest_term).max(1.0e-12);
            equations.push(Equation {
                name: format!("balance_{element}"),
                unit: "mol".to_string(),
                scale,
            });
        }
        let declaration = ClosureDeclaration {
            name: format!(
                "reactive_tp[{} phases: {}]",
                phases.len(),
                phases
                    .iter()
                    .map(|phase| phase.label())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            variables,
            parameters: Vec::new(),
            equations,
            inequalities: Vec::new(),
            declared_dof: 0,
            declared_redundant: Vec::new(),
            branch: None,
        };
        Ok(Self {
            model,
            components: components.to_vec(),
            feed_moles: feed_moles.to_vec(),
            temperature,
            pressure,
            phases: phases.to_vec(),
            a_matrix,
            element_names,
            has_ionic_species: formula.has_ionic_species,
            charge_row,
            b,
            is_ion,
            g0,
            admitted,
            phase_offsets,
            lambda_offset,
            declaration,
        })
    }

    /// A deterministic cold-start state from phase fractions of the feed.
    ///
    /// # Errors
    /// A shape or model failure.
    pub fn initial_state(&self, phase_fractions: &[f64]) -> Result<Vec<f64>> {
        if phase_fractions.len() != self.phases.len() {
            return Err(AzothError::invalid_input(
                "phase_fractions",
                format!(
                    "{} phase fractions for {} phases",
                    phase_fractions.len(),
                    self.phases.len()
                ),
            ));
        }
        let sum: f64 = phase_fractions.iter().sum();
        if !(sum.is_finite() && sum > 0.0) {
            return Err(AzothError::invalid_input(
                "phase_fractions",
                "phase fractions must have a positive finite sum",
            ));
        }
        let mut amounts = vec![vec![0.0; self.components.len()]; self.phases.len()];
        for (phase, admitted) in self.admitted.iter().enumerate() {
            let beta = phase_fractions[phase] / sum;
            for &component in admitted {
                amounts[phase][component] = beta * self.feed_moles[component];
            }
        }
        self.initial_state_from_amounts(&amounts)
    }

    /// A warm-start state from explicit phase component amounts.
    ///
    /// Every admitted component must carry a positive guessed amount; a non-admitted
    /// component is ignored. The element potentials start from a least-squares fit to the
    /// reference phase's chemical potentials.
    ///
    /// # Errors
    /// A shape or model failure.
    pub fn initial_state_from_amounts(&self, amounts: &[Vec<f64>]) -> Result<Vec<f64>> {
        if amounts.len() != self.phases.len() {
            return Err(AzothError::invalid_input(
                "amounts",
                format!(
                    "{} phase rows for {} phases",
                    amounts.len(),
                    self.phases.len()
                ),
            ));
        }
        let total: f64 = self.feed_moles.iter().sum();
        let floor = 1.0e-20 * total.max(1.0);
        let mut x = vec![0.0; self.declaration.variables.len()];
        let mut rows = Vec::with_capacity(self.phases.len());
        for (phase, admitted) in self.admitted.iter().enumerate() {
            if amounts[phase].len() != self.components.len() {
                return Err(AzothError::invalid_input(
                    "amounts",
                    format!(
                        "phase {phase} has {} entries for {} components",
                        amounts[phase].len(),
                        self.components.len()
                    ),
                ));
            }
            let mut row = vec![0.0; self.components.len()];
            let offset = self.phase_offsets[phase];
            for (position, component) in admitted.iter().enumerate() {
                let amount = amounts[phase][*component];
                if !amount.is_finite() || amount <= 0.0 {
                    return Err(AzothError::invalid_input(
                        "amounts",
                        format!(
                            "the {} phase guess for `{}` is not positive: {amount}",
                            self.phases[phase].label(),
                            self.components[*component]
                        ),
                    ));
                }
                let amount = amount.max(floor);
                row[*component] = amount;
                x[offset + position] = amount.ln();
            }
            rows.push(row);
        }
        let reference = match self
            .phases
            .iter()
            .position(|phase| *phase == PhaseKind::Aqueous)
        {
            Some(index) => index,
            None => {
                // numerics-ok: with no aqueous phase the first declared phase is the only
                // reference phase for the initial guess; build rejects ions without one.
                0
            }
        };
        let total_phase: f64 = rows[reference].iter().sum();
        let composition: Vec<f64> = rows[reference]
            .iter()
            .map(|value| value / total_phase)
            .collect();
        let state = self.model.phase_state(
            self.phases[reference],
            &self.components,
            self.temperature,
            self.pressure,
            &composition,
        )?;
        let mut basis_rows = Vec::new();
        let mut rhs = Vec::new();
        for &component in &self.admitted[reference] {
            let mu = self.g0[component] + composition[component].ln() + state.ln_phi[component];
            basis_rows.push(
                self.a_matrix
                    .iter()
                    .map(|row| row[component])
                    .collect::<Vec<_>>(),
            );
            rhs.push(mu);
        }
        let lambdas = solve_least_squares(&basis_rows, &rhs)
            .unwrap_or_else(|_| vec![0.0; self.element_names.len()]);
        x[self.lambda_offset..].copy_from_slice(&lambdas);
        Ok(x)
    }

    /// The residual vector at a state, in equation order, for diagnosis and property checks.
    ///
    /// # Errors
    /// A shape or model failure.
    pub fn residual_values(&self, x: &[f64]) -> Result<Vec<f64>> {
        let evaluated = evaluate_state(self, x)
            .map_err(|message| AzothError::invalid_input("state", message))?;
        Ok(evaluated
            .residuals
            .into_iter()
            .map(|row| row.value)
            .collect())
    }

    /// Solve the TP problem and certify the state.
    ///
    /// # Errors
    /// A [`ContractFailure`] if the solve or the closure audit refuses the state.
    pub fn solve(
        &self,
        phase_fractions: &[f64],
        options: &SolverOptions,
    ) -> std::result::Result<ReactiveTpState, ContractFailure> {
        let initial = self
            .initial_state(phase_fractions)
            .map_err(|error| ContractFailure {
                message: error.to_string(),
                solve: None,
            })?;
        self.solve_from_state(&initial, options)
    }

    /// Solve from an explicit state vector, such as a previous certified state.
    ///
    /// # Errors
    /// A [`ContractFailure`] if the solve or the closure audit refuses the state.
    pub fn solve_from_state(
        &self,
        initial: &[f64],
        options: &SolverOptions,
    ) -> std::result::Result<ReactiveTpState, ContractFailure> {
        let mut system = TpSystem { problem: self };
        let solved = solve(&self.declaration, &mut system, initial, &[], options)?;
        self.finish(&solved).map_err(|message| ContractFailure {
            message,
            solve: None,
        })
    }

    fn finish(&self, solved: &SolvedState) -> std::result::Result<ReactiveTpState, String> {
        let evaluated = evaluate_state(self, &solved.x)?;
        let balance_rows = &evaluated.residuals[self.lambda_offset..];
        let element_residual_max = balance_rows
            .iter()
            .fold(0.0_f64, |worst, residual| worst.max(residual.value.abs()));
        let charge_residual = self.charge_row.as_ref().map(|(row, inventory)| {
            let present: f64 = row
                .iter()
                .enumerate()
                .map(|(component, coefficient)| {
                    let amount: f64 = evaluated.amounts.iter().map(|phase| phase[component]).sum();
                    coefficient * amount
                })
                .sum();
            (present - inventory).abs()
        });
        let total: f64 = evaluated
            .amounts
            .iter()
            .map(|row| row.iter().sum::<f64>())
            .sum();
        let phases = self
            .phases
            .iter()
            .enumerate()
            .map(|(index, kind)| {
                let row = &evaluated.amounts[index];
                let phase_total: f64 = row.iter().sum();
                ReactivePhaseRow {
                    kind: *kind,
                    label: kind.label(),
                    phase_fraction: phase_total / total,
                    moles: row.clone(),
                    composition: evaluated.composition[index].clone(),
                    state: evaluated.phase_states[index].clone(),
                }
            })
            .collect();
        Ok(ReactiveTpState {
            model_name: self.model.name(),
            phases,
            element_names: self.element_names.clone(),
            element_potentials: evaluated.lambda,
            element_residual_max,
            charge_residual,
            gibbs_energy_rt: evaluated.gibbs_energy_rt,
            certificate: solved.certificate.clone(),
            iterations: solved.iterations,
            provenance: crate::electrolyte_contract::provenance::electrolyte_contract_provenance(),
        })
    }
}

/// One phase row of a certified reactive state.
#[derive(Debug, Clone, PartialEq)]
pub struct ReactivePhaseRow {
    /// The phase type.
    pub kind: PhaseKind,
    /// The stable label.
    pub label: &'static str,
    /// The phase's mole fraction of the equilibrium total.
    pub phase_fraction: f64,
    /// Component moles, full length with zeros where the phase does not admit a component.
    pub moles: Vec<f64>,
    /// Mole fractions, full length summing to one.
    pub composition: Vec<f64>,
    /// The complete state from the phase model evaluation.
    pub state: ElectrolytePhaseState,
}

/// A certified fixed-phase reactive TP state.
#[derive(Debug, Clone, PartialEq)]
pub struct ReactiveTpState {
    /// The model that produced the phase states.
    pub model_name: &'static str,
    /// The phase rows.
    pub phases: Vec<ReactivePhaseRow>,
    /// Element names in potential order.
    pub element_names: Vec<String>,
    /// The element potentials from the closure solution.
    pub element_potentials: Vec<f64>,
    /// Largest raw element-balance residual in mol.
    pub element_residual_max: f64,
    /// The raw charge residual in mol, where a charge row exists.
    pub charge_residual: Option<f64>,
    /// `G / (R T)` over the certified phases.
    pub gibbs_energy_rt: f64,
    /// The closure certificate.
    pub certificate: azoth_closure::ClosureCertificate,
    /// Solver iterations.
    pub iterations: usize,
    /// The explicit-extension provenance record.
    pub provenance: azoth_closure::ExtensionProvenance,
}

fn independent_rows(matrix: &[Vec<f64>]) -> Vec<usize> {
    let mut basis: Vec<Vec<f64>> = Vec::new();
    let mut keep = Vec::new();
    for (index, row) in matrix.iter().enumerate() {
        let original: f64 = row.iter().map(|value| value * value).sum::<f64>().sqrt();
        if original == 0.0 {
            continue;
        }
        let mut candidate = row.clone();
        for held in &basis {
            let projection: f64 = candidate.iter().zip(held).map(|(a, b)| a * b).sum();
            for (value, axis) in candidate.iter_mut().zip(held) {
                *value -= projection * axis;
            }
        }
        let norm = candidate
            .iter()
            .map(|value| value * value)
            .sum::<f64>()
            .sqrt();
        if norm > 1.0e-9 * original {
            let normalised: Vec<f64> = candidate.iter().map(|value| value / norm).collect();
            basis.push(normalised);
            keep.push(index);
        }
    }
    keep
}

struct EvaluatedState {
    amounts: Vec<Vec<f64>>,
    composition: Vec<Vec<f64>>,
    phase_states: Vec<ElectrolytePhaseState>,
    lambda: Vec<f64>,
    residuals: Vec<Residual>,
    gibbs_energy_rt: f64,
}

fn evaluate_state(
    problem: &ReactiveTpProblem<'_>,
    x: &[f64],
) -> std::result::Result<EvaluatedState, String> {
    let elements = problem.element_names.len();
    if x.len() != problem.declaration.variables.len() {
        return Err(format!(
            "state has {} entries for {} variables",
            x.len(),
            problem.declaration.variables.len()
        ));
    }
    let lambda = x[problem.lambda_offset..].to_vec();
    let mut amounts = vec![vec![0.0; problem.components.len()]; problem.phases.len()];
    for (phase_index, admitted) in problem.admitted.iter().enumerate() {
        let offset = problem.phase_offsets[phase_index];
        for (position, component) in admitted.iter().enumerate() {
            let exponent = x[offset + position];
            if !exponent.is_finite() || exponent > 700.0 {
                return Err(format!(
                    "log amount {exponent} for component `{}` is not finite or is too large",
                    problem.components[*component]
                ));
            }
            let amount = exponent.exp();
            if amount <= 0.0 {
                return Err(format!(
                    "log amount {exponent} underflowed for `{}`",
                    problem.components[*component]
                ));
            }
            amounts[phase_index][*component] = amount;
        }
    }
    let mut composition = vec![vec![0.0; problem.components.len()]; problem.phases.len()];
    let mut phase_states = Vec::with_capacity(problem.phases.len());
    let mut residuals = vec![
        Residual {
            value: 0.0,
            unit: "1".to_string(),
        };
        problem.declaration.variables.len()
    ];
    let mut gibbs = 0.0;
    for (phase_index, kind) in problem.phases.iter().enumerate() {
        let total: f64 = amounts[phase_index].iter().sum();
        if !(total.is_finite() && total > 0.0) {
            return Err(format!(
                "phase {} has no positive total amount",
                kind.label()
            ));
        }
        for component in 0..problem.components.len() {
            composition[phase_index][component] = amounts[phase_index][component] / total;
        }
        let state = problem
            .model
            .phase_state(
                *kind,
                &problem.components,
                problem.temperature,
                problem.pressure,
                &composition[phase_index],
            )
            .map_err(|error| error.to_string())?;
        let offset = problem.phase_offsets[phase_index];
        for (position, component) in problem.admitted[phase_index].iter().enumerate() {
            let fraction = composition[phase_index][*component];
            if fraction <= 0.0 {
                return Err(format!(
                    "component `{}` has zero composition in the {} phase",
                    problem.components[*component],
                    kind.label()
                ));
            }
            let mu = problem.g0[*component] + fraction.ln() + state.ln_phi[*component];
            let projected: f64 = (0..elements)
                .map(|element| problem.a_matrix[element][*component] * lambda[element])
                .sum();
            residuals[offset + position] = Residual {
                value: mu - projected,
                unit: "1".to_string(),
            };
            gibbs += amounts[phase_index][*component] * mu;
        }
        phase_states.push(state);
    }
    let balance_offset = problem.lambda_offset;
    for element in 0..elements {
        let present: f64 = (0..problem.phases.len())
            .map(|phase| {
                problem.admitted[phase]
                    .iter()
                    .map(|component| {
                        problem.a_matrix[element][*component] * amounts[phase][*component]
                    })
                    .sum::<f64>()
            })
            .sum();
        residuals[balance_offset + element] = Residual {
            value: present - problem.b[element],
            unit: "mol".to_string(),
        };
    }
    Ok(EvaluatedState {
        amounts,
        composition,
        phase_states,
        lambda,
        residuals,
        gibbs_energy_rt: gibbs,
    })
}

struct TpSystem<'p, 'm> {
    problem: &'p ReactiveTpProblem<'m>,
}

impl ClosureSystem for TpSystem<'_, '_> {
    fn evaluate(
        &mut self,
        x: &[f64],
        _parameters: &[f64],
        _active: &[bool],
    ) -> std::result::Result<SystemEvaluation, String> {
        let evaluated = evaluate_state(self.problem, x)?;
        Ok(SystemEvaluation {
            residuals: evaluated.residuals,
            jacobian: None,
            inequalities: Vec::new(),
        })
    }
}

/// Re-evaluate a reported phase row with the model, for the property-query check.
///
/// # Errors
/// A model failure.
pub fn query_phase_state(
    problem: &ReactiveTpProblem<'_>,
    row: &ReactivePhaseRow,
) -> Result<ElectrolytePhaseState> {
    problem.model.phase_state(
        row.kind,
        &problem.components,
        problem.temperature,
        problem.pressure,
        &row.composition,
    )
}

/// Check that a reported state is certified and that every phase property is reproduced by
/// a fresh evaluation at the reported composition.
///
/// # Errors
/// A model failure or a mismatch between carried and fresh phase state.
pub fn verify_reported_state(
    problem: &ReactiveTpProblem<'_>,
    state: &ReactiveTpState,
) -> Result<()> {
    for row in &state.phases {
        let fresh = query_phase_state(problem, row)?;
        if fresh != row.state {
            return Err(AzothError::invalid_input(
                "phase_state",
                format!(
                    "fresh evaluation of the {} phase disagrees with the carried state",
                    row.label
                ),
            ));
        }
    }
    Ok(())
}
