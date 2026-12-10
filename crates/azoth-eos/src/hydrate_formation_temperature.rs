//! `eos.hydrate_formation_temperature` - the temperature at which a fluid's hydrate appears.
//!
//! ```text
//! solve  f_w^hydrate(T, P, fugacities) / f_w^fluid(T, P) - 1 = 0   for T
//! ```
//!
//! NeqSim's `HydrateFormationTemperatureFlash`. Each trial is a full flash of the fluid,
//! because the guests' fugacities come from the gas it produces - which is what NeqSim's
//! `setFug` copies in before every occupancy evaluation - and then the hydrate's water
//! fugacity is built from those by [`crate::hydrate`].
//!
//! # What settles the answer
//!
//! Water. The hydrate and the fluid meet where water's fugacity is the same in both, and the
//! two structures are evaluated at every trial because the **lower** coefficient is the stable
//! hydrate - so the structure is an output of the same comparison the temperature is.
//!
//! # The reference, and why the fluid's equation is an input
//!
//! The coefficient's third term is `ln(f_w^ref/f_w^fluid)`, and `f_w^ref` is the fugacity of
//! pure water on **the same cubic the fluid runs** - NeqSim builds it from a one-component
//! phase of the host's own class. It is computed here from a water-only mixture rather than
//! taken, so the model needs to know the equation; it reads it from the mixture itself.

