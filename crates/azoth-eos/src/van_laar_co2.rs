//! The public CO2-carryover helpers of `SystemVanLaarActivitySRK`.
//!
//! The class exposes the pure-CO2 density, the two acid `kij` fits and the acid/water
//! solubility in a CO2 carrier. They are ordinary calculations on its state, not parts of
//! the flash, and each has its own id.

use azoth_core::units::{
    MassDensity, Pressure, ThermodynamicTemperature, cubic_meters_per_mole, pascals,
};
use azoth_core::{AzothError, Result};

use crate::databank;
use crate::results::{
    AcidSolubilityInCo2PpmResult, Co2NitricAcidKijFromDensityResult, Co2NitricAcidKijResult,
    Co2SrkDensityResult, Co2SulfuricAcidKijResult, ComponentSolubilityInCo2PpmResult,
};

const WATER_MOLAR_MASS: f64 = 18.01528;
const NITRIC_MOLAR_MASS: f64 = 63.01284;
const SULFURIC_MOLAR_MASS: f64 = 98.07848;
const NEGLIGIBLE_MOLES: f64 = 1.0e-30;

fn acid_index(name: &str) -> Result<usize> {
    match name.trim().to_lowercase().as_str() {
        "nitric acid" | "hno3" => Ok(1),
        "sulfuric acid" | "sulphuric acid" | "h2so4" => Ok(2),
        other => Err(AzothError::invalid_input(
            "source_acid",
            format!(
                "`{other}` is not an acid this model covers; it is nitric acid or sulfuric acid"
            ),
        )),
    }
}

fn component_index(name: &str) -> Result<usize> {
    match name.trim().to_lowercase().as_str() {
        "water" | "h2o" => Ok(0),
        "nitric acid" | "hno3" => Ok(1),
        "sulfuric acid" | "sulphuric acid" | "h2so4" => Ok(2),
        other => Err(AzothError::invalid_input(
            "component",
            format!("`{other}` is not a component the Van Laar acid phase covers"),
        )),
    }
}

/// `eos.co2_srk_density`.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn co2_srk_density(T: ThermodynamicTemperature, P: Pressure) -> Result<Co2SrkDensityResult> {
    let (density, z_factor, molar_volume) = databank::pure_carbon_dioxide_state(T.value, P.value)?;
    Ok(Co2SrkDensityResult {
        density_kg_per_m3: azoth_core::units::kilograms_per_cubic_meter(density),
        z_factor,
        molar_volume: cubic_meters_per_mole(molar_volume),
        warnings: Vec::new(),
    })
}

/// `eos.co2_nitric_acid_kij_from_density`.
pub fn co2_nitric_acid_kij_from_density(
    density_kg_per_m3: MassDensity,
) -> Result<Co2NitricAcidKijFromDensityResult> {
    let clamped = density_kg_per_m3.value.clamp(319.0, 1054.0);
    Ok(Co2NitricAcidKijFromDensityResult {
        kij: databank::carbon_dioxide_nitric_acid_kij_from_density(density_kg_per_m3.value),
        clamped_density: azoth_core::units::kilograms_per_cubic_meter(clamped),
        warnings: Vec::new(),
    })
}

/// `eos.co2_sulfuric_acid_kij`.
#[allow(non_snake_case)] // `T` is the symbol in the chemistry
pub fn co2_sulfuric_acid_kij(T: ThermodynamicTemperature) -> Result<Co2SulfuricAcidKijResult> {
    Ok(Co2SulfuricAcidKijResult {
        kij: databank::carbon_dioxide_sulfuric_acid_kij(T.value - 273.15),
        warnings: Vec::new(),
    })
}

/// `eos.co2_nitric_acid_kij`.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn co2_nitric_acid_kij(
    T: ThermodynamicTemperature,
    P: Pressure,
) -> Result<Co2NitricAcidKijResult> {
    let (density, _, _) = databank::pure_carbon_dioxide_state(T.value, P.value)?;
    Ok(Co2NitricAcidKijResult {
        kij: databank::carbon_dioxide_nitric_acid_kij_from_density(density),
        density_kg_per_m3: azoth_core::units::kilograms_per_cubic_meter(density),
        warnings: Vec::new(),
    })
}

