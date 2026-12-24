//! The phase-model seam for the reactive-electrolyte contract.

use azoth_core::units::{kelvins, pascals};
use azoth_core::{AzothError, Result};
use azoth_eos::furst_dielectric::MixingRule as FurstMixingRule;
use azoth_eos::furst_electrolyte::furst_mixture_of;
use azoth_eos::furst_electrolyte_phase::furst_electrolyte_full_state;

use crate::databank::{formation_properties, ionic_charge};
use crate::rand_solver::{ThermoData, standard_potentials};

/// A phase type in the reference calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseKind {
    /// A vapour or gas phase; ions are not admitted.
    Gas,
    /// An aqueous electrolyte phase; all components are admitted.
    Aqueous,
}

impl PhaseKind {
    /// The label the certificate and phase state carry.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Gas => "gas",
            Self::Aqueous => "aqueous",
        }
    }
}

/// One phase's complete state from a single model evaluation.
#[derive(Debug, Clone, PartialEq)]
pub struct ElectrolytePhaseState {
    /// Fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// Compressibility factor.
    pub z_factor: f64,
    /// Molar volume in m3/mol.
    pub molar_volume: f64,
    /// Residual enthalpy over `R T`.
    pub h_departure_rt: f64,
    /// Residual entropy over `R`.
    pub s_departure_r: f64,
    /// Residual heat capacity over `R`, absent where the model does not differentiate it.
    pub cp_departure_r: Option<f64>,
}

/// A thermodynamic phase model admitted to the contract.
pub trait ElectrolyteModel {
    /// A stable name for the model, recorded in diagnostics.
    fn name(&self) -> &'static str;

    /// Whether a phase admits a component.
    ///
    /// The default is the contract's phase admissibility: a gas never admits an ion, an
    /// aqueous phase admits every component the databank carries.
    ///
    /// # Errors
    /// A databank lookup failure.
    fn admits(&self, phase: PhaseKind, component: &str) -> Result<bool> {
        let charge = ionic_charge(component)?.ok_or_else(|| {
            AzothError::invalid_input("components", format!("no databank row for `{component}`"))
        })?;
        Ok(!(phase == PhaseKind::Gas && charge != 0.0))
    }

    /// Evaluate the complete phase state at a composition of the admitted components.
    ///
    /// `x` is a full-length vector summing to one; a phase that excludes an ion carries an
    /// exact zero there and its remaining components are renormalised.
    ///
    /// # Errors
    /// A model or databank failure.
    fn phase_state(
        &self,
        phase: PhaseKind,
        components: &[String],
        temperature: f64,
        pressure: f64,
        x: &[f64],
    ) -> Result<ElectrolytePhaseState>;

    /// The infinite-dilution fugacity reference for every component at `T, P`.
    ///
    /// # Errors
    /// A model or databank failure; a charged feed without its declared solvent is refused.
    fn reference_ln_phi(
        &self,
        components: &[String],
        is_ion: &[bool],
        temperature: f64,
        pressure: f64,
    ) -> Result<Vec<f64>>;

    /// The standard chemical potentials `mu_i^circ / (R T)` used by the equilibrium equations.
    ///
    /// # Errors
    /// A databank or model failure.
    fn standard_potentials(
        &self,
        components: &[String],
        is_ion: &[bool],
        temperature: f64,
        pressure: f64,
    ) -> Result<Vec<f64>>;
}

fn thermo_data(
    components: &[String],
    cp: Option<&azoth_eos::molar_enthalpy_entropy::IdealGasModel>,
) -> Result<Vec<ThermoData>> {
    let mut data = Vec::with_capacity(components.len());
    for (index, component) in components.iter().enumerate() {
        let formation = formation_properties(component)?.ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                format!("the component databank carries no formation row for `{component}`"),
            )
        })?;
        let coefficients = match cp {
            Some(ideal) => [
                ideal.cp_a[index],
                ideal.cp_b[index],
                ideal.cp_c[index],
                ideal.cp_d[index],
                ideal.cp_e[index],
            ],
            None => [0.0; 5],
        };
        data.push(ThermoData {
            enthalpy_of_formation: formation.enthalpy_of_formation,
            absolute_entropy: formation.absolute_entropy,
            gibbs_energy_of_formation: formation.gibbs_energy_of_formation,
            cp: coefficients,
        });
    }
    Ok(data)
}

/// The Fürst electrolyte model, with the gas phase admitting no ions.
#[derive(Debug, Clone, Copy, Default)]
pub struct FurstElectrolyteModel;

