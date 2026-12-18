//! `eos.water_dew_point_temperature` - the temperature a gas condenses water at.
//!
//! NeqSim's `WaterDewPointTemperatureFlash`, reached through
//! `ThermodynamicOperations.waterDewPointTemperatureFlash()`. Spec:
//! `specs/models/eos/water_dew_point_temperature.toml`. Oracle:
//! `validation/neqsim/captures/water_dew_point_probe.tsv`.
//!
//! # The second phase is *stated*, not found
//!
//! Every other saturation operation this crate ports asks a flash where a phase appears.
//! This one does not: it calls `setNumberOfPhases(2)`, sets phase 1 to `1e-30` on every
//! component but one `water`-or-`MEG` at `1.0`, and walks the temperature until that
//! phase's water fugacity matches the vapour's. So it is the one water-family operation
//! that does **not** rest on the seeding [`crate::tp_multiflash`] declines - which is four
//! constructs and not two, as that module's "What is not here" sets out. The phase is
//! prescribed here, and nothing has to find it.
//!
//! # It is a fixed point with a fixed gain, and that is not a detail
//!
//! `funk = z_k - beta_0 * phi_1k / phi_0k`, then `T += 100.0 * funk` - **a hundred
//! kelvin per unit of residual**, not a Newton step. The root `funk = 0` is the
//! incipient-dew condition `z_k phi_vapour = 1 * phi_liquid` with the aqueous phase's
//! water at unit mole fraction, and the fixed point walks to it at a rate this gain
//! fixes. A port that solved the same condition by Newton would return the same
//! temperature and not the same path, so the seed - the component's own
//! `melting_point_temperature`, `273.15` K for water against a triple point of
//! `273.16` - and the gain are both carried.
//!
//! # The maximum, and the zero
//!
//! The class loops over *every* component named `water` or `MEG`, whatever its mole
//! fraction, and returns the **largest** temperature it reached. When a fluid has
//! neither, `maxTemperature` stays at its initialised `0.0` and the class writes a
//! zero temperature - which this port refuses rather than returns, because a zero
//! kelvin is not a state [`ThermodynamicTemperature`] represents. That refusal is
//! stated in the spec rather than patched over.

