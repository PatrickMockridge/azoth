//! `eos.eos_cg_properties` - the EOS-CG property vector at a molar density.
//!
//! ```text
//! map the component names to the EOS-CG order, evaluate the Helmholtz derivatives at
//! (T, D, x), and convert the model's kPa / mol-per-litre vector to SI.
//! ```
//!
//! Spec: `specs/models/eos/eos_cg_properties.toml`. This is the numeric surface of
//! NeqSim's `NeqSimEOSCG.propertiesEOSCG(double)`; the string-keyed `getProperties` is
//! misindexed upstream and is not the contract.

use azoth_core::units::{
    MolarConcentration, ThermodynamicTemperature, joules_per_mole, joules_per_mole_kelvin,
    kelvins_per_pascal, meters_per_second, pascals, pascals_per_kelvin,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::eos_cg;
use crate::model_gen;
use crate::results::EosCgPropertiesResult;

/// The EOS-CG property vector of a combustion-gas mixture at a molar density.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` or `molar_density` is not positive.
/// * [`AzothError::InvalidInput`] if a component name is not an EOS-CG component, the
///   fractions do not match the names in length, or the fractions do not sum to one.
pub fn eos_cg_properties(
    components: &[String],
    t: ThermodynamicTemperature,
    molar_density: MolarConcentration,
    z: &[f64],
) -> Result<EosCgPropertiesResult> {
    let spec = &model_gen::EOS_CG_PROPERTIES_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "molar_density" => Some(molar_density.value),
            _ => None,
        },
        &mut warnings,
    )?;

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

    let mut x = [0.0; eos_cg::NCOMP + 1];
    for (name, fraction) in components.iter().zip(z) {
        let index = eos_cg::component_index(name).ok_or_else(|| {
            AzothError::invalid_input("components", format!("unknown EOS-CG component {name:?}"))
        })?;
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

    let density = molar_density.value / 1000.0;
    if !density.is_finite() || density <= 0.0 {
        return Err(AzothError::out_of_range(
            "molar_density",
            molar_density.value,
            "the molar density must be finite and positive",
        ));
    }
    let props = eos_cg::properties(t.value, density, &x);

    Ok(EosCgPropertiesResult {
        pressure: pascals(props.pressure_kpa * 1000.0),
        z_factor: props.z,
        dp_dd: joules_per_mole(props.dpdd),
        d2p_dd2: props.d2pdd2 * 1.0e-3,
        d2p_dtd: joules_per_mole_kelvin(props.d2pdtd),
        dp_dt: pascals_per_kelvin(props.dpdt * 1000.0),
        u: joules_per_mole(props.u),
        h: joules_per_mole(props.h),
        s: joules_per_mole_kelvin(props.s),
        cv: joules_per_mole_kelvin(props.cv),
        cp: joules_per_mole_kelvin(props.cp),
        w: meters_per_second(props.w),
        g: joules_per_mole(props.g),
        jt: kelvins_per_pascal(props.jt * 1.0e-3),
        kappa: props.kappa,
        warnings,
    })
}
