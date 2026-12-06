//! The aqueous-amine correlations shared by the five `eos.amine_*` calculations.
//!
//! One transcription of `AmineKentEisenberg`'s apparent-equilibrium speciation and
//! `AmineHeatOfAbsorption`'s four heat correlations, including the fixed iteration
//! counts and the strict kinks the classes carry.

use azoth_core::{AzothError, Result};

/// The class's linear solution-density base, kg/m3 (its g/L).
pub(crate) const DENSITY_BASE: f64 = 1000.0;
/// The class's linear solution-density slope, kg/m3 per unit mass fraction.
pub(crate) const DENSITY_SLOPE: f64 = 80.0;
/// Litres per cubic metre, the class's mol/L basis against the SI input.
pub(crate) const LITRES_PER_CUBIC_METRE: f64 = 1000.0;
/// Kilopascals per bar, the class's `pkPa / 100`.
pub(crate) const KPA_PER_BAR: f64 = 100.0;
/// The CO2 hydration constant's temperature coefficient, K.
pub(crate) const CO2_HYDRATION_A: f64 = 12092.1;
/// The CO2 hydration constant's logarithmic coefficient.
pub(crate) const CO2_HYDRATION_B: f64 = 36.7816;
/// The CO2 hydration constant's offset.
pub(crate) const CO2_HYDRATION_C: f64 = 235.482;
/// The bicarbonate constant's temperature coefficient, K.
pub(crate) const BICARBONATE_A: f64 = 12431.7;
/// The bicarbonate constant's logarithmic coefficient.
pub(crate) const BICARBONATE_B: f64 = 35.4819;
/// The bicarbonate constant's offset.
pub(crate) const BICARBONATE_C: f64 = 220.067;
/// The water ion product's temperature coefficient, K.
pub(crate) const WATER_ION_PRODUCT_A: f64 = 13445.9;
/// The water ion product's logarithmic coefficient.
pub(crate) const WATER_ION_PRODUCT_B: f64 = 22.4773;
/// The water ion product's offset.
pub(crate) const WATER_ION_PRODUCT_C: f64 = 140.932;
/// Henry's law pre-exponential, kPa*L/mol.
pub(crate) const HENRY_PREEXPONENTIAL: f64 = 2.82e6;
/// Henry's law temperature coefficient, K.
pub(crate) const HENRY_TEMPERATURE: f64 = 2044.0;
/// MEA's apparent dissociation offset.
pub(crate) const MEA_DISSOCIATION_OFFSET: f64 = -3.10;
/// MEA's apparent dissociation temperature.
pub(crate) const MEA_DISSOCIATION_TEMPERATURE: f64 = 5630.0;
/// DEA's apparent dissociation offset.
pub(crate) const DEA_DISSOCIATION_OFFSET: f64 = -3.66;
/// DEA's apparent dissociation temperature.
pub(crate) const DEA_DISSOCIATION_TEMPERATURE: f64 = 5000.0;
/// MDEA's apparent dissociation offset.
pub(crate) const MDEA_DISSOCIATION_OFFSET: f64 = -6.40;
/// MDEA's apparent dissociation temperature.
pub(crate) const MDEA_DISSOCIATION_TEMPERATURE: f64 = 4210.0;
/// MEA's apparent carbamate reversion offset.
pub(crate) const MEA_CARBAMATE_OFFSET: f64 = 3.90;
/// MEA's apparent carbamate reversion temperature.
pub(crate) const MEA_CARBAMATE_TEMPERATURE: f64 = 1800.0;
/// DEA's apparent carbamate reversion offset.
pub(crate) const DEA_CARBAMATE_OFFSET: f64 = 4.80;
/// DEA's apparent carbamate reversion temperature.
pub(crate) const DEA_CARBAMATE_TEMPERATURE: f64 = 1800.0;
/// The class's outer bisection count.
pub(crate) const MAX_BISECTION: usize = 200;
/// The class's inner carbon-balance count.
pub(crate) const MAX_INNER: usize = 200;
/// The bisection's lower bracket, mol/L.
pub(crate) const BISECTION_LOWER: f64 = 1.0e-14;
/// The bisection's upper bracket, mol/L.
pub(crate) const BISECTION_UPPER: f64 = 1.0;
/// The inner carbon balance's relative stop test.
pub(crate) const INNER_RELATIVE_TOLERANCE: f64 = 1.0e-12;
/// The inner carbon balance's denominator floor.
pub(crate) const CARBON_FLOOR: f64 = 1.0e-30;
/// MEA's low-loading kink in mol CO2 per mol amine.
pub(crate) const MEA_LOW_KINK: f64 = 0.4;
/// MEA's low-loading intercept, kJ/mol.
pub(crate) const MEA_LOW_BASE: f64 = -84.0;
/// MEA's low-loading slope, kJ/mol per unit loading.
pub(crate) const MEA_LOW_SLOPE: f64 = 20.0;
/// MEA's high-loading intercept, kJ/mol.
pub(crate) const MEA_HIGH_BASE: f64 = -76.0;
/// MEA's high-loading slope, kJ/mol per unit loading.
pub(crate) const MEA_HIGH_SLOPE: f64 = 42.0;
/// MEA's high-loading shift.
pub(crate) const MEA_HIGH_SHIFT: f64 = 0.4;
/// MEA's temperature reference, K.
pub(crate) const MEA_TEMPERATURE_REFERENCE: f64 = 313.15;
/// MEA's temperature slope, kJ/(mol*K).
pub(crate) const MEA_TEMPERATURE_SLOPE: f64 = 0.06;
/// MEA's concentration reference.
pub(crate) const MEA_CONCENTRATION_REFERENCE: f64 = 0.30;
/// MEA's concentration slope.
pub(crate) const MEA_CONCENTRATION_SLOPE: f64 = 0.3;
/// DEA's low-loading kink in mol CO2 per mol amine.
pub(crate) const DEA_LOW_KINK: f64 = 0.35;
/// DEA's low-loading intercept, kJ/mol.
pub(crate) const DEA_LOW_BASE: f64 = -72.0;
/// DEA's low-loading slope, kJ/mol per unit loading.
pub(crate) const DEA_LOW_SLOPE: f64 = 15.0;
/// DEA's high-loading intercept, kJ/mol.
pub(crate) const DEA_HIGH_BASE: f64 = -66.8;
/// DEA's high-loading slope, kJ/mol per unit loading.
pub(crate) const DEA_HIGH_SLOPE: f64 = 35.0;
/// DEA's high-loading shift.
pub(crate) const DEA_HIGH_SHIFT: f64 = 0.35;
/// DEA's temperature reference, K.
pub(crate) const DEA_TEMPERATURE_REFERENCE: f64 = 298.15;
/// DEA's temperature slope, kJ/(mol*K).
pub(crate) const DEA_TEMPERATURE_SLOPE: f64 = 0.05;
/// DEA's concentration reference.
pub(crate) const DEA_CONCENTRATION_REFERENCE: f64 = 0.30;
/// DEA's concentration slope.
pub(crate) const DEA_CONCENTRATION_SLOPE: f64 = 0.25;
/// MDEA's intercept, kJ/mol.
pub(crate) const MDEA_BASE: f64 = -55.0;
/// MDEA's loading slope, kJ/mol per unit loading.
pub(crate) const MDEA_LOADING_SLOPE: f64 = 20.0;
/// MDEA's temperature reference, K.
pub(crate) const MDEA_TEMPERATURE_REFERENCE: f64 = 298.15;
/// MDEA's temperature slope, kJ/(mol*K).
pub(crate) const MDEA_TEMPERATURE_SLOPE: f64 = 0.04;
/// MDEA's concentration reference.
pub(crate) const MDEA_CONCENTRATION_REFERENCE: f64 = 0.50;
/// MDEA's concentration slope.
pub(crate) const MDEA_CONCENTRATION_SLOPE: f64 = 0.2;
/// aMDEA's piperazine weight of the blend.
pub(crate) const AMDEA_PIPERAZINE_FRACTION: f64 = 0.1;
/// The piperazine line's intercept, kJ/mol.
pub(crate) const PIPERAZINE_BASE: f64 = -70.0;
/// The piperazine line's loading slope, kJ/mol per unit loading.
pub(crate) const PIPERAZINE_LOADING_SLOPE: f64 = 15.0;
/// The piperazine line's temperature reference, K.
pub(crate) const PIPERAZINE_TEMPERATURE_REFERENCE: f64 = 298.15;
/// The piperazine line's temperature slope, kJ/(mol*K).
pub(crate) const PIPERAZINE_TEMPERATURE_SLOPE: f64 = 0.05;
/// The H2S base heat, kJ/mol.
pub(crate) const H2S_BASE_HEAT: f64 = -29.0;
/// The H2S heat-capacity change, J/(mol*K).
pub(crate) const H2S_HEAT_CAPACITY_CHANGE: f64 = -40.0;
/// The H2S reference temperature, K.
pub(crate) const H2S_REFERENCE_TEMPERATURE: f64 = 298.15;
/// Equal loading intervals in the total-heat sum.
pub(crate) const INTEGRATION_STEPS: usize = 50;
/// The midpoint offset of the total-heat sum.
pub(crate) const INTEGRATION_MIDPOINT: f64 = 0.5;
/// Kilojoules per mole, the kJ/mol to J/mol boundary.
pub(crate) const KILOJOULES_PER_MOLE: f64 = 1000.0;

