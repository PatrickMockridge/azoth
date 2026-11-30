//! `eos.srk_peneloux_phase` - the SRK Peneloux phase state.
//!
//! Spec: `specs/models/eos/srk_peneloux_phase.toml`. NeqSim's
//! `PhaseSrkPenelouxEos` is SRK with `ComponentSrkPeneloux`, whose `calcb` is
//! `b_SRK - c`. The shift is inside the covolume, so it moves the cubic root and the
//! fugacity; it is not the post-solve correction `eos.srk_peneloux_shift` states.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::cpa_phase::{check_phase_inputs, phase_state_of_reduced, side_of};
use crate::model_gen;
use crate::pr_molar_volume::MOLAR_GAS_CONSTANT;
use crate::results::SrkPenelouxPhaseResult;

/// One SRK Peneloux phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is not one entry per component or is
///   not a composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists above the mixture's covolume.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn srk_peneloux_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<SrkPenelouxPhaseResult> {
    let spec = &model_gen::SRK_PENELOUX_PHASE_SPEC;
    check_phase_inputs(spec, T, P, x, components.len(), "x")?;

    let side = side_of(compressed_phase)?;
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _) = crate::databank::mixture_of(&names, crate::Cubic::Srk, None)?;
    let mut reduced = mixture.reduced_parameters(T, P)?;
    for (i, component) in mixture.components().iter().enumerate() {
        // c_i P/(R T): the covolume shift in the cubic's dimensionless B_i.
        reduced.b[i] -= component.volume_shift_srk * P.value / (MOLAR_GAS_CONSTANT * T.value);
    }
    let state = phase_state_of_reduced(&mixture, &reduced, T, P, x, side)?;

    Ok(SrkPenelouxPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
