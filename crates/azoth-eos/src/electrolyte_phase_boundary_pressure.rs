//! `eos.electrolyte_phase_boundary_pressure` - NeqSim's electrolyte phase boundary, bisected
//! on pressure.
//!
//! NeqSim's `ElectrolytePhaseBoundaryFlash`, reached through
//! `ThermodynamicOperations.electrolytePhaseBoundaryPressureFlash()`. Spec:
//! `specs/models/eos/electrolyte_phase_boundary_pressure.toml`. Oracle:
//! `validation/neqsim/captures/electrolyte_phase_boundary_probe.tsv`.
//!
//! The class is a bisection over a caller's bracket and the seven diagnostics it validates
//! before returning; the physics beneath is `ThermodynamicOperations.TPflash()`. A
//! `SystemPitzer` reaches `TPHybridEosGeFlash`, which this tree carries as
//! [`crate::hybrid_eos_ge_flash`], so an evaluation is one call to that flash at the
//! bracket's value. The class's warm-endpoint retry and its eight-step continuation are the
//! fallback path around a failed flash; this model evaluates cold, and the capture's
//! `iterations + 2` count is the measurement that neither fired on the recorded state.
//!
//! **The result's rows do not label themselves.** The flash drops the roles a feed does not
//! support, so a two-row answer may be gas-oil, gas-aqueous or oil-aqueous; the roles come
//! back from the same call as the split.
//!
//! **The class's log-fugacity residual is not the flash's.** The class reports the
//! max-minus-min spread over the material roles (skipping `z` or `x` at or below `1e-20`);
//! the flash reports its first phase against each (skipping `x` at or below `1e-30`). Both
//! are computed, the first for the result and the second for the acceptance gate.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, Warning, apply_checks};

use crate::Cubic;
use crate::hybrid_eos_ge_flash::{ROLE_ORDER, hybrid_eos_ge_flash_with_roles};
use crate::model_gen;
use crate::results::ElectrolytePhaseBoundaryPressureResult;

/// A target phase, one of the hybrid flash's three roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPhase {
    /// The EoS gas role.
    Gas,
    /// The EoS oil role.
    Oil,
    /// The GE aqueous role.
    Aqueous,
}

impl BoundaryPhase {
    /// The spec's spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gas => "gas",
            Self::Oil => "oil",
            Self::Aqueous => "aqueous",
        }
    }

    /// The role index in the flash's `[gas, oil, aqueous]` order.
    #[must_use]
    const fn role_index(self) -> usize {
        match self {
            Self::Gas => 0,
            Self::Oil => 1,
            Self::Aqueous => 2,
        }
    }

    /// The class's `PhaseType` name, which is what its topology and result carry.
    #[must_use]
    fn label(self) -> String {
        ROLE_ORDER[self.role_index()].to_ascii_uppercase()
    }
}

impl std::str::FromStr for BoundaryPhase {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "gas" => Ok(Self::Gas),
            "oil" => Ok(Self::Oil),
            "aqueous" => Ok(Self::Aqueous),
            other => Err(format!(
                "`{other}` is not one of the boundary's three target phases: gas, oil or aqueous"
            )),
        }
    }
}

/// A phase counts as present when its fraction exceeds this, `MATERIAL_PHASE_FRACTION`.
const MATERIAL_PHASE_FRACTION: f64 = 1.0e-10;

/// The `z` or `x` below which the class's log-fugacity diagnostic ignores a component,
/// `COMPONENT_TRACE`.
const COMPONENT_TRACE: f64 = 1.0e-20;

/// The retained-state material-balance gate, `MATERIAL_BALANCE_TOLERANCE`.
const MATERIAL_BALANCE_TOLERANCE: f64 = 1.0e-7;

/// The retained-state normalization gate, `NORMALIZATION_TOLERANCE`.
const NORMALIZATION_TOLERANCE: f64 = 1.0e-10;

/// The retained-state electroneutrality gate, `CHARGE_TOLERANCE_MOLAL`, in mol/kg.
const CHARGE_TOLERANCE_MOLAL: f64 = 1.0e-8;

/// The retained-state ion-confinement gate, `ION_LEAKAGE_TOLERANCE`.
const ION_LEAKAGE_TOLERANCE: f64 = 1.0e-30;

/// The retained-state log-fugacity gate, `LOG_FUGACITY_TOLERANCE`.
const LOG_FUGACITY_TOLERANCE: f64 = 1.0e-5;

/// The hybrid TPflash's own normalization gate, `HYBRID_NORMALIZATION_TOLERANCE`.
const FLASH_NORMALIZATION_TOLERANCE: f64 = 1.0e-8;

