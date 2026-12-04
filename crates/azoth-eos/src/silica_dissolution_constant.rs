//! `eos.silica_dissolution_constant` - the PHREEQC dissolution constant of a silica
//! polymorph at 1 atm.
//!
//! Spec: `specs/models/eos/silica_dissolution_constant.toml`. A *direct* model: one
//! expression or one Van't Hoff conversion, so no `algorithm` block.

use azoth_core::Result;
use azoth_core::apply_checks;
use azoth_core::units::ThermodynamicTemperature;

use crate::model_gen;
use crate::results::SilicaDissolutionConstantResult;

/// The tabulated 25 C log K and dissolution enthalpy, in kcal/mol, of the two minerals
/// the class converts with Van't Hoff. Amorphous silica is not here: its analytical
/// expression takes precedence over the tabulated pair.
const CHALCEDONY: (f64, f64) = (-3.55, 4.720);
const QUARTZ: (f64, f64) = (-3.98, 5.990);

/// The reference temperature of the Pitzer database's tabulated equilibria, K.
const REFERENCE_TEMPERATURE_K: f64 = 298.15;

/// The PHREEQC gas constant used for the Van't Hoff conversion, J/(mol K).
const PHREEQC_GAS_CONSTANT: f64 = 8.3147;

/// The decimal logarithm of a silica polymorph's dissolution constant at 1 atm.
///
/// `amorphous` is PHREEQC 3.7.3's analytical `20.42 + 0.003107 T - 1492/T -
/// 7.68 log10 T`; `chalcedony` and `quartz` convert their 25 C pair with
/// `logK0 + 4184 dH / (ln 10 * 8.3147) (1/298.15 - 1/T)`. The band is the class's:
/// 298.15 to 373.15 K inclusive.
///
/// # Errors
/// [`AzothError::OutOfRange`] outside the temperature band; [`AzothError::InvalidInput`]
/// for a mineral that is not one of the three.
pub fn silica_dissolution_constant(
    mineral: &str,
    temperature: ThermodynamicTemperature,
) -> Result<SilicaDissolutionConstantResult> {
    let spec = &model_gen::SILICA_DISSOLUTION_CONSTANT_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "temperature" => Some(temperature.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let t = temperature.value;
    let log10_dissolution_constant = match mineral {
        "amorphous" => 20.42 + 0.003107 * t - 1492.0 / t - 7.68 * t.log10(),
        "chalcedony" => van_t_hoff(CHALCEDONY, t),
        "quartz" => van_t_hoff(QUARTZ, t),
        other => {
            return Err(azoth_core::AzothError::invalid_input(
                "mineral",
                format!(
                    "`{other}` is not a silica polymorph; expected `amorphous`, \
                     `chalcedony` or `quartz`"
                ),
            ));
        }
    };

    Ok(SilicaDissolutionConstantResult {
        log10_dissolution_constant,
        warnings,
    })
}

/// `logK0 + 4184 dH/(ln 10 * 8.3147) (1/298.15 - 1/T)`, with `dH` in kcal/mol.
fn van_t_hoff(pair: (f64, f64), temperature_k: f64) -> f64 {
    let (log_k0, enthalpy_kcal) = pair;
    let enthalpy_j_per_mol = 4184.0 * enthalpy_kcal;
    log_k0
        + enthalpy_j_per_mol / (std::f64::consts::LN_10 * PHREEQC_GAS_CONSTANT)
            * (1.0 / REFERENCE_TEMPERATURE_K - 1.0 / temperature_k)
}
