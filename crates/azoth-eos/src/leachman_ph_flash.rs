//! `eos.leachman_ph_flash` - the single-phase PH flash over the Leachman surface.

use azoth_core::units::{MolarEnergy, Pressure, joules_per_mole, joules_per_mole_kelvin, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::leachman::{self, HydrogenType};
use crate::model_gen;
use crate::results::LeachmanPhFlashResult;
use crate::single_phase_flash::{self, Surface};

/// The temperature that carries a target molar enthalpy at fixed pressure for pure
/// hydrogen, at the caller's single-phase root.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `P` is not positive.
/// * [`AzothError::InvalidInput`] if an isomer or a root is not usable, or `H` is zero.
/// * [`AzothError::SolverNotConverged`] if the phase surface has no density root at a
///   trial temperature or the inversion reaches its cap.
#[allow(non_snake_case)] // `P` and `H` are the symbols in the chemistry
pub fn leachman_ph_flash(
    P: Pressure,
    H: MolarEnergy,
    hydrogen_type: &str,
    compressed_phase: &str,
) -> Result<LeachmanPhFlashResult> {
    let spec = &model_gen::LEACHMAN_PH_FLASH_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(P.value),
            "H" => Some(H.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let ht: HydrogenType = hydrogen_type
        .parse()
        .map_err(|e| AzothError::invalid_input("hydrogen_type", e))?;
    let liquid = match compressed_phase {
        "liquid" => true,
        "vapour" => false,
        other => {
            return Err(AzothError::invalid_input(
                "compressed_phase",
                format!("{other:?} is not a density root; use \"liquid\" or \"vapour\""),
            ));
        }
    };

    let p_kpa = P.value / 1000.0;
    let solution = single_phase_flash::solve_enthalpy(
        |t| {
            let density = leachman::phase_density(t, p_kpa, ht, liquid).ok_or(
                AzothError::SolverNotConverged {
                    iterations: 0,
                    residual: f64::NAN,
                    tolerance: 1.0e-10,
                },
            )?;
            let props = leachman::phase_properties(t, density, ht);
            Ok(Surface {
                h: props.h,
                s: props.s,
                cp: props.cp,
                z: props.z,
            })
        },
        H.value,
        crate::algorithm_of(spec)?,
    )?;

    Ok(LeachmanPhFlashResult {
        temperature: kelvins(solution.temperature),
        z_factor: solution.surface.z,
        cp: joules_per_mole_kelvin(solution.surface.cp),
        h: joules_per_mole(solution.surface.h),
        iterations: solution.iterations,
        residual: solution.residual,
        warnings,
    })
}