use azoth_core::units::{Pressure, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::Cubic;
use crate::mixture::{Mixture, RootSide};
use crate::model_gen;
use crate::results::WaterDewPointTemperatureResult;

/// The residual the fixed point stops on, in mole fraction. NeqSim's own `1e-7`.
const TOLERANCE: f64 = 1.0e-7;

/// NeqSim's own `maxNumberOfIterations`.
const MAXIMUM_ITERATIONS: u32 = 10_000;

/// The temperature step per unit of residual, in kelvin: NeqSim's own `100.0 * funk`.
const GAIN: f64 = 100.0;

/// The mole fraction every non-target component of the incipient phase is given:
/// NeqSim's own `1e-30`.
const TRACE: f64 = 1.0e-30;

/// The two components the class seeds an incipient phase from.
///
/// NeqSim matches them with `equals("water") || equals("MEG")`, and its own table spells
/// the second one in capitals. This library's spells it `meg`, so the match is made
/// case-insensitively: the *substances* are the same two, and a caller cannot express
/// NeqSim's spelling of the glycol here.
const TARGETS: [&str; 2] = ["water", "meg"];

/// `WaterDewPointTemperatureFlash.FUGACITY_TOLERANCE`, the mixed-liquid route's stop.
const MIXED_LIQUID_TOLERANCE: f64 = 1.0e-9;

/// The mixed-liquid bracket's floor, the class's `minimum`.
const MIXED_LIQUID_MINIMUM_TEMPERATURE: f64 = 100.0;

/// The dissolved-composition loop's relative stop, the class's own `1e-9`.
const MIXED_LIQUID_DISSOLVED_TOLERANCE: f64 = 1.0e-9;

/// The dissolved-composition loop's cap, the class's own `100`.
const MIXED_LIQUID_DISSOLVED_STEPS: u32 = 100;

/// The most incipient liquid the water-rich branch accepts, the class's own `0.5`.
const MIXED_LIQUID_MAXIMUM_DISSOLVED: f64 = 0.5;

/// One component's fixed point, and what it cost.
struct Walk {
    temperature: f64,
    residual: f64,
    iterations: u32,
    converged: bool,
}

/// The incipient phase's composition: every component at [`TRACE`], the target at one.
fn incipient(index: usize, count: usize) -> Vec<f64> {
    let mut x = vec![TRACE; count];
    x[index] = 1.0;
    x
}

/// The fixed point on one target component.
///
/// `feed` is the overall composition, which is phase 0's - the class never changes it.
fn walk(mixture: &Mixture, p: Pressure, feed: &[f64], index: usize, seed: f64) -> Result<Walk> {
    let x = incipient(index, mixture.len());
    let mut temperature = seed;
    let mut residual = 0.0;
    let mut iterations = 0;
    let mut converged = false;
    while iterations < MAXIMUM_ITERATIONS {
        iterations += 1;
        let reduced = mixture.reduced_parameters(kelvins(temperature), p)?;
        let vapour = mixture.phase_state(&reduced, feed, RootSide::Vapour)?;
        let aqueous = mixture.phase_state(&reduced, &x, RootSide::Liquid)?;
        // `beta_0` is phase 0's own fraction, which `setNumberOfPhases(2)` leaves at one:
        // the second phase is incipient, so its amount is zero and the first phase is the
        // whole of the fluid. The ratio is taken in logs because the two coefficients span
        // orders of magnitude at a water mole fraction of `3.5e-5`.
        residual = feed[index] - (aqueous.ln_phi[index] - vapour.ln_phi[index]).exp();
        temperature += GAIN * residual;
        if residual.abs() < TOLERANCE {
            converged = true;
            break;
        }
    }
    Ok(Walk {
        temperature,
        residual,
        iterations,
        converged,
    })
}

/// The mixed-liquid dew point: the route `waterDewPointTemperatureFlash(true)` takes.
///
/// **This is not the prescribed-phase walk above.** With `allowDissolvedComponents`, the
/// incipient liquid holds every dissolved species at its gas/liquid fugacity equality while
/// water closes the sum, and the temperature is bracketed `[100 K, 0.95 Tc]` then refined by
/// regula falsi at `1e-9`. The CPA water boundary calls this route; the legacy id above keeps
/// the `false` route and its `1e-7` fixed point.
pub(crate) struct MixedLiquidDewPoint {
    /// The dew temperature, K.
    pub temperature: f64,
    /// `ln(f_gas_water / f_liquid_water)` at the answer.
    pub residual: f64,
    /// The incipient liquid's composition at the answer.
    pub liquid_composition: Vec<f64>,
}

/// The temperature a gas condenses a water-rich liquid at, with the dissolved species in it.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` does not match the mixture, names no positive water,
///   or forms no water-rich incipient liquid.
/// * [`AzothError::SolverNotConverged`] if the bracket or the regula falsi fails.
pub(crate) fn mixed_liquid_water_dew_point(
    mixture: &Mixture,
    p: Pressure,
    z: &[f64],
) -> Result<MixedLiquidDewPoint> {
    if z.len() != mixture.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a feed for {} components has {} entries",
                mixture.len(),
                z.len()
            ),
        ));
    }
    let water = mixture.index_of("water").ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "the mixed-liquid dew point needs water, and the fluid has none".to_owned(),
        )
    })?;
    if !z[water].is_finite() || z[water] <= 0.0 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "`water` carries {} and the mixed-liquid route needs a positive water mole \
                 fraction",
                z[water]
            ),
        ));
    }

    let dry = 1.0 - z[water];
    let mut liquid = vec![0.0; mixture.len()];
    for (index, fraction) in z.iter().enumerate() {
        liquid[index] = if index == water {
            if dry > 0.0 { 0.9999 } else { 1.0 }
        } else if dry > 0.0 {
            1.0e-4 * fraction / dry
        } else {
            0.0
        };
    }

    let component = &mixture.components()[water];
    let maximum = 0.95 * component.tc.value;
    let start =
        MIXED_LIQUID_MINIMUM_TEMPERATURE.max(maximum.min(component.melting_point_temperature));
    let mut lower = start;
    let mut upper = start;
    let mut lower_residual = mixed_liquid_residual(mixture, p, z, &mut liquid, water, lower)?;
    let mut upper_residual = lower_residual;
    while lower_residual < 0.0 && lower > MIXED_LIQUID_MINIMUM_TEMPERATURE {
        lower = MIXED_LIQUID_MINIMUM_TEMPERATURE.max(lower - 10.0);
        lower_residual = mixed_liquid_residual(mixture, p, z, &mut liquid, water, lower)?;
    }
    while upper_residual > 0.0 && upper < maximum {
        upper = maximum.min(upper + 10.0);
        upper_residual = mixed_liquid_residual(mixture, p, z, &mut liquid, water, upper)?;
    }
    if lower_residual < 0.0 || upper_residual > 0.0 {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: lower_residual,
            tolerance: MIXED_LIQUID_TOLERANCE,
        });
    }

    for iteration in 0..100 {
        let mut temperature =
            lower - lower_residual * (upper - lower) / (upper_residual - lower_residual);
        if iteration % 2 == 1
            || !temperature.is_finite()
            || temperature <= lower
            || temperature >= upper
        {
            temperature = 0.5 * (lower + upper);
        }
        let value = mixed_liquid_residual(mixture, p, z, &mut liquid, water, temperature)?;
        if value.abs() <= MIXED_LIQUID_TOLERANCE {
            return Ok(MixedLiquidDewPoint {
                temperature,
                residual: value,
                liquid_composition: liquid,
            });
        }
        if value > 0.0 {
            lower = temperature;
            lower_residual = value;
        } else {
            upper = temperature;
            upper_residual = value;
        }
    }

    Err(AzothError::SolverNotConverged {
        iterations: 100,
        residual: lower_residual.max(upper_residual.abs()),
        tolerance: MIXED_LIQUID_TOLERANCE,
    })
}

