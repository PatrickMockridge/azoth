//! `eos.mercury_fluid_converter` - a characterized fluid converted to UMR-PRU-MC.
//!
//! Spec: `specs/models/eos/mercury_fluid_converter.toml`. `MercuryFluidConverter` adds
//! each source component to a `SystemUMRPRUMCEos` fluid: a databank substance by name,
//! a TBP or plus fraction under its `_PC` name with its own constants, and mercury at a
//! stated content. The source's interaction parameters are not used - the UMR rule reads
//! its UNIFAC groups - and the result is the converted slate, not a flashed state.
//!
//! **The E300 reader is not ported.** The caller states the characterized fluid as the
//! record list the probe captured from `fluid1.e300`; the arithmetic here is the
//! converter's, and a reader for the file format is a separate port.

use azoth_core::{AzothError, Result, Warning, WarningCode};

use crate::databank::{self, entry, normal_liquid_density};
use crate::mercury_fluid::{
    MercuryFluidComponent, MercuryFluidComponentRow, PROVISIONAL_MERCURY_MOLAR_MASS,
    mercury_content_mole_fraction,
};
use crate::results::MercuryFluidConverterResult;

/// The class's mercury component name.
pub(crate) const MERCURY: &str = "mercury";

/// The suffix NeqSim gives a pseudo-component's name.
const PSEUDO_SUFFIX: &str = "_PC";

/// The Rackett compressibility the class's getter reports where the table carries none.
fn rackett_z(entry: &databank::Entry) -> f64 {
    if entry.rackett_z.abs() >= 1.0e-10 {
        entry.rackett_z
    } else {
        0.29056 - 0.08775 * entry.omega
    }
}

/// A databank row as the converted slate states it.
///
/// A base component has no volume-correction constant: `Component` starts at zero and
/// only the E300 reader sets one, which is why the converted named rows report
/// `volume_correction = 0` while their pseudo siblings keep the source's.
fn from_database(name: &str, moles: f64) -> Result<MercuryFluidComponent> {
    let entry = entry(name, None).map_err(|error| {
        AzothError::invalid_input(
            "component_records",
            format!("could not convert the fluid to UMR-PRU-MC: {error}"),
        )
    })?;
    let molar_mass = entry.molar_mass.unwrap_or(0.0);
    Ok(MercuryFluidComponent {
        name: name.to_string(),
        pseudo_component: false,
        moles,
        molar_mass,
        normal_liquid_density: normal_liquid_density(
            entry.liquid_density_kg_per_m3,
            molar_mass,
            entry.critical_volume,
        ) * 1000.0,
        critical_temperature: entry.tc,
        critical_pressure: entry.pc,
        acentric_factor: entry.omega,
        normal_boiling_point: entry.normal_boiling_point,
        critical_volume: entry.critical_volume.unwrap_or(0.0),
        parachor: entry.parachor,
        rackett_z: rackett_z(&entry),
        volume_correction: 0.0,
    })
}

/// A pseudo row renamed `base_PC` with every constant preserved.
///
/// `addTBPfraction` derives a cut's constants from its molar mass and density and the
/// class then overwrites critical temperature, pressure, acentric factor, molar mass,
/// boiling point, critical volume, parachor, Rackett compressibility and volume
/// correction from the source - so the row is the source's own numbers under the
/// suffixed name.
fn from_pseudo(record: &MercuryFluidComponent) -> MercuryFluidComponent {
    let base = record
        .name
        .strip_suffix(PSEUDO_SUFFIX)
        .unwrap_or(&record.name);
    MercuryFluidComponent {
        name: format!("{base}{PSEUDO_SUFFIX}"),
        pseudo_component: true,
        // The source getter has run NeqSim's fallback by the time the converter reads
        // it, so the converted slate reports the effective value rather than the raw
        // zero the table leaves there.
        rackett_z: if record.rackett_z.abs() >= 1.0e-10 {
            record.rackett_z
        } else {
            0.29056 - 0.08775 * record.acentric_factor
        },
        ..record.clone()
    }
}

/// The moles a mercury content adds to a fluid.
///
/// The class adds the component at a provisional molar mass and then corrects by the
/// database's, which for the shipped row is the same `0.2006`; the two-step add is
/// algebraically the final content, so this computes it once.
fn mercury_moles(
    other_moles: f64,
    other_mass: f64,
    molar_mass: f64,
    content: f64,
    unit: &str,
) -> Result<f64> {
    if unit == "ug/kg" {
        let mass_fraction = content * 1.0e-9;
        if mass_fraction >= 1.0 {
            return Err(AzothError::invalid_input(
                "mercury_content",
                format!("mercury content {content} ug/kg is not below pure mercury"),
            ));
        }
        return Ok(mass_fraction / (1.0 - mass_fraction) * other_mass / molar_mass);
    }
    let mole_fraction = mercury_content_mole_fraction(content, molar_mass, unit)?;
    if mole_fraction >= 1.0 {
        return Err(AzothError::invalid_input(
            "mercury_content",
            format!("mercury content {content} {unit} is not below pure mercury"),
        ));
    }
    Ok(mole_fraction / (1.0 - mole_fraction) * other_moles)
}

