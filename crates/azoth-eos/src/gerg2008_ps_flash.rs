//! `eos.gerg2008_ps_flash` - the single-phase PS flash over the GERG-2008 surface.

use azoth_core::units::{MolarHeatCapacity, Pressure, joules_per_mole_kelvin, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::gerg2008;
use crate::gerg2008_eos_phase::composition;
use crate::model_gen;
use crate::results::Gerg2008PsFlashResult;
use crate::single_phase_flash::{self, Surface};

/// The temperature that carries a target molar entropy at fixed pressure, over the
/// GERG-2008 phase surface at the caller's single-phase root.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `P` is not positive.
/// * [`AzothError::InvalidInput`] if a component, a set or a root is not usable.
/// * [`AzothError::SolverNotConverged`] if the phase surface has no density root at a
///   trial temperature or the inversion reaches its cap.
#[allow(non_snake_case)] // `P` and `S` are the symbols in the chemistry
pub fn gerg2008_ps_flash(
    components: &[String],
    P: Pressure,
    S: MolarHeatCapacity,
    z: &[f64],
    gerg_model: &str,
    compressed_phase: &str,
) -> Result<Gerg2008PsFlashResult> {
    let spec = &model_gen::GERG2008_PS_FLASH_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(P.value),
            "S" => Some(S.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let tables = match gerg_model {
        "standard" => gerg2008::base_tables(),
        "hydrogen_enhanced" => crate::gerg2008_h2_data::h2_tables(),
        "ammonia_extended" => crate::gerg2008_nh3_data::nh3_tables(),
        other => {
            return Err(AzothError::invalid_input(
                "gerg_model",
                format!("unknown GERG-2008 parameter set {other:?}"),
            ));
        }
    };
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

    let x = composition(components, z, tables)?;
    let p_kpa = P.value / 1000.0;
    let solution = single_phase_flash::solve_entropy(
        |t| {
            let density = gerg2008::phase_density(liquid, t, p_kpa, &x, tables).ok_or(
                AzothError::SolverNotConverged {
                    iterations: 0,
                    residual: f64::NAN,
                    tolerance: 1.0e-7,
                },
            )?;
            let props = gerg2008::properties(t, density, &x, tables);
            Ok(Surface {
                h: props.h,
                s: props.s,
                cp: props.cp,
                z: props.z,
            })
        },
        S.value,
        crate::algorithm_of(spec)?,
    )?;

    Ok(Gerg2008PsFlashResult {
        temperature: kelvins(solution.temperature),
        z_factor: solution.surface.z,
        cp: joules_per_mole_kelvin(solution.surface.cp),
        s: joules_per_mole_kelvin(solution.surface.s),
        iterations: solution.iterations,
        residual: solution.residual,
        warnings,
    })
}