/// The three amine families `AmineKentEisenberg.AmineType` carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SolubilityAmine {
    /// Monoethanolamine, primary, carbamate-forming.
    Mea,
    /// Diethanolamine, secondary, carbamate-forming.
    Dea,
    /// Methyldiethanolamine, tertiary, no carbamate.
    Mdea,
}

/// The four amine families `AmineHeatOfAbsorption.AmineType` carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeatAmine {
    /// Monoethanolamine.
    Mea,
    /// Diethanolamine.
    Dea,
    /// Methyldiethanolamine.
    Mdea,
    /// Activated MDEA, the MDEA and piperazine blend.
    Amdea,
}

/// Map a solubility-correlation amine name to its family.
pub(crate) fn solubility_amine(name: &str) -> Result<SolubilityAmine> {
    match name {
        "mea" => Ok(SolubilityAmine::Mea),
        "dea" => Ok(SolubilityAmine::Dea),
        "mdea" => Ok(SolubilityAmine::Mdea),
        other => Err(AzothError::invalid_input(
            "amine_type",
            format!(
                "{other} is not one of mea, dea or mdea; the class's AmineType has three values"
            ),
        )),
    }
}

/// Map a heat-correlation amine name to its family.
pub(crate) fn heat_amine(name: &str) -> Result<HeatAmine> {
    match name {
        "mea" => Ok(HeatAmine::Mea),
        "dea" => Ok(HeatAmine::Dea),
        "mdea" => Ok(HeatAmine::Mdea),
        "amdea" => Ok(HeatAmine::Amdea),
        other => Err(AzothError::invalid_input(
            "amine_type",
            format!("{other} is not one of mea, dea, mdea or amdea"),
        )),
    }
}

