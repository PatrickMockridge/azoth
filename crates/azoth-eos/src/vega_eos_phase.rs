//! `eos.vega_eos_phase` - the Vega helium phase state on the requested root.
//!
//! Spec: `specs/models/eos/vega_eos_phase.toml`.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, kelvins_per_pascal, meters_per_second, moles_per_cubic_meter, pascals,
    pascals_per_kelvin,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::VegaEosPhaseResult;
use crate::vega;

/// The Vega helium phase state at a temperature, pressure and requested root.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
/// * [`AzothError::InvalidInput`] if `compressed_phase` is neither root's spelling.
/// * [`AzothError::SolverNotConverged`] if the Vega density solver returns its failure.
#[allow(non_snake_case)]
pub fn vega_eos_phase(
    T: ThermodynamicTemperature,
    P: Pressure,
    compressed_phase: &str,
) -> Result<VegaEosPhaseResult> {
    let spec = &model_gen::VEGA_EOS_PHASE_SPEC;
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

    let liquid = match compressed_phase {
        "liquid" => true,
        "vapour" => false,
        other => {
            return Err(AzothError::invalid_input(
                "compressed_phase",
                format!("is {other:?}; the roots this model has are `liquid` and `vapour`"),
            ));
        }
    };

    let rho = vega::solve_density_for_phase(T.value, P.value, liquid).map_err(|_| {
        AzothError::SolverNotConverged {
            iterations: 50,
            residual: f64::NAN,
            tolerance: 1.0e-12,
        }
    })?;
    if liquid && T.value < vega::T_CRIT && rho / 1000.0 <= 17.3837 {
        return Err(AzothError::SolverNotConverged {
            iterations: 50,
            residual: f64::NAN,
            tolerance: 1.0e-12,
        });
    }
    let props = vega::properties(T.value, rho);
    let phase_z = props.z * vega::R / 8.314_462_1;

    Ok(VegaEosPhaseResult {
        z_factor: phase_z,
        molar_density: moles_per_cubic_meter(rho),
        molar_volume: cubic_meters_per_mole(1.0 / rho),
        pressure: pascals(rho * vega::R * T.value * props.z),
        phase_type: if liquid { "liquid" } else { "gas" }.to_string(),
        enthalpy: joules_per_mole(props.h),
        entropy: joules_per_mole_kelvin(props.s),
        internal_energy: joules_per_mole(props.u),
        gibbs_energy: joules_per_mole(props.g),
        cp: joules_per_mole_kelvin(props.cp),
        cv: joules_per_mole_kelvin(props.cv),
        sound_speed: meters_per_second(props.sound),
        jt: kelvins_per_pascal(props.jt),
        kappa: props.kappa,
        dp_dt: pascals_per_kelvin(props.dp_dt),
        dp_dd: joules_per_mole(props.dp_drho),
        fugacity_coefficient: props.phi * 8.314_462_1 / vega::R,
        warnings,
    })
}
