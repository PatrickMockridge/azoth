//! `standards.iso6976_2016` - the 2016 revision of ISO 6976's calorific values and density.
//!
//! The sums are the same as `standards.iso6976`; this revision differs by its table,
//! `ISO6976constants2016.csv`, its gas constant, its air compression factors and its
//! explicit 60 °F summation column.

use azoth_core::Result;
use azoth_core::units::{
    ThermodynamicTemperature, joules_per_mole, kilograms_per_cubic_meter, kilograms_per_mole,
};
use uom::si::f64::Ratio;

use crate::iso6976::{Revision, compute};
use crate::iso6976_constants::row_2016;
use crate::model_gen;
use crate::results::Iso69762016Result;

/// The 2016 revision, as `Standard_ISO6976_2016` declares it.
const REVISION_2016: Revision = Revision {
    gas_constant: 8.314_462_1,
    air_compression_factors: &[
        (0.0, 0.999_419),
        (15.0, 0.999_595),
        (15.55, 0.999_601),
        (20.0, 0.999_645),
    ],
    row: row_2016,
};

/// The calorific values and density of a natural gas under ISO 6976:2016.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if the composition and the component list
///   disagree in length, if a component has no row in the 2016 table, or if a reference
///   temperature is outside the set the standard tabulates.
pub fn iso6976_2016(
    components: &[String],
    z: &[f64],
    volumetric_reference_temperature: ThermodynamicTemperature,
    energy_reference_temperature: ThermodynamicTemperature,
) -> Result<Iso69762016Result> {
    let (sums, warnings) = compute(
        components,
        z,
        volumetric_reference_temperature,
        energy_reference_temperature,
        &REVISION_2016,
        &model_gen::ISO6976_2016_SPEC,
    )?;

    Ok(Iso69762016Result {
        molar_mass: kilograms_per_mole(sums.molar_mass),
        compression_factor: Ratio::new::<uom::si::ratio::ratio>(sums.compression_factor),
        relative_density: Ratio::new::<uom::si::ratio::ratio>(sums.relative_density),
        density_ideal: kilograms_per_cubic_meter(sums.density_ideal),
        density_real: kilograms_per_cubic_meter(sums.density_real),
        superior_calorific_value: joules_per_mole(sums.superior_calorific_value),
        inferior_calorific_value: joules_per_mole(sums.inferior_calorific_value),
        warnings,
    })
}
