//! `eos.amine_system` - `AmineSystem`'s builder slate and screening accessors.
//!
//! Spec: `specs/models/eos/amine_system.toml`. A *direct* model: the species walk is a fixed
//! enumeration, and the only loops - the Kent-Eisenberg bisection and the 50-step heat
//! integral - are `eos.amine_co2_partial_pressure` and `eos.amine_total_heat_released`'s own
//! procedures, called through the shared transcription in [`crate::amine_absorption`].
//!
//! The class builds a `SystemElectrolyteCPAstatoil`, and `chemicalReactionInit` appends the
//! reaction set's missing components at 1e-10 mol through
//! `ChemicalReactionOperations.addNewComponents`. On these four systems that is CO2, the
//! neutral amine for DEA/MDEA/aMDEA, and H2S when the sulfide ions are present; the capture
//! records the order and the rows that are enabled.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, bars, joules_per_mole, kelvins, kilograms_per_mole, moles,
    pascals,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::amine_absorption::{
    HeatAmine, KILOJOULES_PER_MOLE, SolubilityAmine, co2_heat, co2_partial_pressure, h2s_heat,
    molarity, total_heat,
};
use crate::model_gen;
use crate::results::AmineSystemResult;

/// The class's hardcoded amine molar mass, g/mol.
const MEA_MOLAR_MASS: f64 = 61.08;
/// The class's hardcoded amine molar mass, g/mol.
const DEA_MOLAR_MASS: f64 = 105.14;
/// The class's hardcoded amine molar mass for MDEA and activated MDEA, g/mol.
const MDEA_MOLAR_MASS: f64 = 119.16;
/// The class's water molar mass, g/mol.
const WATER_MOLAR_MASS: f64 = 18.015;
/// The class's piperazine molar mass, g/mol.
const PIPERAZINE_MOLAR_MASS: f64 = 86.14;
/// The amount every explicitly added ion starts at, mol.
const IONIC_TRACE_MOLES: f64 = 1.0e-20;
/// The amount `addNewComponents` adds a missing reaction component at, mol.
const REACTION_TRACE_MOLES: f64 = 1.0e-10;
/// `createSystem`'s water amount when the stored fraction is not positive.
const FALLBACK_WATER_FRACTION: f64 = 0.7;
/// The one-argument constructor's temperature, K.
const DEFAULT_TEMPERATURE: f64 = 313.15;
/// The one-argument constructor's pressure, bara.
const DEFAULT_PRESSURE_BARA: f64 = 1.01325;
/// The SI boundary: the class works in bara.
const PASCALS_PER_BAR: f64 = 1.0e5;
/// `AmineHeatOfAbsorption`'s own mass-fraction initializer.
const DEFAULT_HEAT_MASS_FRACTION: f64 = 0.30;
/// `AmineHeatOfAbsorption`'s own loading initializer.
const DEFAULT_HEAT_CO2_LOADING: f64 = 0.0;

/// The amine type the Kent-Eisenberg call uses; activated MDEA maps to MDEA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KentEisenbergAmineType {
    /// Monoethanolamine.
    Mea,
    /// Diethanolamine.
    Dea,
    /// Methyldiethanolamine, which activated MDEA is mapped to.
    Mdea,
}

impl KentEisenbergAmineType {
    /// The spec's spelling, which is also the output's.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mea => "mea",
            Self::Dea => "dea",
            Self::Mdea => "mdea",
        }
    }
}

/// The four values `AmineSystem.AmineType` carries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Mea,
    Dea,
    Mdea,
    Amdea,
}

fn kind_of(name: &str) -> Result<Kind> {
    match name {
        "mea" => Ok(Kind::Mea),
        "dea" => Ok(Kind::Dea),
        "mdea" => Ok(Kind::Mdea),
        "amdea" => Ok(Kind::Amdea),
        other => Err(AzothError::invalid_input(
            "amine_type",
            format!("{other} is not one of mea, dea, mdea or amdea"),
        )),
    }
}

/// `getAmineMolarMass`, g/mol.
fn amine_molar_mass(kind: Kind) -> f64 {
    match kind {
        Kind::Mea => MEA_MOLAR_MASS,
        Kind::Dea => DEA_MOLAR_MASS,
        Kind::Mdea | Kind::Amdea => MDEA_MOLAR_MASS,
    }
}

fn contains(components: &[String], name: &str) -> bool {
    components.iter().any(|candidate| candidate == name)
}

fn push(components: &mut Vec<String>, amounts: &mut Vec<f64>, name: &str, amount: f64) {
    components.push(name.to_string());
    amounts.push(amount);
}

