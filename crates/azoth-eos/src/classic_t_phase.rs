//! `eos.classic_t_phase` - the classic temperature-dependent mixing rule's phase state.
//!
//! Spec: `specs/models/eos/classic_t_phase.toml`. Ports `EosMixingRuleHandler$ClassicSRKT`
//! for `SystemSrkEos` and `SystemPrEos`, at one root of the cubic, no flash.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::cpa_phase::{check_phase_inputs, phase_state_of, side_of};
use crate::cubic::Cubic;
use crate::databank;
use crate::mixing_rule::MixingRule;
use crate::model_gen;
use crate::results::ClassicTPhaseResult;

/// One classic-T phase's state at a temperature, pressure and composition.
///
/// `form` is `relative_temperature` for `setMixingRule(8)` (`kij + kij_t * (T/273.15 - 1)`)
/// or `inverse_temperature` for `setMixingRule(12)` (`kij + kij_t / T`). `cubic` selects
/// `SystemSrkEos`'s Soave SRK or `SystemPrEos`'s plain Peng-Robinson.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, `cubic` or `form` is an
///   unknown spelling, or `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists on the chosen side.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn classic_t_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    cubic: &str,
    form: &str,
    compressed_phase: &str,
) -> Result<ClassicTPhaseResult> {
    let spec = &model_gen::CLASSIC_T_PHASE_SPEC;
    check_phase_inputs(spec, T, P, x, components.len(), "x")?;
    let side = side_of(compressed_phase)?;
    let cubic_value = match cubic {
        "srk" => Cubic::Srk,
        "pr" => Cubic::Pr,
        _ => {
            return Err(azoth_core::AzothError::invalid_input(
                "cubic",
                format!("unknown cubic `{cubic}`; expected `srk` or `pr`"),
            ));
        }
    };
    let inverse_temperature = match form {
        "relative_temperature" => false,
        "inverse_temperature" => true,
        _ => {
            return Err(azoth_core::AzothError::invalid_input(
                "form",
                format!(
                    "unknown classic-T form `{form}`; expected `relative_temperature` or \
                     `inverse_temperature`"
                ),
            ));
        }
    };

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (base, _) = databank::mixture_of(&names, cubic_value, None)?;
    let n = names.len();
    let mut kij = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            kij[i * n + j] = base.kij(i, j);
        }
    }
    let mixture = base.with_mixing_rule(MixingRule::ClassicT {
        kij,
        kij_t: databank::classic_kij_t(&names, cubic_value),
        inverse_temperature,
    });
    let state = phase_state_of(&mixture, T, P, x, side)?;
    Ok(ClassicTPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
