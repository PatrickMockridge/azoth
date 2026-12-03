//! `eos.kta_viscosity` - helium viscosity from NeqSim's `KTAViscosityMethod`.
//!
//! Spec: `specs/calcs/eos/kta_viscosity.toml`. Oracle:
//! `validation/neqsim/captures/transport_selector_probe.tsv`, the `viscosity_model=KTA`
//! row.

use azoth_core::units::{ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::KtaViscosityResult;
use crate::spec_gen;

/// The pure-helium viscosity, `mu = 3.674e-7 T^0.7` Pa*s.
///
/// The class refuses any component but `helium`; the name is an input because the
/// guard is part of the class's contract.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `component` is not helium.
/// * [`AzothError::OutOfRange`] if `T` is not positive.
pub fn kta_viscosity(component: &str, t: ThermodynamicTemperature) -> Result<KtaViscosityResult> {
    let spec = &spec_gen::KTA_VISCOSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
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
    Ok(KtaViscosityResult {
        mu: pascal_seconds(3.674e-7 * t.value.powf(0.7)),
        warnings,
    })
}
