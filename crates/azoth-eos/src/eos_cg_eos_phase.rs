//! `eos.eos_cg_eos_phase` - the EOS-CG phase state at a temperature, pressure and
//! composition, on the caller's root.
//!
//! ```text
//! map the component names to the EOS-CG order, solve the density root the requested
//! phase takes, then the Helmholtz derivatives give the property vector.
//! ```
//!
//! Spec: `specs/models/eos/eos_cg_eos_phase.toml`. This is
//! `NeqSimEOSCG.getMolarDensity(PhaseType)`: the liquid request takes the reference-EOS
//! liquid solver and falls back to `DensityEOSCG(2)`, and the vapour request is
//! `DensityEOSCG(0)`.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, kelvins_per_pascal, kilograms_per_mole, meters_per_second,
    moles_per_cubic_meter, pascals, pascals_per_kelvin,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::eos_cg;
use crate::model_gen;
use crate::results::EosCgEosPhaseResult;

/// The EOS-CG phase state of a combustion-gas mixture on the requested root.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
/// * [`AzothError::InvalidInput`] if a component name is not an EOS-CG component, the
///   fractions do not match the names in length, the fractions do not sum to one, or
///   `compressed_phase` is neither root's spelling.
/// * [`AzothError::SolverNotConverged`] if no mechanically stable root is found.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn eos_cg_eos_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    compressed_phase: &str,
) -> Result<EosCgEosPhaseResult> {
    let spec = &model_gen::EOS_CG_EOS_PHASE_SPEC;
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

    let p_kpa = P.value / 1000.0;
    let density = eos_cg::phase_density(liquid, T.value, p_kpa, &x).ok_or(
        AzothError::SolverNotConverged {
            iterations: 50,
            residual: f64::NAN,
            tolerance: 1.0e-7,
        },
    )?;
    let props = eos_cg::properties(T.value, density, &x);

    Ok(EosCgEosPhaseResult {
        molar_density: moles_per_cubic_meter(density * 1000.0),
        molar_volume: cubic_meters_per_mole(1.0 / (density * 1000.0)),
        molar_mass: kilograms_per_mole(eos_cg::molar_mass(&x) / 1000.0),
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