use azoth_core::units::{Pressure, kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::databank;
use crate::hydrate;
use crate::hydrate_inhibitor_wt::{PhaseLabel, label};
use crate::mixture::{Mixture, RootSide};
use crate::model_gen;
use crate::pt_flash::pt_flash;
use crate::results::{HydrateFormationTemperatureResult, HydrateStructure, PtFlashResult};
use crate::tp_multiflash::{Inventory, tp_multiflash};

/// The fugacity of pure water at a state on the cubic the fluid runs, in Pa.
///
/// NeqSim's `refPhase` is a one-component phase of the *host's* class - an SRK phase for an
/// SRK fluid, not `ComponentWater` - and this builds the same thing: the same cubic, water
/// alone, on the liquid root.
///
/// # Errors
/// * [`AzothError`] from the water-only mixture's own state.
fn reference_water_fugacity(mixture: &Mixture, t: f64, p: f64) -> Result<f64> {
    let water = databank::pure_reference_mixture_of("water", mixture)?;
    let reduced = water.reduced_parameters(kelvins(t), pascals(p))?;
    let state = water.phase_state(&reduced, &[1.0], RootSide::Liquid)?;
    Ok(state.ln_phi[0].exp() * p)
}

/// The guests' fugacities at a flash of the fluid, in Pa.
///
/// From the **vapour** phase's composition and coefficients, which is the phase NeqSim's
/// `setFug` reads. A single-phase feed has no vapour to read, so the feed's own composition is
/// its phase composition - and the fugacity coefficients come from whichever phase the flash
/// says it is.
fn guest_fugacities(flash: &PtFlashResult, z: &[f64], p: f64) -> Vec<f64> {
    let composition = match flash.phase {
        crate::results::Phase::TwoPhase => flash.y.clone(),
        _ => z.to_vec(),
    };
    let ln_phi = match flash.phase {
        crate::results::Phase::AllLiquid => &flash.ln_phi_liquid,
        _ => &flash.ln_phi_vapour,
    };
    composition
        .iter()
        .zip(ln_phi)
        .map(|(fraction, coefficient)| fraction * coefficient.exp() * p)
        .collect()
}

/// The temperature at which a fluid's hydrate appears, at a pressure.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the mixture was not resolved for a hydrate - build it
///   with [`hydrate::hydrate_mixture_of`], which is what attaches the guests' tables.
/// * [`AzothError::OutOfRange`] if `P` is not positive, or if a trial temperature's cavity sum
///   has no value.
/// * [`AzothError::SolverNotConverged`] if the scan finds no sign change or the bisection hits
///   its cap.
pub fn hydrate_formation_temperature(
    mixture: &Mixture,
    p: Pressure,
    z: &[f64],
) -> Result<HydrateFormationTemperatureResult> {
    hydrate_formation_temperature_on(mixture, p, z, Inventory::TwoPhase)
}

/// The hydrate formation temperature on a prebuilt mixture and a caller's phase inventory.
///
/// The public id keeps the two-phase cubic flash. The CPA water boundary passes
/// [`Inventory::Multiflash`], because NeqSim's hydrate flash sets `setMultiPhaseCheck(true)`
/// and the aqueous phase's water fugacity is the one an oil- and inhibitor-bearing fluid's
/// boundary needs.
///
/// # Errors
/// As [`hydrate_formation_temperature`].
pub(crate) fn hydrate_formation_temperature_on(
    mixture: &Mixture,
    p: Pressure,
    z: &[f64],
    inventory: Inventory,
) -> Result<HydrateFormationTemperatureResult> {
    let spec = &model_gen::HYDRATE_FORMATION_TEMPERATURE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| (quantity == "P").then_some(p.value),
        &mut warnings,
    )?;

    let hydration = mixture.hydration().ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "this mixture was not resolved for a hydrate; `hydrate_mixture_of` is what \
             attaches the guests' tables"
                .to_string(),
        )
    })?;
    let water_index = hydration
        .water_index
        .expect("the resolver refuses no water");

    let algorithm = crate::algorithm_of(spec)?;
    let bracket = algorithm.bracket.ok_or_else(|| {
        AzothError::invalid_input(
            "algorithm",
            "this procedure needs a `[algorithm.bracket]` to scan for the sign change, and \
             the spec declares none"
                .to_string(),
        )
    })?;

    let residual = |t: f64| -> Result<f64> {
        hydrate_residual(mixture, p, z, hydration, water_index, t, inventory)
    };

    // The scan, then the bisection: a hydrate's formation temperature is monotone in pressure
    // at fixed composition, and a linear scan is what the spec declares.
    let steps = bracket.steps.max(2);
    let mut iterations = 0;
    let mut lower: Option<(f64, f64)> = None;
    let mut previous: Option<(f64, f64)> = None;
    let mut bracket_found = None;
    for step in 0..steps {
        let fraction = step as f64 / (steps - 1) as f64;
        let t = bracket.lower + (bracket.upper - bracket.lower) * fraction;
        let value = residual(t)?;
        iterations += 1;
        if let Some((previous_t, previous_value)) = previous
            && previous_value * value <= 0.0
        {
            bracket_found = Some((previous_t, t));
            break;
        }
        previous = Some((t, value));
        lower = Some((t, value));
    }
    let (mut lo, mut hi) = bracket_found.ok_or(AzothError::SolverNotConverged {
        iterations,
        residual: lower.map(|(_, value)| value).unwrap_or(f64::NAN),
        tolerance: algorithm.tolerance,
    })?;
    let mut lo_value = residual(lo)?;
    iterations += 1;

    for _ in 0..algorithm.max_iterations {
        let mid = 0.5 * (lo + hi);
        let value = residual(mid)?;
        iterations += 1;
        if value.abs() < algorithm.tolerance || hi - lo < 1.0e-9 {
            return finish(
                mixture,
                p,
                z,
                hydration,
                water_index,
                mid,
                value,
                iterations,
                warnings,
                inventory,
            );
        }
        if lo_value * value <= 0.0 {
            hi = mid;
        } else {
            lo = mid;
            lo_value = value;
        }
    }

    Err(AzothError::SolverNotConverged {
        iterations,
        residual: 0.5 * (lo + hi),
        tolerance: algorithm.tolerance,
    })
}

