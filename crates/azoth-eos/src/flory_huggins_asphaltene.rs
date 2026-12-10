//! `eos.flory_huggins_asphaltene` - the model at one temperature and pressure.
//!
//! NeqSim's `FloryHugginsAsphalteneModel`: the oil is flashed, its density (or its
//! cohesive energy density) gives a solubility parameter, and the Flory-Huggins regular
//! solution sets how much asphaltene the oil can hold. Spec:
//! `specs/models/eos/flory_huggins_asphaltene.toml`. Oracle:
//! `validation/neqsim/captures/flory_huggins_probe.tsv`.
//!
//! The scan and the onset are `eos.flory_huggins_asphaltene_onset`; the arithmetic they
//! share is in [`crate::flory_huggins`].

use azoth_core::units::{MassDensity, MolarMass, MolarVolume, Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};

use crate::databank;
use crate::flory_huggins::{Config, chi, oil_state, precipitated_mass_fraction, solubility_limit};
use crate::results::FloryHugginsAsphalteneResult;

/// The configuration from the spec's inputs, in the class's own units.
#[allow(clippy::too_many_arguments)]
pub(crate) fn config(
    asphalt_molar_volume: MolarVolume,
    asphaltene_solubility_parameter: f64,
    asphaltene_molar_mass: MolarMass,
    asphaltene_density: MassDensity,
    asphaltene_mass_fraction: f64,
    delta_rho_coefficient_a: f64,
    delta_rho_coefficient_b: f64,
    reference_temperature: ThermodynamicTemperature,
    temperature_coefficient: f64,
    solubility_parameter_method: &str,
    live_oil_basis: bool,
    number_of_asphaltene_fractions: f64,
    distribution_shape: f64,
) -> Result<Config> {
    if !asphaltene_mass_fraction.is_finite() || !(0.0..=1.0).contains(&asphaltene_mass_fraction) {
        return Err(AzothError::invalid_input(
            "asphaltene_mass_fraction",
            format!("{asphaltene_mass_fraction} is not a mass fraction between zero and one"),
        ));
    }
    if !asphaltene_molar_mass.value.is_finite() || asphaltene_molar_mass.value <= 0.0 {
        return Err(AzothError::out_of_range(
            "asphaltene_molar_mass",
            asphaltene_molar_mass.value,
            "a molar mass is positive",
        ));
    }
    if !asphaltene_density.value.is_finite() || asphaltene_density.value <= 0.0 {
        return Err(AzothError::out_of_range(
            "asphaltene_density",
            asphaltene_density.value,
            "a density is positive",
        ));
    }
    if !asphalt_molar_volume.value.is_finite() || asphalt_molar_volume.value <= 0.0 {
        return Err(AzothError::out_of_range(
            "asphalt_molar_volume",
            asphalt_molar_volume.value,
            "a molar volume is positive",
        ));
    }
    if !distribution_shape.is_finite() || distribution_shape <= 0.0 {
        return Err(AzothError::invalid_input(
            "distribution_shape",
            "the gamma split's shape is positive".to_owned(),
        ));
    }
    let fractions = if number_of_asphaltene_fractions < 1.0 {
        return Err(AzothError::invalid_input(
            "number_of_asphaltene_fractions",
            "the gamma split needs at least one slice".to_owned(),
        ));
    } else if (number_of_asphaltene_fractions - number_of_asphaltene_fractions.round()).abs()
        > 1.0e-9
    {
        return Err(AzothError::invalid_input(
            "number_of_asphaltene_fractions",
            format!("{number_of_asphaltene_fractions} is not a whole number of slices"),
        ));
    } else {
        number_of_asphaltene_fractions as usize
    };
    let use_eos = match solubility_parameter_method {
        "density_correlation" => false,
        "eos" => true,
        other => {
            return Err(AzothError::invalid_input(
                "solubility_parameter_method",
                format!("`{other}` is not `density_correlation` or `eos`"),
            ));
        }
    };
    Ok(Config {
        asphalt_molar_volume_cm3: asphalt_molar_volume.value * 1.0e6,
        delta_asphaltene: asphaltene_solubility_parameter,
        delta_temperature_coefficient: temperature_coefficient,
        delta_reference_temperature: reference_temperature.value,
        asphaltene_molar_mass: asphaltene_molar_mass.value * 1000.0,
        asphaltene_density: asphaltene_density.value,
        asphaltene_mass_fraction,
        delta_rho_a: delta_rho_coefficient_a,
        delta_rho_b: delta_rho_coefficient_b,
        use_eos,
        live_oil_basis,
        fractions,
        shape: distribution_shape,
    })
}

