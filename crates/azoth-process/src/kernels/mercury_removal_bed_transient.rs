//! `process.mercury_removal_bed` - the transient step.
//!
//! The class keeps the axial grid in fields. This port is stateless: the grid, the elapsed
//! clock and the breakthrough state arrive as the caller's inputs and leave as outputs, so a
//! second step is a second call with the first call's vectors. `preload_fraction` is
//! `preloadBed`; a call without carried state is `initialiseTransientGrid`.
//!
//! **The degradation scales the capacity, not the rate.** `runTransient` computes
//! `effectiveCapacity = maxMercuryCapacity * degradationFactor` and leaves
//! `effectiveRateConstant` alone; the steady NTU is the path that multiplies the rate.
//!
//! **The Ergun drop reads the inlet's cached properties.** The class calls
//! `addComponent` on the outlet clone, which moves the mole counts but not the phase
//! composition or the density/viscosity caches, and it computes the drop before `init(0)`.
//! The values are the inlet's, and the port reads its own prepared inlet values.

use azoth_core::{AzothError, Result, Warning, WarningCode};

use crate::kernels::mercury_removal_bed::{
    ARRHENIUS_GAS_CONSTANT, BedFeed, BedOutcome, BedSettings, MERCURY_MOLAR_MASS_G,
    MG_PER_KG_PER_FRACTION, REMOVAL_CAP, REMOVAL_FLOOR, check_settings, ergun_drop, mercury_index,
    prepare_inlet,
};

/// The class's breakthrough threshold, the outlet/inlet concentration ratio that trips it.
const BREAKTHROUGH_THRESHOLD: f64 = 0.01;
/// The CFL factor on the cell transit time.
const CFL_FACTOR: f64 = 0.8;
/// The floor under the interstitial velocity in the CFL step.
const INTERSTITIAL_FLOOR: f64 = 1.0e-10;
/// A safety ceiling on the class's uncapped sub-stepping.
const MAX_SUB_STEPS: f64 = 10_000_000.0;
/// Below this the class computes no breakthrough ratio and no removal.
const CONCENTRATION_FLOOR: f64 = 1.0e-15;
/// The mass-transfer zone's low and high normalised concentrations.
const MTZ_LOW: f64 = 0.05;
const MTZ_HIGH: f64 = 0.95;

/// The carried state and the step a transient call takes.
pub struct TransientRequest<'a> {
    /// The step, seconds. Positive.
    pub time_step_s: f64,
    /// The axial cells.
    pub number_of_cells: usize,
    /// `preloadBed`: the initial fraction of the effective capacity, in `[0, 1]`.
    pub preload_fraction: Option<f64>,
    /// The carried loading as a sorbent mass fraction.
    pub cell_loading_fraction: Option<&'a [f64]>,
    /// The carried gas-phase mercury concentration, kg/m3.
    pub cell_concentration_kg_m3: Option<&'a [f64]>,
    /// The carried elapsed clock, hours.
    pub elapsed_time_hours: Option<f64>,
    /// The carried breakthrough flag.
    pub breakthrough_occurred: Option<bool>,
    /// The carried breakthrough time, hours.
    pub breakthrough_time_hours: Option<f64>,
}

