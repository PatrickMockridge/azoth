//! The refinery blend screening rules shared by the six `Refinery*` kernels.
//!
//! NeqSim's `thermo/characterization/Refinery*` classes are immutable computations over
//! primitive arrays. The validation, the Refutas pair, the ideal-additive-volume gravity and
//! the binary interval intersection are each used by more than one class, so they live here
//! once rather than being restated in six kernels.

use azoth_core::units::{DiffusionCoefficient, ThermodynamicTemperature, square_meters_per_second};
use azoth_core::{AzothError, Result};

/// `RefineryAssayBlend.WATER_DENSITY_60F_KG_M3`, also the batch's.
pub(crate) const WATER_DENSITY_60F_KG_M3: f64 = 999.016;

/// `RefineryViscosityBlend.MINIMUM_KINEMATIC_VISCOSITY_CST`.
pub(crate) const MINIMUM_KINEMATIC_VISCOSITY_CST: f64 = 0.2;

const REFUTAS_SCALE: f64 = 14.534;
const REFUTAS_OFFSET: f64 = 10.975;
const REFUTAS_VISCOSITY_OFFSET_CST: f64 = 0.8;
const CST_PER_SI: f64 = 1.0e6;

/// `RefineryBlendBatch.FRACTION_CLOSURE_TOLERANCE` and the ledger's.
pub(crate) const FRACTION_CLOSURE_TOLERANCE: f64 = 1.0e-12;

/// `RefineryBinaryBlendEnvelope.FRACTION_ROUNDOFF_TOLERANCE`.
pub(crate) const FRACTION_ROUNDOFF_TOLERANCE: f64 = 1.0e-14;

/// A finite, non-negative value.
pub(crate) fn require_non_negative(value: f64, field: impl Into<String>) -> Result<()> {
    if !value.is_finite() || value < 0.0 {
        return Err(AzothError::invalid_input(
            field,
            format!("{value} must be finite and non-negative"),
        ));
    }
    Ok(())
}

/// A finite, strictly positive value.
pub(crate) fn require_positive(value: f64, field: impl Into<String>) -> Result<()> {
    if !value.is_finite() || !(value > 0.0) {
        return Err(AzothError::invalid_input(
            field,
            format!("{value} must be finite and positive"),
        ));
    }
    Ok(())
}

/// A finite value in the closed unit interval.
pub(crate) fn require_mass_fraction(value: f64, field: impl Into<String>) -> Result<()> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(AzothError::invalid_input(
            field,
            format!("{value} must be finite and between 0 and 1"),
        ));
    }
    Ok(())
}

/// The sources' total mass and their normalised mass fractions.
pub(crate) fn normalised_masses(masses: &[f64]) -> Result<(f64, Vec<f64>)> {
    if masses.is_empty() {
        return Err(AzothError::invalid_input(
            "sources",
            "a blend of no sources has no mass",
        ));
    }
    let mut total = 0.0;
    for (index, mass) in masses.iter().enumerate() {
        require_non_negative(*mass, format!("sources[{index}].mass"))?;
        total += mass;
        if !total.is_finite() {
            return Err(AzothError::invalid_input(
                "sources",
                "the total source mass is not finite",
            ));
        }
    }
    if !(total > 0.0) {
        return Err(AzothError::invalid_input(
            "sources",
            "the blend must contain positive source mass",
        ));
    }
    Ok((total, masses.iter().map(|mass| mass / total).collect()))
}

/// `RefineryViscosityBlend.calculateViscosityBlendingNumber`, taking SI.
pub(crate) fn viscosity_blending_number(viscosity: DiffusionCoefficient) -> Result<f64> {
    let cst = viscosity.value * CST_PER_SI;
    if !viscosity.value.is_finite() || !(cst > MINIMUM_KINEMATIC_VISCOSITY_CST) {
        return Err(AzothError::invalid_input(
            "kinematic_viscosity",
            "kinematic viscosity must be finite and greater than 0.2 cSt",
        ));
    }
    let number = REFUTAS_SCALE * (cst + REFUTAS_VISCOSITY_OFFSET_CST).ln().ln() + REFUTAS_OFFSET;
    if !number.is_finite() {
        return Err(AzothError::invalid_input(
            "kinematic_viscosity",
            "the viscosity blending number must be finite",
        ));
    }
    Ok(number)
}