/// The guests' fugacities and the water fugacity at a trial state.
///
/// **Two-phase** reads the vapour phase (or the feed), which is what the public id always
/// has. **Multiphase** is `HydrateFormationTemperatureFlash`: `setFug` reads the **gas**
/// phase's component fugacities, and `findWaterPhaseIndex` takes the phase with the largest
/// water mole fraction above `0.3`, else the gas.
fn inventory_fugacities(
    mixture: &Mixture,
    z: &[f64],
    water_index: usize,
    t: f64,
    p: f64,
    inventory: Inventory,
) -> Result<(Vec<f64>, f64)> {
    match inventory {
        Inventory::TwoPhase => {
            let flash = pt_flash(mixture, kelvins(t), pascals(p), z)?;
            let fugacities = guest_fugacities(&flash, z, p);
            let water = fugacities[water_index];
            Ok((fugacities, water))
        }
        Inventory::Multiflash => {
            let flash = tp_multiflash(mixture, kelvins(t), pascals(p), z)?;
            if flash.x.is_empty() {
                return Err(AzothError::out_of_range(
                    "P",
                    p,
                    "the multiphase flash returned no phase",
                ));
            }
            let reduced = mixture.reduced_parameters(kelvins(t), pascals(p))?;
            let mut labels = Vec::with_capacity(flash.x.len());
            for index in 0..flash.x.len() {
                labels.push(label(
                    mixture,
                    &reduced,
                    &flash.x[index],
                    flash.z_factor[index],
                )?);
            }
            let gas = labels
                .iter()
                .position(|candidate| *candidate == PhaseLabel::Gas)
                .ok_or_else(|| {
                    AzothError::out_of_range(
                        "P",
                        p,
                        "the hydrate fluid has no gas phase, which `setFug` reads its guests \
                         from",
                    )
                })?;
            // `findAqueousPhaseIndex`: the largest water mole fraction above `0.3`.
            let mut water_phase = None;
            let mut largest = 0.3;
            for (index, composition) in flash.x.iter().enumerate() {
                let water = composition.get(water_index).copied().unwrap_or(0.0);
                if water > largest {
                    largest = water;
                    water_phase = Some(index);
                }
            }
            let water_phase = water_phase.unwrap_or(gas);
            if flash.ln_phi[gas].len() < mixture.len()
                || flash.ln_phi[water_phase].len() <= water_index
            {
                return Err(AzothError::out_of_range(
                    "P",
                    p,
                    "a phase of the multiphase flash carries no fugacity coefficients",
                ));
            }
            let guests = flash.x[gas]
                .iter()
                .zip(&flash.ln_phi[gas])
                .map(|(fraction, ln_phi)| fraction * ln_phi.exp() * p)
                .collect();
            let water = flash.x[water_phase][water_index]
                * flash.ln_phi[water_phase][water_index].exp()
                * p;
            Ok((guests, water))
        }
    }
}

/// The class's own secant cap, `HydrateFormationTemperatureFlash.runTemperatureIterations`.
const CLASS_MAXIMUM_ITERATIONS: u32 = 50;

/// The class's own tolerance.
const CLASS_TOLERANCE: f64 = 1.0e-6;

/// The class's own solve: a secant from the input temperature, `1 - f_hyd/f_fluid`.
///
/// The public id keeps the spec's linear scan; this is the path
/// `HydrateFormationTemperatureFlash.run` takes at the pin, and the CPA water boundary uses
/// it because its residual is a multiphase flash and the scan would evaluate a hundred of
/// them. The root is the same; the cap and tolerance are the class's.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the mixture carries no hydration.
/// * [`AzothError::SolverNotConverged`] if the secant misses the class's tolerance in 50 steps.
pub(crate) fn hydrate_formation_temperature_class(
    mixture: &Mixture,
    p: Pressure,
    z: &[f64],
    start_temperature: f64,
    inventory: Inventory,
) -> Result<HydrateFormationTemperatureResult> {
    let hydration = mixture.hydration().ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "this mixture was not resolved for a hydrate; `hydrate_mixture_of` is what \
             attaches the guests' tables"
                .to_string(),
        )
    })?;
    let water_index = hydration
        .water_index
        .expect("the resolver refuses no water");
    let class_residual = |temperature: f64| -> Result<f64> {
        Ok(-hydrate_residual(
            mixture,
            p,
            z,
            hydration,
            water_index,
            temperature,
            inventory,
        )?)
    };

    let mut temperature = start_temperature.clamp(150.0, 350.0);
    let mut diff = class_residual(temperature)?;
    let mut old_temperature = temperature;
    let mut old_diff = 0.0;
    // Assigned at the top of every loop body before the secant reads them.
    let mut old_old_temperature: f64;
    let mut old_old_diff: f64;
    let mut lower = f64::NAN;
    let mut lower_residual = f64::NAN;
    let mut upper = f64::NAN;
    let mut upper_residual = f64::NAN;
    let mut iterations = 0;

    loop {
        iterations += 1;
        if diff > 0.0 {
            lower = temperature;
            lower_residual = diff;
        } else if diff < 0.0 {
            upper = temperature;
            upper_residual = diff;
        }
        old_old_temperature = old_temperature;
        old_temperature = temperature;
        old_old_diff = old_diff;
        old_diff = diff;

        let mut step = if iterations < 3 {
            (-diff * 5.0).clamp(-10.0, 10.0)
        } else {
            let derivative = (old_diff - old_old_diff) / (old_temperature - old_old_temperature);
            if derivative.is_finite() && derivative.abs() > 1.0e-10 {
                (old_diff / derivative).clamp(-10.0, 10.0)
            } else {
                (-diff * 3.0).clamp(-5.0, 5.0)
            }
        };
        if !step.is_finite() {
            step = if diff > 0.0 { -5.0 } else { 5.0 };
        }
        temperature -= step;

        // **Once the root is bracketed, a regula-falsi step with a bisection every fourth
        // trial**, the class's own guard against a flat secant.
        if lower.is_finite() && upper.is_finite() && lower < upper {
            let width = upper - lower;
            let interpolated = lower + width * lower_residual / (lower_residual - upper_residual);
            let margin = 0.1 * width;
            temperature = if iterations % 4 == 0
                || !interpolated.is_finite()
                || interpolated <= lower + margin
                || interpolated >= upper - margin
            {
                lower + 0.5 * width
            } else {
                interpolated
            };
        }
        temperature = temperature.clamp(150.0, 350.0);
        diff = class_residual(temperature)?;

        if iterations > 3 && diff.abs() > old_diff.abs() * 1.1 {
            temperature = 0.5 * (old_temperature + temperature);
            diff = class_residual(temperature)?;
        }
        if diff.is_finite() && diff.abs() <= CLASS_TOLERANCE {
            break;
        }
        if iterations >= CLASS_MAXIMUM_ITERATIONS {
            return Err(AzothError::SolverNotConverged {
                iterations,
                residual: diff,
                tolerance: CLASS_TOLERANCE,
            });
        }
    }

    finish(
        mixture,
        p,
        z,
        hydration,
        water_index,
        temperature,
        diff,
        iterations,
        Vec::new(),
        inventory,
    )
}

