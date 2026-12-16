//! `eos.umr_pru_mc_new_flash` - the term-19 UMR-PRU-MC multiphase flash.
//!
//! Spec: `specs/models/eos/umr_pru_mc_new_flash.toml`. The fluid is
//! [`crate::databank::umr_pru_mc_new_mixture_of`]'s: Peng-Robinson with the five-parameter
//! Mathias-Copeman alpha (`attractiveTermNumber = 19`), the `_umrmc` tables, the linear
//! co-volume and the `PhasePrEosvolcor` translation. The flash is
//! [`crate::tp_multiflash::tp_multiflash`]'s.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::databank::umr_pru_mc_new_mixture_of;
use crate::results::UmrPruMcNewFlashResult;
use crate::tp_multiflash::tp_multiflash;

/// The term-19 UMR-PRU-MC flash at a temperature and pressure.
///
/// # Errors
/// As [`crate::tp_multiflash::tp_multiflash`], plus a name the databank cannot resolve,
/// a component with no `_umrmc` UNIFAC group decomposition, or a glycol whose
/// group-assignment override is not vendored.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn umr_pru_mc_new_flash(
    components: &[&str],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
) -> Result<UmrPruMcNewFlashResult> {
    let (mixture, _) = umr_pru_mc_new_mixture_of(components)?;
    let result = tp_multiflash(&mixture, T, P, z)?;
    Ok(UmrPruMcNewFlashResult {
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