/// `RefineryViscosityBlend.calculateKinematicViscosityCSt`'s inverse, returning SI.
pub(crate) fn kinematic_viscosity(number: f64) -> Result<DiffusionCoefficient> {
    if !number.is_finite() {
        return Err(AzothError::invalid_input(
            "viscosity_blending_number",
            "the viscosity blending number must be finite",
        ));
    }
    let cst =
        ((number - REFUTAS_OFFSET) / REFUTAS_SCALE).exp().exp() - REFUTAS_VISCOSITY_OFFSET_CST;
    if !cst.is_finite() || !(cst > MINIMUM_KINEMATIC_VISCOSITY_CST) {
        return Err(AzothError::invalid_input(
            "kinematic_viscosity",
            "the calculated kinematic viscosity must be finite and greater than 0.2 cSt",
        ));
    }
    Ok(square_meters_per_second(cst / CST_PER_SI))
}

/// `RefineryAssayBlend`'s ideal-additive-volume blend gravity.
///
/// A zero-mass source's gravity is not read; a positive-mass source's must be finite and
/// positive.
pub(crate) fn blend_specific_gravity(weights: &[f64], gravities: &[f64]) -> Result<f64> {
    let mut additive_volume = 0.0;
    for (index, (weight, gravity)) in weights.iter().zip(gravities).enumerate() {
        if !(*weight > 0.0) {
            continue;
        }
        require_positive(*gravity, format!("sources[{index}].specific_gravity"))?;
        additive_volume += weight / gravity;
    }
    let gravity = 1.0 / additive_volume;
    require_positive(gravity, "specific_gravity")?;
    Ok(gravity)
}

/// `RefineryAssayBlend.getApiGravity`, unclamped.
pub(crate) fn api_gravity(specific_gravity: f64) -> f64 {
    141.5 / specific_gravity - 131.5
}

/// The two-source input domain of the envelope and the plan: exactly two sources, each
/// gravity positive, each quality in `[0,1]`, each viscosity in the Refutas domain.
pub(crate) fn validate_binary_sources(
    gravities: &[f64],
    sulfur: &[f64],
    nitrogen: &[f64],
    viscosities: &[DiffusionCoefficient],
) -> Result<()> {
    for (name, length) in [
        ("specific_gravity", gravities.len()),
        ("sulfur_mass_fraction", sulfur.len()),
        ("nitrogen_mass_fraction", nitrogen.len()),
        ("kinematic_viscosity", viscosities.len()),
    ] {
        if length != 2 {
            return Err(AzothError::invalid_input(
                name,
                format!("exactly two source {name} values are required, got {length}"),
            ));
        }
    }
    for (index, gravity) in gravities.iter().enumerate() {
        require_positive(*gravity, format!("specific_gravity[{index}]"))?;
    }
    for (index, value) in sulfur.iter().enumerate() {
        require_mass_fraction(*value, format!("sulfur_mass_fraction[{index}]"))?;
    }
    for (index, value) in nitrogen.iter().enumerate() {
        require_mass_fraction(*value, format!("nitrogen_mass_fraction[{index}]"))?;
    }
    for viscosity in viscosities {
        viscosity_blending_number(*viscosity)?;
    }
    Ok(())
}

/// The envelope's quality bounds.
pub(crate) fn validate_binary_bounds(
    temperature: ThermodynamicTemperature,
    minimum_api: f64,
    maximum_api: f64,
    maximum_sulfur: f64,
    maximum_nitrogen: f64,
    minimum_viscosity: DiffusionCoefficient,
    maximum_viscosity: DiffusionCoefficient,
) -> Result<()> {
    if !temperature.value.is_finite() {
        return Err(AzothError::invalid_input(
            "temperature",
            "the common viscosity temperature must be finite",
        ));
    }
    if !minimum_api.is_finite() || !maximum_api.is_finite() || maximum_api < minimum_api {
        return Err(AzothError::invalid_input(
            "api_gravity",
            "API-gravity bounds must be finite and ordered",
        ));
    }
    require_mass_fraction(maximum_sulfur, "maximum_sulfur_mass_fraction")?;
    require_mass_fraction(maximum_nitrogen, "maximum_nitrogen_mass_fraction")?;
    if !minimum_viscosity.value.is_finite()
        || !maximum_viscosity.value.is_finite()
        || !(minimum_viscosity.value > MINIMUM_KINEMATIC_VISCOSITY_CST / CST_PER_SI)
        || maximum_viscosity.value < minimum_viscosity.value
    {
        return Err(AzothError::invalid_input(
            "kinematic_viscosity",
            "kinematic-viscosity bounds must be finite, ordered, and greater than 0.2 cSt",
        ));
    }
    Ok(())
}

