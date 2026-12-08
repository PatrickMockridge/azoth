//! `eos.leachman_eos_phase` - the Leachman hydrogen phase surface.
//!
//! Spec: `specs/models/eos/leachman_eos_phase.toml`. The density root is
//! `NeqSimLeachman.getMolarDensity`'s (`T < Tc` and a liquid request select the shared
//! liquid scan; every other request takes `DensityLeachman(0)`), the properties are the
//! 15-slot set in NeqSim's units, and the fugacity coefficient is the component's
//! analytic single-component result.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, meters_per_second,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::leachman::{self, HydrogenType};
use crate::model_gen;
use crate::results::LeachmanEosPhaseResult;

/// The Leachman hydrogen phase state at a temperature and pressure.
///
/// `hydrogen_type` names the spin-isomer the equation is parameterised for.
/// `compressed_phase` selects the density root; a liquid request at or above the
/// critical temperature answers the single root, as the class does.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
/// * [`AzothError::InvalidInput`] if `hydrogen_type` is not `normal`, `para` or `ortho`,
///   or `compressed_phase` is neither `liquid` nor `vapour`.
/// * [`AzothError::SolverNotConverged`] if a liquid root has no mechanically stable,
///   pressure-closed density.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn leachman_eos_phase(
    T: ThermodynamicTemperature,
    P: Pressure,
    hydrogen_type: &str,
    compressed_phase: &str,
) -> Result<LeachmanEosPhaseResult> {
    let spec = &model_gen::LEACHMAN_EOS_PHASE_SPEC;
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

    let ht: HydrogenType = hydrogen_type
        .parse()
        .map_err(|e| AzothError::invalid_input("hydrogen_type", e))?;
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

    let t = T.value;
    let p_kpa = P.value / 1000.0;
    let density =
        leachman::phase_density(t, p_kpa, ht, liquid).ok_or(AzothError::SolverNotConverged {
            iterations: 0,
            residual: f64::NAN,
            tolerance: 1.0e-10,
        })?;
    if density <= 0.0 || !density.is_finite() {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: f64::NAN,
            tolerance: 1.0e-10,
        });
    }

    let props = leachman::phase_properties(t, density, ht);
    let z_phase = props.z
        * (leachman::R / leachman::NEQSIM_R)
        * (leachman::COMPONENT_MOLAR_MASS / leachman::MOLAR_MASS);
    if z_phase <= 0.0 || !z_phase.is_finite() {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: f64::NAN,
            tolerance: 1.0e-10,
        });
    }

    Ok(LeachmanEosPhaseResult {
        z_factor: props.z,
        molar_volume: cubic_meters_per_mole(1.0e-3 / density),
        ln_phi: props.ar00 + props.ar01 - z_phase.ln(),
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