/// The gas and liquid log fugacity coefficients at a trial state.
fn mixed_liquid_states(
    mixture: &Mixture,
    p: Pressure,
    temperature: f64,
    gas_composition: &[f64],
    liquid_composition: &[f64],
) -> Result<(Vec<f64>, Vec<f64>)> {
    let reduced = mixture.reduced_parameters(kelvins(temperature), p)?;
    let gas = mixture.phase_state(&reduced, gas_composition, RootSide::Vapour)?;
    let liquid = mixture.phase_state(&reduced, liquid_composition, RootSide::Liquid)?;
    Ok((gas.ln_phi, liquid.ln_phi))
}

/// The mixed-liquid residual at a trial temperature, updating the incipient composition.
fn mixed_liquid_residual(
    mixture: &Mixture,
    p: Pressure,
    z: &[f64],
    liquid: &mut [f64],
    water: usize,
    temperature: f64,
) -> Result<f64> {
    for _ in 0..MIXED_LIQUID_DISSOLVED_STEPS {
        let (gas, coefficients) = mixed_liquid_states(mixture, p, temperature, z, liquid)?;
        let mut next = vec![0.0; z.len()];
        let mut total = 0.0;
        for index in 0..z.len() {
            if index == water {
                continue;
            }
            next[index] = if z[index] == 0.0 {
                0.0
            } else {
                (z[index].ln() + gas[index] - coefficients[index]).exp()
            };
            total += next[index];
        }
        if !total.is_finite() || total >= MIXED_LIQUID_MAXIMUM_DISSOLVED {
            return Err(AzothError::invalid_input(
                "z",
                "No water-rich incipient liquid; use the full multiphase operation".to_owned(),
            ));
        }
        next[water] = 1.0 - total;
        let mut difference: f64 = 0.0;
        for index in 0..z.len() {
            let value = (next[index] - liquid[index]).abs() / (1.0e-12 + next[index]);
            difference = difference.max(value);
            liquid[index] = next[index];
        }
        if difference <= MIXED_LIQUID_DISSOLVED_TOLERANCE {
            let (gas, coefficients) = mixed_liquid_states(mixture, p, temperature, z, liquid)?;
            let value = z[water].ln() + gas[water] - next[water].ln() - coefficients[water];
            if !value.is_finite() {
                return Err(AzothError::out_of_range(
                    "P",
                    p.value,
                    "Non-finite water fugacity in the mixed-liquid dew point",
                ));
            }
            return Ok(value);
        }
    }
    Err(AzothError::SolverNotConverged {
        iterations: MIXED_LIQUID_DISSOLVED_STEPS,
        residual: f64::NAN,
        tolerance: MIXED_LIQUID_DISSOLVED_TOLERANCE,
    })
}

