//! `eos.umr_pru_mc_flash` - the UMR-PRU-MC multiphase flash.
//!
//! Spec: `specs/models/eos/umr_pru_mc_flash.toml`. The fluid is
//! [`crate::databank::umr_pru_mc_mixture_of`]'s: Peng-Robinson with the three-parameter
//! Mathias-Copeman alpha (`attractiveTermNumber = 13`) and the UMR rule on the `_umrmc`
//! tables. The flash is [`crate::tp_multiflash`]'s, because the mercury test fluids
//! include gas/oil/aqueous states; the two-phase `eos.pt_flash` is not enough.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::databank::umr_pru_mc_mixture_of;
use crate::results::UmrPruMcFlashResult;
use crate::tp_multiflash::tp_multiflash;

/// The UMR-PRU-MC flash at a temperature and pressure.
///
/// # Errors
/// As [`crate::tp_multiflash::tp_multiflash`], plus a name the databank cannot resolve
/// or a component with no `_umrmc` UNIFAC group decomposition.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn umr_pru_mc_flash(
    names: &[&str],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
) -> Result<UmrPruMcFlashResult> {
    let (mixture, _) = umr_pru_mc_mixture_of(names)?;
    let result = tp_multiflash(&mixture, T, P, z)?;
    Ok(UmrPruMcFlashResult {
        phase_count: result.phase_count,
        phase_fractions: result.phase_fractions,
        x: result.x,
        z_factor: result.z_factor,
        ln_phi: result.ln_phi,
        seeded: result.seeded,
        tm: result.tm,
        iterations: result.iterations,
        residual: result.residual,
        min_t_over_tc: result.min_t_over_tc,
        warnings: result.warnings,
    })
}