/// The class's molarity from a mass fraction and the amine's molar mass, mol/m3.
pub(crate) fn molarity(mass_fraction: f64, molar_mass: f64) -> f64 {
    mass_fraction * (DENSITY_BASE + DENSITY_SLOPE * mass_fraction) / molar_mass
}

fn co2_hydration(temperature: f64) -> f64 {
    (-CO2_HYDRATION_A / temperature - CO2_HYDRATION_B * temperature.ln() + CO2_HYDRATION_C).exp()
}

fn bicarbonate(temperature: f64) -> f64 {
    (-BICARBONATE_A / temperature - BICARBONATE_B * temperature.ln() + BICARBONATE_C).exp()
}

fn water_ion_product(temperature: f64) -> f64 {
    (-WATER_ION_PRODUCT_A / temperature - WATER_ION_PRODUCT_B * temperature.ln()
        + WATER_ION_PRODUCT_C)
        .exp()
}

fn henry_co2(temperature: f64) -> f64 {
    HENRY_PREEXPONENTIAL * (-HENRY_TEMPERATURE / temperature).exp()
}

fn amine_dissociation(kind: SolubilityAmine, temperature: f64) -> f64 {
    match kind {
        SolubilityAmine::Mea => {
            (MEA_DISSOCIATION_OFFSET - MEA_DISSOCIATION_TEMPERATURE / temperature).exp()
        }
        SolubilityAmine::Dea => {
            (DEA_DISSOCIATION_OFFSET - DEA_DISSOCIATION_TEMPERATURE / temperature).exp()
        }
        SolubilityAmine::Mdea => {
            (MDEA_DISSOCIATION_OFFSET - MDEA_DISSOCIATION_TEMPERATURE / temperature).exp()
        }
    }
}

