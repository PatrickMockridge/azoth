//! `eos.asphaltene_onset_function` - one onset at a temperature for a fitted parameter.
//!
//! NeqSim's `AsphalteneOnsetFunction.calcValue`: the current fitting parameters are applied
//! to the fluid, then the onset pressure is searched from a fixed start. The result is
//! **always finite**, so the Levenberg-Marquardt Jacobian stays defined: an unstable start
//! returns the start pressure, and a scan that finds no onset returns its minimum.
//! Spec: `specs/models/eos/asphaltene_onset_function.toml`. Oracle:
//! `validation/neqsim/captures/asphaltene_remainder_probe.tsv`.
//!
//! Two parameter types are cubic arithmetic and are carried here: `BINARY_INTERACTION`
//! scales the asphaltene-methane `kij` across the components by their size asymmetry, and
//! `MOLAR_MASS` re-characterises the asphaltene's molar mass with its mass conserved. The
//! class's two association modes need a CPA phase and are a caller's calculation.

use azoth_core::units::{MolarMass, Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::asphaltene_solid::{is_asphaltene, size_asymmetry_kij};
use crate::databank;
use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::{AsphalteneOnsetFunctionResult, AsphalteneOnsetKind};
use crate::tp_solid_flash::tp_solid_flash_on;

/// The class's `MAX_ITERATIONS`, inherited from the pressure flash.
const MAXIMUM_ITERATIONS: u32 = 100;

/// The class's bisection cap.
const BISECTION_LIMIT: u32 = 60;

/// The function's default `startPressure`, bara.
const DEFAULT_START_PRESSURE: f64 = 500.0;

/// The function's default `minPressure`, bara.
const DEFAULT_MINIMUM_PRESSURE: f64 = 10.0;

/// The function's default `pressureStep`, bara.
const DEFAULT_STEP: f64 = 10.0;

/// The function's default `pressureTolerance`, bara.
const DEFAULT_TOLERANCE: f64 = 0.5;

/// `PedersenAsphalteneCharacterization`'s molar-mass clamp, g/mol.
const MINIMUM_ASPHALTENE_MW: f64 = 500.0;

/// See [`MINIMUM_ASPHALTENE_MW`].
const MAXIMUM_ASPHALTENE_MW: f64 = 5000.0;

/// Methane's default size, `Tc/Pc` in K/Pa (`190.564 K / 45.99 bar`).
const DEFAULT_METHANE_SIZE: f64 = 190.564 / 4.599e6;

/// NeqSim's pressure unit.
const BARA: f64 = 1.0e5;

/// The asphaltene-methane `kij` applied to every pair by size asymmetry, the class's
/// `applyScaledKij`. Water is skipped and both directions are set.
fn scaled_kij(mixture: Mixture, index: usize, kij: f64) -> Mixture {
    let asph_size = mixture.components()[index].tc.value / mixture.components()[index].pc.value;
    let methane_size = mixture
        .index_of("methane")
        .map_or(DEFAULT_METHANE_SIZE, |position| {
            let row = &mixture.components()[position];
            row.tc.value / row.pc.value
        });
    let methane_shape = size_asymmetry_kij(asph_size, methane_size, 1.0);
    let mut mixture = mixture;
    for k in 0..mixture.len() {
        if k == index || mixture.names().is_some_and(|names| names[k] == "water") {
            continue;
        }
        let size = mixture.components()[k].tc.value / mixture.components()[k].pc.value;
        let value = if methane_shape > 0.0 {
            kij * size_asymmetry_kij(asph_size, size, 1.0) / methane_shape
        } else {
            kij
        };
        mixture = mixture.with_kij_at(index, k, value);
    }
    mixture
}

/// The mixture with the base `kij` and the parameter applied, and the feed it is flashed
/// with (the molar-mass mode renormalises it).
#[allow(clippy::too_many_arguments)]
fn parameterised_mixture(
    components: &[String],
    z: &[f64],
    eos: &str,
    parameter_type: &str,
    base_methane_kij: Option<f64>,
    methane_kij: Option<f64>,
    asphaltene_molar_mass: Option<MolarMass>,
    index: usize,
) -> Result<(Mixture, Vec<f64>)> {
    let cubic = match eos {
        "pr" => crate::Cubic::Pr,
        "srk" => crate::Cubic::Srk,
        other => {
            return Err(AzothError::invalid_input(
                "eos",
                format!("`{other}` is not a cubic the onset function runs; expected `pr` or `srk`"),
            ));
        }
    };
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _) = databank::mixture_of(&names, cubic, None)?;
    // **The class is stateful**: the test applies a `kij` with one call and a molar mass
    // with the next on the same system, so the parameter being fitted need not be the only
    // one applied. The base interaction is that carried state.
    let mixture = match base_methane_kij {
        Some(kij) => {
            if !kij.is_finite() {
                return Err(AzothError::invalid_input(
                    "base_methane_kij",
                    "the interaction parameter must be finite".to_owned(),
                ));
            }
            scaled_kij(mixture, index, kij)
        }
        None => mixture,
    };

    match parameter_type {
        "binary_interaction" => {
            let kij = methane_kij.ok_or_else(|| {
                AzothError::invalid_input(
                    "methane_kij",
                    "the binary-interaction mode needs the asphaltene-methane interaction parameter"
                        .to_owned(),
                )
            })?;
            if !kij.is_finite() {
                return Err(AzothError::invalid_input(
                    "methane_kij",
                    "the interaction parameter must be finite".to_owned(),
                ));
            }
            Ok((scaled_kij(mixture, index, kij), z.to_vec()))
        }
        "molar_mass" => {
            let molar_mass = asphaltene_molar_mass.ok_or_else(|| {
                AzothError::invalid_input(
                    "asphaltene_molar_mass",
                    "the molar-mass mode needs the asphaltene's molar mass".to_owned(),
                )
            })?;
            let clamped = (molar_mass.value * 1000.0)
                .clamp(MINIMUM_ASPHALTENE_MW, MAXIMUM_ASPHALTENE_MW)
                / 1000.0;
            let old_mass = mixture.components()[index].molar_mass.ok_or_else(|| {
                AzothError::property_unavailable(
                    components[index].clone(),
                    "molar mass".to_owned(),
                    "the molar-mass mode needs the asphaltene's own molar mass".to_owned(),
                )
            })?;
            let inventory = z[index] * old_mass;
            let new_moles = inventory / clamped;
            let total = 1.0 - z[index] + new_moles;
            let mut adjusted: Vec<f64> = z.iter().map(|fraction| fraction / total).collect();
            adjusted[index] = new_moles / total;

            let n = mixture.len();
            let mut matrix = vec![0.0; n * n];
            for i in 0..n {
                for j in 0..n {
                    matrix[i * n + j] = mixture.kij(i, j);
                }
            }
            let mut rows = mixture.components().to_vec();
            rows[index].molar_mass = Some(clamped);
            let rebuilt = Mixture::new(rows, matrix)?
                .with_cubic(cubic)
                .with_names(names.iter().map(|name| (*name).to_owned()).collect());
            Ok((rebuilt, adjusted))
        }
        other => Err(AzothError::invalid_input(
            "parameter_type",
            format!("`{other}` is not `binary_interaction` or `molar_mass`"),
        )),
    }
}

