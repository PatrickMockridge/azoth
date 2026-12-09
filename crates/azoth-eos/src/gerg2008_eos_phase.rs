//! `eos.gerg2008_eos_phase` - the GERG-2008 phase state with fugacity coefficients.
//!
//! Spec: `specs/models/eos/gerg2008_eos_phase.toml`. The density root is the phase
//! class's (`compressed_phase` selects it), the properties are the equation's, and the
//! fugacity coefficients are the class's composition-perturbation difference of the
//! residual Helmholtz energy at constant molar density.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, meters_per_second,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::gerg2008::{self, MAX_COMPONENTS, Tables};
use crate::model_gen;
use crate::results::Gerg2008EosPhaseResult;

/// The perturbation floor of the class's composition difference, NeqSim's
/// `COMPOSITION_PERTURBATION_FLOOR`.
const COMPOSITION_PERTURBATION_FLOOR: f64 = 1.0e-6;
/// The relative composition perturbation, NeqSim's `RELATIVE_COMPOSITION_PERTURBATION`.
const RELATIVE_COMPOSITION_PERTURBATION: f64 = 1.0e-4;

/// The GERG-2008 phase state of a mixture, at the requested density root.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
/// * [`AzothError::InvalidInput`] if a name is not a GERG-2008 component, `ammonia` is
///   named on the standard or hydrogen set, the fractions do not match the names in
///   length or do not sum to one, or an enum input is not one of its values.
/// * [`AzothError::SolverNotConverged`] if the liquid root has no mechanically stable,
///   pressure-closed density.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn gerg2008_eos_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    gerg_model: &str,
    compressed_phase: &str,
) -> Result<Gerg2008EosPhaseResult> {
    let spec = &model_gen::GERG2008_EOS_PHASE_SPEC;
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

    let tables = match gerg_model {
        "standard" => gerg2008::base_tables(),
        "hydrogen_enhanced" => crate::gerg2008_h2_data::h2_tables(),
        "ammonia_extended" => crate::gerg2008_nh3_data::nh3_tables(),
        other => {
            return Err(AzothError::invalid_input(
                "gerg_model",
                format!("unknown GERG-2008 parameter set {other:?}"),
            ));
        }
    };
    let liquid = match compressed_phase {
        "liquid" => true,
        "vapour" => false,
        other => {
            return Err(AzothError::invalid_input(
                "compressed_phase",
                format!("{other:?} is not a density root; use \"liquid\" or \"vapour\""),
            ));
        }
    };

    let x = composition(components, z, tables)?;
    let sum: f64 = x.iter().skip(1).sum();
    if !sum.is_finite() {
        return Err(AzothError::invalid_input(
            "z",
            "the composition is not finite; every mole fraction must be a number",
        ));
    }

    let p_kpa = P.value / 1000.0;
    let density = gerg2008::phase_density(liquid, T.value, p_kpa, &x, tables).ok_or(
        AzothError::SolverNotConverged {
            iterations: 0,
            residual: f64::NAN,
            tolerance: 1.0e-7,
        },
    )?;
    let props = gerg2008::properties(T.value, density, &x, tables);
    if !(props.z > 0.0 && props.z.is_finite()) {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: f64::NAN,
            tolerance: 1.0e-7,
        });
    }
    let ln_phi = log_fugacity_coefficients(components, T.value, density, &x, tables, props.z);

    Ok(Gerg2008EosPhaseResult {
        z_factor: props.z,
        molar_volume: cubic_meters_per_mole(1.0e-3 / density),
        ln_phi,
        u: joules_per_mole(props.u),
        h: joules_per_mole(props.h),
        s: joules_per_mole_kelvin(props.s),
        cv: joules_per_mole_kelvin(props.cv),
        cp: joules_per_mole_kelvin(props.cp),
        g: joules_per_mole(props.g),
        w: meters_per_second(props.w),
        kappa: props.kappa,
        warnings,
    })
}

/// Map GERG-2008 component names and fractions to the 1-indexed slot array, refusing an
/// unknown name, an out-of-set component, a length mismatch and a non-unit sum.
pub(crate) fn composition(
    components: &[String],
    z: &[f64],
    tables: &Tables,
) -> Result<[f64; MAX_COMPONENTS + 1]> {
    if components.len() != z.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "{} components but {} fractions; the two must match",
                components.len(),
                z.len()
            ),
        ));
    }

    let mut x = [0.0; MAX_COMPONENTS + 1];
    for (name, fraction) in components.iter().zip(z) {
        let index = gerg2008::component_index(name).ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                format!("unknown GERG-2008 component {name:?}"),
            )
        })?;
        if index > tables.ncomp {
            return Err(AzothError::invalid_input(
                "components",
                format!("{name:?} is not a component of this GERG-2008 set"),
            ));
        }
        x[index] += fraction;
    }
    let sum: f64 = x.iter().skip(1).sum();
    if (sum - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the composition sums to {sum}, not to one; renormalising here would hide a caller's error"
            ),
        ));
    }
    Ok(x)
}

/// The fugacity coefficients as logarithms, one per named component in the caller's
/// order, NeqSim's `PhaseGERG2008Eos.calculateLogFugacityCoefficients`.
fn log_fugacity_coefficients(
    components: &[String],
    t: f64,
    density: f64,
    x: &[f64],
    tables: &Tables,
    z: f64,
) -> Vec<f64> {
    let ln_z = z.ln();
    let mut ln_phi = Vec::with_capacity(components.len());
    for name in components {
        let component = gerg2008::component_index(name).expect("the names were checked");
        let perturbation =
            COMPOSITION_PERTURBATION_FLOOR.max(x[component] * RELATIVE_COMPOSITION_PERTURBATION);
        let residual_chemical_potential = if x[component] > 2.0 * perturbation {
            let plus = perturbed_mole_energy(t, density, x, component, perturbation, tables);
            let minus = perturbed_mole_energy(t, density, x, component, -perturbation, tables);
            (plus - minus) / (2.0 * perturbation)
        } else {
            let plus_moles = 1.0 + perturbation;
            let plus_composition = perturb_composition(x, component, perturbation, plus_moles);
            let plus_alpha =
                gerg2008::residual_energy(t, density * plus_moles, &plus_composition, tables);
            let base_alpha = gerg2008::residual_energy(t, density, x, tables);
            (plus_moles * plus_alpha - base_alpha) / perturbation
        };
        ln_phi.push(residual_chemical_potential - ln_z);
    }
    ln_phi
}

/// `n alpha^r` after perturbing one component on a one-mole basis at constant volume.
fn perturbed_mole_energy(
    t: f64,
    density: f64,
    x: &[f64],
    component: usize,
    change: f64,
    tables: &Tables,
) -> f64 {
    let moles = 1.0 + change;
    let composition = perturb_composition(x, component, change, moles);
    moles * gerg2008::residual_energy(t, density * moles, &composition, tables)
}

/// Normalize a composition after perturbing one component on a one-mole basis.
fn perturb_composition(
    x: &[f64],
    component: usize,
    change: f64,
    total: f64,
) -> [f64; MAX_COMPONENTS + 1] {
    let mut perturbed = [0.0; MAX_COMPONENTS + 1];
    for i in 1..=MAX_COMPONENTS {
        perturbed[i] = x[i] / total;
    }
    perturbed[component] = (x[component] + change) / total;
    perturbed
}