struct Solubility {
    ppm: f64,
    liquid_fugacity: f64,
    carrier_fugacity_coefficient: f64,
}

#[allow(clippy::too_many_arguments)]
fn solubility(
    component: &str,
    source_acid: &str,
    acid_weight_percent: f64,
    water_weight_percent: f64,
    t_kelvin: f64,
    p_pascal: f64,
) -> Result<Solubility> {
    let acid = acid_index(source_acid)?;
    let target = component_index(component)?;
    if !(acid_weight_percent.is_finite() && acid_weight_percent > 0.0) {
        return Err(AzothError::invalid_input(
            "acid_weight_percent",
            "must be finite and positive; a source liquid needs an acid",
        ));
    }
    if !(water_weight_percent.is_finite() && water_weight_percent >= 0.0) {
        return Err(AzothError::invalid_input(
            "water_weight_percent",
            "must be finite and non-negative",
        ));
    }
    if !(t_kelvin.is_finite() && t_kelvin > 0.0) {
        return Err(AzothError::out_of_range(
            "T",
            t_kelvin,
            "an absolute temperature; zero and below are not states",
        ));
    }
    if !(p_pascal.is_finite() && p_pascal > 0.0) {
        return Err(AzothError::out_of_range(
            "P",
            p_pascal,
            "an absolute pressure; zero and below are not states",
        ));
    }

    let names = ["water", "nitric acid", "sulfuric acid"];
    let mut composition = [
        water_weight_percent / WATER_MOLAR_MASS,
        if acid == 1 {
            acid_weight_percent / NITRIC_MOLAR_MASS
        } else {
            NEGLIGIBLE_MOLES
        },
        if acid == 2 {
            acid_weight_percent / SULFURIC_MOLAR_MASS
        } else {
            NEGLIGIBLE_MOLES
        },
    ];
    let total: f64 = composition.iter().sum();
    for value in &mut composition {
        *value /= total;
    }

    let params = databank::ge_van_laar_acid_phase_parameters(&names, None)?;
    let phase = crate::ge_van_laar_acid_phase::ge_van_laar_acid_phase(
        &params,
        t_kelvin,
        1.0e5,
        &composition,
    )?;
    let liquid_fugacity = composition[target] * phase.ln_phi[target].exp() * 1.0e5;

    let trace = databank::van_laar_trace_carrier_ln_phi(t_kelvin, p_pascal, acid == 2)?;
    let trace_index = target + 1; // the trace order is CO2, water, nitric, sulfuric
    let carrier_fugacity_coefficient = trace[trace_index].exp();

    Ok(Solubility {
        ppm: liquid_fugacity / (carrier_fugacity_coefficient * p_pascal) * 1.0e6,
        liquid_fugacity,
        carrier_fugacity_coefficient,
    })
}

/// `eos.acid_solubility_in_co2_ppm`.
#[allow(clippy::too_many_arguments)]
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn acid_solubility_in_co2_ppm(
    acid: &str,
    acid_weight_percent: f64,
    water_weight_percent: f64,
    T: f64,
    P: f64,
) -> Result<AcidSolubilityInCo2PpmResult> {
    let result = solubility(acid, acid, acid_weight_percent, water_weight_percent, T, P)?;
    Ok(AcidSolubilityInCo2PpmResult {
        ppm: result.ppm,
        liquid_fugacity: pascals(result.liquid_fugacity),
        carrier_fugacity_coefficient: result.carrier_fugacity_coefficient,
        warnings: Vec::new(),
    })
}

/// `eos.component_solubility_in_co2_ppm`.
#[allow(clippy::too_many_arguments)]
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn component_solubility_in_co2_ppm(
    component: &str,
    source_acid: &str,
    acid_weight_percent: f64,
    water_weight_percent: f64,
    T: f64,
    P: f64,
) -> Result<ComponentSolubilityInCo2PpmResult> {
    let result = solubility(
        component,
        source_acid,
        acid_weight_percent,
        water_weight_percent,
        T,
        P,
    )?;
    Ok(ComponentSolubilityInCo2PpmResult {
        ppm: result.ppm,
        liquid_fugacity: pascals(result.liquid_fugacity),
        carrier_fugacity_coefficient: result.carrier_fugacity_coefficient,
        warnings: Vec::new(),
    })
}
