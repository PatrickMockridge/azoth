//! `process.mercury_removal_bed` - the guard bed's kernel as a registered id.
//!
//! Spec: `specs/models/process/mercury_removal_bed.toml`. The arithmetic is
//! [`crate::kernels::mercury_removal_bed`]; the mechanical design is
//! [`crate::kernels::mercury_removal_bed_design`].

use azoth_core::units::{
    DynamicViscosity, Length, Mass, MassDensity, MolarEnergy, Pressure, ThermodynamicTemperature,
    Time, Velocity, Volume, cubic_meters, hours, kelvins, kilograms, kilograms_per_cubic_meter,
    meters, meters_per_second, pascal_seconds, pascals, seconds,
};
use azoth_core::{AzothError, Result, Warning, apply_checks};
use serde::Serialize;

use crate::executor::json::{optional_scalar, scalar, warnings as wire_warnings};
use crate::kernels::mercury_removal_bed::{self as kernel, BedEos, BedFeed, BedSettings};
use crate::kernels::mercury_removal_bed_design::{
    self as design_kernel, BedDesignRequest,
};
use crate::model_gen;

/// One bill-of-materials row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MercuryRemovalBomRow {
    /// The line's name.
    pub item: String,
    /// The line's material.
    pub material: String,
    /// The line's weight.
    #[serde(serialize_with = "scalar")]
    pub weight_kg: Mass,
}

/// Result of `process.mercury_removal_bed`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MercuryRemovalBedResult {
    /// The outlet molar flow.
    pub outlet_n: f64,
    /// The outlet composition.
    pub outlet_z: Vec<f64>,
    /// The outlet pressure.
    #[serde(serialize_with = "scalar")]
    pub outlet_p: Pressure,
    /// The outlet temperature.
    #[serde(serialize_with = "scalar")]
    pub outlet_t: ThermodynamicTemperature,
    /// The NTU efficiency.
    pub efficiency: f64,
    /// The class's removal-efficiency getter; absent where it returns -1.
    pub removal_efficiency: Option<f64>,
    /// The number of transfer units.
    pub ntu: f64,
    /// The mercury moles removed.
    pub removed_moles: f64,
    /// The Ergun drop.
    #[serde(serialize_with = "scalar")]
    pub pressure_drop: Pressure,
    /// Phase-0 mass density with the translation.
    #[serde(serialize_with = "scalar")]
    pub gas_density: MassDensity,
    /// Phase-0 molar density with the translation.
    pub gas_density_mol: f64,
    /// Phase-0 dynamic viscosity.
    #[serde(serialize_with = "scalar")]
    pub viscosity: DynamicViscosity,
    /// The superficial velocity.
    #[serde(serialize_with = "scalar")]
    pub superficial_velocity: Velocity,
    /// The gas residence time.
    #[serde(serialize_with = "scalar")]
    pub residence_time: Time,
    /// The Arrhenius rate constant.
    pub rate_constant: f64,
    /// The bed volume.
    #[serde(serialize_with = "scalar")]
    pub bed_volume: Volume,
    /// The sorbent mass.
    #[serde(serialize_with = "scalar")]
    pub sorbent_mass: Mass,
    /// The system-total mercury moles the removal reads.
    pub inlet_mercury_moles: f64,
    /// The class's lifetime; absent where it returns -1.
    #[serde(serialize_with = "optional_scalar")]
    pub bed_lifetime: Option<Time>,
    /// The mean cell loading; zero in the steady path.
    pub average_loading: f64,
    /// The bed utilisation; zero in the steady path.
    pub bed_utilisation: f64,
    /// The mass-transfer-zone length; zero in the steady path.
    #[serde(serialize_with = "scalar")]
    pub mass_transfer_zone_length: Length,
    /// Whether breakthrough occurred; false in the steady path.
    pub breakthrough_occurred: bool,
    /// The breakthrough time; absent in the steady path.
    #[serde(serialize_with = "optional_scalar")]
    pub breakthrough_time_hours: Option<Time>,
    /// The transient elapsed time; zero in the steady path.
    #[serde(serialize_with = "scalar")]
    pub elapsed_time_hours: Time,
    /// The design pressure.
    #[serde(serialize_with = "optional_scalar")]
    pub design_pressure: Option<Pressure>,
    /// The shell thickness.
    #[serde(serialize_with = "optional_scalar")]
    pub wall_thickness: Option<Length>,
    /// The outside diameter.
    #[serde(serialize_with = "optional_scalar")]
    pub outer_diameter: Option<Length>,
    /// The tangent-to-tangent length.
    #[serde(serialize_with = "optional_scalar")]
    pub tantan_length: Option<Length>,
    /// The empty vessel weight.
    #[serde(serialize_with = "optional_scalar")]
    pub vessel_shell_weight: Option<Mass>,
    /// The internals weight.
    #[serde(serialize_with = "optional_scalar")]
    pub internals_weight: Option<Mass>,
    /// The sorbent charge weight.
    #[serde(serialize_with = "optional_scalar")]
    pub sorbent_charge_weight: Option<Mass>,
    /// The nozzle weight.
    #[serde(serialize_with = "optional_scalar")]
    pub nozzle_weight: Option<Mass>,
    /// The piping weight.
    #[serde(serialize_with = "optional_scalar")]
    pub piping_weight: Option<Mass>,
    /// The structural steel weight.
    #[serde(serialize_with = "optional_scalar")]
    pub structural_weight: Option<Mass>,
    /// The electrical and instrumentation weight.
    #[serde(serialize_with = "optional_scalar")]
    pub electrical_weight: Option<Mass>,
    /// The dry weight.
    #[serde(serialize_with = "optional_scalar")]
    pub dry_weight: Option<Mass>,
    /// The total skid weight.
    #[serde(serialize_with = "optional_scalar")]
    pub total_skid_weight: Option<Mass>,
    /// The module width.
    #[serde(serialize_with = "optional_scalar")]
    pub module_width: Option<Length>,
    /// The module length.
    #[serde(serialize_with = "optional_scalar")]
    pub module_length: Option<Length>,
    /// The module height.
    #[serde(serialize_with = "optional_scalar")]
    pub module_height: Option<Length>,
    /// The class's four-row bill of materials; empty without the design.
    pub bill_of_materials: Vec<MercuryRemovalBomRow>,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

