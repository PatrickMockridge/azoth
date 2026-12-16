//! Phase inventories for process models.
//!
//! NeqSim's glycol models edit phase amounts in place and then recompute compositions
//! and properties. This module carries the same value: ordered phases with component
//! amounts, stored compositions and fractions, and explicit operations for the
//! prescribed transfer and reinitialization steps.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};
use azoth_eos::results::TpMultiflashResult;
use azoth_eos::{
    FluidPackage, IdealGasModel, Mixture, PhaseState, RootSide, molar_enthalpy_entropy,
};

/// The kind of a material phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseKind {
    Gas,
    Oil,
    Aqueous,
}

impl PhaseKind {
    /// The root side this kind occupies.
    #[must_use]
    pub fn root(self) -> RootSide {
        match self {
            Self::Gas => RootSide::Vapour,
            Self::Oil | Self::Aqueous => RootSide::Liquid,
        }
    }

    /// The NeqSim phase-type name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Gas => "gas",
            Self::Oil => "oil",
            Self::Aqueous => "aqueous",
        }
    }
}

/// Whether a phase is a flash result or a prescribed phase state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseStatus {
    Equilibrium,
    Prescribed,
}

/// One phase inventory.
#[derive(Debug, Clone, PartialEq)]
pub struct PhaseInventory {
    /// Component moles in this phase.
    pub amounts: Vec<f64>,
    /// The phase's stored mole fractions.
    pub composition: Vec<f64>,
    /// The phase's stored fraction of the material.
    pub beta: f64,
    /// The phase kind.
    pub kind: PhaseKind,
    /// The root side used to evaluate this phase.
    pub root: RootSide,
    /// Whether this phase is equilibrium or prescribed.
    pub status: PhaseStatus,
    /// The compressibility reported by the flash, when one was carried.
    pub compressibility: Option<f64>,
}

/// A material state: a fluid package, component names, ordered phases and state.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialState {
    pub package: FluidPackage,
    pub components: Vec<String>,
    pub phases: Vec<PhaseInventory>,
    pub temperature: ThermodynamicTemperature,
    pub pressure: Pressure,
}

impl MaterialState {
    /// Construct and validate a material state.
    ///
    /// # Errors
    /// [`AzothError::InvalidInput`] if the component list is empty, a phase has the wrong
    /// number of entries, an amount or fraction is non-finite/negative, a composition does
    /// not sum to one on a non-empty phase, or the state is not positive.
    pub fn new(
        package: FluidPackage,
        components: Vec<String>,
        temperature: ThermodynamicTemperature,
        pressure: Pressure,
        phases: Vec<PhaseInventory>,
    ) -> Result<Self> {
        if components.is_empty() {
            return Err(AzothError::invalid_input(
                "components",
                "a material state needs at least one component",
            ));
        }
        if !temperature.value.is_finite() || temperature.value <= 0.0 {
            return Err(AzothError::invalid_input(
                "temperature",
                "a material state needs a positive finite temperature",
            ));
        }
        if !pressure.value.is_finite() || pressure.value <= 0.0 {
            return Err(AzothError::invalid_input(
                "pressure",
                "a material state needs a positive finite pressure",
            ));
        }
        let n = components.len();
        for (index, phase) in phases.iter().enumerate() {
            if phase.amounts.len() != n || phase.composition.len() != n {
                return Err(AzothError::invalid_input(
                    "phases",
                    format!("phase {index} does not have {n} component entries"),
                ));
            }
            if phase
                .amounts
                .iter()
                .any(|value| !value.is_finite() || *value < 0.0)
                || phase
                    .composition
                    .iter()
                    .any(|value| !value.is_finite() || *value < 0.0)
                || !phase.beta.is_finite()
                || phase.beta < 0.0
            {
                return Err(AzothError::invalid_input(
                    "phases",
                    format!("phase {index} has a non-finite or negative amount or fraction"),
                ));
            }
            let total: f64 = phase.amounts.iter().sum();
            if total > 0.0 && (phase.composition.iter().sum::<f64>() - 1.0).abs() > 1.0e-6 {
                return Err(AzothError::invalid_input(
                    "phases",
                    format!("phase {index} composition does not sum to one"),
                ));
            }
        }
        Ok(Self {
            package,
            components,
            phases,
            temperature,
            pressure,
        })
    }

    /// The mixture and ideal-gas model of this state's package.
    pub fn mixture(&self) -> Result<(Mixture, IdealGasModel)> {
        let names: Vec<&str> = self.components.iter().map(String::as_str).collect();
        self.package.mixture_of(&names, None)
    }