/// A characterized fluid converted to UMR-PRU-MC.
///
/// # Errors
/// [`AzothError::InvalidInput`] for an empty fluid, an unresolved base component, a
/// missing constant, a mercury content that is negative, non-finite or at least pure
/// mercury, or an unsupported content unit.
pub fn mercury_fluid_converter(
    component_records: &[MercuryFluidComponent],
    mercury_content: Option<f64>,
    mercury_content_unit: Option<&str>,
) -> Result<MercuryFluidConverterResult> {
    if component_records.is_empty() {
        return Err(AzothError::invalid_input(
            "component_records",
            "the fluid needs at least one component",
        ));
    }
    if mercury_content.is_none() && mercury_content_unit.is_some() {
        return Err(AzothError::invalid_input(
            "mercury_content_unit",
            "a mercury unit is stated without a content; the one-argument conversion keeps \
             the source's mercury",
        ));
    }
    if let Some(content) = mercury_content
        && (!content.is_finite() || content < 0.0)
    {
        return Err(AzothError::invalid_input(
            "mercury_content",
            format!("mercury content must be zero or positive, but is {content}"),
        ));
    }
    let replace = mercury_content.is_some();
    let content = mercury_content.unwrap_or(0.0);
    let unit = if content > 0.0 {
        Some(mercury_content_unit.unwrap_or("mole fraction"))
    } else {
        None
    };

    let mut warnings = Vec::new();
    let mut converted: Vec<MercuryFluidComponent> = Vec::new();
    let mut other_moles = 0.0;
    let mut other_mass = 0.0;
    for (index, record) in component_records.iter().enumerate() {
        if !record.moles.is_finite() || record.moles < 0.0 {
            return Err(AzothError::invalid_input(
                format!("component_records[{index}].moles"),
                "a mole amount is finite and non-negative",
            ));
        }
        let mercury = record.name == MERCURY;
        if mercury && replace {
            continue;
        }
        if !mercury {
            if !record.molar_mass.is_finite() || record.molar_mass <= 0.0 {
                return Err(AzothError::invalid_input(
                    format!("component_records[{index}].molar_mass"),
                    "a component that contributes to the fluid's mass needs a finite \
                     positive molar mass",
                ));
            }
            other_moles += record.moles;
            other_mass += record.moles * record.molar_mass;
        }
        let pseudo = record.pseudo_component || record.name.ends_with(PSEUDO_SUFFIX);
        if pseudo {
            converted.push(from_pseudo(record));
        } else {
            if matches!(record.name.as_str(), "MEG" | "DEG" | "TEG") {
                warnings.push(Warning::for_field(
                    WarningCode::OutOfValidRange,
                    format!("component_records[{index}].name"),
                    format!(
                        "{} is outside the range of the UMR-PRU-MC mercury parameters",
                        record.name
                    ),
                ));
            }
            converted.push(from_database(&record.name, record.moles)?);
        }
    }

    if let Some(unit) = unit {
        if !other_moles.is_finite() || other_moles <= 0.0 {
            return Err(AzothError::invalid_input(
                "component_records",
                "the fluid needs at least one component in addition to mercury",
            ));
        }
        let mercury_entry = entry(MERCURY, None)?;
        let molar_mass = mercury_entry
            .molar_mass
            .unwrap_or(PROVISIONAL_MERCURY_MOLAR_MASS);
        let moles = mercury_moles(other_moles, other_mass, molar_mass, content, unit)?;
        converted.push(from_database(MERCURY, moles)?);
    }

    let converted_moles: f64 = converted.iter().map(|row| row.moles).sum();
    let mercury_moles: f64 = converted
        .iter()
        .filter(|row| row.name == MERCURY)
        .map(|row| row.moles)
        .sum();

    Ok(MercuryFluidConverterResult {
        source_component_count: u32::try_from(component_records.len())
            .map_err(|_| AzothError::invalid_input("component_records", "too many components"))?,
        converted_component_count: u32::try_from(converted.len())
            .map_err(|_| AzothError::invalid_input("component_records", "too many components"))?,
        converted_moles,
        mercury_moles,
        mercury_mole_fraction: if converted_moles > 0.0 {
            mercury_moles / converted_moles
        } else {
            0.0
        },
        mercury_replaced: replace && content > 0.0,
        mercury_removed: replace && content == 0.0,
        converted: converted
            .into_iter()
            .map(MercuryFluidComponentRow::from)
            .collect(),
        warnings,
    })
}