/// One amine system's slate and screening values, in class units (K, bara, g/mol).
///
/// # Errors
/// * [`AzothError::InvalidInput`] for an unknown amine type, a non-finite input, or an
///   amine molarity state the class's Kent-Eisenberg call cannot enter.
/// * [`AzothError::OutOfRange`] from the declared input ranges.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn amine_system(
    amine_type: &str,
    temperature: Option<ThermodynamicTemperature>,
    pressure: Option<Pressure>,
    amine_mass_fraction: Option<f64>,
    co2_loading: Option<f64>,
    h2s_loading: Option<f64>,
    piperazine_mass_fraction: Option<f64>,
) -> Result<AmineSystemResult> {
    let spec = &model_gen::AMINE_SYSTEM_SPEC;
    let kind = kind_of(amine_type)?;

    for (name, value) in [
        ("temperature", temperature.map(|t| t.value)),
        ("pressure", pressure.map(|p| p.value)),
        ("amine_mass_fraction", amine_mass_fraction),
        ("co2_loading", co2_loading),
        ("h2s_loading", h2s_loading),
        ("piperazine_mass_fraction", piperazine_mass_fraction),
    ] {
        if let Some(value) = value {
            if !value.is_finite() {
                return Err(AzothError::invalid_input(
                    name,
                    format!("{value} is not a finite number"),
                ));
            }
        }
    }

    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "temperature" => temperature.map(|t| t.value),
            "pressure" => pressure.map(|p| p.value),
            "amine_mass_fraction" => amine_mass_fraction,
            "co2_loading" => co2_loading,
            "h2s_loading" => h2s_loading,
            "piperazine_mass_fraction" => piperazine_mass_fraction,
            _ => None,
        },
        &mut warnings,
    )?;

    let t = temperature.map_or(DEFAULT_TEMPERATURE, |t| t.value);
    let p_bara = pressure.map_or(DEFAULT_PRESSURE_BARA, |p| p.value / PASCALS_PER_BAR);
    let amine_molar_mass_g = amine_molar_mass(kind);

    let (amine_mol, water_mol) = match amine_mass_fraction {
        Some(w) => {
            let amine_part = w / amine_molar_mass_g;
            let mole_fraction = amine_part / (amine_part + (1.0 - w) / WATER_MOLAR_MASS);
            (mole_fraction, 1.0 - mole_fraction)
        }
        None => (0.0, 0.0),
    };
    let co2_mol = co2_loading.unwrap_or(0.0) * amine_mol;
    let h2s_mol = h2s_loading.unwrap_or(0.0) * amine_mol;
    let has_h2s = h2s_loading.is_some_and(|loading| loading > 0.0);
    let piperazine_mol = match piperazine_mass_fraction {
        Some(w) => {
            let part = w / PIPERAZINE_MOLAR_MASS;
            part / (part + (1.0 - w) / WATER_MOLAR_MASS)
        }
        None => 0.0,
    };
    let effective_water = if water_mol > 0.0 {
        water_mol
    } else {
        FALLBACK_WATER_FRACTION
    };
    let heat_mass_fraction = amine_mass_fraction.unwrap_or(DEFAULT_HEAT_MASS_FRACTION);
    let heat_loading = co2_loading.unwrap_or(DEFAULT_HEAT_CO2_LOADING);

    let mut components: Vec<String> = Vec::new();
    let mut amounts: Vec<f64> = Vec::new();
    if co2_mol > 0.0 {
        push(&mut components, &mut amounts, "CO2", co2_mol);
    }
    if h2s_mol > 0.0 {
        push(&mut components, &mut amounts, "H2S", h2s_mol);
    }
    push(&mut components, &mut amounts, "water", effective_water);
    match kind {
        Kind::Mea => {
            if amine_mol > 0.0 {
                push(&mut components, &mut amounts, "MEA", amine_mol);
            }
            push(&mut components, &mut amounts, "MEA+", IONIC_TRACE_MOLES);
            push(&mut components, &mut amounts, "MEACOO-", IONIC_TRACE_MOLES);
        }
        Kind::Dea => {
            if amine_mol > 0.0 {
                push(&mut components, &mut amounts, "DEA", amine_mol);
            }
            push(&mut components, &mut amounts, "DEA+", IONIC_TRACE_MOLES);
            push(&mut components, &mut amounts, "DEACOO-", IONIC_TRACE_MOLES);
        }
        Kind::Mdea => {
            if amine_mol > 0.0 {
                push(&mut components, &mut amounts, "MDEA", amine_mol);
            }
            push(&mut components, &mut amounts, "MDEA+", IONIC_TRACE_MOLES);
        }
        Kind::Amdea => {
            if amine_mol > 0.0 {
                push(&mut components, &mut amounts, "MDEA", amine_mol);
            }
            push(&mut components, &mut amounts, "MDEA+", IONIC_TRACE_MOLES);
            if piperazine_mol > 0.0 {
                push(&mut components, &mut amounts, "Piperazine", piperazine_mol);
            }
            push(
                &mut components,
                &mut amounts,
                "Piperazine+",
                IONIC_TRACE_MOLES,
            );
            push(&mut components, &mut amounts, "PZCOO-", IONIC_TRACE_MOLES);
        }
    }
    for ion in ["H3O+", "OH-", "HCO3-", "CO3--"] {
        push(&mut components, &mut amounts, ion, IONIC_TRACE_MOLES);
    }
    if has_h2s {
        push(&mut components, &mut amounts, "HS-", IONIC_TRACE_MOLES);
        push(&mut components, &mut amounts, "S--", IONIC_TRACE_MOLES);
    }
    // `chemicalReactionInit`'s additions, in the reaction list's measured order.
    match kind {
        Kind::Mea => {
            if !contains(&components, "CO2") {
                push(&mut components, &mut amounts, "CO2", REACTION_TRACE_MOLES);
            }
        }
        Kind::Dea => {
            if !contains(&components, "DEA") {
                push(&mut components, &mut amounts, "DEA", REACTION_TRACE_MOLES);
            }
            if !contains(&components, "CO2") {
                push(&mut components, &mut amounts, "CO2", REACTION_TRACE_MOLES);
            }
        }
        Kind::Mdea | Kind::Amdea => {
            if !contains(&components, "CO2") {
                push(&mut components, &mut amounts, "CO2", REACTION_TRACE_MOLES);
            }
            if !contains(&components, "MDEA") {
                push(&mut components, &mut amounts, "MDEA", REACTION_TRACE_MOLES);
            }
        }
    }
    if has_h2s && !contains(&components, "H2S") {
        push(&mut components, &mut amounts, "H2S", REACTION_TRACE_MOLES);
    }

    let total_moles: f64 = amounts.iter().sum();

    let ke_kind = match kind {
        Kind::Mea => SolubilityAmine::Mea,
        Kind::Dea => SolubilityAmine::Dea,
        Kind::Mdea | Kind::Amdea => SolubilityAmine::Mdea,
    };
    let heat_kind = match kind {
        Kind::Mea => HeatAmine::Mea,
        Kind::Dea => HeatAmine::Dea,
        Kind::Mdea => HeatAmine::Mdea,
        Kind::Amdea => HeatAmine::Amdea,
    };
    let molar_mass_kg = amine_molar_mass_g / 1000.0;
    let amine_molarity = molarity(amine_mass_fraction.unwrap_or(0.0), molar_mass_kg);
    let partial_pressure = if amine_molarity > 0.0 {
        Some(pascals(
            co2_partial_pressure(ke_kind, t, amine_molarity, co2_loading.unwrap_or(0.0))
                * PASCALS_PER_BAR,
        ))
    } else {
        None
    };

    Ok(AmineSystemResult {
        temperature: kelvins(t),
        pressure: bars(p_bara),
        components,
        component_moles: amounts.into_iter().map(moles).collect(),
        total_moles: moles(total_moles),
        amine_mol_fraction: amine_mol,
        water_mol_fraction: water_mol,
        effective_water_mol_fraction: effective_water,
        co2_mol_fraction: co2_mol,
        h2s_mol_fraction: h2s_mol,
        piperazine_mol_fraction: piperazine_mol,
        heat_amine_mass_fraction: heat_mass_fraction,
        heat_co2_loading: heat_loading,
        amine_molar_mass: kilograms_per_mole(molar_mass_kg),
        has_h2s,
        ke_amine_type: match ke_kind {
            SolubilityAmine::Mea => KentEisenbergAmineType::Mea,
            SolubilityAmine::Dea => KentEisenbergAmineType::Dea,
            SolubilityAmine::Mdea => KentEisenbergAmineType::Mdea,
        },
        co2_partial_pressure: partial_pressure,
        heat_of_absorption_co2: joules_per_mole(
            co2_heat(heat_kind, heat_mass_fraction, heat_loading, t) * KILOJOULES_PER_MOLE,
        ),
        heat_of_absorption_h2s: joules_per_mole(h2s_heat(t) * KILOJOULES_PER_MOLE),
        total_heat_released: joules_per_mole(
            total_heat(heat_kind, heat_mass_fraction, heat_loading, t) * KILOJOULES_PER_MOLE,
        ),
        warnings,
    })
}