fn carbamate_reversion(kind: SolubilityAmine, temperature: f64) -> f64 {
    match kind {
        SolubilityAmine::Mea => {
            (MEA_CARBAMATE_OFFSET - MEA_CARBAMATE_TEMPERATURE / temperature).exp()
        }
        SolubilityAmine::Dea => {
            (DEA_CARBAMATE_OFFSET - DEA_CARBAMATE_TEMPERATURE / temperature).exp()
        }
        SolubilityAmine::Mdea => f64::NAN,
    }
}

/// The five apparent equilibrium constants of one solved state.
struct Speciation {
    co2_hydration: f64,
    bicarbonate: f64,
    water_ion_product: f64,
    amine_dissociation: f64,
    carbamate_reversion: f64,
}

fn tertiary_residual(h: f64, eq: &Speciation, amine_molarity: f64, carbon_total: f64) -> f64 {
    let k1 = eq.co2_hydration;
    let k2 = eq.bicarbonate;
    let oh = eq.water_ion_product / h;
    let denom = 1.0 + k1 / h + k1 * k2 / (h * h);
    let co2 = carbon_total / denom;
    let hco3 = k1 * co2 / h;
    let co3 = k2 * hco3 / h;
    let amine = amine_molarity / (1.0 + h / eq.amine_dissociation);
    let amine_protonated = amine_molarity - amine;
    (h + amine_protonated) - (oh + hco3 + 2.0 * co3)
}

fn free_co2_at_h(h: f64, eq: &Speciation, amine_molarity: f64, carbon_total: f64) -> f64 {
    let mut co2 = carbon_total;
    for _ in 0..MAX_INNER {
        let hco3 = eq.co2_hydration * co2 / h;
        let co3 = eq.bicarbonate * hco3 / h;
        let amine =
            amine_molarity / (1.0 + h / eq.amine_dissociation + hco3 / eq.carbamate_reversion);
        let carbamate = amine * hco3 / eq.carbamate_reversion;
        let carbon = co2 + hco3 + co3 + carbamate;
        let co2_new = co2 * carbon_total / carbon.max(CARBON_FLOOR);
        if (co2_new - co2).abs() < INNER_RELATIVE_TOLERANCE * (co2 + INNER_RELATIVE_TOLERANCE) {
            return co2_new;
        }
        co2 = co2_new;
    }
    co2
}

fn carbamate_residual(h: f64, eq: &Speciation, amine_molarity: f64, carbon_total: f64) -> f64 {
    let k1 = eq.co2_hydration;
    let k2 = eq.bicarbonate;
    let kc = eq.carbamate_reversion;
    let free_co2 = free_co2_at_h(h, eq, amine_molarity, carbon_total);
    let oh = eq.water_ion_product / h;
    let hco3 = k1 * free_co2 / h;
    let co3 = k2 * hco3 / h;
    let amine = amine_molarity / (1.0 + h / eq.amine_dissociation + hco3 / kc);
    let amine_protonated = amine * h / eq.amine_dissociation;
    let carbamate = amine * hco3 / kc;
    (h + amine_protonated) - (oh + hco3 + 2.0 * co3 + carbamate)
}

/// The class's fixed geometric bisection, returning the final bracket midpoint.
fn bisect(mut residual: impl FnMut(f64) -> f64) -> f64 {
    let mut lo = BISECTION_LOWER;
    let mut hi = BISECTION_UPPER;
    let mut res_lo = residual(lo);
    for _ in 0..MAX_BISECTION {
        let mid = (lo * hi).sqrt();
        let res_mid = residual(mid);
        if res_lo * res_mid <= 0.0 {
            hi = mid;
        } else {
            lo = mid;
            res_lo = res_mid;
        }
    }
    (lo * hi).sqrt()
}

/// The Kent-Eisenberg CO2 partial pressure, bar.
pub(crate) fn co2_partial_pressure(
    kind: SolubilityAmine,
    temperature: f64,
    molarity: f64,
    loading: f64,
) -> f64 {
    if loading == 0.0 {
        return 0.0;
    }
    let amine_molarity = molarity / LITRES_PER_CUBIC_METRE;
    let carbon_total = loading * amine_molarity;
    let eq = Speciation {
        co2_hydration: co2_hydration(temperature),
        bicarbonate: bicarbonate(temperature),
        water_ion_product: water_ion_product(temperature),
        amine_dissociation: amine_dissociation(kind, temperature),
        carbamate_reversion: carbamate_reversion(kind, temperature),
    };
    let pkpa = match kind {
        SolubilityAmine::Mdea => {
            let h = bisect(|h| tertiary_residual(h, &eq, amine_molarity, carbon_total));
            let denom = 1.0 + eq.co2_hydration / h + eq.co2_hydration * eq.bicarbonate / (h * h);
            let free_co2 = carbon_total / denom;
            henry_co2(temperature) * free_co2
        }
        SolubilityAmine::Mea | SolubilityAmine::Dea => {
            let h = bisect(|h| carbamate_residual(h, &eq, amine_molarity, carbon_total));
            let free_co2 = free_co2_at_h(h, &eq, amine_molarity, carbon_total);
            henry_co2(temperature) * free_co2
        }
    };
    pkpa / KPA_PER_BAR
}