impl MercuryRemovalBedResult {
    /// The result of one kernel call.
    #[must_use]
    pub fn of(
        outcome: &kernel::BedOutcome,
        design: Option<&design_kernel::BedDesign>,
        warnings: Vec<Warning>,
    ) -> Self {
        Self {
            outlet_n: outcome.outlet_n,
            outlet_z: outcome.outlet_z.clone(),
            outlet_p: pascals(outcome.outlet_p),
            outlet_t: kelvins(outcome.outlet_t),
            efficiency: outcome.efficiency,
            removal_efficiency: outcome.removal_efficiency,
            ntu: outcome.ntu,
            removed_moles: outcome.removed_moles,
            pressure_drop: pascals(outcome.pressure_drop),
            gas_density: kilograms_per_cubic_meter(outcome.gas_density_kg_m3),
            gas_density_mol: outcome.gas_density_mol_m3,
            viscosity: pascal_seconds(outcome.viscosity_pa_s),
            superficial_velocity: meters_per_second(outcome.superficial_velocity_m_s),
            residence_time: seconds(outcome.residence_time_s),
            rate_constant: outcome.rate_constant_per_s,
            bed_volume: cubic_meters(outcome.bed_volume_m3),
            sorbent_mass: kilograms(outcome.sorbent_mass_kg),
            inlet_mercury_moles: outcome.inlet_mercury_moles,
            bed_lifetime: outcome.bed_lifetime_hours.map(hours),
            average_loading: outcome.average_loading,
            bed_utilisation: outcome.bed_utilisation,
            mass_transfer_zone_length: meters(outcome.mass_transfer_zone_length_m),
            breakthrough_occurred: outcome.breakthrough_occurred,
            breakthrough_time_hours: outcome.breakthrough_time_hours.map(hours),
            elapsed_time_hours: hours(outcome.elapsed_time_hours),
            design_pressure: design.map(|value| pascals(value.design_pressure_pa)),
            wall_thickness: design.map(|value| meters(value.wall_thickness_m)),
            outer_diameter: design.map(|value| meters(value.outer_diameter_m)),
            tantan_length: design.map(|value| meters(value.tantan_length_m)),
            vessel_shell_weight: design.map(|value| kilograms(value.vessel_shell_weight_kg)),
            internals_weight: design.map(|value| kilograms(value.internals_weight_kg)),
            sorbent_charge_weight: design.map(|value| kilograms(value.sorbent_charge_weight_kg)),
            nozzle_weight: design.map(|value| kilograms(value.nozzle_weight_kg)),
            piping_weight: design.map(|value| kilograms(value.piping_weight_kg)),
            structural_weight: design.map(|value| kilograms(value.structural_weight_kg)),
            electrical_weight: design.map(|value| kilograms(value.electrical_weight_kg)),
            dry_weight: design.map(|value| kilograms(value.dry_weight_kg)),
            total_skid_weight: design.map(|value| kilograms(value.total_skid_weight_kg)),
            module_width: design.map(|value| meters(value.module_width_m)),
            module_length: design.map(|value| meters(value.module_length_m)),
            module_height: design.map(|value| meters(value.module_height_m)),
            bill_of_materials: design.map_or_else(Vec::new, |value| {
                value
                    .bill_of_materials
                    .iter()
                    .map(|row| MercuryRemovalBomRow {
                        item: row.item.clone(),
                        material: row.material.clone(),
                        weight_kg: kilograms(row.weight_kg),
                    })
                    .collect()
            }),
            warnings,
        }
    }
}

