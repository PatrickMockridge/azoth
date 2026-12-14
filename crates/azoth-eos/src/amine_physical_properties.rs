//! `eos.amine_physical_properties` - NeqSim's `AminePhysicalProperties` at a phase state.
//!
//! Spec: `specs/models/eos/amine_physical_properties.toml`. The class assigns
//! `FilippovConductivityMethod`, `AmineViscosity`, `AmineDiffusivity` and the gas `Density`
//! in its constructor; this composes the first three carried kernels and the density
//! formula the fourth shares with the liquid `Density` class.

use azoth_core::units::{
    MolarMass, MolarVolume, Pressure, ThermodynamicTemperature, kilograms_per_cubic_meter,
    kilograms_per_mole, pascal_seconds, square_meters_per_second, watts_per_meter_kelvin,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::Cubic;
use crate::amine_diffusivity::amine_diffusivity;
use crate::amine_viscosity::amine_viscosity;
use crate::databank::mixture_of_with_ions;
use crate::filippov_conductivity::filippov_conductivity;
use crate::model_gen;
use crate::results::AminePhysicalPropertiesResult;

/// `FilippovConductivityMethod`'s default interaction coefficient.
const FILIPPOV_COEFFICIENT: f64 = 0.72;

/// One amine phase's physical properties by `AminePhysicalProperties`.
///
/// The phase's own density is `M_mix / V` (`Phase.getDensity()`), which the diffusivity
/// reads and the kinematic viscosity divides by; the physical-properties density is the
/// `Density` calculator's `M_mix / (V - sum z_i dv_i)`. `volume_correction` carries the
/// per-component `dv_i = getVolumeCorrection() + getVolumeCorrectionT() * (T - 288.15)`
/// that `use_volume_correction` gates.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the vectors are not one entry per component, `z` is
///   not a composition, a name is not in the databank, a component carries no molar mass,
///   or a CO2-free slate is given.
/// * [`AzothError::OutOfRange`] if an input is outside the spec's range, or the density
///   denominator is not positive.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
#[allow(clippy::too_many_arguments)] // The signature is the spec's declared inputs.
pub fn amine_physical_properties(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    molar_volume: MolarVolume,
    volume_correction: &[MolarVolume],
    use_volume_correction: bool,
) -> Result<AminePhysicalPropertiesResult> {
    let spec = &model_gen::AMINE_PHYSICAL_PROPERTIES_SPEC;
    let mut warnings = Vec::new();
    let n = components.len();
    if z.len() != n || volume_correction.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a mixture of {n} component(s) needs {n} mole fraction(s) and {n} volume \
                 correction(s), got {} and {}",
                z.len(),
                volume_correction.len()
            ),
        ));
    }
    if z.iter().any(|&value| value < 0.0) || (z.iter().sum::<f64>() - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "z",
            "mole fractions must be non-negative and sum to one",
        ));
    }
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            "z" => z.iter().copied().reduce(f64::min),
            "molar_volume" => Some(molar_volume.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _) = mixture_of_with_ions(&names, Cubic::Pr, None)?;
    let entries = mixture.components();
    let masses: Vec<f64> = entries
        .iter()
        .map(|component| {
            component.molar_mass.ok_or_else(|| {
                AzothError::invalid_input(
                    "components",
                    "a component carries no molar mass, and these correlations are functions \
                     of one",
                )
            })
        })
        .collect::<Result<Vec<f64>>>()?;
    let mixture_mass: f64 = z.iter().zip(&masses).map(|(x, m)| x * m).sum();
    if !mixture_mass.is_finite() || mixture_mass <= 0.0 {
        return Err(AzothError::invalid_input(
            "z",
            "the mixture molar mass is not positive",
        ));
    }

    let mu = amine_viscosity(&mixture, T, z)?.mu.value;
    let conductivity: Vec<[f64; 3]> = entries
        .iter()
        .map(|component| component.liquid_conductivity)
        .collect();
    let molar_masses: Vec<MolarMass> = masses.iter().map(|m| kilograms_per_mole(*m)).collect();
    let tc: Vec<ThermodynamicTemperature> = entries.iter().map(|component| component.tc).collect();
    let pc: Vec<Pressure> = entries.iter().map(|component| component.pc).collect();
    let k = filippov_conductivity(
        &conductivity,
        &molar_masses,
        z,
        &tc,
        &pc,
        T,
        P,
        FILIPPOV_COEFFICIENT,
        true,
    )?
    .k
    .value;

    let molar_volume_value = molar_volume.value;
    let phase_density = mixture_mass / molar_volume_value;
    let correction: f64 = if use_volume_correction {
        z.iter()
            .zip(volume_correction)
            .map(|(x, value)| x * value.value)
            .sum()
    } else {
        0.0
    };
    let denominator = molar_volume_value - correction;
    if !denominator.is_finite() || denominator <= 0.0 {
        return Err(AzothError::OutOfRange {
            field: "molar_volume".to_string(),
            value: molar_volume_value,
            detail: format!(
                "the density denominator V - sum z*dv is {denominator}; the class's \
                 `Density` divides by it unchecked and this refuses the state"
            ),
        });
    }
    let density = mixture_mass / denominator;
    let kinematic_viscosity = mu / phase_density;

    let co2_index = mixture.index_of("CO2").ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "the amine diffusivity's matrix reads `getComponent(\"CO2\")` on every non-MDEA \
             row, and this component list carries no CO2; the class throws there and this \
             refuses the state"
                .to_string(),
        )
    })?;
    let mdea_index = mixture.index_of("MDEA");
    let mdea_ion_index = mixture.index_of("MDEA+");
    let (d_co2, d_mdea, d_binary) = match (mdea_index, mdea_ion_index) {
        (Some(mdea), Some(mdea_ion)) => {
            let diffusivity = amine_diffusivity(
                T,
                phase_density,
                mixture_mass,
                z,
                mu,
                mdea,
                mdea_ion,
                co2_index,
            )?;
            (
                diffusivity.d_co2.value,
                diffusivity.d_mdea.value,
                diffusivity.d_binary,
            )
        }
        _ => (0.0, 0.0, vec![vec![0.0; n]; n]),
    };
    let d_effective: Vec<f64> = (0..n)
        .map(|index| {
            if Some(index) == mdea_index {
                d_mdea
            } else {
                d_co2
            }
        })
        .collect();

    Ok(AminePhysicalPropertiesResult {
        mu: pascal_seconds(mu),
        k: watts_per_meter_kelvin(k),
        density: kilograms_per_cubic_meter(density),
        kinematic_viscosity: square_meters_per_second(kinematic_viscosity),
        d_co2: square_meters_per_second(d_co2),
        d_mdea: square_meters_per_second(d_mdea),
        d_effective,
        d_binary,
        warnings,
    })
}