fn mea_heat(mass_fraction: f64, loading: f64, temperature: f64) -> f64 {
    let base = if loading < MEA_LOW_KINK {
        MEA_LOW_BASE + MEA_LOW_SLOPE * loading
    } else {
        MEA_HIGH_BASE + MEA_HIGH_SLOPE * (loading - MEA_HIGH_SHIFT)
    };
    base * (1.0 + MEA_CONCENTRATION_SLOPE * (mass_fraction - MEA_CONCENTRATION_REFERENCE))
        + MEA_TEMPERATURE_SLOPE * (temperature - MEA_TEMPERATURE_REFERENCE)
}

fn dea_heat(mass_fraction: f64, loading: f64, temperature: f64) -> f64 {
    let base = if loading < DEA_LOW_KINK {
        DEA_LOW_BASE + DEA_LOW_SLOPE * loading
    } else {
        DEA_HIGH_BASE + DEA_HIGH_SLOPE * (loading - DEA_HIGH_SHIFT)
    };
    base * (1.0 + DEA_CONCENTRATION_SLOPE * (mass_fraction - DEA_CONCENTRATION_REFERENCE))
        + DEA_TEMPERATURE_SLOPE * (temperature - DEA_TEMPERATURE_REFERENCE)
}

fn mdea_heat(mass_fraction: f64, loading: f64, temperature: f64) -> f64 {
    let base = MDEA_BASE + MDEA_LOADING_SLOPE * loading;
    base * (1.0 + MDEA_CONCENTRATION_SLOPE * (mass_fraction - MDEA_CONCENTRATION_REFERENCE))
        + MDEA_TEMPERATURE_SLOPE * (temperature - MDEA_TEMPERATURE_REFERENCE)
}

/// The differential CO2 heat of absorption, kJ/mol CO2 (negative).
pub(crate) fn co2_heat(kind: HeatAmine, mass_fraction: f64, loading: f64, temperature: f64) -> f64 {
    match kind {
        HeatAmine::Mea => mea_heat(mass_fraction, loading, temperature),
        HeatAmine::Dea => dea_heat(mass_fraction, loading, temperature),
        HeatAmine::Mdea => mdea_heat(mass_fraction, loading, temperature),
        HeatAmine::Amdea => {
            let piperazine = PIPERAZINE_BASE
                + PIPERAZINE_LOADING_SLOPE * loading
                + PIPERAZINE_TEMPERATURE_SLOPE * (temperature - PIPERAZINE_TEMPERATURE_REFERENCE);
            (1.0 - AMDEA_PIPERAZINE_FRACTION) * mdea_heat(mass_fraction, loading, temperature)
                + AMDEA_PIPERAZINE_FRACTION * piperazine
        }
    }
}

/// The class's H2S heat of absorption, kJ/mol H2S (negative).
pub(crate) fn h2s_heat(temperature: f64) -> f64 {
    H2S_BASE_HEAT
        + H2S_HEAT_CAPACITY_CHANGE * (temperature - H2S_REFERENCE_TEMPERATURE) / KILOJOULES_PER_MOLE
}

/// The class's 50-step midpoint total heat, kJ per mol amine (positive).
pub(crate) fn total_heat(
    kind: HeatAmine,
    mass_fraction: f64,
    loading: f64,
    temperature: f64,
) -> f64 {
    let d_alpha = loading / INTEGRATION_STEPS as f64;
    let mut total = 0.0;
    for step in 0..INTEGRATION_STEPS {
        let alpha = (step as f64 + INTEGRATION_MIDPOINT) * d_alpha;
        total += co2_heat(kind, mass_fraction, alpha, temperature).abs() * d_alpha;
    }
    total
}
