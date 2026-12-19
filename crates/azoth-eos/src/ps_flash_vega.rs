//! `eos.ps_flash_vega` - the single-phase PS flash over the Vega helium surface.
//!
//! Spec: `specs/models/eos/ps_flash_vega.toml`.

use azoth_core::units::{
    MolarHeatCapacity, Pressure, ThermodynamicTemperature, joules_per_mole_kelvin, kelvins,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::PsFlashVegaResult;
use crate::single_phase_flash::{self, Surface};
use crate::vega;

fn vega_surface(t: f64, p: f64, liquid: bool) -> Result<Surface> {
    let rho = vega::solve_density_for_phase(t, p, liquid).map_err(|_| {
        AzothError::SolverNotConverged {
            iterations: 50,
            residual: f64::NAN,
            tolerance: 1.0e-12,
        }
    })?;
    let props = vega::properties(t, rho);
    Ok(Surface {
        h: props.h,
        s: props.s,
        cp: props.cp,
        z: props.z,
    })
}

/// The temperature that carries a target molar entropy at fixed pressure for pure
/// helium at the caller's single-phase root.
#[allow(non_snake_case)]
pub fn ps_flash_vega(
    P: Pressure,
    S: MolarHeatCapacity,
    compressed_phase: &str,
    initial_temperature: ThermodynamicTemperature,
) -> Result<PsFlashVegaResult> {
    let spec = &model_gen::PS_FLASH_VEGA_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(P.value),
            "S" => Some(S.value),
            "initial_temperature" => Some(initial_temperature.value),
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
                format!("{other:?} is not a density root; use \"liquid\" or \"vapour\""),
            ));
        }
    };

    let mut algorithm = crate::algorithm_of(spec)?.clone();
    algorithm.initial_temperature = Some(initial_temperature.value);
    let solution = single_phase_flash::solve_entropy(
        |t| vega_surface(t, P.value, liquid),
        S.value,
        &algorithm,
    )?;

    Ok(PsFlashVegaResult {
        temperature: kelvins(solution.temperature),
        z_factor: solution.surface.z,
        cp: joules_per_mole_kelvin(solution.surface.cp),
        s: joules_per_mole_kelvin(solution.surface.s),
        iterations: solution.iterations,
        residual: solution.residual,
        warnings,
    })
}
