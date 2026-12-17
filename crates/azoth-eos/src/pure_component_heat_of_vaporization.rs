//! `eos.pure_component_heat_of_vaporization` - NeqSim's pure-component latent heat
//! from the active component table.
//!
//! Spec: `specs/models/eos/pure_component_heat_of_vaporization.toml`. NeqSim's
//! `Component.getPureComponentHeatOfVaporization(double)` reads the component's
//! `HEATOFVAPORIZATIONCOEFS1`-`4` and critical temperature and evaluates
//! `1e-3 * c0 * (1 - Tr)**(c1 + c2*Tr + c3*Tr**2)`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_mole};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::PureComponentHeatOfVaporizationResult;

/// The pure-component heat of vaporisation at a temperature, from the active
/// component databank's coefficients.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `components` is not exactly one entry.
/// * [`AzothError::PropertyUnavailable`] if the name is not in the active table or its
///   heat-of-vaporisation coefficients are absent or non-finite.
/// * [`AzothError::OutOfRange`] if `T` is not positive, `T >= Tc`, or the class's
///   positivity guards on the exponent or the result fail.
pub fn pure_component_heat_of_vaporization(
    components: &[String],
    t: ThermodynamicTemperature,
) -> Result<PureComponentHeatOfVaporizationResult> {
    let spec = &model_gen::PURE_COMPONENT_HEAT_OF_VAPORIZATION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| (quantity == "T").then_some(t.value),
        &mut warnings,
    )?;

    if components.len() != 1 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "a pure-component heat of vaporisation takes exactly one component, not {}",
                components.len()
            ),
        ));
    }
    let name = components[0].trim().to_lowercase();
    let entry = crate::databank::entry(&name, None)?;
    let tc = entry.tc;
    if !tc.is_finite() || tc <= 0.0 {
        return Err(AzothError::property_unavailable(
            name,
            "critical temperature",
            format!(
                "the active component table gives Tc = {tc}, which is not a critical temperature"
            ),
        ));
    }
    let reduced = t.value / tc;
    apply_checks(
        spec.derived_checks(),
        |quantity| (quantity == "t_over_tc").then_some(reduced),
        &mut warnings,
    )?;

    let [c0, c1, c2, c3] = entry.heat_of_vaporization_coefs;
    if !(c0.is_finite() && c1.is_finite() && c2.is_finite() && c3.is_finite()) || c0 <= 0.0 {
        return Err(AzothError::property_unavailable(
            name,
            "heat of vaporization coefficients",
            format!(
                "the active component table gives coefficients {:?}; the \
                 class requires a positive finite c0 and finite coefficients",
                [c0, c1, c2, c3]
            ),
        ));
    }
    let exponent = c1 + reduced * (c2 + reduced * c3);
    if !exponent.is_finite() || exponent <= 0.0 {
        return Err(AzothError::out_of_range(
            "exponent",
            exponent,
            "the class's exponent `c1 + c2 Tr + c3 Tr**2` is not positive and finite, so it \
             returns NaN for this state",
        ));
    }
    let hov = 1.0e-3 * c0 * (1.0 - reduced).powf(exponent);
    if !hov.is_finite() || hov <= 0.0 {
        return Err(AzothError::out_of_range(
            "hov",
            hov,
            "the correlation gives a non-positive or non-finite latent heat for this state",
        ));
    }

    Ok(PureComponentHeatOfVaporizationResult {
        hov: joules_per_mole(hov),
        warnings,
    })
}