/// A validated feed and its mixture.
pub(crate) fn mixture(
    components: &[String],
    eos: &str,
    z: &[f64],
) -> Result<crate::mixture::Mixture> {
    let cubic = match eos {
        "pr" => crate::Cubic::Pr,
        "srk" => crate::Cubic::Srk,
        other => {
            return Err(AzothError::invalid_input(
                "eos",
                format!("`{other}` is not a cubic the model flashes; expected `pr` or `srk`"),
            ));
        }
    };
    let n = components.len();
    if z.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!("a feed for {n} components has {} entries", z.len()),
        ));
    }
    if let Some(bad) = z.iter().position(|&value| value < 0.0) {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "z[{bad}] is {} but a mole fraction cannot be negative",
                z[bad]
            ),
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-09 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the mole fractions sum to {sum}, not to one. Renormalising them here would \
                 make a composition error invisible in every number downstream, so it is \
                 refused instead"
            ),
        ));
    }
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    databank::mixture_of(&names, cubic, None).map(|(mixture, _)| mixture)
}

/// The model at `(T, P)`.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn flory_huggins_asphaltene(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    eos: &str,
    asphalt_molar_volume: MolarVolume,
    asphaltene_solubility_parameter: f64,
    asphaltene_molar_mass: MolarMass,
    asphaltene_density: MassDensity,
    asphaltene_mass_fraction: f64,
    delta_rho_coefficient_a: f64,
    delta_rho_coefficient_b: f64,
    reference_temperature: ThermodynamicTemperature,
    temperature_coefficient: f64,
    solubility_parameter_method: &str,
    live_oil_basis: bool,
    number_of_asphaltene_fractions: f64,
    distribution_shape: f64,
) -> Result<FloryHugginsAsphalteneResult> {
    let spec = &crate::model_gen::FLORY_HUGGINS_ASPHALTENE_SPEC;
    let mut warnings = Vec::new();
    azoth_core::apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            _ => None,
        },
        &mut warnings,
    )?;
    let config = config(
        asphalt_molar_volume,
        asphaltene_solubility_parameter,
        asphaltene_molar_mass,
        asphaltene_density,
        asphaltene_mass_fraction,
        delta_rho_coefficient_a,
        delta_rho_coefficient_b,
        reference_temperature,
        temperature_coefficient,
        solubility_parameter_method,
        live_oil_basis,
        number_of_asphaltene_fractions,
        distribution_shape,
    )?;
    let mixture = mixture(components, eos, z)?;
    let state = oil_state(&mixture, T.value, P.value, z, &config)?;
    let delta_asphaltene = config.delta_asphaltene_at(T.value);
    let interaction = chi(
        config.asphalt_molar_volume_cm3,
        state.delta_l,
        T.value,
        delta_asphaltene,
    );
    let limit = solubility_limit(
        interaction,
        config.asphalt_molar_volume_cm3 / state.molar_volume_cm3,
    );
    let precipitated = precipitated_mass_fraction(&state, T.value, &config)?;

    Ok(FloryHugginsAsphalteneResult {
        oil_density: azoth_core::units::kilograms_per_cubic_meter(state.density),
        oil_molar_volume: azoth_core::units::cubic_meters_per_mole(state.molar_volume_cm3 * 1.0e-6),
        oil_mass_ratio: state.mass_ratio,
        liquid_solubility_parameter: state.delta_l,
        chi: interaction,
        max_dissolved_volume_fraction: limit,
        precipitated_mass_fraction: precipitated,
        warnings,
    })
}
