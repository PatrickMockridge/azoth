//! `characterization.refinery_binary_blend_plan` - a point or a minimum-cost endpoint.
//!
//! Spec: `specs/models/characterization/refinery_binary_blend_plan.toml`. Oracle:
//! `validation/neqsim/captures/refinery_blend_probe.tsv`.
//!
//! Two modes, matching the class's two methods: an evaluation point with no cost, or the two
//! source costs selecting an endpoint of the feasible interval. The plan's blend is the full
//! assay blend with qualities and the viscosity blend at `[w1, 1-w1]`.

use azoth_core::units::{DiffusionCoefficient, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};

use crate::refinery::{
    api_gravity, binary_envelope, blend_specific_gravity,
    kinematic_viscosity as viscosity_from_number, require_mass_fraction, require_non_negative,
    viscosity_blending_number,
};
use crate::results::RefineryBinaryBlendPlanResult;

/// A point or a minimum-cost endpoint of a binary blend envelope.
///
/// # Errors
/// `InvalidInput` for the envelope's own refusals, for stating both or neither of a point and
/// its costs, for a point outside the interval, for a cost that is not finite and non-negative,
/// or for equal costs over a non-degenerate interval.
#[allow(clippy::too_many_arguments)]
pub fn refinery_binary_blend_plan(
    specific_gravity: &[f64],
    sulfur_mass_fraction: &[f64],
    nitrogen_mass_fraction: &[f64],
    kinematic_viscosity: &[DiffusionCoefficient],
    temperature: ThermodynamicTemperature,
    minimum_api_gravity: f64,
    maximum_api_gravity: f64,
    maximum_sulfur_mass_fraction: f64,
    maximum_nitrogen_mass_fraction: f64,
    minimum_kinematic_viscosity: DiffusionCoefficient,
    maximum_kinematic_viscosity: DiffusionCoefficient,
    first_source_mass_fraction: Option<f64>,
    first_source_cost_per_mass: Option<f64>,
    second_source_cost_per_mass: Option<f64>,
) -> Result<RefineryBinaryBlendPlanResult> {
    let envelope = binary_envelope(
        specific_gravity,
        sulfur_mass_fraction,
        nitrogen_mass_fraction,
        kinematic_viscosity,
        temperature,
        minimum_api_gravity,
        maximum_api_gravity,
        maximum_sulfur_mass_fraction,
        maximum_nitrogen_mass_fraction,
        minimum_kinematic_viscosity,
        maximum_kinematic_viscosity,
    )?;

    let (first, unit_cost) = match (
        first_source_mass_fraction,
        first_source_cost_per_mass,
        second_source_cost_per_mass,
    ) {
        (Some(fraction), None, None) => {
            if !fraction.is_finite() || fraction < envelope.minimum || fraction > envelope.maximum {
                return Err(AzothError::invalid_input(
                    "first_source_mass_fraction",
                    "the first-source mass fraction must lie inside the feasible interval",
                ));
            }
            (fraction, None)
        }
        (None, Some(first_cost), Some(second_cost)) => {
            require_non_negative(first_cost, "first_source_cost_per_mass")?;
            require_non_negative(second_cost, "second_source_cost_per_mass")?;
            let fraction = if first_cost < second_cost {
                envelope.maximum
            } else if first_cost > second_cost {
                envelope.minimum
            } else if envelope.minimum == envelope.maximum {
                envelope.minimum
            } else {
                return Err(AzothError::invalid_input(
                    "first_source_cost_per_mass",
                    "equal source costs do not define a unique minimum-cost blend inside this envelope",
                ));
            };
            let cost = fraction * first_cost + (1.0 - fraction) * second_cost;
            require_non_negative(cost, "unit_cost_per_mass")?;
            (fraction, Some(cost))
        }
        (None, None, None) => {
            return Err(AzothError::invalid_input(
                "first_source_mass_fraction",
                "state a point, or both source costs",
            ));
        }
        _ => {
            return Err(AzothError::invalid_input(
                "first_source_mass_fraction",
                "state a point with no costs, or both costs with no point",
            ));
        }
    };

    let second = 1.0 - first;
    let weights = [first, second];
    let gravity = blend_specific_gravity(&weights, specific_gravity)?;
    let api = api_gravity(gravity);
    let sulfur = weights[0] * sulfur_mass_fraction[0] + weights[1] * sulfur_mass_fraction[1];
    let nitrogen = weights[0] * nitrogen_mass_fraction[0] + weights[1] * nitrogen_mass_fraction[1];
    require_mass_fraction(sulfur, "sulfur_mass_fraction")?;
    require_mass_fraction(nitrogen, "nitrogen_mass_fraction")?;

    let first_number = viscosity_blending_number(kinematic_viscosity[0])?;
    let second_number = viscosity_blending_number(kinematic_viscosity[1])?;
    let minimum_number = first_number.min(second_number);
    let maximum_number = first_number.max(second_number);
    let blend_number = (weights[0] * first_number + weights[1] * second_number)
        .clamp(minimum_number, maximum_number);
    let viscosity = viscosity_from_number(blend_number)?;

    Ok(RefineryBinaryBlendPlanResult {
        first_source_mass_fraction: first,
        second_source_mass_fraction: second,
        specific_gravity: gravity,
        api_gravity: api,
        sulfur_mass_fraction: sulfur,
        nitrogen_mass_fraction: nitrogen,
        kinematic_viscosity: viscosity,
        has_unit_cost: unit_cost.is_some(),
        unit_cost_per_mass: unit_cost,
        warnings: Vec::new(),
    })
}
