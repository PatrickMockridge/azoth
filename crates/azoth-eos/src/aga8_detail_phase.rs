//! `eos.aga8_detail_phase` - NeqSim's `NeqSimAGA8Detail` phase state.
//!
//! ```text
//! map the component names to DETAIL's order, solve the density at (T, P), then the
//! virial terms give the pressure and the caloric properties.
//! ```
//!
//! Spec: `specs/models/eos/aga8_detail_phase.toml`. The composition is the DETAIL
//! component set, mapped by name to the model's fixed 21-component order.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, kelvins_per_pascal, kilograms_per_mole, meters_per_second,
    moles_per_cubic_meter, pascals, pascals_per_kelvin,
};
use azoth_core::{AzothError, Result, Warning, WarningCode, apply_checks};

use crate::aga8_detail;
use crate::model_gen;
use crate::results::Aga8DetailPhaseResult;

/// The AGA8-DETAIL phase state of a natural-gas mixture.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
/// * [`AzothError::InvalidInput`] if a component name is not a DETAIL component, the
///   fractions do not match the names in length, or the fractions do not sum to one.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn aga8_detail_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
) -> Result<Aga8DetailPhaseResult> {
    let spec = &model_gen::AGA8_DETAIL_PHASE_SPEC;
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

    let mut x = [0.0; aga8_detail::NCDETAIL + 1];
    for (name, fraction) in components.iter().zip(z) {
        let index = aga8_detail::component_index(name).ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                format!("unknown AGA8-DETAIL component {name:?}"),
            )
        })?;
        x[index] += fraction;
    }
    let sum: f64 = x.iter().skip(1).sum();
    if !sum.is_finite() || (sum - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the composition sums to {sum}, not to one; renormalising here would hide a caller's error"
            ),
        ));
    }

    let terms = aga8_detail::x_terms(&x);
    let p_kpa = P.value / 1000.0;
    let (density, ierr) = aga8_detail::density_detail(T.value, p_kpa, &terms);
    if ierr {
        // **The class's own fallback, warned rather than silent.** `DensityDetail`
        // returns the ideal-gas density with `ierr = 1`, and `NeqSimAGA8Detail` does not
        // read the flag; the state is still produced, so the caller is told the density
        // is the fallback rather than a root.
        warnings.push(Warning::new(
            WarningCode::SolverNotConverged,
            "the DETAIL density solve did not converge; the returned state is at the ideal-gas density",
        ));
    }
    let props = aga8_detail::properties_detail(T.value, density, &x, &terms);
    let molar_mass = aga8_detail::molar_mass(&x) / 1000.0;

    Ok(Aga8DetailPhaseResult {
        molar_density: moles_per_cubic_meter(density * 1000.0),
        molar_volume: cubic_meters_per_mole(1.0 / (density * 1000.0)),
        molar_mass: kilograms_per_mole(molar_mass),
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
