//! `eos.span_wagner_eos_phase` - the Span-Wagner CO2 phase state on the phase
//! rule `PhaseSpanWagnerEos.init` applies.
//!
//! Spec: `specs/models/eos/span_wagner_eos_phase.toml`.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, kelvins_per_pascal, meters_per_second, moles_per_cubic_meter, pascals,
    pascals_per_kelvin,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::SpanWagnerEosPhaseResult;
use crate::spanwagner;

/// The Span-Wagner CO2 phase state after the class's saturation and density phase rules.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
/// * [`AzothError::InvalidInput`] if `compressed_phase` is neither root's spelling.
#[allow(non_snake_case)]
pub fn span_wagner_eos_phase(
    T: ThermodynamicTemperature,
    P: Pressure,
    compressed_phase: &str,
) -> Result<SpanWagnerEosPhaseResult> {
    let spec = &model_gen::SPAN_WAGNER_EOS_PHASE_SPEC;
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

    let requested_liquid = match compressed_phase {
        "liquid" => true,
        "vapour" => false,
        other => {
            return Err(AzothError::invalid_input(
                "compressed_phase",
                format!("is {other:?}; the roots this model has are `liquid` and `vapour`"),
            ));
        }
    };

    let t = T.value;
    let p = P.value;
    let in_vapour_liquid_range = (spanwagner::TRIPLE_TEMPERATURE..spanwagner::T_CRIT).contains(&t);
    let mut effective_liquid = requested_liquid;
    if t < spanwagner::T_CRIT {
        let saturation = spanwagner::saturation_pressure(t);
        if p > saturation {
            effective_liquid = true;
        } else if p < saturation || !in_vapour_liquid_range || !requested_liquid {
            effective_liquid = false;
        }
    }

    let rho = spanwagner::solve_density_for_phase(t, p, effective_liquid);
    if !rho.is_finite() || rho <= 0.0 {
        return Err(AzothError::SolverNotConverged {
            iterations: 100,
            residual: f64::NAN,
            tolerance: 1.0e-12,
        });
    }
    let props = spanwagner::properties(t, rho);
    let (dp_dt, dp_dd) = spanwagner::pressure_derivatives(t, rho);
    let published_liquid = if in_vapour_liquid_range {
        effective_liquid
    } else {
        rho > 10_624.9 * 0.5
    };

    Ok(SpanWagnerEosPhaseResult {
        z_factor: props.z,
        molar_density: moles_per_cubic_meter(rho),
        molar_volume: cubic_meters_per_mole(1.0 / rho),
        pressure: pascals(p),
        phase_type: if published_liquid { "liquid" } else { "gas" }.to_string(),
        enthalpy: joules_per_mole(props.h),
        entropy: joules_per_mole_kelvin(props.s),
        internal_energy: joules_per_mole(props.u),
        gibbs_energy: joules_per_mole(props.g),
        cp: joules_per_mole_kelvin(props.cp),
        cv: joules_per_mole_kelvin(props.cv),
        sound_speed: meters_per_second(props.sound),
        jt: kelvins_per_pascal(props.jt),
        dp_dt: pascals_per_kelvin(dp_dt),
        dp_dd: joules_per_mole(dp_dd),
        fugacity_coefficient: props.phi,
        warnings,
    })
}
