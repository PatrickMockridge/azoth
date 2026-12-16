//! The volume-translated UMR-CPA phase state.
//!
//! Spec: `specs/models/eos/umr_cpa_volcor_phase.toml`. `PhaseUMRCPAvolcor` keeps the
//! UMR-CPA physical and association terms and adds the per-component Peneloux translation
//! inside the cubic Helmholtz primitives; the per-component `c_i` is the UMR-CPA Rackett-Z
//! selection and `cT_i` is zero at the pin.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::model_gen;
use crate::results::UmrCpaVolcorPhaseResult;

/// One `SystemUMRCPAvolcor` phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `z` is not one entry per component, is
///   not a composition, a name is not in the databank, or `compressed_phase` is neither
///   root's spelling.
/// * [`azoth_core::AzothError::PropertyUnavailable`] if a component carries no
///   `UMRCPA_MC1..5` set or no `UNIFACcompUMRPRU` group decomposition.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no translated
///   volume root exists above the co-volume.
pub fn umr_cpa_volcor_phase(
    components: &[String],
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    compressed_phase: &str,
) -> Result<UmrCpaVolcorPhaseResult> {
    let state = crate::cpa_phase::cpa_phase_with(
        &model_gen::UMR_CPA_VOLCOR_PHASE_SPEC,
        components,
        t,
        p,
        z,
        compressed_phase,
        "z",
        |names| crate::databank::umr_cpa_volcor_mixture_of(names).map(|(mixture, _)| mixture),
    )?;
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let mut translation = 0.0;
    for (value, name) in z.iter().zip(&names) {
        translation += value * crate::databank::entry(name, None)?.umr_cpa_volume_shift()?;
    }
    Ok(UmrCpaVolcorPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        translation: cubic_meters_per_mole(translation),
        warnings: state.warnings,
    })
}