/// One evaluated bracket point, with the rows' roles.
struct Evaluation {
    value: f64,
    present: bool,
    topology: String,
    roles: Vec<usize>,
    fractions: Vec<f64>,
    composition: Vec<Vec<f64>>,
    ln_phi: Vec<Vec<f64>>,
    warnings: Vec<Warning>,
}

/// One flash, its acceptance gate, and its classification.
fn evaluate(
    names: &[&str],
    moles: &[f64],
    t: f64,
    pressure: f64,
    target: BoundaryPhase,
) -> Result<Evaluation> {
    let (flash, roles) = hybrid_eos_ge_flash_with_roles(names, Cubic::Srk, t, pressure, moles)?;
    let normalization = normalization_residual(&flash.phase_fractions, &flash.x);
    if !normalization.is_finite() || normalization > FLASH_NORMALIZATION_TOLERANCE {
        return Err(AzothError::SolverNotConverged {
            iterations: 1,
            residual: normalization,
            tolerance: FLASH_NORMALIZATION_TOLERANCE,
        });
    }
    if !flash.max_material_balance_residual.is_finite()
        || flash.max_material_balance_residual > MATERIAL_BALANCE_TOLERANCE
    {
        return Err(AzothError::SolverNotConverged {
            iterations: 1,
            residual: flash.max_material_balance_residual,
            tolerance: MATERIAL_BALANCE_TOLERANCE,
        });
    }
    if !flash.max_log_fugacity_residual.is_finite()
        || flash.max_log_fugacity_residual > LOG_FUGACITY_TOLERANCE
    {
        return Err(AzothError::SolverNotConverged {
            iterations: 1,
            residual: flash.max_log_fugacity_residual,
            tolerance: LOG_FUGACITY_TOLERANCE,
        });
    }

    let present_roles: Vec<usize> = roles
        .iter()
        .zip(&flash.phase_fractions)
        .filter(|(_, fraction)| **fraction > MATERIAL_PHASE_FRACTION)
        .map(|(&role, _)| role)
        .collect();
    let present = present_roles.contains(&target.role_index());
    let topology = topology_string(&present_roles);

    Ok(Evaluation {
        value: pressure,
        present,
        topology,
        roles,
        fractions: flash.phase_fractions,
        composition: flash.x,
        ln_phi: flash.ln_phi,
        warnings: flash.warnings,
    })
}

/// The class's `topology()`: the present roles' labels, sorted, in `List.toString()` form.
fn topology_string(present_roles: &[usize]) -> String {
    let mut labels: Vec<String> = present_roles
        .iter()
        .map(|&role| ROLE_ORDER[role].to_ascii_uppercase())
        .collect();
    labels.sort_unstable();
    format!("[{}]", labels.join(", "))
}

/// The class's phase normalization residual: the worst `|1 - sum x|`, raised to `|1 - sum beta|`.
fn normalization_residual(fractions: &[f64], composition: &[Vec<f64>]) -> f64 {
    let mut residual: f64 = 0.0;
    let mut beta_sum = 0.0;
    for (fraction, row) in fractions.iter().zip(composition) {
        let sum: f64 = row.iter().sum();
        residual = residual.max((1.0 - sum).abs());
        beta_sum += fraction;
    }
    residual.max((1.0 - beta_sum).abs())
}

/// The class's diagnostics at the retained endpoint.
struct Diagnostics {
    material: f64,
    normalization: f64,
    charge: f64,
    leakage: f64,
    log_fugacity: f64,
}