/// Whether a flash at the state carries a material precipitate, on the seam's mixture.
fn has_precipitate(
    mixture: &Mixture,
    index: usize,
    asphaltene: &str,
    temperature: f64,
    pressure_bara: f64,
    z: &[f64],
) -> Result<bool> {
    let result = tp_solid_flash_on(
        mixture,
        index,
        asphaltene,
        kelvins(temperature),
        pascals(pressure_bara * BARA),
        z,
    )?;
    Ok(result.solid_fraction > 1.0e-10)
}

/// The function's onset pressure at a temperature, in bara, with its finite fallbacks.
#[allow(clippy::too_many_arguments)]
fn scan(
    mixture: &Mixture,
    index: usize,
    asphaltene: &str,
    temperature: f64,
    z: &[f64],
    start: f64,
    minimum: f64,
    step: f64,
    tolerance: f64,
) -> Result<(f64, AsphalteneOnsetKind)> {
    let present = |pressure_bara: f64| {
        has_precipitate(mixture, index, asphaltene, temperature, pressure_bara, z)
    };
    if present(start)? {
        return Ok((start, AsphalteneOnsetKind::StartPrecipitated));
    }
    let mut previous = start;
    let mut iteration = 0;
    while previous > minimum {
        if iteration >= MAXIMUM_ITERATIONS {
            return Ok((start, AsphalteneOnsetKind::StartPrecipitated));
        }
        let current = (previous - step).max(minimum);
        if current == previous {
            return Err(AzothError::invalid_input(
                "pressure_step",
                "the step is too small to advance the search".to_owned(),
            ));
        }
        if present(current)? {
            let mut high = previous;
            let mut low = current;
            let mut bisections = 0;
            while high - low > tolerance && bisections < BISECTION_LIMIT {
                bisections += 1;
                let middle = 0.5 * (high + low);
                if present(middle)? {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            if high - low > tolerance {
                // The class's bracket failure is an `IllegalStateException` the function
                // catches, answering the start.
                return Ok((start, AsphalteneOnsetKind::StartPrecipitated));
            }
            return Ok((0.5 * (high + low), AsphalteneOnsetKind::Onset));
        }
        previous = current;
        iteration += 1;
    }
    Ok((minimum, AsphalteneOnsetKind::NoOnset))
}

/// The onset pressure at a temperature for one fitted parameter.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is the wrong length or does not sum to one; if
///   the feed names no single asphaltene or the named one carries no inventory; if the
///   parameter type and its parameter disagree; or if a search setting is not positive.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn asphaltene_onset_function(
    components: &[String],
    z: &[f64],
    temperature: ThermodynamicTemperature,
    eos: &str,
    parameter_type: &str,
    base_methane_kij: Option<f64>,
    methane_kij: Option<f64>,
    asphaltene_molar_mass: Option<MolarMass>,
    start_pressure: Option<Pressure>,
    min_pressure: Option<Pressure>,
    pressure_step: Option<Pressure>,
    pressure_tolerance: Option<Pressure>,
    asphaltene_component: Option<&str>,
) -> Result<AsphalteneOnsetFunctionResult> {
    let spec = &model_gen::ASPHALTENE_ONSET_FUNCTION_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "temperature" => Some(temperature.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let n = components.len();
    if z.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!("a feed for {n} components has {} entries", z.len()),
        ));
    }
    if let Some(bad) = z.iter().position(|&value| value < 0.0) {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "z[{bad}] is {} but a mole fraction cannot be negative",
                z[bad]
            ),
        ));
    }
    let sum: f64 = z.iter().sum();
    if !sum.is_finite() {
        return Err(AzothError::invalid_input(
            "z",
            "the mole fractions must be finite".to_owned(),
        ));
    }
    if (sum - 1.0).abs() > 1.0e-09 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the mole fractions sum to {sum}, not to one. They are checked, not renormalised"
            ),
        ));
    }

    let index = match asphaltene_component {
        Some(name) => components
            .iter()
            .position(|component| component.eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                AzothError::invalid_input(
                    "asphaltene_component",
                    format!("`{name}` is not one of the feed's components"),
                )
            })?,
        None => {
            let found: Vec<usize> = components
                .iter()
                .enumerate()
                .filter(|(_, component)| is_asphaltene(component))
                .map(|(index, _)| index)
                .collect();
            if found.len() != 1 {
                return Err(AzothError::invalid_input(
                    "asphaltene_component",
                    format!(
                        "the feed names {} asphaltene components, and exactly one is required",
                        found.len()
                    ),
                ));
            }
            found[0]
        }
    };
    if z[index] <= 0.0 {
        return Err(AzothError::invalid_input(
            "asphaltene_component",
            "the asphaltene carries no positive inventory, and the onset needs a precipitate to find"
                .to_owned(),
        ));
    }

    if parameter_type == "binary_interaction" && asphaltene_molar_mass.is_some() {
        return Err(AzothError::invalid_input(
            "asphaltene_molar_mass",
            "the binary-interaction mode does not read a molar mass".to_owned(),
        ));
    }
    if parameter_type == "molar_mass" && methane_kij.is_some() {
        return Err(AzothError::invalid_input(
            "methane_kij",
            "the molar-mass mode does not read an interaction parameter".to_owned(),
        ));
    }

    let start = start_pressure.map_or(DEFAULT_START_PRESSURE, |value| value.value / BARA);
    let minimum = min_pressure.map_or(DEFAULT_MINIMUM_PRESSURE, |value| value.value / BARA);
    let step = pressure_step.map_or(DEFAULT_STEP, |value| value.value / BARA);
    let tolerance = pressure_tolerance.map_or(DEFAULT_TOLERANCE, |value| value.value / BARA);
    if !minimum.is_finite() || minimum <= 0.0 || !start.is_finite() || start < minimum {
        return Err(AzothError::invalid_input(
            "min_pressure",
            format!("the range [{minimum}, {start}] bara is not a positive interval"),
        ));
    }
    if !step.is_finite() || step <= 0.0 {
        return Err(AzothError::invalid_input(
            "pressure_step",
            "the step must be positive".to_owned(),
        ));
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(AzothError::invalid_input(
            "pressure_tolerance",
            "the tolerance must be positive".to_owned(),
        ));
    }

    let asphaltene = components[index].as_str();
    let (mixture, z_used) = parameterised_mixture(
        components,
        z,
        eos,
        parameter_type,
        base_methane_kij,
        methane_kij,
        asphaltene_molar_mass,
        index,
    )?;
    let (onset_bara, kind) = match scan(
        &mixture,
        index,
        asphaltene,
        temperature.value,
        &z_used,
        start,
        minimum,
        step,
        tolerance,
    ) {
        Ok(value) => value,
        // The class catches `IllegalStateException` - a failed trial flash or a bracket it
        // could not close - and answers the start; a refused setting is not caught.
        Err(error @ AzothError::InvalidInput { .. }) => return Err(error),
        Err(_) => (start, AsphalteneOnsetKind::StartPrecipitated),
    };

    Ok(AsphalteneOnsetFunctionResult {
        onset_pressure: onset_bara * BARA,
        kind,
        warnings,
    })
}