/// One transient step.
///
/// # Errors
/// * [`AzothError::InvalidInput`] for a non-positive step, a carried state without both
///   vectors, a vector whose length is not `number_of_cells`, a negative carried entry, a
///   preload fraction outside `[0, 1]`, or a sub-step count above the safety ceiling.
/// * Whatever [`prepare_inlet`], the Ergun drop or the mixture raises.
pub fn mercury_removal_bed_transient(
    feed: &BedFeed<'_>,
    settings: &BedSettings,
    request: &TransientRequest<'_>,
) -> Result<BedOutcome> {
    let settings = settings.clamped();
    check_settings(&settings)?;
    if !(request.time_step_s.is_finite() && request.time_step_s > 0.0) {
        return Err(AzothError::invalid_input(
            "time_step",
            format!(
                "a transient step is positive, and {} is not",
                request.time_step_s
            ),
        ));
    }
    let mut warnings = Vec::new();
    let cells = request.number_of_cells.max(2);
    if request.number_of_cells < 2 {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            format!(
                "`setNumberOfCells` floors the count at 2; {} cells were read as {cells}",
                request.number_of_cells
            ),
        ));
    }

    let carried =
        request.cell_loading_fraction.is_some() || request.cell_concentration_kg_m3.is_some();
    let (mut loading, mut concentration, elapsed, mut breakthrough, mut breakthrough_time) =
        if carried {
            let loading_fraction = request.cell_loading_fraction.ok_or_else(|| {
                AzothError::invalid_input(
                    "cell_loading",
                    "a carried transient state needs both `cell_loading` and \
                     `cell_mercury_concentration`",
                )
            })?;
            let concentration_kg_m3 = request.cell_concentration_kg_m3.ok_or_else(|| {
                AzothError::invalid_input(
                    "cell_mercury_concentration",
                    "a carried transient state needs both `cell_loading` and \
                     `cell_mercury_concentration`",
                )
            })?;
            if loading_fraction.len() != cells || concentration_kg_m3.len() != cells {
                return Err(AzothError::invalid_input(
                    "number_of_cells",
                    format!(
                        "the carried vectors are {} and {} long, and `number_of_cells` is {cells}",
                        loading_fraction.len(),
                        concentration_kg_m3.len()
                    ),
                ));
            }
            if loading_fraction
                .iter()
                .any(|value| !value.is_finite() || *value < 0.0)
            {
                return Err(AzothError::invalid_input(
                    "cell_loading",
                    "a carried cell loading is finite and non-negative",
                ));
            }
            if concentration_kg_m3
                .iter()
                .any(|value| !value.is_finite() || *value < 0.0)
            {
                return Err(AzothError::invalid_input(
                    "cell_mercury_concentration",
                    "a carried cell concentration is finite and non-negative",
                ));
            }
            let elapsed = request.elapsed_time_hours.unwrap_or(0.0);
            if !elapsed.is_finite() || elapsed < 0.0 {
                return Err(AzothError::invalid_input(
                    "elapsed_time_hours",
                    "a carried elapsed clock is finite and non-negative",
                ));
            }
            (
                loading_fraction
                    .iter()
                    .map(|value| value * MG_PER_KG_PER_FRACTION)
                    .collect::<Vec<_>>(),
                concentration_kg_m3
                    .iter()
                    .map(|value| value / 1.0e-9)
                    .collect::<Vec<_>>(),
                elapsed,
                request.breakthrough_occurred.unwrap_or(false),
                request.breakthrough_time_hours,
            )
        } else {
            if request.elapsed_time_hours.is_some()
                || request.breakthrough_occurred.is_some()
                || request.breakthrough_time_hours.is_some()
            {
                return Err(AzothError::invalid_input(
                    "cell_loading",
                    "a carried elapsed or breakthrough state needs both grid vectors; a \
                     call without them starts from the class's zero grid",
                ));
            }
            (vec![0.0; cells], vec![0.0; cells], 0.0, false, None)
        };

    let effective_capacity_mg_kg = settings.max_mercury_capacity_fraction
        * MG_PER_KG_PER_FRACTION
        * settings.degradation_factor;
    if let Some(preload) = request.preload_fraction {
        if !(0.0..=1.0).contains(&preload) {
            return Err(AzothError::invalid_input(
                "preload_fraction",
                format!("a preload fraction is in [0, 1], and {preload} is not"),
            ));
        }
        loading.fill(preload * effective_capacity_mg_kg);
    }

    let inlet = prepare_inlet(feed, &settings)?;
    warnings.extend(inlet.warnings.iter().cloned());
    let area = std::f64::consts::PI / 4.0 * settings.bed_diameter_m * settings.bed_diameter_m;
    let bed_volume = area * settings.bed_length_m;
    let sorbent_mass =
        bed_volume * (1.0 - settings.void_fraction) * settings.sorbent_bulk_density_kg_m3;
    let superficial_velocity = feed.n / (inlet.gas_density_mol_m3 * area);
    let rate_constant = settings.reaction_rate_constant_per_s
        * (-settings.activation_energy_j_mol / ARRHENIUS_GAS_CONSTANT
            * (1.0 / feed.t.value - 1.0 / settings.reference_temperature_k))
            .exp();
    let mercury = mercury_index(feed.components);
    let elapsed_after = elapsed + request.time_step_s / 3600.0;

    let Some(mercury) = mercury else {
        warnings.push(Warning::new(
            WarningCode::MissingEvidence,
            "the fluid carries no mercury; the removal efficiency and lifetime are absent",
        ));
        warnings.push(Warning::new(
            WarningCode::FallbackToInput,
            "the no-mercury `runTransient` path computes no Ergun drop and the class keeps \
             its prior `pressureDrop` field; this stateless call publishes zero",
        ));
        let average_loading = loading.iter().sum::<f64>() / cells as f64;
        let bed_utilisation = if effective_capacity_mg_kg > 0.0 {
            average_loading / effective_capacity_mg_kg
        } else {
            0.0
        };
        return Ok(BedOutcome {
            outlet_n: feed.n,
            outlet_z: feed.z.to_vec(),
            outlet_p: feed.p.value,
            outlet_t: feed.t.value,
            efficiency: None,
            removal_efficiency: None,
            ntu: None,
            removed_moles: 0.0,
            pressure_drop: 0.0,
            gas_density_kg_m3: inlet.gas_density_kg_m3,
            gas_density_mol_m3: inlet.gas_density_mol_m3,
            viscosity_pa_s: inlet.viscosity_pa_s,
            superficial_velocity_m_s: superficial_velocity,
            residence_time_s: None,
            rate_constant_per_s: rate_constant,
            bed_volume_m3: bed_volume,
            sorbent_mass_kg: sorbent_mass,
            inlet_mercury_moles: 0.0,
            bed_lifetime_hours: None,
            average_loading: average_loading / MG_PER_KG_PER_FRACTION,
            bed_utilisation,
            mass_transfer_zone_length_m: 0.0,
            breakthrough_occurred: breakthrough,
            breakthrough_time_hours: breakthrough_time,
            elapsed_time_hours: elapsed_after,
            cell_loading_mg_per_kg: loading,
            cell_concentration_ug_per_m3: concentration,
            warnings,
        });
    };

    let x0 = &inlet.flash.x[inlet.phase];
    let cell_length = settings.bed_length_m / cells as f64;
    let cell_volume = area * cell_length;
    let cell_void_volume = cell_volume * settings.void_fraction;
    let cell_sorbent_mass =
        cell_volume * (1.0 - settings.void_fraction) * settings.sorbent_bulk_density_kg_m3;
    let inlet_concentration = x0[mercury] * inlet.gas_density_mol_m3 * MERCURY_MOLAR_MASS_G * 1.0e6;
    let interstitial_velocity = superficial_velocity / settings.void_fraction;
    let max_dt = CFL_FACTOR * cell_length / interstitial_velocity.max(INTERSTITIAL_FLOOR);
    let sub_steps = (request.time_step_s / max_dt).ceil().max(1.0);
    if !(sub_steps.is_finite() && sub_steps <= MAX_SUB_STEPS) {
        return Err(AzothError::invalid_input(
            "time_step",
            format!(
                "the CFL step needs {sub_steps} sub-steps, above the {MAX_SUB_STEPS} safety \
                 ceiling; lower the step or coarsen the grid"
            ),
        ));
    }
    let sub_steps = sub_steps as u64;
    let sub_dt = request.time_step_s / sub_steps as f64;
    let bypass = settings.bypass_fraction;

    let mut current = concentration;
    let mut next = vec![0.0; cells];
    for _ in 0..sub_steps {
        let mut upstream = inlet_concentration * (1.0 - bypass);
        for cell in 0..cells {
            let flux = interstitial_velocity * (upstream - current[cell]) / cell_length;
            next[cell] = current[cell] + sub_dt * flux;
            upstream = current[cell];
        }
        for cell in 0..cells {
            let remaining = (effective_capacity_mg_kg - loading[cell]).max(0.0);
            if remaining.is_nan() || remaining <= 0.0 {
                continue;
            }
            let theta = (loading[cell] / effective_capacity_mg_kg).min(1.0);
            let reaction_rate = rate_constant * next[cell] * (1.0 - theta);
            let mut removed = next[cell].min(sub_dt * reaction_rate);
            let capacity_concentration = remaining * cell_sorbent_mass / cell_void_volume * 1.0e3;
            removed = removed.min(capacity_concentration);
            loading[cell] += removed * cell_void_volume / cell_sorbent_mass * 1.0e-3;
            next[cell] = (next[cell] - removed).max(0.0);
        }
        std::mem::swap(&mut current, &mut next);
    }
    concentration = current;

    let outlet_concentration = concentration[cells - 1] + inlet_concentration * bypass;
    if inlet_concentration > CONCENTRATION_FLOOR {
        let ratio = outlet_concentration / inlet_concentration;
        if ratio > BREAKTHROUGH_THRESHOLD && !breakthrough {
            breakthrough = true;
            breakthrough_time = Some(elapsed);
        }
    }

    let inlet_mercury = feed.z[mercury] * feed.n;
    let (removed, removal_efficiency, outlet_n, outlet_z) = if inlet_mercury > 0.0 {
        let fraction = if inlet_concentration > 0.0 {
            1.0 - (outlet_concentration / inlet_concentration).min(1.0)
        } else {
            0.0
        };
        let requested = (fraction * inlet_mercury).min(REMOVAL_CAP * inlet_mercury);
        let removed = if requested > REMOVAL_FLOOR {
            requested
        } else {
            0.0
        };
        let outlet_n = feed.n - removed;
        let mut composition = feed.z.to_vec();
        if removed > 0.0 {
            for (value, overall) in composition.iter_mut().zip(feed.z) {
                *value = overall * feed.n / outlet_n;
            }
            composition[mercury] = (feed.z[mercury] * feed.n - removed) / outlet_n;
        }
        let efficiency = 1.0 - (inlet_mercury - removed) / inlet_mercury;
        (removed, Some(efficiency), outlet_n, composition)
    } else {
        (0.0, None, feed.n, feed.z.to_vec())
    };

    let pressure_drop = if settings.calculate_pressure_drop {
        ergun_drop(
            inlet.viscosity_pa_s,
            inlet.gas_density_kg_m3,
            superficial_velocity,
            settings.void_fraction,
            settings.particle_diameter_m,
            settings.bed_length_m,
        )
    } else {
        0.0
    };
    let outlet_p = if settings.calculate_pressure_drop && feed.p.value - pressure_drop > 0.0 {
        feed.p.value - pressure_drop
    } else {
        if settings.calculate_pressure_drop {
            warnings.push(Warning::new(
                WarningCode::FallbackToInput,
                format!(
                    "the {pressure_drop} Pa Ergun drop reaches zero pressure; the outlet is \
                     held at the inlet pressure, as `MercuryRemovalBed.runTransient` does"
                ),
            ));
        }
        feed.p.value
    };

    let average_loading = loading.iter().sum::<f64>() / cells as f64;
    let bed_utilisation = if effective_capacity_mg_kg > 0.0 {
        average_loading / effective_capacity_mg_kg
    } else {
        0.0
    };
    let mass_transfer_zone_length = if cells < 2 {
        0.0
    } else {
        let reference = if concentration[0] >= CONCENTRATION_FLOOR {
            concentration[0]
        } else {
            inlet_concentration
        };
        if reference < CONCENTRATION_FLOOR {
            0.0
        } else {
            let mut low = None;
            let mut high = None;
            for (cell, value) in concentration.iter().enumerate() {
                let normalised = value / reference;
                if normalised >= MTZ_LOW && low.is_none() {
                    low = Some(cell);
                }
                if normalised >= MTZ_HIGH && high.is_none() {
                    high = Some(cell);
                }
            }
            match (low, high) {
                (Some(low), Some(high)) if high > low => (high - low) as f64 * cell_length,
                _ => 0.0,
            }
        }
    };

    let bed_lifetime_hours = if x0[mercury] > 0.0 {
        let feed_rate = x0[mercury] * feed.n * MERCURY_MOLAR_MASS_G * 1.0e3;
        if feed_rate > 0.0 {
            let capacity = settings.max_mercury_capacity_fraction
                * MG_PER_KG_PER_FRACTION
                * settings.degradation_factor
                * sorbent_mass
                * settings.replacement_utilisation;
            Some(capacity / feed_rate / 3600.0)
        } else {
            None
        }
    } else {
        None
    };

    Ok(BedOutcome {
        outlet_n,
        outlet_z,
        outlet_p,
        outlet_t: feed.t.value,
        efficiency: None,
        removal_efficiency,
        ntu: None,
        removed_moles: removed,
        pressure_drop,
        gas_density_kg_m3: inlet.gas_density_kg_m3,
        gas_density_mol_m3: inlet.gas_density_mol_m3,
        viscosity_pa_s: inlet.viscosity_pa_s,
        superficial_velocity_m_s: superficial_velocity,
        residence_time_s: None,
        rate_constant_per_s: rate_constant,
        bed_volume_m3: bed_volume,
        sorbent_mass_kg: sorbent_mass,
        inlet_mercury_moles: inlet_mercury,
        bed_lifetime_hours,
        average_loading: average_loading / MG_PER_KG_PER_FRACTION,
        bed_utilisation,
        mass_transfer_zone_length_m: mass_transfer_zone_length,
        breakthrough_occurred: breakthrough,
        breakthrough_time_hours: breakthrough_time,
        elapsed_time_hours: elapsed_after,
        cell_loading_mg_per_kg: loading,
        cell_concentration_ug_per_m3: concentration,
        warnings,
    })
}
