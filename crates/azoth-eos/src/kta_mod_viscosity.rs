//! `eos.kta_mod_viscosity` - helium viscosity from NeqSim's modified KTA correlation.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::KtaModViscosityResult;
use crate::spec_gen;

/// The pure-helium viscosity of the modified KTA correlation.
///
/// The pressure is NeqSim's bara; the input is SI Pa and is converted here because the
/// class's `P_crit = 0.22832` is compared against the bara value.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `component` is not helium.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
pub fn kta_mod_viscosity(
    component: &str,
    t: ThermodynamicTemperature,
    p: Pressure,
) -> Result<KtaModViscosityResult> {
    let spec = &spec_gen::KTA_MOD_VISCOSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;
    if !component.eq_ignore_ascii_case("helium") {
        return Err(AzothError::invalid_input(
            "component",
            format!("`{component}` is not helium; KTA viscosity supports pure helium only"),
        ));
    }
    let temperature = t.value;
    let pressure = p.value / 1.0e5;
    let a = (2.0 - temperature / 300.0).powf(5.05);
    let b = (2.0 - 300.0 / temperature).powi(2) - 1.0;
    let c = (1.0 - 0.3 / (1.0 + (-0.5 * (temperature - 450.0)).exp()))
        / (1.0 + (-0.5 * (temperature - 377.0)).exp())
        - 1.5 / (1.0 + (-0.5 * (temperature - 572.0)).exp());
    let mu = 1.0e-7
        * (3.817 * temperature.powf(0.6938)
            + pressure.powf(a) / (temperature * 0.22832)
            + (-(temperature - 325.0).powi(2) / 1000.0).exp()
                * ((pressure / 25.0).powf(2.7) - temperature.powf(b))
            - c);
    Ok(KtaModViscosityResult {
        mu: pascal_seconds(mu),
        warnings,
    })
}
