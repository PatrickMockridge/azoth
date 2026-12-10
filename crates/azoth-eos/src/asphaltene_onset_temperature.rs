//! `eos.asphaltene_onset_temperature` - where a solid asphaltene dissolves or appears.
//!
//! NeqSim's `AsphalteneOnsetTemperatureFlash`: a scan from the start temperature in one
//! direction, a flash with the solid check at every trial, and a bisection on the first
//! change in whether a precipitate is present. Spec:
//! `specs/models/eos/asphaltene_onset_temperature.toml`. Oracle:
//! `validation/neqsim/captures/asphaltene_onset_pin_probe.tsv`.
//!
//! **The layer underneath is `eos.tp_solid_flash`**, the `SolidFlash` route a
//! `TPflash` takes when `setSolidPhaseCheck` named a component; the asphaltene row's
//! heat of fusion, triple point and density tables are what the solid's fugacity reads.
//! The probe pinned no upper *pressure* onset - the row's zero density tables make
//! precipitation rise with pressure - so this class is the family's reachable scan.

use azoth_core::units::{
    Pressure, TemperatureInterval, ThermodynamicTemperature, kelvins, pascals,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::asphaltene_solid::is_asphaltene;
use crate::model_gen;
use crate::results::AsphalteneOnsetTemperatureResult;
use crate::tp_solid_flash::tp_solid_flash;

/// The class's `MAX_ITERATIONS`.
const MAXIMUM_ITERATIONS: u32 = 100;

/// The class's bisection cap.
const BISECTION_LIMIT: u32 = 60;

/// The class's default `minTemperature`, K.
const DEFAULT_MINIMUM_TEMPERATURE: f64 = 273.15;

/// The class's default `maxTemperature`, K.
const DEFAULT_MAXIMUM_TEMPERATURE: f64 = 473.15;

/// The class's default `temperatureStep`, K.
const DEFAULT_STEP: f64 = 10.0;

/// The class's default `temperatureTolerance`, K.
const DEFAULT_TOLERANCE: f64 = 0.5;

/// Whether a state carries a material asphaltene precipitate.
///
/// The class's `AsphalteneOnsetFlashSupport.hasPrecipitate`: an asphaltene-bearing phase
/// with more than `1e-10` mol, on a one-mole feed.
fn has_precipitate(
    components: &[String],
    asphaltene: &str,
    temperature: f64,
    pressure: f64,
    z: &[f64],
    eos: &str,
) -> Result<bool> {
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let result = tp_solid_flash(
        &names,
        asphaltene,
        kelvins(temperature),
        pascals(pressure),
        z,
        eos,
    )?;
    Ok(result.solid_fraction > 1.0e-10)
}

/// The onset temperature of a solid asphaltene.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is the wrong length or does not sum to one; if
///   `asphaltene_component` is not one of the feed's components or the feed names no
///   single asphaltene; if the search bounds or steps are not positive; or if the start
///   lies outside the range.
/// * [`AzothError::SolverNotConverged`] if the search exhausts its step budget or a
///   flash along it fails.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn asphaltene_onset_temperature(
    components: &[String],
    z: &[f64],
    pressure: Pressure,
    start_temperature: ThermodynamicTemperature,
    eos: &str,
    min_temperature: Option<ThermodynamicTemperature>,
    max_temperature: Option<ThermodynamicTemperature>,
    temperature_step: Option<TemperatureInterval>,
    temperature_tolerance: Option<TemperatureInterval>,
    search_decreasing: Option<bool>,
    asphaltene_component: Option<&str>,
) -> Result<AsphalteneOnsetTemperatureResult> {
    let spec = &model_gen::ASPHALTENE_ONSET_TEMPERATURE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "pressure" => Some(pressure.value),
            "start_temperature" => Some(start_temperature.value),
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
    if (sum - 1.0).abs() > 1.0e-09 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the mole fractions sum to {sum}, not to one. Renormalising them here would \
                 make a composition error invisible in every number downstream, so it is \
                 refused instead"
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
                        "the feed names {} asphaltene components, and exactly one is required; \
                         name it explicitly or characterize a single fraction",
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
    let asphaltene = components[index].as_str();

    let minimum = min_temperature.map_or(DEFAULT_MINIMUM_TEMPERATURE, |value| value.value);
    let maximum = max_temperature.map_or(DEFAULT_MAXIMUM_TEMPERATURE, |value| value.value);
    let step = temperature_step.map_or(DEFAULT_STEP, |value| value.value);
    let tolerance = temperature_tolerance.map_or(DEFAULT_TOLERANCE, |value| value.value);
    let decreasing = search_decreasing.unwrap_or(true);

    if !minimum.is_finite() || minimum <= 0.0 || !maximum.is_finite() || maximum <= minimum {
        return Err(AzothError::invalid_input(
            "min_temperature",
            format!("the range [{minimum}, {maximum}] K is not a positive interval"),
        ));
    }
    if !step.is_finite() || step <= 0.0 {
        return Err(AzothError::invalid_input(
            "temperature_step",
            "the step must be finite and positive".to_owned(),
        ));
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(AzothError::invalid_input(
            "temperature_tolerance",
            "the tolerance must be finite and positive".to_owned(),
        ));
    }
    if start_temperature.value < minimum || start_temperature.value > maximum {
        return Err(AzothError::invalid_input(
            "start_temperature",
            format!(
                "the start {} K lies outside the range [{minimum}, {maximum}] K",
                start_temperature.value
            ),
        ));
    }

    let present = |temperature: f64| {
        has_precipitate(components, asphaltene, temperature, pressure.value, z, eos)
    };

    let limit = if decreasing { minimum } else { maximum };
    let direction = if decreasing { -1.0 } else { 1.0 };
    let mut previous = start_temperature.value;
    let mut previously_precipitated = present(previous)?;
    let mut iteration = 0;
    while previous != limit {
        if iteration >= MAXIMUM_ITERATIONS {
            return Err(AzothError::SolverNotConverged {
                iterations: iteration,
                residual: (previous - limit).abs(),
                tolerance: step,
            });
        }
        let trial = previous + direction * step;
        let current = if decreasing {
            trial.max(limit)
        } else {
            trial.min(limit)
        };
        if current == previous {
            return Err(AzothError::invalid_input(
                "temperature_step",
                "the step is too small to advance the search".to_owned(),
            ));
        }
        let precipitated = present(current)?;
        if precipitated != previously_precipitated {
            let (stable, unstable) = if precipitated {
                (previous, current)
            } else {
                (current, previous)
            };
            let onset = bisect(&present, stable, unstable, tolerance)?;
            return Ok(AsphalteneOnsetTemperatureResult {
                onset_temperature: Some(onset),
                onset_found: true,
                warnings,
            });
        }
        previously_precipitated = precipitated;
        previous = current;
        iteration += 1;
    }

    Ok(AsphalteneOnsetTemperatureResult {
        onset_temperature: None,
        onset_found: false,
        warnings,
    })
}

/// The class's `refineTemperature`: bisection on a bracket that has a stable end and an
/// unstable one.
fn bisect(
    present: &impl Fn(f64) -> Result<bool>,
    stable_temperature: f64,
    unstable_temperature: f64,
    tolerance: f64,
) -> Result<f64> {
    let mut stable = stable_temperature;
    let mut unstable = unstable_temperature;
    let mut iterations = 0;
    while (stable - unstable).abs() > tolerance && iterations < BISECTION_LIMIT {
        iterations += 1;
        let middle = 0.5 * (stable + unstable);
        if present(middle)? {
            unstable = middle;
        } else {
            stable = middle;
        }
    }
    if (stable - unstable).abs() > tolerance {
        return Err(AzothError::SolverNotConverged {
            iterations,
            residual: (stable - unstable).abs(),
            tolerance,
        });
    }
    Ok(0.5 * (stable + unstable))
}