/// The feasible first-source mass fraction of a binary blend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BinaryEnvelope {
    pub(crate) minimum: f64,
    pub(crate) maximum: f64,
}

/// `RefineryBinaryBlendEnvelope`'s constructor: the four constraint intersections.
#[allow(clippy::too_many_arguments)]
pub(crate) fn binary_envelope(
    gravities: &[f64],
    sulfur: &[f64],
    nitrogen: &[f64],
    viscosities: &[DiffusionCoefficient],
    temperature: ThermodynamicTemperature,
    minimum_api: f64,
    maximum_api: f64,
    maximum_sulfur: f64,
    maximum_nitrogen: f64,
    minimum_viscosity: DiffusionCoefficient,
    maximum_viscosity: DiffusionCoefficient,
) -> Result<BinaryEnvelope> {
    validate_binary_sources(gravities, sulfur, nitrogen, viscosities)?;
    validate_binary_bounds(
        temperature,
        minimum_api,
        maximum_api,
        maximum_sulfur,
        maximum_nitrogen,
        minimum_viscosity,
        maximum_viscosity,
    )?;

    let mut interval = [0.0, 1.0];
    intersect(
        &mut interval,
        api_gravity(gravities[0]),
        api_gravity(gravities[1]),
        minimum_api,
        maximum_api,
        "API-gravity",
    )?;
    intersect(
        &mut interval,
        sulfur[0],
        sulfur[1],
        0.0,
        maximum_sulfur,
        "sulfur",
    )?;
    intersect(
        &mut interval,
        nitrogen[0],
        nitrogen[1],
        0.0,
        maximum_nitrogen,
        "nitrogen",
    )?;
    let first_number = viscosity_blending_number(viscosities[0])?;
    let second_number = viscosity_blending_number(viscosities[1])?;
    let minimum_number = viscosity_blending_number(minimum_viscosity)?;
    let maximum_number = viscosity_blending_number(maximum_viscosity)?;
    intersect(
        &mut interval,
        first_number,
        second_number,
        minimum_number,
        maximum_number,
        "kinematic viscosity",
    )?;
    Ok(BinaryEnvelope {
        minimum: interval[0],
        maximum: interval[1],
    })
}

/// `RefineryBinaryBlendEnvelope.intersectLinearConstraint`, in place.
fn intersect(
    interval: &mut [f64; 2],
    first_value: f64,
    second_value: f64,
    minimum_value: f64,
    maximum_value: f64,
    property_name: &str,
) -> Result<()> {
    let slope = first_value - second_value;
    if slope == 0.0 {
        if first_value < minimum_value || first_value > maximum_value {
            return Err(no_feasible(property_name));
        }
        return Ok(());
    }
    let first_intersection = (minimum_value - second_value) / slope;
    let second_intersection = (maximum_value - second_value) / slope;
    let property_minimum = first_intersection.min(second_intersection);
    let property_maximum = first_intersection.max(second_intersection);
    let updated_minimum = interval[0].max(property_minimum);
    let updated_maximum = interval[1].min(property_maximum);
    if updated_minimum > updated_maximum {
        if updated_minimum - updated_maximum <= FRACTION_ROUNDOFF_TOLERANCE {
            let shared = (0.5 * (updated_minimum + updated_maximum)).clamp(0.0, 1.0);
            interval[0] = shared;
            interval[1] = shared;
            return Ok(());
        }
        return Err(no_feasible(property_name));
    }
    interval[0] = updated_minimum.max(0.0);
    interval[1] = updated_maximum.min(1.0);
    Ok(())
}

fn no_feasible(property_name: &str) -> AzothError {
    AzothError::invalid_input(
        "bounds",
        format!("no feasible binary blend satisfies the {property_name} constraint"),
    )
}