/// The steady bed at one feed.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a non-positive geometry, a capacity, a rate constant, a
/// composition the databank cannot resolve, or a design input stated without
/// `mechanical_design`; [`AzothError::OutOfRange`] for a hard range check; and whatever the
/// flash, the viscosity model or the design raises.
#[allow(clippy::too_many_arguments)] // one parameter per declared input
pub fn mercury_removal_bed(
    components: &[String],
    eos: &str,
    inlet_n: f64,
    inlet_z: &[f64],
    inlet_p: Pressure,
    inlet_t: ThermodynamicTemperature,
    bed_diameter: Option<Length>,
    bed_length: Option<Length>,
    void_fraction: Option<f64>,
    sorbent_bulk_density: Option<MassDensity>,
    particle_diameter: Option<Length>,
    max_mercury_capacity: Option<f64>,
    reaction_rate_constant: Option<f64>,
    activation_energy: Option<MolarEnergy>,
    reference_temperature: Option<ThermodynamicTemperature>,
    degradation_factor: Option<f64>,
    bypass_fraction: Option<f64>,
    replacement_utilisation: Option<f64>,
    calculate_pressure_drop: Option<bool>,
    mechanical_design: Option<bool>,
    sorbent_type: Option<&str>,
    max_operation_pressure: Option<Pressure>,
    material_grade: Option<&str>,
    design_standard_code: Option<&str>,
) -> Result<MercuryRemovalBedResult> {
    let spec = &model_gen::MERCURY_REMOVAL_BED_SPEC;
    let mut warnings = Vec::new();
    let design_requested = mechanical_design.unwrap_or(false);
    for (name, stated) in [
        ("sorbent_type", sorbent_type.is_some()),
        ("max_operation_pressure", max_operation_pressure.is_some()),
        ("material_grade", material_grade.is_some()),
        ("design_standard_code", design_standard_code.is_some()),
    ] {
        if stated && !design_requested {
            return Err(AzothError::invalid_input(
                name,
                "a design input is stated without `mechanical_design`",
            ));
        }
    }
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "inlet_t" => Some(inlet_t.value),
            "inlet_p" => Some(inlet_p.value),
            "bed_diameter" => bed_diameter.map(|value| value.value),
            "bed_length" => bed_length.map(|value| value.value),
            "void_fraction" => void_fraction,
            "max_mercury_capacity" => max_mercury_capacity,
            "degradation_factor" => degradation_factor,
            "bypass_fraction" => bypass_fraction,
            "replacement_utilisation" => replacement_utilisation,
            "max_operation_pressure" => max_operation_pressure.map(|value| value.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let settings = BedSettings {
        eos: BedEos::parse(eos)?,
        bed_diameter_m: bed_diameter.map_or(1.5, |value| value.value),
        bed_length_m: bed_length.map_or(4.0, |value| value.value),
        void_fraction: void_fraction.unwrap_or(0.40),
        sorbent_bulk_density_kg_m3: sorbent_bulk_density.map_or(1100.0, |value| value.value),
        particle_diameter_m: particle_diameter.map_or(0.004, |value| value.value),
        max_mercury_capacity_fraction: max_mercury_capacity.unwrap_or(0.1),
        reaction_rate_constant_per_s: reaction_rate_constant.unwrap_or(0.5),
        activation_energy_j_mol: activation_energy.map_or(25_000.0, |value| value.value),
        reference_temperature_k: reference_temperature.map_or(298.15, |value| value.value),
        degradation_factor: degradation_factor.unwrap_or(1.0),
        bypass_fraction: bypass_fraction.unwrap_or(0.0),
        replacement_utilisation: replacement_utilisation.unwrap_or(0.50),
        calculate_pressure_drop: calculate_pressure_drop.unwrap_or(true),
    };

    let feed = BedFeed {
        components,
        z: inlet_z,
        n: inlet_n,
        t: inlet_t,
        p: inlet_p,
    };
    let outcome = kernel::mercury_removal_bed(&feed, &settings)?;
    warnings.extend(outcome.warnings.iter().cloned());

    let design = if design_requested {
        let request = BedDesignRequest {
            max_operation_pressure_pa: max_operation_pressure.map_or(1.0e7, |value| value.value),
            sorbent_type: sorbent_type.unwrap_or("PuraSpec").to_string(),
            material_grade: material_grade.unwrap_or("SA-516-70").to_string(),
            design_standard_code: design_standard_code
                .unwrap_or("ASME-VIII-Div1")
                .to_string(),
        };
        Some(design_kernel::design(
            settings.bed_diameter_m,
            settings.bed_length_m,
            outcome.sorbent_mass_kg,
            &request,
        )?)
    } else {
        None
    };

    Ok(MercuryRemovalBedResult::of(&outcome, design.as_ref(), warnings))
}