/// The temperature a gas condenses water at, by NeqSim's `WaterDewPointTemperatureFlash`.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `components` and `z` are not the same length, if `z`
///   does not name a `water` or `MEG` component at a positive mole fraction, or if that
///   component's `melting_point_temperature` is absent - which is a card's substance.
pub fn water_dew_point_temperature(
    components: &[String],
    z: &[f64],
    p: Pressure,
    cubic: Cubic,
) -> Result<WaterDewPointTemperatureResult> {
    let spec = &model_gen::WATER_DEW_POINT_TEMPERATURE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;

    if components.len() != z.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "{} components and {} mole fractions",
                components.len(),
                z.len()
            ),
        ));
    }

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _) = crate::databank::mixture_of(&names, cubic, None)?;
    let walk = choose_target_walk(&mixture, components, z, p)?;

    Ok(WaterDewPointTemperatureResult {
        temperature: kelvins(walk.temperature),
        residual: walk.residual,
        iterations: walk.iterations,
        converged: walk.converged,
        warnings,
    })
}

/// Select and run the target walk on an already-built mixture.
fn choose_target_walk(
    mixture: &Mixture,
    components: &[String],
    z: &[f64],
    p: Pressure,
) -> Result<Walk> {
    let mut best: Option<Walk> = None;
    for (index, name) in components.iter().enumerate() {
        let lowered = name.trim().to_lowercase();
        if !TARGETS.contains(&lowered.as_str()) {
            continue;
        }
        // The class seeds from every `water` or `MEG` component whatever its mole
        // fraction, so a trace one walks too; a zero would make the residual `-ratio` and
        // is refused here rather than walked, which the spec states.
        if !z[index].is_finite() || z[index] <= 0.0 {
            return Err(AzothError::invalid_input(
                "z",
                format!(
                    "`{name}` is the phase this model seeds from and its mole fraction is \
                     {}, so there is no dew point to find - NeqSim walks it anyway and \
                     answers a number that is not one",
                    z[index]
                ),
            ));
        }
        let seed = mixture.components()[index].melting_point_temperature;
        if !seed.is_finite() || seed <= 0.0 {
            return Err(AzothError::invalid_input(
                "components",
                format!(
                    "`{name}` carries no melting-point temperature, which is the \
                     temperature the fixed point starts from; a card's substance has none, \
                     and seeding at zero kelvin is not a state this library represents"
                ),
            ));
        }
        let result = walk(mixture, p, z, index, seed)?;
        if best
            .as_ref()
            .is_none_or(|held| result.temperature > held.temperature)
        {
            best = Some(result);
        }
    }
    best.ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "the fluid names neither `water` nor `MEG`, which are the two components this \
             model seeds an incipient phase from. NeqSim writes a zero temperature there; \
             this refuses."
                .to_string(),
        )
    })
}

/// The fixed-point water dew point on a caller-built mixture, including a CPA one.
///
/// # Errors
/// As [`water_dew_point_temperature`], without the spec range check.
pub fn water_dew_point_temperature_for_mixture(
    mixture: &Mixture,
    components: &[String],
    z: &[f64],
    p: Pressure,
) -> Result<WaterDewPointTemperatureResult> {
    if components.len() != z.len() || components.len() != mixture.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "{} components, {} mole fractions and a {}-component mixture",
                components.len(),
                z.len(),
                mixture.len()
            ),
        ));
    }
    let walk = choose_bracket_walk(mixture, components, z, p)?;
    Ok(WaterDewPointTemperatureResult {
        temperature: kelvins(walk.temperature),
        residual: walk.residual,
        iterations: walk.iterations,
        converged: walk.converged,
        warnings: Vec::new(),
    })
}

