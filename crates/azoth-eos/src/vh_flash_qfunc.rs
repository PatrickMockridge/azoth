//! `eos.vh_flash_qfunc` - the coupled volume-enthalpy flash of `VHflashQfunc`.
//!
//! Spec: `specs/models/eos/vh_flash_qfunc.toml`.
//!
//! The class solves `Qp = P (V - Vspec)/(RT)` and `Qt = (Hspec - H)/(RT)` together, with a
//! cross term in the 2x2; the single-phase predictor and the two-phase analytic Jacobian
//! are path choices, and the finite-difference branch is the class's own fallback.

use azoth_core::units::{MolarEnergy, MolarVolume, kelvins, pascals};
use azoth_core::{Result, apply_checks};

use crate::algorithm_of;
use crate::flash_property::solve_vh_qfunc;
use crate::mixture::Mixture;
use crate::model_gen;
use crate::molar_enthalpy_entropy::IdealGasModel;
use crate::results::VhFlashQfuncResult;

/// The pressure and temperature at which a mixture has a given molar volume and enthalpy,
/// by NeqSim's coupled `VHflashQfunc` Newton.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `V` is not positive or `H` is not finite.
/// * [`azoth_core::AzothError::SolverNotConverged`] if the loop misses its `1e-8` gate.
pub fn vh_flash_qfunc(
    mixture: &Mixture,
    ideal_gas: &IdealGasModel,
    v: MolarVolume,
    h: MolarEnergy,
    z: &[f64],
) -> Result<VhFlashQfuncResult> {
    let spec = &model_gen::VH_FLASH_QFUNC_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "V" => Some(v.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let algorithm = algorithm_of(spec)?;
    let start_temperature = algorithm
        .initial_temperature
        .unwrap_or(crate::DEFAULT_START_TEMPERATURE);
    let solved = solve_vh_qfunc(
        mixture,
        ideal_gas,
        v.value,
        h.value,
        z,
        algorithm.tolerance,
        algorithm.max_iterations,
        start_temperature,
    )?;

    Ok(VhFlashQfuncResult {
        pressure: pascals(solved.pressure),
        temperature: kelvins(solved.temperature),
        residual_v: solved.residual_v,
        residual_h: solved.residual_h,
        warnings,
    })
}