    /// A component index by name, case-insensitively.
    #[must_use]
    pub fn component_index(&self, name: &str) -> Option<usize> {
        let key = name.trim().to_lowercase();
        self.components
            .iter()
            .position(|candidate| candidate.to_lowercase() == key)
    }

    fn phase(&self, index: usize) -> Result<&PhaseInventory> {
        self.phases.get(index).ok_or_else(|| {
            AzothError::invalid_input(
                "phase",
                format!(
                    "phase {index} does not exist in a {}-phase state",
                    self.phases.len()
                ),
            )
        })
    }

    /// Total moles over all phases.
    #[must_use]
    pub fn total_moles(&self) -> f64 {
        self.phases
            .iter()
            .flat_map(|phase| phase.amounts.iter())
            .sum()
    }

    /// Moles in one phase.
    pub fn phase_moles(&self, index: usize) -> Result<f64> {
        Ok(self.phase(index)?.amounts.iter().sum())
    }

    /// The stored phase fraction.
    pub fn phase_fraction(&self, index: usize) -> Result<f64> {
        Ok(self.phase(index)?.beta)
    }

    /// The stored phase composition.
    pub fn phase_composition(&self, index: usize) -> Result<&[f64]> {
        Ok(&self.phase(index)?.composition)
    }

    /// Total moles of one component across all phases.
    pub fn component_total(&self, component: usize) -> Result<f64> {
        if component >= self.components.len() {
            return Err(AzothError::invalid_input(
                "component",
                format!("component {component} does not exist"),
            ));
        }
        Ok(self
            .phases
            .iter()
            .map(|phase| phase.amounts[component])
            .sum())
    }

    /// Add a signed component amount to one phase without changing its stored composition
    /// or fraction.
    pub fn add_component_to_phase(
        &mut self,
        phase_index: usize,
        component: usize,
        delta: f64,
    ) -> Result<()> {
        if component >= self.components.len() {
            return Err(AzothError::invalid_input(
                "component",
                format!("component {component} does not exist"),
            ));
        }
        if !delta.is_finite() {
            return Err(AzothError::invalid_input(
                "delta",
                "a component transfer must be finite",
            ));
        }
        let phase_count = self.phases.len();
        let phase = self.phases.get_mut(phase_index).ok_or_else(|| {
            AzothError::invalid_input(
                "phase",
                format!("phase {phase_index} does not exist in a {phase_count}-phase state"),
            )
        })?;
        let next = phase.amounts[component] + delta;
        if !next.is_finite() || next < 0.0 {
            return Err(AzothError::invalid_input(
                "delta",
                format!(
                    "phase {phase_index} component {component} would become {next} mol from {} mol",
                    phase.amounts[component]
                ),
            ));
        }
        phase.amounts[component] = next;
        Ok(())
    }

    /// Move a component amount from one phase to another without re-equilibrating.
    pub fn transfer_component(
        &mut self,
        from: usize,
        to: usize,
        component: usize,
        delta: f64,
    ) -> Result<()> {
        if !delta.is_finite() || delta < 0.0 {
            return Err(AzothError::invalid_input(
                "delta",
                "a transfer amount must be finite and non-negative",
            ));
        }
        let available = self
            .phases
            .get(from)
            .and_then(|phase| phase.amounts.get(component))
            .copied()
            .ok_or_else(|| AzothError::invalid_input("phase", "source phase/component missing"))?;
        if delta > available {
            return Err(AzothError::invalid_input(
                "delta",
                format!("transfer {delta} mol exceeds the {available} mol in phase {from}"),
            ));
        }
        if from != to {
            self.add_component_to_phase(from, component, -delta)?;
            self.add_component_to_phase(to, component, delta)?;
        }
        Ok(())
    }

    /// Recompute each phase's stored composition from its component amounts.
    ///
    /// This is the `init_x_y` step: it does not flash or change phase amounts.
    pub fn recompute_compositions(&mut self) -> Result<()> {
        for phase in &mut self.phases {
            let total: f64 = phase.amounts.iter().sum();
            if total > 0.0 {
                phase.composition = phase.amounts.iter().map(|value| value / total).collect();
            } else {
                phase.composition = vec![0.0; self.components.len()];
            }
            phase.compressibility = None;
        }
        Ok(())
    }

    /// Recompute each phase's stored fraction from its component amounts.
    pub fn recompute_phase_fractions(&mut self) -> Result<()> {
        let total = self.total_moles();
        if total == 0.0 {
            for phase in &mut self.phases {
                phase.beta = 0.0;
            }
            return Ok(());
        }
        for phase in &mut self.phases {
            phase.beta = phase.amounts.iter().sum::<f64>() / total;
            phase.compressibility = None;
        }
        Ok(())
    }