const BRACKET_FUGACITY_TOLERANCE: f64 = 1.0e-9;
const BRACKET_MINIMUM_TEMPERATURE: f64 = 100.0;
const BRACKET_STEP: f64 = 10.0;
const BRACKET_ITERATIONS: u32 = 100;

fn log_dew_residual(
    mixture: &Mixture,
    p: Pressure,
    feed: &[f64],
    index: usize,
    temperature: f64,
) -> Result<f64> {
    let x = incipient(index, mixture.len());
    let reduced = mixture.reduced_parameters(kelvins(temperature), p)?;
    let vapour = mixture.phase_state(&reduced, feed, RootSide::Vapour)?;
    let aqueous = mixture.phase_state(&reduced, &x, RootSide::Liquid)?;
    let value = feed[index].ln() + vapour.ln_phi[index] - aqueous.ln_phi[index];
    if !value.is_finite() {
        return Err(AzothError::property_unavailable(
            "water dew point",
            "a finite logarithmic fugacity residual",
            format!("the residual at {temperature} K is {value}"),
        ));
    }
    Ok(value)
}

fn solve_bracket_target(
    mixture: &Mixture,
    p: Pressure,
    feed: &[f64],
    index: usize,
) -> Result<Walk> {
    let component = &mixture.components()[index];
    let minimum = BRACKET_MINIMUM_TEMPERATURE;
    let maximum = 0.95 * component.tc.value;
    let mut lower = minimum.max(maximum.min(component.melting_point_temperature));
    let mut upper = lower;
    let mut lower_residual = log_dew_residual(mixture, p, feed, index, lower)?;
    let mut upper_residual = lower_residual;
    while lower_residual < 0.0 && lower > minimum {
        lower = minimum.max(lower - BRACKET_STEP);
        lower_residual = log_dew_residual(mixture, p, feed, index, lower)?;
    }
    while upper_residual > 0.0 && upper < maximum {
        upper = maximum.min(upper + BRACKET_STEP);
        upper_residual = log_dew_residual(mixture, p, feed, index, upper)?;
    }
    if lower_residual < 0.0 || upper_residual > 0.0 {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: lower_residual,
            tolerance: BRACKET_FUGACITY_TOLERANCE,
        });
    }
    let mut evaluations = 0;
    for iteration in 0..BRACKET_ITERATIONS {
        let mut temperature = lower
            - lower_residual * (upper - lower) / (upper_residual - lower_residual);
        if iteration % 2 == 1
            || !temperature.is_finite()
            || temperature <= lower
            || temperature >= upper
        {
            temperature = 0.5 * (lower + upper);
        }
        evaluations += 1;
        let value = log_dew_residual(mixture, p, feed, index, temperature)?;
        if value.abs() <= BRACKET_FUGACITY_TOLERANCE {
            return Ok(Walk {
                temperature,
                residual: value,
                iterations: evaluations,
                converged: true,
            });
        }
        if value > 0.0 {
            lower = temperature;
            lower_residual = value;
        } else {
            upper = temperature;
            upper_residual = value;
        }
    }
    Err(AzothError::SolverNotConverged {
        iterations: BRACKET_ITERATIONS,
        residual: lower_residual,
        tolerance: BRACKET_FUGACITY_TOLERANCE,
    })
}

fn choose_bracket_walk(
    mixture: &Mixture,
    components: &[String],
    z: &[f64],
    p: Pressure,
) -> Result<Walk> {
    let mut best: Option<Walk> = None;
    for (index, name) in components.iter().enumerate() {
        let lowered = name.trim().to_lowercase();
        if !TARGETS.contains(&lowered.as_str()) {
            continue;
        }
        if !z[index].is_finite() || z[index] <= 0.0 {
            continue;
        }
        let result = solve_bracket_target(mixture, p, z, index)?;
        if best
            .as_ref()
            .is_none_or(|held| result.temperature > held.temperature)
        {
            best = Some(result);
        }
    }
    best.ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "the fluid needs a positive water or MEG mole fraction for a water dew point",
        )
    })
}