fn diagnostics(
    evaluation: &Evaluation,
    z: &[f64],
    ion: &[bool],
    charge: &[f64],
    molar_mass: &[f64],
) -> Result<Diagnostics> {
    let components = z.len();
    let mut material: f64 = 0.0;
    for (component, overall) in z.iter().enumerate() {
        let mut recovered = 0.0;
        for (row, _) in evaluation.roles.iter().enumerate() {
            recovered += evaluation.fractions[row] * evaluation.composition[row][component];
        }
        material = material.max((*overall - recovered).abs());
    }

    let normalization = normalization_residual(&evaluation.fractions, &evaluation.composition);

    let mut log_fugacity: f64 = 0.0;
    for component in 0..components {
        if ion[component] || charge[component] != 0.0 || z[component] <= COMPONENT_TRACE {
            continue;
        }
        let mut minimum = f64::INFINITY;
        let mut maximum = f64::NEG_INFINITY;
        let mut material_phases = 0;
        for (row, _) in evaluation.roles.iter().enumerate() {
            let x = evaluation.composition[row][component];
            let ln_phi = evaluation.ln_phi[row][component];
            if evaluation.fractions[row] > MATERIAL_PHASE_FRACTION
                && x > COMPONENT_TRACE
                && ln_phi.is_finite()
            {
                let value = x.ln() + ln_phi;
                if value.is_finite() {
                    minimum = minimum.min(value);
                    maximum = maximum.max(value);
                    material_phases += 1;
                }
            }
        }
        if material_phases > 1 {
            log_fugacity = log_fugacity.max(maximum - minimum);
        }
    }

    let mut aqueous_charge = 0.0;
    let mut leakage: f64 = 0.0;
    for (row, &role) in evaluation.roles.iter().enumerate() {
        let mean_molar_mass = mean_molar_mass(&evaluation.composition[row], molar_mass)?;
        for component in 0..components {
            if !ion[component] && charge[component] == 0.0 {
                continue;
            }
            if role == BoundaryPhase::Aqueous.role_index() {
                aqueous_charge +=
                    evaluation.composition[row][component] / mean_molar_mass * charge[component];
            } else {
                leakage = leakage.max(evaluation.composition[row][component]);
            }
        }
    }

    Ok(Diagnostics {
        material,
        normalization,
        charge: aqueous_charge,
        leakage,
        log_fugacity,
    })
}

/// The phase's mean molar mass, `sum_j x_j M_j`, which is what `Component.getMolality`
/// divides by.
fn mean_molar_mass(composition: &[f64], molar_mass: &[f64]) -> Result<f64> {
    let mut mean = 0.0;
    for (x, mass) in composition.iter().zip(molar_mass) {
        mean += x * mass;
    }
    if !mean.is_finite() || mean <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!("the phase's mean molar mass is {mean}, which has no molality"),
        ));
    }
    Ok(mean)
}

/// The retained-state gates, each the class's own.
fn validate(diagnostics: &Diagnostics) -> Result<()> {
    if !diagnostics.material.is_finite() || diagnostics.material > MATERIAL_BALANCE_TOLERANCE {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: diagnostics.material,
            tolerance: MATERIAL_BALANCE_TOLERANCE,
        });
    }
    if !diagnostics.normalization.is_finite() || diagnostics.normalization > NORMALIZATION_TOLERANCE
    {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: diagnostics.normalization,
            tolerance: NORMALIZATION_TOLERANCE,
        });
    }
    if !diagnostics.charge.is_finite() || diagnostics.charge.abs() > CHARGE_TOLERANCE_MOLAL {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: diagnostics.charge,
            tolerance: CHARGE_TOLERANCE_MOLAL,
        });
    }
    if !diagnostics.leakage.is_finite() || diagnostics.leakage > ION_LEAKAGE_TOLERANCE {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: diagnostics.leakage,
            tolerance: ION_LEAKAGE_TOLERANCE,
        });
    }
    if !diagnostics.log_fugacity.is_finite() || diagnostics.log_fugacity > LOG_FUGACITY_TOLERANCE {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: diagnostics.log_fugacity,
            tolerance: LOG_FUGACITY_TOLERANCE,
        });
    }
    Ok(())
}

