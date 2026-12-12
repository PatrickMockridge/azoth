//! The component slate `eos.mercury_fluid_converter` reads and writes.
//!
//! One row per component, in SI: the fields are the class's `ComponentInterface`
//! getters, which is the fluid a characterized E300 slate carries once the reader has
//! run. A pseudo row states its own constants and a base row names a databank
//! substance; the converter replaces a base row's constants with the databank's, as
//! `MercuryFluidConverter` adds it by name.
//!
//! **The same row is `eos.umr_pru_mc_flash`'s `component_records` input**, so a
//! converted slate flashes without a second shape: the flash reads a pseudo row's
//! constants and ignores a base row's, resolving the name instead.

use azoth_core::{AzothError, Result};

/// Moles of ideal gas in one standard cubic metre at 15 C and 1.01325 bara.
pub const MOLES_PER_SM3: f64 = 42.29255785;
/// Moles of ideal gas in one normal cubic metre at 0 C and 1.01325 bara.
pub const MOLES_PER_NM3: f64 = 44.61503;
/// The provisional mercury molar mass the class adds the component with, kg/mol.
pub const PROVISIONAL_MERCURY_MOLAR_MASS: f64 = 0.2006;

/// One component of a characterized fluid, in SI.
#[derive(Debug, Clone, PartialEq)]
pub struct MercuryFluidComponent {
    /// The component's name, as the source fluid spells it.
    pub name: String,
    /// Whether the row is a TBP/plus fraction rather than a databank substance.
    pub pseudo_component: bool,
    /// The mole amount, mol.
    pub moles: f64,
    /// The molar mass, kg/mol.
    pub molar_mass: f64,
    /// The normal liquid density, kg/m3.
    pub normal_liquid_density: f64,
    /// The critical temperature, K.
    pub critical_temperature: f64,
    /// The critical pressure, Pa.
    pub critical_pressure: f64,
    /// The acentric factor, dimensionless.
    pub acentric_factor: f64,
    /// The normal boiling point, K.
    pub normal_boiling_point: f64,
    /// The critical molar volume, m3/mol.
    pub critical_volume: f64,
    /// The parachor, on NeqSim's own scale.
    pub parachor: f64,
    /// The Rackett compressibility, dimensionless.
    pub rackett_z: f64,
    /// The volume-correction constant, dimensionless.
    pub volume_correction: f64,
}

/// The converter's output row: the converted component, one per slate entry.
///
/// A distinct type from [`MercuryFluidComponent`] because the input and output rows
/// are two registrations with two shapes, even where the fields coincide; the
/// generator's record tables key each by its Rust struct name.
#[derive(Debug, Clone, PartialEq)]
pub struct MercuryFluidComponentRow {
    /// The converted name: a base row's source name, a pseudo row's `base_PC`, or `mercury`.
    pub name: String,
    /// Whether the row is a pseudo component.
    pub pseudo_component: bool,
    /// The component's mole amount, mol.
    pub moles: f64,
    /// The component's molar mass, kg/mol.
    pub molar_mass: f64,
    /// The component's normal liquid density, kg/m3.
    pub normal_liquid_density: f64,
    /// The component's critical temperature, K.
    pub critical_temperature: f64,
    /// The component's critical pressure, Pa.
    pub critical_pressure: f64,
    /// The component's acentric factor, dimensionless.
    pub acentric_factor: f64,
    /// The component's normal boiling point, K.
    pub normal_boiling_point: f64,
    /// The component's critical molar volume, m3/mol.
    pub critical_volume: f64,
    /// The component's parachor, on NeqSim's own scale.
    pub parachor: f64,
    /// The component's Rackett compressibility, dimensionless.
    pub rackett_z: f64,
    /// The component's volume-correction constant, dimensionless.
    pub volume_correction: f64,
}

impl From<MercuryFluidComponent> for MercuryFluidComponentRow {
    fn from(row: MercuryFluidComponent) -> Self {
        Self {
            name: row.name,
            pseudo_component: row.pseudo_component,
            moles: row.moles,
            molar_mass: row.molar_mass,
            normal_liquid_density: row.normal_liquid_density,
            critical_temperature: row.critical_temperature,
            critical_pressure: row.critical_pressure,
            acentric_factor: row.acentric_factor,
            normal_boiling_point: row.normal_boiling_point,
            critical_volume: row.critical_volume,
            parachor: row.parachor,
            rackett_z: row.rackett_z,
            volume_correction: row.volume_correction,
        }
    }
}

impl From<&MercuryFluidComponentRow> for MercuryFluidComponent {
    fn from(row: &MercuryFluidComponentRow) -> Self {
        Self {
            name: row.name.clone(),
            pseudo_component: row.pseudo_component,
            moles: row.moles,
            molar_mass: row.molar_mass,
            normal_liquid_density: row.normal_liquid_density,
            critical_temperature: row.critical_temperature,
            critical_pressure: row.critical_pressure,
            acentric_factor: row.acentric_factor,
            normal_boiling_point: row.normal_boiling_point,
            critical_volume: row.critical_volume,
            parachor: row.parachor,
            rackett_z: row.rackett_z,
            volume_correction: row.volume_correction,
        }
    }
}

/// A mercury content in a phase, temperature or flow unit, as a mole fraction.
///
/// The class's `convertMercuryConcentration` inverted for the four units a content can
/// be stated in; `ug/kg` is a mass basis and is not one of them (it needs the phase's
/// other-component mass), so the caller handles it.
///
/// # Errors
/// [`AzothError::InvalidInput`] for an unsupported unit.
pub fn mercury_content_mole_fraction(
    content: f64,
    molar_mass_kg_per_mol: f64,
    unit: &str,
) -> Result<f64> {
    match unit {
        "mole fraction" => Ok(content),
        "ppb" => Ok(content / 1.0e9),
        "ug/Sm3" => Ok(content / (molar_mass_kg_per_mol * 1.0e9 * MOLES_PER_SM3)),
        "ug/Nm3" => Ok(content / (molar_mass_kg_per_mol * 1.0e9 * MOLES_PER_NM3)),
        other => Err(AzothError::invalid_input(
            "mercury_content_unit",
            format!(
                "unit {other} is not supported for a mercury content; use mole fraction, \
                 ppb, ug/Sm3, ug/Nm3 or ug/kg"
            ),
        )),
    }
}
