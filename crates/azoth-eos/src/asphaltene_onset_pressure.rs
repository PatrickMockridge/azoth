//! `eos.asphaltene_onset_pressure` - where a solid asphaltene appears as pressure falls.
//!
//! NeqSim's `AsphalteneOnsetPressureFlash`: a walk down from the start pressure, a
//! solid-check flash at every trial, a bisection on the first change in whether a
//! precipitate is present, and - when asked - the same search continued below the upper
//! onset for the pressure where the precipitate re-dissolves. Spec:
//! `specs/models/eos/asphaltene_onset_pressure.toml`. Oracle:
//! `validation/neqsim/captures/asphaltene_remainder_probe.tsv`.
//!
//! **The layer underneath is `eos.tp_solid_flash`**, the `SolidFlash` route a `TPflash`
//! takes when `setSolidPhaseCheck` named a component. The class's own pressure is bara;
//! this kernel reproduces its arithmetic in bara and converts once at the boundary.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::asphaltene_solid::is_asphaltene;
use crate::model_gen;
use crate::results::AsphalteneOnsetPressureResult;
use crate::tp_solid_flash::tp_solid_flash;

/// The class's `MAX_ITERATIONS`.
const MAXIMUM_ITERATIONS: u32 = 100;

/// The class's bisection cap, shared by the upper and lower searches.
const BISECTION_LIMIT: u32 = 60;

/// The class's default `minPressure`, bara.
const DEFAULT_MINIMUM_PRESSURE: f64 = 1.0;

/// The class's default `pressureStep`, bara.
const DEFAULT_STEP: f64 = 5.0;

/// The class's default `pressureTolerance`, bara.
const DEFAULT_TOLERANCE: f64 = 0.1;

/// NeqSim's pressure unit, the class's own arithmetic's scale.
const BARA: f64 = 1.0e5;

/// A flash at the trial state; the solid route is `eos.tp_solid_flash`'s.
fn solid_fraction(
    components: &[String],
    asphaltene: &str,
    temperature: f64,
    pressure_bara: f64,
    z: &[f64],
    eos: &str,
) -> Result<f64> {
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let result = tp_solid_flash(
        &names,
        asphaltene,
        kelvins(temperature),
        pascals(pressure_bara * BARA),
        z,
        eos,
    )?;
    Ok(result.solid_fraction)
}

/// Whether a state carries a material asphaltene precipitate, the class's
/// `AsphalteneOnsetFlashSupport.hasPrecipitate`.
fn has_precipitate(
    components: &[String],
    asphaltene: &str,
    temperature: f64,
    pressure_bara: f64,
    z: &[f64],
    eos: &str,
) -> Result<bool> {
    Ok(solid_fraction(components, asphaltene, temperature, pressure_bara, z, eos)? > 1.0e-10)
}

