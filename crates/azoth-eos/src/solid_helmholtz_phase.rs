//! `eos.solid_helmholtz_phase` - the one-phase pure-solid Helmholtz system state.
//!
//! Spec: `specs/models/eos/solid_helmholtz_phase.toml`. NeqSim's
//! `SystemSolidHelmholtzEos` builds one `PhaseSolidHelmholtzEos` around a
//! `SolidHelmholtzEquation`; the phase stores molar volume in NeqSim's `1e5 x m3/mol`
//! internal scale, computes `Z = P_bara * v_internal / (R T)` with
//! `ThermodynamicConstantsInterface.R = 8.3144621`, and reads every other property from
//! the `SolidHelmholtzState` the equation returns.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, kilograms_per_cubic_meter,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::SolidHelmholtzPhaseResult;

/// NeqSim's `ThermodynamicConstantsInterface.R`, the constant `PhaseSolidHelmholtzEos`
/// uses for its `Z`; not the rounded gas constant of either solid equation.
pub const R_PHASE: f64 = 8.314_462_1;

/// One pure solid's phase state at a temperature and pressure.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `components` is not exactly one entry or `equation`
///   is neither `"argon"` nor `"para-hydrogen"`.
/// * [`AzothError::PropertyUnavailable`] if the component is absent from the databank or
///   has no molar mass.
/// * [`AzothError::OutOfRange`] or [`AzothError::SolverNotConverged`] from the solid
///   equation's own range or volume solve.
pub fn solid_helmholtz_phase(
    components: &[String],
    equation: &str,
    t: ThermodynamicTemperature,
    p: Pressure,
) -> Result<SolidHelmholtzPhaseResult> {
    let spec = &model_gen::SOLID_HELMHOLTZ_PHASE_SPEC;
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

    if components.len() != 1 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "a pure-solid Helmholtz system carries exactly one component, not {}",
                components.len()
            ),
        ));
    }
    let name = components[0].trim().to_lowercase();
    let entry = crate::databank::entry(&name, None)?;
    let molar_mass = entry.molar_mass.ok_or_else(|| {
        AzothError::property_unavailable(
            name.clone(),
            "molar mass",
            "the system's density is molar mass over molar volume, and this component \
             carries none",
        )
    })?;

    let state = match equation {
        "argon" => crate::argon_solid::properties(t.value, p.value)?,
        "para-hydrogen" => crate::parahydrogen_solid::properties(t.value, p.value)?,
        other => {
            return Err(AzothError::invalid_input(
                "equation",
                format!(
                    "`{other}` is not one of the solid Helmholtz equations this carries: \
                     `argon` or `para-hydrogen`"
                ),
            ));
        }
    };

    let density = molar_mass / state.v;
    let z_factor = p.value * state.v / (R_PHASE * t.value);
    let ln_phi = state.ln_phi;

    Ok(SolidHelmholtzPhaseResult {
        molar_volume: cubic_meters_per_mole(state.v),
        density: kilograms_per_cubic_meter(density),
        z_factor,
        helmholtz_energy: joules_per_mole(state.a),
        internal_energy: joules_per_mole(state.u),
        entropy: joules_per_mole_kelvin(state.s),
        enthalpy: joules_per_mole(state.h),
        gibbs_energy: joules_per_mole(state.g),
        cp: joules_per_mole_kelvin(state.cp),
        cv: joules_per_mole_kelvin(state.cv),
        ln_fugacity_coefficient: ln_phi,
        fugacity_coefficient: ln_phi.exp(),
        chemical_potential: joules_per_mole(state.g),
        warnings,
    })
}
