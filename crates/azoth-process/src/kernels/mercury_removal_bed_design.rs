//! `MercuryRemovalMechanicalDesign.calcDesign` - the guard bed's vessel screening.
//!
//! The class's literals, not the base `MechanicalDesign` fields: an allowable stress of
//! `137.9` MPa and a joint efficiency of `0.85` are hardcoded, and no corrosion allowance is
//! added. The wall is `Pd_MPa D 1000 / (2 * 137.9 * 0.85 - Pd_MPa)` mm, floored at 6 mm, with
//! `Pd = 1.1 * maxOperationPressure` bara. The weights and the four-row bill of materials are
//! the class's own.

use azoth_core::{AzothError, Result};

/// The allowable stress, MPa, the class's literal.
const ALLOWABLE_STRESS_MPA: f64 = 137.9;
/// The welded-joint efficiency, the class's literal.
const JOINT_EFFICIENCY: f64 = 0.85;
/// The 6 mm shell floor.
const MIN_WALL_MM: f64 = 6.0;
/// The design pressure's factor over the maximum operating pressure.
const PRESSURE_FACTOR: f64 = 1.1;
/// One bar in pascals.
const PASCALS_PER_BAR: f64 = 1.0e5;
/// One bar in megapascals (`0.1` MPa per bar).
const MPA_PER_BAR: f64 = 0.1;
/// The empty-vessel weight coefficient, `0.032 t_mm D_mm L_tantan`.
const SHELL_WEIGHT_COEFFICIENT: f64 = 0.032;
/// The internals' sorbent fraction.
const INTERNALS_FRACTION: f64 = 0.05;
/// The internals' floor, kg.
const INTERNALS_FLOOR_KG: f64 = 150.0;
/// The nozzles' fraction of the empty vessel.
const NOZZLE_FRACTION: f64 = 0.05;
/// The piping's fraction of the empty vessel.
const PIPING_FRACTION: f64 = 0.40;
/// The structural steel's fraction of the empty vessel.
const STRUCTURAL_FRACTION: f64 = 0.10;
/// The electrical and instrumentation fraction of the empty vessel.
const ELECTRICAL_FRACTION: f64 = 0.08;

/// The design request: the class's settable design fields.
#[derive(Debug, Clone)]
pub struct BedDesignRequest {
    /// The maximum operating pressure, Pa.
    pub max_operation_pressure_pa: f64,
    /// The sorbent's name, which the bill of materials carries.
    pub sorbent_type: String,
    /// The pressure-vessel material grade.
    pub material_grade: String,
    /// The design standard code, reported only.
    pub design_standard_code: String,
}

impl Default for BedDesignRequest {
    fn default() -> Self {
        Self {
            max_operation_pressure_pa: 100.0 * PASCALS_PER_BAR,
            sorbent_type: "PuraSpec".to_string(),
            material_grade: "SA-516-70".to_string(),
            design_standard_code: "ASME-VIII-Div1".to_string(),
        }
    }
}

/// One bill-of-materials line.
#[derive(Debug, Clone)]
pub struct BedBomRow {
    /// The line's name.
    pub item: String,
    /// The line's material.
    pub material: String,
    /// The line's weight, kg.
    pub weight_kg: f64,
}

/// The design's answer.
#[derive(Debug, Clone)]
pub struct BedDesign {
    /// The design pressure, Pa.
    pub design_pressure_pa: f64,
    /// The shell thickness, m.
    pub wall_thickness_m: f64,
    /// The outside diameter, m.
    pub outer_diameter_m: f64,
    /// The inside diameter, m.
    pub inner_diameter_m: f64,
    /// The tangent-to-tangent length, m.
    pub tantan_length_m: f64,
    /// The empty vessel weight, kg.
    pub vessel_shell_weight_kg: f64,
    /// The internals weight, kg.
    pub internals_weight_kg: f64,
    /// The sorbent charge weight, kg.
    pub sorbent_charge_weight_kg: f64,
    /// The nozzle weight, kg.
    pub nozzle_weight_kg: f64,
    /// The piping weight, kg.
    pub piping_weight_kg: f64,
    /// The structural steel weight, kg.
    pub structural_weight_kg: f64,
    /// The electrical and instrumentation weight, kg.
    pub electrical_weight_kg: f64,
    /// The dry weight, kg.
    pub dry_weight_kg: f64,
    /// The total skid weight, kg.
    pub total_skid_weight_kg: f64,
    /// The module width, m.
    pub module_width_m: f64,
    /// The module length, m.
    pub module_length_m: f64,
    /// The module height, m.
    pub module_height_m: f64,
    /// The material grade.
    pub material_grade: String,
    /// The design standard code.
    pub design_standard_code: String,
    /// The bill of materials, in the class's order.
    pub bill_of_materials: Vec<BedBomRow>,
}