    fn phase_state(&self, index: usize) -> Result<(Mixture, IdealGasModel, PhaseState)> {
        let phase = self.phase(index)?;
        let (mixture, ideal_gas) = self.mixture()?;
        let reduced = mixture.reduced_parameters(self.temperature, self.pressure)?;
        let state = match phase.compressibility {
            Some(z) => mixture.phase_state_at(&reduced, &phase.composition, z)?,
            None => mixture.phase_state(&reduced, &phase.composition, phase.root)?,
        };
        Ok((mixture, ideal_gas, state))
    }

    /// Molar enthalpy of one phase, J/mol, at its stored composition.
    pub fn phase_enthalpy(&self, index: usize) -> Result<f64> {
        let (mixture, ideal_gas, state) = self.phase_state(index)?;
        let phase = self.phase(index)?;
        let result = molar_enthalpy_entropy(
            &mixture,
            &ideal_gas,
            self.temperature,
            self.pressure,
            &phase.composition,
            state.z,
        )?;
        Ok(result.h.value)
    }

    /// Molar entropy of one phase, J/(mol K), at its stored composition.
    pub fn phase_entropy(&self, index: usize) -> Result<f64> {
        let (mixture, ideal_gas, state) = self.phase_state(index)?;
        let phase = self.phase(index)?;
        let result = molar_enthalpy_entropy(
            &mixture,
            &ideal_gas,
            self.temperature,
            self.pressure,
            &phase.composition,
            state.z,
        )?;
        Ok(result.s.value)
    }

    /// Fugacity coefficients of one phase at its stored composition.
    pub fn phase_fugacity_coefficients(&self, index: usize) -> Result<Vec<f64>> {
        let (_, _, state) = self.phase_state(index)?;
        Ok(state.ln_phi.iter().map(|value| value.exp()).collect())
    }

    /// Total enthalpy of the material, J, on the package's reference state.
    pub fn total_enthalpy(&self) -> Result<f64> {
        let mut total = 0.0;
        for index in 0..self.phases.len() {
            total += self.phase_moles(index)? * self.phase_enthalpy(index)?;
        }
        Ok(total)
    }

    /// Molar heat capacity of one phase, J/(mol K), at its stored composition.
    pub fn phase_heat_capacity(&self, index: usize) -> Result<f64> {
        let (mixture, ideal_gas, state) = self.phase_state(index)?;
        let phase = self.phase(index)?;
        let result = molar_enthalpy_entropy(
            &mixture,
            &ideal_gas,
            self.temperature,
            self.pressure,
            &phase.composition,
            state.z,
        )?;
        Ok(result.cp.value)
    }

    /// Total heat capacity of the material, J/K.
    pub fn total_heat_capacity(&self) -> Result<f64> {
        let mut total = 0.0;
        for index in 0..self.phases.len() {
            total += self.phase_moles(index)? * self.phase_heat_capacity(index)?;
        }
        Ok(total)
    }

    /// Extract one phase as a one-phase material state.
    pub fn extract_phase(&self, index: usize) -> Result<Self> {
        let phase = self.phase(index)?;
        let mut extracted = phase.clone();
        extracted.beta = 1.0;
        Self::new(
            self.package,
            self.components.clone(),
            self.temperature,
            self.pressure,
            vec![extracted],
        )
    }

    /// Build a material state from a `tp_multiflash` result on a unit feed of `total_moles`.
    pub fn from_flash_result(
        package: FluidPackage,
        components: Vec<String>,
        temperature: ThermodynamicTemperature,
        pressure: Pressure,
        total_moles: f64,
        result: &TpMultiflashResult,
        kinds: &[PhaseKind],
    ) -> Result<Self> {
        let count = result.phase_count as usize;
        if result.x.len() != count || kinds.len() != count || result.phase_fractions.len() != count
        {
            return Err(AzothError::invalid_input(
                "result",
                "the flash result and phase kinds disagree on the phase count",
            ));
        }
        if !total_moles.is_finite() || total_moles <= 0.0 {
            return Err(AzothError::invalid_input(
                "total_moles",
                "a flash result needs a positive finite total mole amount",
            ));
        }
        let phases = (0..count)
            .map(|index| PhaseInventory {
                amounts: result.x[index]
                    .iter()
                    .map(|value| value * result.phase_fractions[index] * total_moles)
                    .collect(),
                composition: result.x[index].clone(),
                beta: result.phase_fractions[index],
                kind: kinds[index],
                root: kinds[index].root(),
                status: PhaseStatus::Equilibrium,
                compressibility: Some(result.z_factor[index]),
            })
            .collect();
        Self::new(package, components, temperature, pressure, phases)
    }
}
