//! The translated-volume phase state shared by `eos.srk_volcor_phase` and
//! `eos.pr_volcor_phase`.
//!
//! `PhaseSrkEosvolcor` and `PhasePrEosvolcor` write the base cubic in `u = v + C/n`,
//! with `c_ij = (c_i + c_j)/2`. On the databank path `Ci = c_i`, `Cij = 0` and
//! `CT = CTT = 0`, so the whole surface reduces to the untranslated state translated by
//! `c_mix = sum x_i c_i`:
//!
//! ```text
//! v      = v_base - c_mix
//! Z      = P v / (R T)
//! ln phi = ln phi_base - P c_i / (R T)
//! h_res  = h_res_base - P c_mix
//! ```
//!
//! with `s_res` and `cp_res` unchanged. The probes print the class's own `calcg`,
//! `calcf`, the `g`/`f` derivatives and the base state beside each other, and the
//! identity is checked from that capture rather than assumed.

use azoth_core::AzothError;
use azoth_core::Result;
use azoth_core::spec::ModelSpec;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::association::R;
use crate::cpa_phase::{check_phase_inputs, phase_state_of, side_of};
use crate::cubic::Cubic;
use crate::databank;
use crate::mixture::Component;

/// One translated phase's state, before it is wrapped in the model's result type.
pub(crate) struct VolcorState {
    pub z_factor: f64,
    pub ln_phi: Vec<f64>,
    pub h_res: f64,
    pub s_res: f64,
    pub cp_res: f64,
    pub molar_volume: f64,
    pub translation: f64,
    pub warnings: Vec<azoth_core::Warning>,
}

/// The translated phase state of one cubic at a temperature, pressure and composition.
///
/// `shift` reads the component's translation in `m**3/mol`: `volume_shift_srk` for the
/// SRK phase and `volume_shift` for the PR one.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `x` is the wrong length or not a composition, a
///   name is not in the databank, an ion is named, or `compressed_phase` is neither
///   root's spelling.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive or no root exists.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
#[allow(clippy::too_many_arguments)] // the model's own spec, direction and six inputs
pub(crate) fn volcor_state(
    spec: &ModelSpec,
    cubic: Cubic,
    shift: fn(&Component) -> f64,
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<VolcorState> {
    check_phase_inputs(spec, T, P, x, components.len(), "x")?;
    let side = side_of(compressed_phase)?;
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _) = databank::mixture_of(&names, cubic, None)?;
    let base = phase_state_of(&mixture, T, P, x, side)?;

    let mut translation = 0.0;
    let mut ln_phi = base.ln_phi.clone();
    let r_t = R * T.value;
    for (index, component) in mixture.components().iter().enumerate() {
        let c = shift(component);
        translation += x[index] * c;
        ln_phi[index] -= P.value * c / r_t;
    }
    let molar_volume = base.molar_volume - translation;
    if !(molar_volume.is_finite() && molar_volume > 0.0) {
        return Err(AzothError::out_of_range(
            "molar_volume",
            molar_volume,
            "the translated molar volume is not positive at this state; the class refuses \
             a non-positive result",
        ));
    }
    Ok(VolcorState {
        z_factor: P.value * molar_volume / r_t,
        ln_phi,
        h_res: base.h_res - P.value * translation,
        s_res: base.s_res,
        cp_res: base.cp_res,
        molar_volume,
        translation,
        warnings: base.warnings,
    })
}