/// `calcDesign` at one request.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a non-positive diameter, length, sorbent mass or
/// maximum operating pressure, or a pressure that leaves no positive wall denominator.
pub fn design(
    bed_diameter_m: f64,
    bed_length_m: f64,
    sorbent_mass_kg: f64,
    request: &BedDesignRequest,
) -> Result<BedDesign> {
    check_positive("bed_diameter", bed_diameter_m)?;
    check_positive("bed_length", bed_length_m)?;
    check_positive("sorbent_mass", sorbent_mass_kg)?;
    check_positive("max_operation_pressure", request.max_operation_pressure_pa)?;

    let design_pressure_bara =
        request.max_operation_pressure_pa / PASCALS_PER_BAR * PRESSURE_FACTOR;
    let design_pressure_mpa = design_pressure_bara * MPA_PER_BAR;
    let denominator = 2.0 * ALLOWABLE_STRESS_MPA * JOINT_EFFICIENCY - design_pressure_mpa;
    if denominator.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return Err(AzothError::invalid_input(
            "max_operation_pressure",
            format!(
                "the design pressure {design_pressure_mpa} MPa leaves no positive wall \
                 denominator (2 * {ALLOWABLE_STRESS_MPA} * {JOINT_EFFICIENCY})"
            ),
        ));
    }
    let wall_mm = (design_pressure_mpa * bed_diameter_m * 1000.0 / denominator).max(MIN_WALL_MM);
    let wall_m = wall_mm / 1000.0;
    let diameter_mm = bed_diameter_m * 1000.0;
    let dome_height = bed_diameter_m * 0.5;
    let tantan_length = bed_length_m + 2.0 * dome_height;

    let vessel_shell = SHELL_WEIGHT_COEFFICIENT * wall_mm * diameter_mm * tantan_length;
    let internals = INTERNALS_FRACTION * sorbent_mass_kg + INTERNALS_FLOOR_KG;
    let nozzles = vessel_shell * NOZZLE_FRACTION;
    let piping = vessel_shell * PIPING_FRACTION;
    let structural = vessel_shell * STRUCTURAL_FRACTION;
    let electrical = vessel_shell * ELECTRICAL_FRACTION;
    let dry = vessel_shell + internals + nozzles;
    let total = dry + piping + structural + electrical;

    let bill_of_materials = vec![
        BedBomRow {
            item: "Pressure Vessel Shell".to_string(),
            material: request.material_grade.clone(),
            weight_kg: vessel_shell,
        },
        BedBomRow {
            item: format!("Sorbent Charge ({})", request.sorbent_type),
            material: request.sorbent_type.clone(),
            weight_kg: sorbent_mass_kg,
        },
        BedBomRow {
            item: "Support Grids and Distribution Plates".to_string(),
            material: "SS316L".to_string(),
            weight_kg: internals,
        },
        BedBomRow {
            item: "Inlet/Outlet Nozzles".to_string(),
            material: request.material_grade.clone(),
            weight_kg: nozzles,
        },
    ];

    Ok(BedDesign {
        design_pressure_pa: design_pressure_bara * PASCALS_PER_BAR,
        wall_thickness_m: wall_m,
        outer_diameter_m: bed_diameter_m + 2.0 * wall_m,
        inner_diameter_m: bed_diameter_m,
        tantan_length_m: tantan_length,
        vessel_shell_weight_kg: vessel_shell,
        internals_weight_kg: internals,
        sorbent_charge_weight_kg: sorbent_mass_kg,
        nozzle_weight_kg: nozzles,
        piping_weight_kg: piping,
        structural_weight_kg: structural,
        electrical_weight_kg: electrical,
        dry_weight_kg: dry,
        total_skid_weight_kg: total,
        module_width_m: bed_diameter_m * 2.0,
        module_length_m: bed_diameter_m * 2.5,
        module_height_m: tantan_length + 1.0,
        material_grade: request.material_grade.clone(),
        design_standard_code: request.design_standard_code.clone(),
        bill_of_materials,
    })
}

fn check_positive(name: &str, value: f64) -> Result<()> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(AzothError::invalid_input(
            name,
            format!("a mercury bed design's {name} is positive, and {value} is not"),
        ))
    }
}