/// The onset pressure of a solid asphaltene.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is the wrong length or does not sum to one; if
///   the feed names no single asphaltene or the named one carries no inventory; if the
///   step, tolerance or range is not positive; or if the start lies below the minimum.
/// * [`AzothError::SolverNotConverged`] if the start is already precipitated, the scan
///   exhausts its budget, or a bisection does not close.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn asphaltene_onset_pressure(
    components: &[String],
    z: &[f64],
    temperature: ThermodynamicTemperature,
    start_pressure: Pressure,
    eos: &str,
    min_pressure: Option<Pressure>,
    pressure_step: Option<Pressure>,
    pressure_tolerance: Option<Pressure>,
    search_lower_onset: Option<bool>,
    asphaltene_component: Option<&str>,
) -> Result<AsphalteneOnsetPressureResult> {
    let spec = &model_gen::ASPHALTENE_ONSET_PRESSURE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "temperature" => Some(temperature.value),
            "start_pressure" => Some(start_pressure.value),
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

    let minimum = min_pressure.map_or(DEFAULT_MINIMUM_PRESSURE, |value| value.value / BARA);
    let step = pressure_step.map_or(DEFAULT_STEP, |value| value.value / BARA);
    let tolerance = pressure_tolerance.map_or(DEFAULT_TOLERANCE, |value| value.value / BARA);
    let lower = search_lower_onset.unwrap_or(true);
    let start = start_pressure.value / BARA;
    let t = temperature.value;

    if !minimum.is_finite() || minimum <= 0.0 {
        return Err(AzothError::invalid_input(
            "min_pressure",
            "the minimum pressure must be finite and positive".to_owned(),
        ));
    }
    if !step.is_finite() || step <= 0.0 {
        return Err(AzothError::invalid_input(
            "pressure_step",
            "the step must be finite and positive".to_owned(),
        ));
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(AzothError::invalid_input(
            "pressure_tolerance",
            "the tolerance must be finite and positive".to_owned(),
        ));
    }
    if !start.is_finite() || start <= 0.0 || start < minimum {
        return Err(AzothError::invalid_input(
            "start_pressure",
            format!(
                "the start {start} bara is not a positive pressure at or above the minimum {minimum} bara"
            ),
        ));
    }

    let present =
        |pressure_bara: f64| has_precipitate(components, asphaltene, t, pressure_bara, z, eos);

    // **A start that already carries a precipitate does not prove an onset at the start**;
    // the class throws `IllegalStateException` and the caller must choose a higher start.
    let start_fraction = solid_fraction(components, asphaltene, t, start, z, eos)?;
    if start_fraction > 1.0e-10 {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: start_fraction,
            tolerance: 1.0e-10,
        });
    }

    let mut previous = start;
    let mut iteration = 0;
    while previous > minimum {
        if iteration >= MAXIMUM_ITERATIONS {
            return Err(AzothError::SolverNotConverged {
                iterations: iteration,
                residual: previous - minimum,
                tolerance: step,
            });
        }
        let current = (previous - step).max(minimum);
        if current == previous {
            return Err(AzothError::invalid_input(
                "pressure_step",
                "the step is too small to advance the search".to_owned(),
            ));
        }
        if present(current)? {
            let onset = bisect(&present, previous, current, tolerance)?;
            let lower_onset = if lower {
                find_lower_onset(&present, current, minimum, step, tolerance)?
            } else {
                None
            };
            // The class reports the fraction just below the onset, where the precipitate
            // is present: `max(min, onset - tolerance)`.
            let state = (onset - tolerance).max(minimum);
            let solid = solid_fraction(components, asphaltene, t, state, z, eos)?;
            let precipitated_fraction = if z[index] > 1.0e-20 {
                (solid / z[index]).min(1.0)
            } else {
                0.0
            };
            return Ok(AsphalteneOnsetPressureResult {
                onset_pressure: Some(onset * BARA),
                lower_onset_pressure: lower_onset.map(|value| value * BARA),
                onset_found: true,
                precipitated_fraction,
                warnings,
            });
        }
        previous = current;
        iteration += 1;
    }

    Ok(AsphalteneOnsetPressureResult {
        onset_pressure: None,
        lower_onset_pressure: None,
        onset_found: false,
        precipitated_fraction: 0.0,
        warnings,
    })
}

/// The class's `refinePressure`: bisection on a bracket whose upper end is stable.
fn bisect(
    present: &impl Fn(f64) -> Result<bool>,
    stable_pressure: f64,
    unstable_pressure: f64,
    tolerance: f64,
) -> Result<f64> {
    let mut high = stable_pressure;
    let mut low = unstable_pressure;
    let mut iterations = 0;
    while high - low > tolerance && iterations < BISECTION_LIMIT {
        iterations += 1;
        let middle = 0.5 * (high + low);
        if present(middle)? {
            low = middle;
        } else {
            high = middle;
        }
    }
    if high - low > tolerance {
        return Err(AzothError::SolverNotConverged {
            iterations,
            residual: high - low,
            tolerance,
        });
    }
    Ok(0.5 * (high + low))
}

/// The class's `searchLowerOnset`: walk from a precipitated pressure to the first stable
/// one and bisect it, returning `None` when the precipitate persists to the minimum.
fn find_lower_onset(
    present: &impl Fn(f64) -> Result<bool>,
    unstable_pressure: f64,
    minimum: f64,
    step: f64,
    tolerance: f64,
) -> Result<Option<f64>> {
    let mut previous = unstable_pressure;
    for _ in 0..MAXIMUM_ITERATIONS {
        if previous <= minimum {
            break;
        }
        let current = (previous - step).max(minimum);
        if current == previous {
            break;
        }
        if !present(current)? {
            let mut unstable = previous;
            let mut stable = current;
            let mut iterations = 0;
            while unstable - stable > tolerance && iterations < BISECTION_LIMIT {
                iterations += 1;
                let middle = 0.5 * (unstable + stable);
                if present(middle)? {
                    unstable = middle;
                } else {
                    stable = middle;
                }
            }
            return Ok(Some(0.5 * (unstable + stable)));
        }
        previous = current;
    }
    Ok(None)
}
