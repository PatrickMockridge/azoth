//! `process.pipe_specification` - nominal pipe size and schedule as an inside diameter.
//!
//! Spec: `specs/models/process/pipe_specification.toml`. Ports
//! `PipeBeggsAndBrills.setPipeSpecification` from the pinned NeqSim jar: it selects the
//! `PIPEDATA` row by nominal size and the schedule column by name, then computes wall
//! thickness and inside diameter.

use azoth_core::units::{Length, meters};
use azoth_core::{AzothError, Result, Warning, apply_checks};
use serde::Serialize;

use crate::executor::json::{scalar, warnings as wire_warnings};
use crate::model_gen;
use crate::pipe_specifications::{rows, schedule_index, schedule_name};

/// Metres in one inch, exact.
const METERS_PER_INCH: f64 = 0.0254;

/// The relative tolerance on the nominal size in inches. The input crosses the inch/metre
/// unit boundary, so an exact match on parsed floats would reject a listed size; the table's
/// sizes are at least 0.25 in apart.
const SIZE_RELATIVE_TOLERANCE: f64 = 1.0e-9;

/// Result of `process.pipe_specification`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PipeSpecificationResult {
    /// The inside diameter, `getDiameter()`, m.
    #[serde(serialize_with = "scalar")]
    pub inside_diameter: Length,
    /// The wall thickness, `getThickness()`, m.
    #[serde(serialize_with = "scalar")]
    pub wall_thickness: Length,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

/// Compute `(inside_diameter, wall_thickness)` in metres from an outer diameter and wall
/// thickness in millimetres, preserving the class's operation order and validation.
fn dimensions(od_mm: f64, wall_mm: f64, schedule: &str, nominal_in: f64) -> Result<(f64, f64)> {
    let wall_thickness = wall_mm / 1000.0;
    let outer_diameter = od_mm / 1000.0;
    if !wall_thickness.is_finite()
        || !outer_diameter.is_finite()
        || wall_thickness <= 0.0
        || outer_diameter <= 2.0 * wall_thickness
    {
        return Err(AzothError::invalid_input(
            "pipe_dimensions",
            format!(
                "invalid pipe dimensions for {schedule} at nominal diameter {nominal_in} inch: \
                 wall thickness {wall_mm} mm and OD {od_mm} mm"
            ),
        ));
    }
    Ok((outer_diameter - 2.0 * wall_thickness, wall_thickness))
}

/// The inside diameter and wall thickness for a nominal pipe size and schedule.
///
/// # Errors
/// [`azoth_core::AzothError::InvalidInput`] for a non-positive or non-finite nominal
/// diameter, a blank or unknown schedule, a nominal size absent from the table, a blank
/// schedule cell, or dimensions that do not leave a positive inside diameter.
pub fn pipe_specification(
    nominal_diameter: Length,
    schedule: &str,
) -> Result<PipeSpecificationResult> {
    let spec = &model_gen::PIPE_SPECIFICATION_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "nominal_diameter" => Some(nominal_diameter.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let nominal_in = nominal_diameter.value / METERS_PER_INCH;
    if !nominal_in.is_finite() || nominal_in <= 0.0 {
        return Err(AzothError::invalid_input(
            "nominal_diameter",
            format!("Nominal pipe diameter must be finite and positive: {nominal_in}"),
        ));
    }

    let requested = schedule.trim();
    if requested.is_empty() {
        return Err(AzothError::invalid_input(
            "schedule",
            format!("Pipe specification must be provided for nominal diameter {nominal_in} inch"),
        ));
    }
    let Some(index) = schedule_index(requested) else {
        return Err(AzothError::invalid_input(
            "schedule",
            format!("Unknown pipe specification {requested} at nominal diameter {nominal_in} inch"),
        ));
    };
    let canonical = schedule_name(index);

    let Some(row) = rows()
        .iter()
        .find(|row| (row.size_in - nominal_in).abs() <= SIZE_RELATIVE_TOLERANCE * row.size_in)
    else {
        return Err(AzothError::invalid_input(
            "nominal_diameter",
            format!("No pipe data for {requested} at nominal diameter {nominal_in} inch"),
        ));
    };

    let Some(wall_mm) = row.schedules[index] else {
        return Err(AzothError::invalid_input(
            "schedule",
            format!(
                "Pipe specification is not available: {canonical} at nominal diameter \
                 {nominal_in} inch"
            ),
        ));
    };

    let (inside_diameter, wall_thickness) = dimensions(row.od_mm, wall_mm, canonical, nominal_in)?;

    Ok(PipeSpecificationResult {
        inside_diameter: meters(inside_diameter),
        wall_thickness: meters(wall_thickness),
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::dimensions;

    #[test]
    fn the_inside_diameter_check_refuses_a_wall_at_least_as_thick_as_the_radius() {
        let error = dimensions(10.0, 5.0, "ld201", 1.0).expect_err("OD equal to 2t");
        assert!(error.to_string().contains("invalid pipe dimensions"));
        let error = dimensions(10.0, 6.0, "ld201", 1.0).expect_err("OD below 2t");
        assert!(error.to_string().contains("invalid pipe dimensions"));
    }
}