/// The hydrate-water fugacity residual at a trial state, in the public id's sign
/// (`f_hyd/f_fluid - 1`).
fn hydrate_residual(
    mixture: &Mixture,
    p: Pressure,
    z: &[f64],
    hydration: &hydrate::Hydration,
    water_index: usize,
    t: f64,
    inventory: Inventory,
) -> Result<f64> {
    let (fugacities, water_fugacity) =
        inventory_fugacities(mixture, z, water_index, t, p.value, inventory)?;
    // **Guo-Finch's reference is the empty lattice's vapour pressure**, so the pure-water
    // reference PVTsim needs is not computed for it - and on a CPA host it would be a CPA
    // phase, which is why the host model builds it rather than a plain cubic.
    let reference = match hydration.model {
        hydrate::HydrateModel::Pvtsim => reference_water_fugacity(mixture, t, p.value)?,
        hydrate::HydrateModel::GuoFinch => 0.0,
    };
    let (_structure, coefficient) = hydrate::stable_structure(
        &hydration.guests,
        &fugacities,
        hydration.model,
        t,
        p.value,
        reference,
    )?;
    Ok(coefficient * p.value / water_fugacity - 1.0)
}

/// The answer, with the structure the same comparison chose.
#[allow(clippy::too_many_arguments)]
fn finish(
    mixture: &Mixture,
    p: Pressure,
    z: &[f64],
    hydration: &hydrate::Hydration,
    water_index: usize,
    temperature: f64,
    residual: f64,
    iterations: u32,
    warnings: Vec<azoth_core::Warning>,
    inventory: Inventory,
) -> Result<HydrateFormationTemperatureResult> {
    let (fugacities, _water_fugacity) =
        inventory_fugacities(mixture, z, water_index, temperature, p.value, inventory)?;
    let reference = match hydration.model {
        hydrate::HydrateModel::Pvtsim => reference_water_fugacity(mixture, temperature, p.value)?,
        hydrate::HydrateModel::GuoFinch => 0.0,
    };
    let (structure, _coefficient) = hydrate::stable_structure(
        &hydration.guests,
        &fugacities,
        hydration.model,
        temperature,
        p.value,
        reference,
    )?;

    Ok(HydrateFormationTemperatureResult {
        temperature: kelvins(temperature),
        structure: if structure == 0 {
            HydrateStructure::StructureI
        } else {
            HydrateStructure::StructureIi
        },
        iterations,
        residual,
        warnings,
    })
}