impl ElectrolyteModel for FurstElectrolyteModel {
    fn name(&self) -> &'static str {
        "eos.furst_electrolyte_phase"
    }

    fn phase_state(
        &self,
        phase: PhaseKind,
        components: &[String],
        temperature: f64,
        pressure: f64,
        x: &[f64],
    ) -> Result<ElectrolytePhaseState> {
        let root = match phase {
            PhaseKind::Gas => "vapour",
            PhaseKind::Aqueous => "liquid",
        };
        let state = furst_electrolyte_full_state(
            components,
            kelvins(temperature),
            pascals(pressure),
            x,
            root,
        )?;
        Ok(ElectrolytePhaseState {
            ln_phi: state.ln_phi,
            z_factor: state.z_factor,
            molar_volume: state.molar_volume,
            h_departure_rt: state.h_departure_rt,
            s_departure_r: state.s_departure_r,
            cp_departure_r: state.cp_departure_r,
        })
    }

    fn reference_ln_phi(
        &self,
        components: &[String],
        is_ion: &[bool],
        temperature: f64,
        pressure: f64,
    ) -> Result<Vec<f64>> {
        let solvent = components
            .iter()
            .position(|name| name.eq_ignore_ascii_case("water"))
            .ok_or_else(|| {
                AzothError::invalid_input(
                    "components",
                    "a charged feed needs a water solvent for the infinite-dilution reference",
                )
            })?;
        const DILUTE_MOLES: f64 = 1.0e-10;
        const SOLVENT_MOLES: f64 = 10.0;
        let total = DILUTE_MOLES + SOLVENT_MOLES;
        let mut references = vec![0.0; components.len()];
        for (index, component) in components.iter().enumerate() {
            if !is_ion[index] {
                continue;
            }
            let pair = [component.clone(), components[solvent].clone()];
            let fractions = [DILUTE_MOLES / total, SOLVENT_MOLES / total];
            let state = furst_electrolyte_full_state(
                &pair,
                kelvins(temperature),
                pascals(pressure),
                &fractions,
                "liquid",
            )?;
            references[index] = state.ln_phi[0];
        }
        Ok(references)
    }

    fn standard_potentials(
        &self,
        components: &[String],
        is_ion: &[bool],
        temperature: f64,
        pressure: f64,
    ) -> Result<Vec<f64>> {
        let names: Vec<&str> = components.iter().map(String::as_str).collect();
        let (_, ideal) = furst_mixture_of(&names, FurstMixingRule::default_for_the_model(), None)?;
        let data = thermo_data(components, Some(&ideal))?;
        let references = self.reference_ln_phi(components, is_ion, temperature, pressure)?;
        Ok(standard_potentials(
            &data,
            temperature,
            pressure / 1.0e5,
            is_ion,
            &references,
        ))
    }
}

/// An ideal electrolyte fixture: unit fugacity coefficients, ideal volume and no excess
/// caloric terms. It exists to prove the contract's algebra before a real model is attached.
#[derive(Debug, Clone, Copy, Default)]
pub struct IdealElectrolyteModel;

impl ElectrolyteModel for IdealElectrolyteModel {
    fn name(&self) -> &'static str {
        "ideal-electrolyte-fixture"
    }

    fn phase_state(
        &self,
        _phase: PhaseKind,
        components: &[String],
        temperature: f64,
        pressure: f64,
        _x: &[f64],
    ) -> Result<ElectrolytePhaseState> {
        Ok(ElectrolytePhaseState {
            ln_phi: vec![0.0; components.len()],
            z_factor: 1.0,
            molar_volume: azoth_eos::MOLAR_GAS_CONSTANT * temperature / pressure,
            h_departure_rt: 0.0,
            s_departure_r: 0.0,
            cp_departure_r: None,
        })
    }

    fn reference_ln_phi(
        &self,
        components: &[String],
        _is_ion: &[bool],
        _temperature: f64,
        _pressure: f64,
    ) -> Result<Vec<f64>> {
        Ok(vec![0.0; components.len()])
    }

    fn standard_potentials(
        &self,
        components: &[String],
        is_ion: &[bool],
        temperature: f64,
        pressure: f64,
    ) -> Result<Vec<f64>> {
        let data = thermo_data(components, None)?;
        let references = vec![0.0; components.len()];
        Ok(standard_potentials(
            &data,
            temperature,
            pressure / 1.0e5,
            is_ion,
            &references,
        ))
    }
}