/// The electrolyte phase boundary, bisected on pressure.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the feed, the bracket or the target phase is not a
///   state the class accepts.
/// * [`AzothError::SolverNotConverged`] if an evaluation fails the hybrid flash's
///   acceptance gate, the bracket does not close, or the retained state fails a diagnostic.
// The class's own parameter set: the feed, the fixed state, the target and the caller's
// bracket. Grouping them into a struct would be a second spelling of the spec's inputs.
#[allow(clippy::too_many_arguments)]
pub fn electrolyte_phase_boundary_pressure(
    names: &[&str],
    moles: &[f64],
    t: ThermodynamicTemperature,
    target_phase: BoundaryPhase,
    lower_pressure: Pressure,
    upper_pressure: Pressure,
    tolerance_pressure: Pressure,
    max_iterations: u32,
) -> Result<ElectrolytePhaseBoundaryPressureResult> {
    let spec = &model_gen::ELECTROLYTE_PHASE_BOUNDARY_PRESSURE_SPEC;
    let mut warnings = Vec::new();
    let lower = lower_pressure.value;
    let upper = upper_pressure.value;
    let tolerance = tolerance_pressure.value;
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "lower_pressure" => Some(lower),
            "upper_pressure" => Some(upper),
            "tolerance_pressure" => Some(tolerance),
            _ => None,
        },
        &mut warnings,
    )?;

    if !(lower.is_finite() && upper.is_finite() && lower > 0.0 && upper > lower) {
        return Err(AzothError::invalid_input(
            "upper_pressure",
            "phase-boundary bounds must be finite, positive and ordered",
        ));
    }
    if !tolerance.is_finite() || tolerance <= 0.0 || tolerance >= upper - lower {
        return Err(AzothError::invalid_input(
            "tolerance_pressure",
            "the tolerance must be finite, positive and narrower than the bracket",
        ));
    }
    if max_iterations == 0 {
        return Err(AzothError::invalid_input(
            "max_iterations",
            "the iteration cap must be at least one",
        ));
    }

    let components = names.len();
    if moles.len() != components {
        return Err(AzothError::invalid_input(
            "moles",
            format!(
                "a feed for {components} components has {} entries",
                moles.len()
            ),
        ));
    }
    let total: f64 = moles.iter().sum();
    if !total.is_finite() || total <= 0.0 {
        return Err(AzothError::invalid_input(
            "moles",
            format!("the feed sums to {total}, which is not a mole count"),
        ));
    }
    let z: Vec<f64> = moles.iter().map(|value| value / total).collect();
    let mut ion = Vec::with_capacity(components);
    let mut charge = Vec::with_capacity(components);
    let mut molar_mass = Vec::with_capacity(components);
    for name in names {
        let entry = crate::databank::entry(name, None)?;
        ion.push(entry.class == crate::databank::ION || entry.ionic_charge != 0.0);
        charge.push(entry.ionic_charge);
        molar_mass.push(entry.molar_mass.ok_or_else(|| {
            AzothError::property_unavailable(
                *name,
                "molar mass",
                "the charge diagnostic divides by the phase's mean molar mass",
            )
        })?);
    }

    let mut lower_evaluation = evaluate(names, moles, t.value, lower, target_phase)?;
    let mut upper_evaluation = evaluate(names, moles, t.value, upper, target_phase)?;
    if lower_evaluation.present == upper_evaluation.present {
        return Err(AzothError::invalid_input(
            "upper_pressure",
            format!(
                "bounds do not bracket a {} phase transition: lower={}, upper={}",
                target_phase.label(),
                lower_evaluation.topology,
                upper_evaluation.topology
            ),
        ));
    }

    let mut iterations: u32 = 0;
    while upper_evaluation.value - lower_evaluation.value > tolerance && iterations < max_iterations
    {
        let middle_value = 0.5 * (lower_evaluation.value + upper_evaluation.value);
        let middle = evaluate(names, moles, t.value, middle_value, target_phase)?;
        if middle.present == lower_evaluation.present {
            lower_evaluation = middle;
        } else {
            upper_evaluation = middle;
        }
        iterations += 1;
    }
    let width = upper_evaluation.value - lower_evaluation.value;
    if width > tolerance {
        return Err(AzothError::SolverNotConverged {
            iterations,
            residual: width,
            tolerance,
        });
    }

    let retained = if lower_evaluation.present {
        &lower_evaluation
    } else {
        &upper_evaluation
    };
    let retained_diagnostics = diagnostics(retained, &z, &ion, &charge, &molar_mass)?;
    validate(&retained_diagnostics)?;
    let target_phase_fraction: f64 = retained
        .roles
        .iter()
        .zip(&retained.fractions)
        .filter(|(role, _)| **role == target_phase.role_index())
        .map(|(_, &fraction)| fraction)
        .sum();
    warnings.extend(retained.warnings.iter().cloned());

    Ok(ElectrolytePhaseBoundaryPressureResult {
        lower_bound: lower_evaluation.value,
        upper_bound: upper_evaluation.value,
        boundary_value: 0.5 * (lower_evaluation.value + upper_evaluation.value),
        bracket_width: width,
        target_present_at_lower_bound: lower_evaluation.present,
        target_present_value: retained.value,
        target_phase_fraction,
        target_phase: target_phase.label(),
        iterations,
        flash_evaluations: iterations + 2,
        lower_topology: lower_evaluation.topology,
        upper_topology: upper_evaluation.topology,
        max_material_balance_residual: retained_diagnostics.material,
        max_phase_normalization_residual: retained_diagnostics.normalization,
        aqueous_charge_molality: retained_diagnostics.charge,
        max_ion_mole_fraction_outside_aqueous: retained_diagnostics.leakage,
        max_log_fugacity_residual: retained_diagnostics.log_fugacity,
        max_absolute_element_balance_residual: 0.0,
        max_absolute_reaction_log_residual: 0.0,
        warnings,
    })
}
