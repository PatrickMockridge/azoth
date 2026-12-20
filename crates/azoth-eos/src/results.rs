//! Result types for the equations-of-state calculations.
//!
//! The same contract as every other namespace's results: one struct per
//! calculation, field names identical to the Python result dataclass and listed in
//! [`CalcResult::FIELDS`], with a test asserting the three agree. See
//! `crates/azoth-core/src/result.rs` for why the duplication is deliberate.

use azoth_core::units::{
    AmountOfSubstance, AvailableEnergy, DiffusionCoefficient, DynamicViscosity, HeatTransfer,
    Length, Mass, MassDensity, MassRate, Molality, MolarConcentration, MolarEnergy,
    MolarHeatCapacity, MolarMass, MolarVolume, Pressure, PressurePerTemperature,
    SpecificHeatCapacity, SurfaceTension, TemperatureInterval, TemperaturePerPressure,
    ThermalConductivity, ThermodynamicTemperature, Time, Velocity,
};
use azoth_core::{CalcResult, Warning};

use crate::amine_system::KentEisenbergAmineType;
use crate::mercury_fluid::MercuryFluidComponentRow;
use crate::mineral_thermo::{SpeciesPhase, SpeciesPressureModel};

/// Result of `eos.pr_kappa`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrKappaResult {
    /// The Peng-Robinson alpha-function coefficient. Dimensionless, and a property
    /// of the substance alone - it carries no temperature or pressure dependence.
    pub kappa: f64,
    /// Caveats. A negative `kappa` is returned rather than refused, carrying
    /// `OutOfValidRange`: the arithmetic is well defined and inspecting the limit
    /// is a legitimate thing for a caller to be doing.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrKappaResult {
    const CALC_ID: &'static str = "eos.pr_kappa";
    const FIELDS: &'static [&'static str] = &["kappa", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr_alpha_ab`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrAlphaAbResult {
    /// The alpha function, where Peng-Robinson's temperature dependence lives.
    /// A square, so never negative, and exactly 1 at `Tr = 1` whatever `kappa` is.
    pub alpha: f64,
    /// `A = a*alpha*P/(R**2*T**2)`, the dimensionless attraction parameter.
    pub a_reduced: f64,
    /// `B = b*P/(R*T)`, the dimensionless repulsion parameter.
    pub b_reduced: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrAlphaAbResult {
    const CALC_ID: &'static str = "eos.pr_alpha_ab";
    const FIELDS: &'static [&'static str] = &["alpha", "a_reduced", "b_reduced", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ammonia_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmmoniaPhaseResult {
    /// The compressibility factor `Z = P/(rho R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// The fugacity coefficient's logarithm.
    pub ln_phi: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmmoniaPhaseResult {
    const CALC_ID: &'static str = "eos.ammonia_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor", "u", "h", "s", "cv", "cp", "g", "ln_phi", "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydrogen_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrogenPhaseResult {
    /// The compressibility factor `Z = P/(rho R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrogenPhaseResult {
    const CALC_ID: &'static str = "eos.hydrogen_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.leachman_eos_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct LeachmanEosPhaseResult {
    /// The kernel compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The phase's physical molar volume.
    pub molar_volume: MolarVolume,
    /// The analytic fugacity coefficient, as a logarithm.
    pub ln_phi: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// The speed of sound.
    pub w: Velocity,
    /// The isentropic exponent.
    pub kappa: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LeachmanEosPhaseResult {
    const CALC_ID: &'static str = "eos.leachman_eos_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "molar_volume",
        "ln_phi",
        "u",
        "h",
        "s",
        "cv",
        "cp",
        "g",
        "w",
        "kappa",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gerg2008_ph_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct Gerg2008PhFlashResult {
    /// The temperature that satisfies the enthalpy.
    pub temperature: ThermodynamicTemperature,
    /// The phase surface's compressibility factor at the answer.
    pub z_factor: f64,
    /// The molar isobaric heat capacity at the answer.
    pub cp: MolarHeatCapacity,
    /// The molar enthalpy at the answer.
    pub h: MolarEnergy,
    /// The wrapper's iteration counter.
    pub iterations: u32,
    /// The relative enthalpy closure at the returned temperature.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Gerg2008PhFlashResult {
    const CALC_ID: &'static str = "eos.gerg2008_ph_flash";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "z_factor",
        "cp",
        "h",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gerg2008_ps_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct Gerg2008PsFlashResult {
    /// The temperature that satisfies the entropy.
    pub temperature: ThermodynamicTemperature,
    /// The phase surface's compressibility factor at the answer.
    pub z_factor: f64,
    /// The molar isobaric heat capacity at the answer.
    pub cp: MolarHeatCapacity,
    /// The molar entropy at the answer.
    pub s: MolarHeatCapacity,
    /// The wrapper's iteration counter.
    pub iterations: u32,
    /// The absolute entropy closure at the returned temperature.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Gerg2008PsFlashResult {
    const CALC_ID: &'static str = "eos.gerg2008_ps_flash";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "z_factor",
        "cp",
        "s",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.leachman_ph_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct LeachmanPhFlashResult {
    /// The temperature that satisfies the enthalpy.
    pub temperature: ThermodynamicTemperature,
    /// The 15-slot kernel compressibility factor at the answer.
    pub z_factor: f64,
    /// The molar isobaric heat capacity at the answer.
    pub cp: MolarHeatCapacity,
    /// The molar enthalpy at the answer.
    pub h: MolarEnergy,
    /// The wrapper's iteration counter.
    pub iterations: u32,
    /// The relative enthalpy closure at the returned temperature.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LeachmanPhFlashResult {
    const CALC_ID: &'static str = "eos.leachman_ph_flash";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "z_factor",
        "cp",
        "h",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.leachman_ps_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct LeachmanPsFlashResult {
    /// The temperature that satisfies the entropy.
    pub temperature: ThermodynamicTemperature,
    /// The 15-slot kernel compressibility factor at the answer.
    pub z_factor: f64,
    /// The molar isobaric heat capacity at the answer.
    pub cp: MolarHeatCapacity,
    /// The molar entropy at the answer.
    pub s: MolarHeatCapacity,
    /// The wrapper's iteration counter.
    pub iterations: u32,
    /// The absolute entropy closure at the returned temperature.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LeachmanPsFlashResult {
    const CALC_ID: &'static str = "eos.leachman_ps_flash";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "z_factor",
        "cp",
        "s",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.helium_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct HeliumPhaseResult {
    /// The compressibility factor `Z = P/(rho R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HeliumPhaseResult {
    const CALC_ID: &'static str = "eos.helium_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.span_wagner_eos_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanWagnerEosPhaseResult {
    /// The compressibility factor.
    pub z_factor: f64,
    /// The molar density.
    pub molar_density: MolarConcentration,
    /// The molar volume.
    pub molar_volume: MolarVolume,
    /// The pressure at the selected root.
    pub pressure: Pressure,
    /// The published phase type.
    pub phase_type: String,
    /// The molar enthalpy.
    pub enthalpy: MolarEnergy,
    /// The molar entropy.
    pub entropy: MolarHeatCapacity,
    /// The molar internal energy.
    pub internal_energy: MolarEnergy,
    /// The molar Gibbs energy.
    pub gibbs_energy: MolarEnergy,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The speed of sound.
    pub sound_speed: Velocity,
    /// The Joule-Thomson coefficient.
    pub jt: TemperaturePerPressure,
    /// `dP/dT` at constant molar density.
    pub dp_dt: PressurePerTemperature,
    /// `dP/drho` at constant temperature.
    pub dp_dd: MolarEnergy,
    /// The component's fugacity coefficient.
    pub fugacity_coefficient: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SpanWagnerEosPhaseResult {
    const CALC_ID: &'static str = "eos.span_wagner_eos_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "molar_density",
        "molar_volume",
        "pressure",
        "phase_type",
        "enthalpy",
        "entropy",
        "internal_energy",
        "gibbs_energy",
        "cp",
        "cv",
        "sound_speed",
        "jt",
        "dp_dt",
        "dp_dd",
        "fugacity_coefficient",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.vega_eos_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct VegaEosPhaseResult {
    /// The compressibility factor.
    pub z_factor: f64,
    /// The molar density.
    pub molar_density: MolarConcentration,
    /// The molar volume.
    pub molar_volume: MolarVolume,
    /// The pressure.
    pub pressure: Pressure,
    /// The published phase type.
    pub phase_type: String,
    /// The molar enthalpy.
    pub enthalpy: MolarEnergy,
    /// The molar entropy.
    pub entropy: MolarHeatCapacity,
    /// The molar internal energy.
    pub internal_energy: MolarEnergy,
    /// The molar Gibbs energy.
    pub gibbs_energy: MolarEnergy,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The speed of sound.
    pub sound_speed: Velocity,
    /// The Joule-Thomson coefficient.
    pub jt: TemperaturePerPressure,
    /// The isentropic exponent.
    pub kappa: f64,
    /// `dP/dT` at constant molar density.
    pub dp_dt: PressurePerTemperature,
    /// `dP/drho` at constant temperature.
    pub dp_dd: MolarEnergy,
    /// The component fugacity coefficient.
    pub fugacity_coefficient: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for VegaEosPhaseResult {
    const CALC_ID: &'static str = "eos.vega_eos_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "molar_density",
        "molar_volume",
        "pressure",
        "phase_type",
        "enthalpy",
        "entropy",
        "internal_energy",
        "gibbs_energy",
        "cp",
        "cv",
        "sound_speed",
        "jt",
        "kappa",
        "dp_dt",
        "dp_dd",
        "fugacity_coefficient",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.methane_bwr32_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct MethaneBwr32PhaseResult {
    /// The compressibility factor.
    pub z_factor: f64,
    /// The molar density.
    pub molar_density: MolarConcentration,
    /// The molar volume.
    pub molar_volume: MolarVolume,
    /// The pressure.
    pub pressure: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MethaneBwr32PhaseResult {
    const CALC_ID: &'static str = "eos.methane_bwr32_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "molar_density",
        "molar_volume",
        "pressure",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ph_flash_vega`.
#[derive(Debug, Clone, PartialEq)]
pub struct PhFlashVegaResult {
    /// The temperature that satisfies the enthalpy.
    pub temperature: ThermodynamicTemperature,
    /// The Vega kernel compressibility factor.
    pub z_factor: f64,
    /// The molar isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The molar enthalpy.
    pub h: MolarEnergy,
    /// The wrapper's iteration counter.
    pub iterations: u32,
    /// The relative enthalpy closure.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PhFlashVegaResult {
    const CALC_ID: &'static str = "eos.ph_flash_vega";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "z_factor",
        "cp",
        "h",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ps_flash_vega`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsFlashVegaResult {
    /// The temperature that satisfies the entropy.
    pub temperature: ThermodynamicTemperature,
    /// The Vega kernel compressibility factor.
    pub z_factor: f64,
    /// The molar isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The molar entropy.
    pub s: MolarHeatCapacity,
    /// The wrapper's iteration counter.
    pub iterations: u32,
    /// The entropy closure.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PsFlashVegaResult {
    const CALC_ID: &'static str = "eos.ps_flash_vega";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "z_factor",
        "cp",
        "s",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.eos_cg_vu_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct EosCgVuFlashResult {
    /// Which solver produced the answer.
    pub branch: String,
    /// The phase state at the answer.
    pub phase_type: String,
    /// The solved temperature.
    pub temperature: ThermodynamicTemperature,
    /// The solved pressure.
    pub pressure: Pressure,
    /// The vapor fraction.
    pub gas_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for EosCgVuFlashResult {
    const CALC_ID: &'static str = "eos.eos_cg_vu_flash";
    const FIELDS: &'static [&'static str] = &[
        "branch",
        "phase_type",
        "temperature",
        "pressure",
        "gas_fraction",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2PhaseResult {
    /// The compressibility factor `Z = P/(rho R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2PhaseResult {
    const CALC_ID: &'static str = "eos.co2_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.iapws_saturation_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct IapwsSaturationPressureResult {
    /// The pressure at which liquid water and its vapour are in equilibrium at the
    /// temperature given, from the IAPWS-IF97 Region 4 equation.
    pub p_sat: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for IapwsSaturationPressureResult {
    const CALC_ID: &'static str = "eos.iapws_saturation_pressure";
    const FIELDS: &'static [&'static str] = &["p_sat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.water_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterPhaseResult {
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// The speed of sound. **The one output that is not molar**: IF97 gives it in `m/s` and it
    /// crosses the mass-to-molar conversion untouched.
    pub w: Velocity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaterPhaseResult {
    const CALC_ID: &'static str = "eos.water_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "w", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.argon_solid_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct ArgonSolidPhaseResult {
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ArgonSolidPhaseResult {
    const CALC_ID: &'static str = "eos.argon_solid_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_solid_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenSolidPhaseResult {
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenSolidPhaseResult {
    const CALC_ID: &'static str = "eos.parahydrogen_solid_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.solid_helmholtz_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SolidHelmholtzPhaseResult {
    /// The molar volume.
    pub molar_volume: MolarVolume,
    /// The mass density, molar mass over molar volume.
    pub density: MassDensity,
    /// The compressibility factor `Z = P v/(R T)` on the phase class's gas constant.
    pub z_factor: f64,
    /// The molar Helmholtz energy.
    pub helmholtz_energy: MolarEnergy,
    /// The molar internal energy.
    pub internal_energy: MolarEnergy,
    /// The molar entropy.
    pub entropy: MolarHeatCapacity,
    /// The molar enthalpy.
    pub enthalpy: MolarEnergy,
    /// The molar Gibbs energy.
    pub gibbs_energy: MolarEnergy,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The natural logarithm of the pure solid's fugacity coefficient.
    pub ln_fugacity_coefficient: f64,
    /// The pure solid's fugacity coefficient.
    pub fugacity_coefficient: f64,
    /// The pure solid's chemical potential, its molar Gibbs energy.
    pub chemical_potential: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SolidHelmholtzPhaseResult {
    const CALC_ID: &'static str = "eos.solid_helmholtz_phase";
    const FIELDS: &'static [&'static str] = &[
        "molar_volume",
        "density",
        "z_factor",
        "helmholtz_energy",
        "internal_energy",
        "entropy",
        "enthalpy",
        "gibbs_energy",
        "cp",
        "cv",
        "ln_fugacity_coefficient",
        "fugacity_coefficient",
        "chemical_potential",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.solid_density`.
#[derive(Debug, Clone, PartialEq)]
pub struct SolidDensityResult {
    /// The solid physical-properties density.
    pub density: MassDensity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SolidDensityResult {
    const CALC_ID: &'static str = "eos.solid_density";
    const FIELDS: &'static [&'static str] = &["density", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ph_solid_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct PhSolidFlashResult {
    /// The temperature at which the solid-check flash matches the specified enthalpy.
    pub temperature: ThermodynamicTemperature,
    /// Outer PH steps taken.
    pub iterations: u32,
    /// How many phases the feed splits into, the solid counted when it is there.
    pub phase_count: u32,
    /// The mole fraction of the feed in each phase, summing to one, the solid last.
    pub phase_fractions: Vec<f64>,
    /// The composition of each phase, one vector per phase, each summing to one.
    pub x: Vec<Vec<f64>>,
    /// The fraction of the feed's moles in the pure solid, and zero where none forms.
    pub solid_fraction: f64,
    /// The pure solid's fugacity coefficient.
    pub solid_fugacity_coefficient: f64,
    /// Whether the outer temperature step met the tolerance.
    pub converged: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PhSolidFlashResult {
    const CALC_ID: &'static str = "eos.ph_solid_flash";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "iterations",
        "phase_count",
        "phase_fractions",
        "x",
        "solid_fraction",
        "solid_fugacity_coefficient",
        "converged",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.eos_cg_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct EosCgPhaseResult {
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for EosCgPhaseResult {
    const CALC_ID: &'static str = "eos.eos_cg_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.eos_cg_properties`.
#[derive(Debug, Clone, PartialEq)]
pub struct EosCgPropertiesResult {
    /// The pressure at the given density.
    pub pressure: Pressure,
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The first pressure derivative with respect to density.
    pub dp_dd: MolarEnergy,
    /// The second pressure derivative with respect to density.
    pub d2p_dd2: f64,
    /// The mixed second pressure derivative.
    pub d2p_dtd: MolarHeatCapacity,
    /// The pressure derivative with respect to temperature at constant density.
    pub dp_dt: PressurePerTemperature,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The speed of sound.
    pub w: Velocity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// The Joule-Thomson coefficient.
    pub jt: TemperaturePerPressure,
    /// The isentropic exponent.
    pub kappa: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for EosCgPropertiesResult {
    const CALC_ID: &'static str = "eos.eos_cg_properties";
    const FIELDS: &'static [&'static str] = &[
        "pressure", "z_factor", "dp_dd", "d2p_dd2", "d2p_dtd", "dp_dt", "u", "h", "s", "cv", "cp",
        "w", "g", "jt", "kappa", "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.eos_cg_eos_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct EosCgEosPhaseResult {
    /// The molar density at the solved root.
    pub molar_density: MolarConcentration,
    /// The molar volume, the root's inverse.
    pub molar_volume: MolarVolume,
    /// The mixture's molar mass.
    pub molar_mass: MolarMass,
    /// The pressure at the solved root.
    pub pressure: Pressure,
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The first pressure derivative with respect to density.
    pub dp_dd: MolarEnergy,
    /// The second pressure derivative with respect to density.
    pub d2p_dd2: f64,
    /// The mixed second pressure derivative.
    pub d2p_dtd: MolarHeatCapacity,
    /// The pressure derivative with respect to temperature at constant density.
    pub dp_dt: PressurePerTemperature,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The speed of sound.
    pub w: Velocity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// The Joule-Thomson coefficient.
    pub jt: TemperaturePerPressure,
    /// The isentropic exponent.
    pub kappa: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for EosCgEosPhaseResult {
    const CALC_ID: &'static str = "eos.eos_cg_eos_phase";
    const FIELDS: &'static [&'static str] = &[
        "molar_density",
        "molar_volume",
        "molar_mass",
        "pressure",
        "z_factor",
        "dp_dd",
        "d2p_dd2",
        "d2p_dtd",
        "dp_dt",
        "u",
        "h",
        "s",
        "cv",
        "cp",
        "w",
        "g",
        "jt",
        "kappa",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.aga8_detail_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct Aga8DetailPhaseResult {
    /// The molar density at the solved root.
    pub molar_density: MolarConcentration,
    /// The molar volume, the root's inverse.
    pub molar_volume: MolarVolume,
    /// The mixture's molar mass.
    pub molar_mass: MolarMass,
    /// The pressure at the solved root.
    pub pressure: Pressure,
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The first pressure derivative with respect to density.
    pub dp_dd: MolarEnergy,
    /// The second pressure derivative with respect to density.
    pub d2p_dd2: f64,
    /// The mixed second pressure derivative.
    pub d2p_dtd: MolarHeatCapacity,
    /// The pressure derivative with respect to temperature at constant density.
    pub dp_dt: PressurePerTemperature,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The speed of sound.
    pub w: Velocity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// The Joule-Thomson coefficient.
    pub jt: TemperaturePerPressure,
    /// The isentropic exponent.
    pub kappa: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Aga8DetailPhaseResult {
    const CALC_ID: &'static str = "eos.aga8_detail_phase";
    const FIELDS: &'static [&'static str] = &[
        "molar_density",
        "molar_volume",
        "molar_mass",
        "pressure",
        "z_factor",
        "dp_dd",
        "d2p_dd2",
        "d2p_dtd",
        "dp_dt",
        "u",
        "h",
        "s",
        "cv",
        "cp",
        "w",
        "g",
        "jt",
        "kappa",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gerg2008_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct Gerg2008PhaseResult {
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Gerg2008PhaseResult {
    const CALC_ID: &'static str = "eos.gerg2008_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gerg2008_h2_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct Gerg2008H2PhaseResult {
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Gerg2008H2PhaseResult {
    const CALC_ID: &'static str = "eos.gerg2008_h2_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gerg2008_nh3_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct Gerg2008Nh3PhaseResult {
    /// The compressibility factor `Z = P v/(R T)`.
    pub z_factor: f64,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Gerg2008Nh3PhaseResult {
    const CALC_ID: &'static str = "eos.gerg2008_nh3_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "u", "h", "s", "cv", "cp", "g", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gerg2008_eos_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct Gerg2008EosPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The phase's molar volume.
    pub molar_volume: MolarVolume,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The internal energy.
    pub u: MolarEnergy,
    /// The enthalpy.
    pub h: MolarEnergy,
    /// The entropy.
    pub s: MolarHeatCapacity,
    /// The isochoric heat capacity.
    pub cv: MolarHeatCapacity,
    /// The isobaric heat capacity.
    pub cp: MolarHeatCapacity,
    /// The Gibbs energy.
    pub g: MolarEnergy,
    /// The speed of sound.
    pub w: Velocity,
    /// The isentropic exponent.
    pub kappa: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Gerg2008EosPhaseResult {
    const CALC_ID: &'static str = "eos.gerg2008_eos_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "molar_volume",
        "ln_phi",
        "u",
        "h",
        "s",
        "cv",
        "cp",
        "g",
        "w",
        "kappa",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bwrs_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct BwrsPhaseResult {
    /// The compressibility factor `Z = P/(rho R T)`.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// The residual isobaric heat capacity.
    pub cp_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BwrsPhaseResult {
    const CALC_ID: &'static str = "eos.bwrs_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "ln_phi", "h_res", "s_res", "cp_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_peneloux_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkPenelouxPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// The residual isobaric heat capacity.
    pub cp_res: MolarHeatCapacity,
    /// The phase's molar volume.
    pub molar_volume: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkPenelouxPhaseResult {
    const CALC_ID: &'static str = "eos.srk_peneloux_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "ln_phi",
        "h_res",
        "s_res",
        "cp_res",
        "molar_volume",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.tst_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct TstPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// The residual isobaric heat capacity.
    pub cp_res: MolarHeatCapacity,
    /// The phase's molar volume.
    pub molar_volume: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TstPhaseResult {
    const CALC_ID: &'static str = "eos.tst_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "ln_phi",
        "h_res",
        "s_res",
        "cp_res",
        "molar_volume",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.psrk_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsrkPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// The residual isobaric heat capacity.
    pub cp_res: MolarHeatCapacity,
    /// The phase's molar volume.
    pub molar_volume: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PsrkPhaseResult {
    const CALC_ID: &'static str = "eos.psrk_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "ln_phi",
        "h_res",
        "s_res",
        "cp_res",
        "molar_volume",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.csp_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct CspPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The mapped phase's fugacity coefficients, as logarithms.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy of the mapped phase.
    pub h_res: MolarEnergy,
    /// The residual entropy of the mapped phase.
    pub s_res: MolarHeatCapacity,
    /// The residual isobaric heat capacity of the mapped phase.
    pub cp_res: MolarHeatCapacity,
    /// The phase's molar volume.
    pub molar_volume: MolarVolume,
    /// The residual Helmholtz over `R T`, per mole.
    pub residual_helmholtz: f64,
    /// The energy scale.
    pub f_scale: f64,
    /// The volume scale.
    pub h_scale: f64,
    /// The methane reference temperature.
    pub reference_temperature: ThermodynamicTemperature,
    /// The reported reference pressure.
    pub reference_pressure: Pressure,
    /// The reference molar volume.
    pub reference_molar_volume: MolarVolume,
    /// Each component's energy scale.
    pub component_f_scale: Vec<f64>,
    /// Each component's volume scale.
    pub component_h_scale: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CspPhaseResult {
    const CALC_ID: &'static str = "eos.csp_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "ln_phi",
        "h_res",
        "s_res",
        "cp_res",
        "molar_volume",
        "residual_helmholtz",
        "f_scale",
        "h_scale",
        "reference_temperature",
        "reference_pressure",
        "reference_molar_volume",
        "component_f_scale",
        "component_h_scale",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bns_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct BnsPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The phase's molar volume.
    pub molar_volume: MolarVolume,
    /// The mixture volume translation, `sum_i x_i vshift_i b_i`.
    pub translation: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BnsPhaseResult {
    const CALC_ID: &'static str = "eos.bns_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "ln_phi",
        "molar_volume",
        "translation",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.tp_flash_saft`.
#[derive(Debug, Clone, PartialEq)]
pub struct SaftFlashResult {
    /// The vapour fraction, or `None` when the flash reports a single phase.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions - the feed itself when there is one phase.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions - the feed itself when there is one phase.
    pub y: Vec<f64>,
    /// `K_i = phi_liquid_i / phi_vapour_i`, the iterate the loop converges on.
    pub k: Vec<f64>,
    /// `ln phi_i` in the liquid phase.
    pub ln_phi_liquid: Vec<f64>,
    /// `ln phi_i` in the vapour phase.
    pub ln_phi_vapour: Vec<f64>,
    /// The compressibility factor of the liquid solve.
    pub z_liquid: f64,
    /// The compressibility factor of the vapour solve.
    pub z_vapour: f64,
    /// What the converged state is.
    pub phase: Phase,
    /// Successive-substitution steps taken.
    pub iterations: u32,
    /// The largest relative change in a K-value at the last step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SaftFlashResult {
    const CALC_ID: &'static str = "eos.tp_flash_saft";
    const FIELDS: &'static [&'static str] = &[
        "vapour_fraction",
        "x",
        "y",
        "k",
        "ln_phi_liquid",
        "ln_phi_vapour",
        "z_liquid",
        "z_vapour",
        "phase",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.saft_vr_mie_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SaftVrMiePhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The molar volume at the chosen root, in m^3/mol.
    pub v: MolarVolume,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SaftVrMiePhaseResult {
    const CALC_ID: &'static str = "eos.saft_vr_mie_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "ln_phi", "v", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pcsaft_rahmat_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct PcsaftRahmatPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The molar volume at the chosen root, in m^3/mol.
    pub v: MolarVolume,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PcsaftRahmatPhaseResult {
    const CALC_ID: &'static str = "eos.pcsaft_rahmat_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "ln_phi", "v", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pcsafta_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct PcsaftaPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The molar volume at the chosen root, in m^3/mol.
    pub v: MolarVolume,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PcsaftaPhaseResult {
    const CALC_ID: &'static str = "eos.pcsafta_phase";
    const FIELDS: &'static [&'static str] =
        &["z_factor", "ln_phi", "v", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// How many admissible real roots the cubic had.
///
/// Reported so a caller can tell a single-root state from one where `z_min` and
/// `z_max` are genuinely two different roots, without comparing floats.
///
/// **There is no `Two`, and that is a theorem.** The polynomial at `z = b_reduced`
/// is exactly `-2*b_reduced**2` - see the spec's `root_structure` description for
/// the algebra - so `B` lies either below all three roots or between the middle
/// and the largest one. The admissible count is therefore 1 or 3 and never 2. A
/// variant that cannot occur would be a value a caller branches on and never sees,
/// which is worse than an absent one, so it is absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootStructure {
    /// One admissible root: `z_min` and `z_max` are the same number.
    One,
    /// Three admissible roots, the usual subcritical case.
    Three,
}

impl RootStructure {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::One => "one_root",
            Self::Three => "three_roots",
        }
    }
}

/// Result of `eos.pr_z_factor`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrZFactorResult {
    /// The smallest admissible root.
    pub z_min: f64,
    /// The largest admissible root. Equal to `z_min` when only one is admissible.
    pub z_max: f64,
    /// How many admissible roots there were.
    pub root_structure: RootStructure,
    /// Newton steps the polish took, summed over the roots. Reported because the
    /// answer alone does not say whether the solver did any work.
    pub iterations: u32,
    /// Whether the polish met its stopping rule.
    pub converged: bool,
    /// The largest `|x_k - x_{k-1}|` at the final polish step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// Result of `eos.pr_departure`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrDepartureResult {
    /// The logarithm of the fugacity coefficient.
    pub ln_phi: f64,
    /// The departure enthalpy over `R*T`.
    pub h_dep_rt: f64,
    /// The departure entropy over `R`.
    pub s_dep_r: f64,
    /// The departure heat capacity over `R`.
    pub cp_dep_r: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// Result of `eos.vdw1f_mix_binary`.
#[derive(Debug, Clone, PartialEq)]
pub struct Vdw1fMixBinaryResult {
    /// The mixture's attraction parameter.
    pub a_mix: f64,
    /// The mixture's repulsion parameter.
    pub b_mix: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// Result of `eos.pr_molar_volume`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrMolarVolumeResult {
    /// Molar volume. The namespace's only dimensioned output.
    pub v: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// Which of the two hydrate structures a state's cages are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HydrateStructure {
    /// Structure I: two small `5^12` and six large `5^12 6^2` cavities per forty-six waters.
    StructureI,
    /// Structure II: sixteen small `5^12` and eight large `5^12 6^4` per a hundred and
    /// thirty-six.
    StructureIi,
}

impl HydrateStructure {
    /// The name the spec's enum declares.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StructureI => "structure_i",
            Self::StructureIi => "structure_ii",
        }
    }
}

/// Result of `eos.hydrate_fraction`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrateFractionResult {
    /// The fraction of the feed's moles that is hydrate.
    pub hydrate_fraction: f64,
    /// The stable structure.
    pub structure: HydrateStructure,
    /// The largest `|sum_p beta_p x_ip - z_i|` over the components at the answer.
    pub balance_error: f64,
    /// Flash evaluations taken.
    pub iterations: u32,
    /// `ln(f_w^hydrate/f_w^fluid)` at the reported fraction.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrateFractionResult {
    const CALC_ID: &'static str = "eos.hydrate_fraction";
    const FIELDS: &'static [&'static str] = &[
        "hydrate_fraction",
        "structure",
        "balance_error",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydrate_formation_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrateFormationTemperatureResult {
    /// The temperature at which the hydrate's water fugacity meets the fluid's.
    pub temperature: ThermodynamicTemperature,
    /// The structure that comparison found stable.
    pub structure: HydrateStructure,
    /// Flash evaluations taken, the scan's and the bisection's together.
    pub iterations: u32,
    /// `f_w^hydrate / f_w^fluid - 1` at the reported temperature.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrateFormationTemperatureResult {
    const CALC_ID: &'static str = "eos.hydrate_formation_temperature";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "structure",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.wax_solid_fugacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaxSolidFugacityResult {
    /// The wax phase's fugacity coefficient for one component, dimensionless.
    pub fugacity_coefficient: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaxSolidFugacityResult {
    const CALC_ID: &'static str = "eos.wax_solid_fugacity";
    const FIELDS: &'static [&'static str] = &["fugacity_coefficient", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.tp_solid_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct TpSolidFlashResult {
    /// The fraction of the feed's moles in the pure solid, and zero where none forms.
    pub solid_fraction: f64,
    /// How many phases the feed splits into, the solid counted when it is there.
    pub phase_count: u32,
    /// The mole fraction of the feed in each phase, summing to one, the solid last.
    pub phase_fractions: Vec<f64>,
    /// The composition of each phase, one vector per phase, each summing to one.
    pub x: Vec<Vec<f64>>,
    /// The pure solid's fugacity coefficient - the number the phase exists at all is
    /// answered from, and the one the flash's equilibrium pins the feed's water to.
    pub solid_fugacity_coefficient: f64,
    /// Newton steps taken by the last fraction solve.
    pub iterations: u32,
    /// The norm of the last fraction correction.
    pub residual: f64,
    /// Whether the residual met the tolerance.
    pub converged: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TpSolidFlashResult {
    const CALC_ID: &'static str = "eos.tp_solid_flash";
    const FIELDS: &'static [&'static str] = &[
        "solid_fraction",
        "phase_count",
        "phase_fractions",
        "x",
        "solid_fugacity_coefficient",
        "iterations",
        "residual",
        "converged",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.water_dew_point_line`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterDewPointLineResult {
    /// The dew-point temperatures, in `[minimum_pressure, maximum_pressure]` order.
    pub temperature: Vec<f64>,
    /// The pressures the line was formed at, parallel to `temperature`.
    pub pressure: Vec<f64>,
    /// How many of the ten points did not solve. **Upstream records the previous point's
    /// temperature where one fails and says nothing**, so a line with a failure in it is a line
    /// with a repeated value and no marker; this is the marker.
    pub failed_points: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaterDewPointLineResult {
    const CALC_ID: &'static str = "eos.water_dew_point_line";
    const FIELDS: &'static [&'static str] =
        &["temperature", "pressure", "failed_points", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.water_dew_point_multiphase`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterDewPointMultiphaseResult {
    /// The water dew-point temperature: the bracket's midpoint, which is what upstream
    /// reports rather than either endpoint.
    pub temperature: ThermodynamicTemperature,
    /// The bracket's width at the answer, in K. Upstream bisects to `1e-4` and stops there,
    /// so this is the resolution the temperature is stated to rather than a residual - and it
    /// is reported because the answer is the midpoint of a bracket whose history fixed it,
    /// which makes the last digits a fact about the search.
    pub bracket_width: f64,
    /// How many phases the fluid has at the answer. Two where the dew point is a real
    /// crossing, which is the state the bracket was looking for.
    pub phase_count: u32,
    /// Trial flashes taken by both the coarse search and the bisection, over upstream's own
    /// counter - which is not reset between them.
    pub iterations: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaterDewPointMultiphaseResult {
    const CALC_ID: &'static str = "eos.water_dew_point_multiphase";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "bracket_width",
        "phase_count",
        "iterations",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Which trial of `eos.multiflash_stability_test` found the phase, or that none did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MultiflashSeedPath {
    /// No trial lay below the tangent plane.
    Stable,
    /// The liquid-like Wilson trial, seeded `z / K`.
    WilsonLiquid,
    /// The vapour-like Wilson trial, seeded `K z`.
    WilsonVapour,
    /// A pure-component trial, seeded one component at one and the rest at `1e-12`.
    PureComponent,
}

impl MultiflashSeedPath {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::WilsonLiquid => "wilson_liquid",
            Self::WilsonVapour => "wilson_vapour",
            Self::PureComponent => "pure_component",
        }
    }
}

/// Result of `eos.multiflash_stability_test`.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiflashStabilityTestResult {
    /// Which trial found the phase, or `Stable` when none did.
    pub path: MultiflashSeedPath,
    /// The tangent-plane distance of every trial attempted, in the order the method runs
    /// them: the liquid-like Wilson trial, the vapour-like one, then the pure-component
    /// trials in the order their components were visited.
    pub tm: Vec<f64>,
    /// The phase to add: the trial composition that lay below the plane, or empty when
    /// `path` is `Stable`.
    pub seed_composition: Vec<f64>,
    /// The fraction to start that phase at - the feed mole fraction of the trial's own
    /// component upstream names, which differs between the two Wilson trials and the
    /// pure-component ones.
    pub seed_fraction: f64,
    /// Which component the pure-component trial started from, as its position in the
    /// feed, or `-1` when the path is not `PureComponent`.
    ///
    /// **A position and not a name**, because a `Mixture` built from critical constants
    /// carries none - the transport crosses `Tc`, `Pc` and `omega`, not the substances'
    /// identities - and a port whose two implementations disagreed about this field would
    /// be reporting one fact two ways.
    pub seed_component_index: i64,
    /// Successive-substitution steps taken over every trial.
    pub iterations: u32,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MultiflashStabilityTestResult {
    const CALC_ID: &'static str = "eos.multiflash_stability_test";
    const FIELDS: &'static [&'static str] = &[
        "path",
        "tm",
        "seed_composition",
        "seed_fraction",
        "seed_component_index",
        "iterations",
        "min_t_over_tc",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.water_dew_point_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterDewPointTemperatureResult {
    /// The incipient dew-point temperature: the largest the model's per-target fixed
    /// points reached, which is the class's own rule when a fluid carries both a `water`
    /// and a `MEG` component.
    pub temperature: ThermodynamicTemperature,
    /// The residual `z - beta * phi_1 / phi_0` at the reported temperature, in mole
    /// fraction. **NeqSim publishes no such number** - its own iteration counter and
    /// residual are locals - so this is the port's own diagnostic and not a compared one.
    pub residual: f64,
    /// Fixed-point steps taken. NeqSim's is a local too, so this is the port's own.
    pub iterations: u32,
    /// Whether the residual met `1e-7` before the `10000`-step cap. The gain is fixed at
    /// `100 K` per unit residual, so a walk that runs out of steps is a real outcome.
    pub converged: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaterDewPointTemperatureResult {
    const CALC_ID: &'static str = "eos.water_dew_point_temperature";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "residual",
        "iterations",
        "converged",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.tp_multiflash_wax`.
#[derive(Debug, Clone, PartialEq)]
pub struct TpMultiflashWaxResult {
    /// The fraction of the feed's moles in the wax phase, and zero where none forms.
    pub wax_fraction: f64,
    /// How many phases the feed splits into: two, or three where the wax survives.
    pub phase_count: u32,
    /// The mole fraction of the feed in each phase, summing to one, the wax last.
    pub phase_fractions: Vec<f64>,
    /// The composition of each phase, one vector per phase.
    pub x: Vec<Vec<f64>>,
    /// Fraction-solve steps taken.
    pub iterations: u32,
    /// The norm of the last fraction correction.
    pub residual: f64,
    /// Whether the residual met the tolerance. **Not which answer was returned**: the
    /// three-phase state is reported whenever the wax survived above the floor.
    pub converged: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TpMultiflashWaxResult {
    const CALC_ID: &'static str = "eos.tp_multiflash_wax";
    const FIELDS: &'static [&'static str] = &[
        "wax_fraction",
        "phase_count",
        "phase_fractions",
        "x",
        "iterations",
        "residual",
        "converged",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.salt_precipitation`.
#[derive(Debug, Clone, PartialEq)]
pub struct SaltPrecipitationResult {
    /// The solid taken, in moles per mole of feed.
    pub precipitated_moles: f64,
    /// `IAP/Ksp` before anything was taken.
    pub initial_saturation_ratio: f64,
    /// `IAP/Ksp` at the answer: one where the mineral precipitated, and the initial ratio
    /// where it did not.
    pub final_saturation_ratio: f64,
    /// Bisection steps taken.
    pub iterations: u32,
    /// The extent reached against the bracket's upper end: one where an ion was exhausted.
    pub extent_of_maximum: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SaltPrecipitationResult {
    const CALC_ID: &'static str = "eos.salt_precipitation";
    const FIELDS: &'static [&'static str] = &[
        "precipitated_moles",
        "initial_saturation_ratio",
        "final_saturation_ratio",
        "iterations",
        "extent_of_maximum",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.solid_fugacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct SolidFugacityResult {
    /// The solid's fugacity coefficient for one component, dimensionless.
    pub fugacity_coefficient: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SolidFugacityResult {
    const CALC_ID: &'static str = "eos.solid_fugacity";
    const FIELDS: &'static [&'static str] = &["fugacity_coefficient", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pitzer_scale_activity`.
#[derive(Debug, Clone, PartialEq)]
pub struct PitzerScaleActivityResult {
    /// The selected salt's mean molal activity coefficient at its molality.
    pub mean_activity_coefficient: f64,
    /// The selected ion's coefficient at the configured ionic strength.
    pub ion_activity_coefficient: f64,
    /// The selected cation's and anion's coefficients, multiplied.
    pub activity_coefficient_product: f64,
    /// Sodium's coefficient.
    pub gamma_sodium: f64,
    /// Chloride's coefficient.
    pub gamma_chloride: f64,
    /// Calcium's coefficient.
    pub gamma_calcium: f64,
    /// Barium's coefficient.
    pub gamma_barium: f64,
    /// Strontium's coefficient.
    pub gamma_strontium: f64,
    /// Ferrous iron's coefficient.
    pub gamma_ferrous: f64,
    /// Sulphate's coefficient.
    pub gamma_sulphate: f64,
    /// Carbonate's coefficient.
    pub gamma_carbonate: f64,
    /// Bicarbonate's coefficient.
    pub gamma_bicarbonate: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PitzerScaleActivityResult {
    const CALC_ID: &'static str = "eos.pitzer_scale_activity";
    const FIELDS: &'static [&'static str] = &[
        "mean_activity_coefficient",
        "ion_activity_coefficient",
        "activity_coefficient_product",
        "gamma_sodium",
        "gamma_chloride",
        "gamma_calcium",
        "gamma_barium",
        "gamma_strontium",
        "gamma_ferrous",
        "gamma_sulphate",
        "gamma_carbonate",
        "gamma_bicarbonate",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.barite_celestite_solid_solution`.
#[derive(Debug, Clone, PartialEq)]
pub struct BariteCelestiteSolidSolutionResult {
    /// BaSO4's mole fraction in the solid.
    pub x_baso4: f64,
    /// SrSO4's mole fraction in the solid.
    pub x_srso4: f64,
    /// The Ba arm's saturation index; absent where the class returns `-infinity`.
    pub total_saturation_index: Option<f64>,
    /// Whether the total index is positive.
    pub supersaturated: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BariteCelestiteSolidSolutionResult {
    const CALC_ID: &'static str = "eos.barite_celestite_solid_solution";
    const FIELDS: &'static [&'static str] = &[
        "x_baso4",
        "x_srso4",
        "total_saturation_index",
        "supersaturated",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.scale_mass`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleMassResult {
    /// The precipitated mass per litre of water.
    pub precipitated_mass: MassDensity,
    /// The precipitated moles per litre.
    pub precipitated_moles: MolarConcentration,
    /// `min(1 - 10^-SI, 0.99)`, or zero at or below saturation.
    pub fraction_excess: f64,
    /// `min(c_cation, c_anion)`.
    pub limiting_concentration: MolarConcentration,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ScaleMassResult {
    const CALC_ID: &'static str = "eos.scale_mass";
    const FIELDS: &'static [&'static str] = &[
        "precipitated_mass",
        "precipitated_moles",
        "fraction_excess",
        "limiting_concentration",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.scale_prediction`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScalePredictionResult {
    /// `TDS/40000`, the class's ionic strength.
    pub ionic_strength: MolarConcentration,
    /// The Debye-Huckel A from water's density and dielectric constant.
    pub debye_huckel_a: f64,
    /// The Davies coefficient for a divalent ion.
    pub divalent_activity_coefficient: f64,
    /// The Davies coefficient for a monovalent ion.
    pub monovalent_activity_coefficient: f64,
    /// The pH the calculation used: the input, or the class's estimate under `auto_ph`.
    pub ph_used: f64,
    /// Free calcium after ion pairing.
    pub free_calcium: MolarConcentration,
    /// Free sulphate after ion pairing.
    pub free_sulphate: MolarConcentration,
    /// Free carbonate after ion pairing.
    pub free_carbonate: MolarConcentration,
    /// Free bicarbonate after ion pairing.
    pub free_bicarbonate: MolarConcentration,
    /// Total barium, which the class does not ion-pair.
    pub total_barium: MolarConcentration,
    /// Total strontium.
    pub total_strontium: MolarConcentration,
    /// Total iron.
    pub total_iron: MolarConcentration,
    /// Total sodium, divided by the class's getter constant `22989.77`.
    pub total_sodium: MolarConcentration,
    /// Calcite's solubility product, in `(mol/L)^2`.
    pub ksp_calcite: f64,
    /// Barite's solubility product.
    pub ksp_barite: f64,
    /// Celestite's solubility product.
    pub ksp_celestite: f64,
    /// Anhydrite's solubility product.
    pub ksp_anhydrite: f64,
    /// Siderite's solubility product.
    pub ksp_siderite: f64,
    /// Calcite's `log10(Ksp)`.
    pub log10_ksp_calcite: f64,
    /// Barite's `log10(Ksp)`.
    pub log10_ksp_barite: f64,
    /// Celestite's `log10(Ksp)`.
    pub log10_ksp_celestite: f64,
    /// Anhydrite's `log10(Ksp)`.
    pub log10_ksp_anhydrite: f64,
    /// Siderite's `log10(Ksp)`.
    pub log10_ksp_siderite: f64,
    /// Calcite's saturation index; absent only if the activity product is not positive.
    pub si_caco3: Option<f64>,
    /// Barite's saturation index; absent when the water has no barium or no sulphate.
    pub si_baso4: Option<f64>,
    /// Celestite's saturation index; absent when the water has no strontium or no sulphate.
    pub si_srso4: Option<f64>,
    /// Anhydrite's saturation index; absent when the water has no sulphate.
    pub si_caso4: Option<f64>,
    /// Siderite's saturation index; absent when the water has no iron.
    pub si_feco3: Option<f64>,
    /// Whether any saturation index is positive.
    pub has_scaling_risk: bool,
    /// How many are.
    pub scale_risk_count: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ScalePredictionResult {
    const CALC_ID: &'static str = "eos.scale_prediction";
    const FIELDS: &'static [&'static str] = &[
        "ionic_strength",
        "debye_huckel_a",
        "divalent_activity_coefficient",
        "monovalent_activity_coefficient",
        "ph_used",
        "free_calcium",
        "free_sulphate",
        "free_carbonate",
        "free_bicarbonate",
        "total_barium",
        "total_strontium",
        "total_iron",
        "total_sodium",
        "ksp_calcite",
        "ksp_barite",
        "ksp_celestite",
        "ksp_anhydrite",
        "ksp_siderite",
        "log10_ksp_calcite",
        "log10_ksp_barite",
        "log10_ksp_celestite",
        "log10_ksp_anhydrite",
        "log10_ksp_siderite",
        "si_caco3",
        "si_baso4",
        "si_srso4",
        "si_caso4",
        "si_feco3",
        "has_scaling_risk",
        "scale_risk_count",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.electrolyte_scale_calculator`.
#[derive(Debug, Clone, PartialEq)]
pub struct ElectrolyteScaleCalculatorResult {
    /// `0.5 * sum(m_i z_i^2)` over the eleven ions.
    pub ionic_strength: Molality,
    /// The temperature-adjusted Debye-Huckel A.
    pub debye_hueckel_a: f64,
    /// The Davies coefficient for a divalent ion.
    pub divalent_activity_coefficient: f64,
    /// The Davies coefficient for a monovalent ion.
    pub monovalent_activity_coefficient: f64,
    /// Calcite's activity-corrected saturation index.
    pub si_caco3: f64,
    /// Barite's activity-corrected saturation index.
    pub si_baso4: f64,
    /// Gypsum's activity-corrected saturation index.
    pub si_caso4: f64,
    /// Celestite's activity-corrected saturation index.
    pub si_srso4: f64,
    /// Brucite's activity-corrected saturation index.
    pub si_brucite: f64,
    /// The hydroxide activity the class derives from pH and its `Kw(T)`.
    pub hydroxide_activity: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ElectrolyteScaleCalculatorResult {
    const CALC_ID: &'static str = "eos.electrolyte_scale_calculator";
    const FIELDS: &'static [&'static str] = &[
        "ionic_strength",
        "debye_hueckel_a",
        "divalent_activity_coefficient",
        "monovalent_activity_coefficient",
        "si_caco3",
        "si_baso4",
        "si_caso4",
        "si_srso4",
        "si_brucite",
        "hydroxide_activity",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One mixing fraction's mineral indices.
#[derive(Debug, Clone, PartialEq)]
pub struct BrineMixingPointRow {
    /// The fraction of brine A in the mixture.
    pub fraction_a: f64,
    /// Calcite's index.
    pub si_caco3: f64,
    /// Barite's index.
    pub si_baso4: f64,
    /// Gypsum's index.
    pub si_caso4: f64,
    /// Celestite's index.
    pub si_srso4: f64,
}

/// Result of `eos.brine_mixing_scale_evaluator`.
#[derive(Debug, Clone, PartialEq)]
pub struct BrineMixingScaleEvaluatorResult {
    /// One row per mixing fraction, from all brine A to all brine B.
    pub points: Vec<BrineMixingPointRow>,
    /// The fraction of brine A where the worst index occurs.
    pub worst_fraction_a: f64,
    /// The mineral that produced it.
    pub worst_mineral: String,
    /// The worst index itself.
    pub worst_saturation_index: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BrineMixingScaleEvaluatorResult {
    const CALC_ID: &'static str = "eos.brine_mixing_scale_evaluator";
    const FIELDS: &'static [&'static str] = &[
        "points",
        "worst_fraction_a",
        "worst_mineral",
        "worst_saturation_index",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.scale_inhibitor_performance`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleInhibitorPerformanceResult {
    /// The minimum inhibitor concentration the correlation returns.
    pub minimum_inhibitor_concentration: MassDensity,
    /// `1.5 * minimum_inhibitor_concentration`.
    pub recommended_dose: MassDensity,
    /// The efficiency at the supplied dose, 0..1.
    pub efficiency: f64,
    /// Whether the supplied dose meets the MIC.
    pub adequate: bool,
    /// Phosphonate above 175 C.
    pub thermal_degradation_risk: bool,
    /// Phosphonate with more than 2000 mg/L calcium.
    pub calcium_phosphonate_precipitation_risk: bool,
    /// A saturation ratio above 100.
    pub extreme_supersaturation_risk: bool,
    /// Phosphate ester below 40 C.
    pub low_temperature_solubility_risk: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ScaleInhibitorPerformanceResult {
    const CALC_ID: &'static str = "eos.scale_inhibitor_performance";
    const FIELDS: &'static [&'static str] = &[
        "minimum_inhibitor_concentration",
        "recommended_dose",
        "efficiency",
        "adequate",
        "thermal_degradation_risk",
        "calcium_phosphonate_precipitation_risk",
        "extreme_supersaturation_risk",
        "low_temperature_solubility_risk",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.scale_kinetics`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleKineticsResult {
    /// `S = 10^SI`.
    pub supersaturation_ratio: f64,
    /// The nucleation induction time; infinite at or below saturation.
    pub induction_time: Time,
    /// The surface-reaction growth rate.
    pub surface_limited_growth: Velocity,
    /// The mass-transport growth rate; zero when no transport data are given.
    pub transport_limited_growth: Velocity,
    /// The rate-controlling growth rate.
    pub effective_growth_rate: Velocity,
    /// `REACTION`, `TRANSPORT` or `NONE`.
    pub limiting_regime: String,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ScaleKineticsResult {
    const CALC_ID: &'static str = "eos.scale_kinetics";
    const FIELDS: &'static [&'static str] = &[
        "supersaturation_ratio",
        "induction_time",
        "surface_limited_growth",
        "transport_limited_growth",
        "effective_growth_rate",
        "limiting_regime",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One candidate remedy from the remediation knowledge base.
#[derive(Debug, Clone, PartialEq)]
pub struct RemediationOptionRow {
    /// The canonical deposit key, `UNKNOWN` for the fallback.
    pub scale_type: String,
    /// `MINERAL_SCALE`, `SCAVENGER_SOLIDS`, `ORGANIC_DEPOSIT` or `UNSPECIFIED`.
    pub category: String,
    /// The dissolver or solvent chemistry.
    pub dissolver: String,
    /// The recommended concentration or dilution, as the CSV states it.
    pub concentration: String,
    /// The application method.
    pub method: String,
    /// `HIGH`, `MEDIUM` or `LOW`.
    pub effectiveness: String,
    /// The lower bound of the effective window.
    pub min_temperature: ThermodynamicTemperature,
    /// The upper bound of the effective window.
    pub max_temperature: ThermodynamicTemperature,
    /// The operational and safety cautions.
    pub cautions: String,
    /// The informational standard reference.
    pub standard: String,
}

/// Result of `eos.scale_remediation_advisor`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleRemediationAdvisorResult {
    /// The knowledge-base key the lookup used.
    pub canonical_key: String,
    /// The candidate remedies, ordered by descending effectiveness.
    pub options: Vec<RemediationOptionRow>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ScaleRemediationAdvisorResult {
    const CALC_ID: &'static str = "eos.scale_remediation_advisor";
    const FIELDS: &'static [&'static str] = &["canonical_key", "options", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One scale's uninhibited index.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleControlRow {
    /// `CACO3`, `BASO4`, `SRSO4`, `CASO4` or `FECO3`.
    pub scale: String,
    /// The index; absent where the water has none.
    pub saturation_index: Option<f64>,
}

/// One scale's inhibited risk index.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleControlRiskRow {
    /// `CACO3`, `BASO4`, `SRSO4`, `CASO4` or `FECO3`.
    pub scale: String,
    /// The risk index; absent where the thermodynamic index is.
    pub risk_index: Option<f64>,
}

/// Result of `eos.scale_control_assessor`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleControlAssessorResult {
    /// The uninhibited indices, in the class's order.
    pub thermodynamic_si: Vec<ScaleControlRow>,
    /// The inhibited risk indices, in the same order.
    pub kinetic_risk_index: Vec<ScaleControlRiskRow>,
    /// The largest defined risk index.
    pub worst_kinetic_risk_index: Option<f64>,
    /// Whether the worst index is below the class's 0.5 threshold.
    pub kinetically_controlled: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ScaleControlAssessorResult {
    const CALC_ID: &'static str = "eos.scale_control_assessor";
    const FIELDS: &'static [&'static str] = &[
        "thermodynamic_si",
        "kinetic_risk_index",
        "worst_kinetic_risk_index",
        "kinetically_controlled",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One mineral's precipitated mass and rate in a stream analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamScaleMineralRow {
    /// The mineral's formula.
    pub mineral: String,
    /// The index before anything precipitated.
    pub initial_si: f64,
    /// The index at the answer.
    pub final_si: f64,
    /// The precipitated mass per cubic metre of water.
    pub precipitated_mass: MassDensity,
    /// The precipitated mass times the aqueous throughput.
    pub scale_rate: MassRate,
}

/// Result of `eos.stream_scale_analyzer`.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamScaleAnalyzerResult {
    /// One row per registered mineral, in the equilibrium's order.
    pub minerals: Vec<StreamScaleMineralRow>,
    /// The total precipitated mass per cubic metre.
    pub total_scale_mass: MassDensity,
    /// The total mass rate.
    pub total_scale_rate: MassRate,
    /// The mineral precipitating the greatest mass, or `none`.
    pub dominant_scale: String,
    /// Whether the total precipitated mass is positive.
    pub has_scaling: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for StreamScaleAnalyzerResult {
    const CALC_ID: &'static str = "eos.stream_scale_analyzer";
    const FIELDS: &'static [&'static str] = &[
        "minerals",
        "total_scale_mass",
        "total_scale_rate",
        "dominant_scale",
        "has_scaling",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.valve_scale_drift`.
#[derive(Debug, Clone, PartialEq)]
pub struct ValveScaleDriftResult {
    /// The accumulated radial deposit thickness.
    pub deposit_thickness: Length,
    /// The time the state is at.
    pub elapsed_time: Time,
    /// The open flow area as a fraction of the clean area.
    pub open_area_fraction: f64,
    /// The loss of effective flow coefficient, capped at 0.999999.
    pub fouling_fraction: f64,
    /// The clean Kv times the open-area fraction.
    pub effective_kv: f64,
    /// The time for the port to close.
    pub time_to_plug: Time,
    /// The opening needed to hold the same flow, capped at 100.
    pub opening_percent: f64,
    /// The time for the opening to reach 100 percent.
    pub time_to_pin: Time,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ValveScaleDriftResult {
    const CALC_ID: &'static str = "eos.valve_scale_drift";
    const FIELDS: &'static [&'static str] = &[
        "deposit_thickness",
        "elapsed_time",
        "open_area_fraction",
        "fouling_fraction",
        "effective_kv",
        "time_to_plug",
        "opening_percent",
        "time_to_pin",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The corrosion severity band a corrected rate falls in, per NORSOK M-001.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorrosionSeverity {
    /// Below 0.1 mm/yr.
    Low,
    /// 0.1 to 0.3 mm/yr.
    Medium,
    /// 0.3 to 1.0 mm/yr.
    High,
    /// Above 1.0 mm/yr.
    VeryHigh,
}

impl CorrosionSeverity {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::VeryHigh => "very_high",
        }
    }
}

/// The iron-sulfide morphology the temperature band predicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeSMorphology {
    /// No H2S and no elemental sulfur, so no FeS forms.
    None,
    /// Below 60 C: porous and non-protective.
    Mackinawite,
    /// 60 to 120 C: partially protective.
    CubicFesTroilite,
    /// Above 120 C: dense and protective.
    Pyrrhotite,
}

impl FeSMorphology {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Mackinawite => "mackinawite",
            Self::CubicFesTroilite => "cubic_fes_troilite",
            Self::Pyrrhotite => "pyrrhotite",
        }
    }
}

/// Result of `eos.de_waard_milliams_corrosion`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeWaardMilliamsCorrosionResult {
    /// The uncorrected de Waard-Milliams 1991 rate.
    pub baseline_rate: Velocity,
    /// De Waard-Lotz pH correction, at most one where the film protects.
    pub ph_correction_factor: f64,
    /// Protective-scale correction above 80 C and pH 5.
    pub scale_correction_factor: f64,
    /// Glycol correction on the aqueous phase's water activity.
    pub glycol_correction_factor: f64,
    /// Mass-transfer correction above 1 m/s, capped at five.
    pub flow_correction_factor: f64,
    /// `1 - inhibitor_efficiency`, after the class's clamp.
    pub inhibitor_factor: f64,
    /// CO2 rate with every correction and the sulfur contribution.
    pub corrected_rate: Velocity,
    /// The elemental-sulfur contribution.
    pub sulfur_rate: Velocity,
    /// The H2S/FeS contribution, capped at 100 mm/yr.
    pub fes_rate: Velocity,
    /// `corrected_rate` less the sulfur contribution.
    pub co2_corrected_rate: Velocity,
    /// `corrected_rate` plus the FeS contribution.
    pub total_corrosion_rate: Velocity,
    /// The FeCO3 saturation index, above one where scale forms.
    pub feco3_saturation_index: f64,
    /// Whether the FeCO3 index exceeds one.
    pub feco3_scale_forming: bool,
    /// NACE MR0175 sour service: H2S partial pressure above 0.003 bar.
    pub is_sour_service: bool,
    /// The NORSOK M-001 severity band.
    pub corrosion_severity: CorrosionSeverity,
    /// The FeS morphology the temperature band predicts.
    pub fes_morphology: FeSMorphology,
    /// The corrected rate times the design life.
    pub corrosion_allowance: Length,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for DeWaardMilliamsCorrosionResult {
    const CALC_ID: &'static str = "eos.de_waard_milliams_corrosion";
    const FIELDS: &'static [&'static str] = &[
        "baseline_rate",
        "ph_correction_factor",
        "scale_correction_factor",
        "glycol_correction_factor",
        "flow_correction_factor",
        "inhibitor_factor",
        "corrected_rate",
        "sulfur_rate",
        "fes_rate",
        "co2_corrected_rate",
        "total_corrosion_rate",
        "feco3_saturation_index",
        "feco3_scale_forming",
        "is_sour_service",
        "corrosion_severity",
        "fes_morphology",
        "corrosion_allowance",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The erosion risk band the rate and velocity ratio put a line in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErosionRiskLevel {
    /// Rate at most 0.1 mm/yr and ratio at most 0.8.
    Low,
    /// Rate above 0.1 mm/yr or ratio above 0.8.
    Medium,
    /// Rate above 0.5 mm/yr or ratio above 1.0.
    High,
    /// Rate above 1.0 mm/yr or ratio above 1.5.
    Critical,
}

impl ErosionRiskLevel {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

/// Result of `eos.erosion_prediction`.
#[derive(Debug, Clone, PartialEq)]
pub struct ErosionPredictionResult {
    /// The API RP 14E erosional velocity at the mixture density.
    pub erosional_velocity: Velocity,
    /// The actual velocity over the erosional one.
    pub velocity_ratio: f64,
    /// The DNV RP O501 wall-loss rate, or the straight-pipe empirical rate.
    pub erosion_rate: Velocity,
    /// The rate over the design life.
    pub cumulative_erosion: Length,
    /// The wall less the cumulative erosion and the corrosion allowance.
    pub remaining_wall_thickness: Length,
    /// Whether the velocity ratio is at most one.
    pub within_api_limits: bool,
    /// Whether the remaining wall is positive.
    pub within_erosion_limits: bool,
    /// The rate-and-ratio risk band.
    pub risk_level: ErosionRiskLevel,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ErosionPredictionResult {
    const CALC_ID: &'static str = "eos.erosion_prediction";
    const FIELDS: &'static [&'static str] = &[
        "erosional_velocity",
        "velocity_ratio",
        "erosion_rate",
        "cumulative_erosion",
        "remaining_wall_thickness",
        "within_api_limits",
        "within_erosion_limits",
        "risk_level",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Which phase is continuous in an emulsion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmulsionType {
    /// Water droplets in oil, below the inversion water cut.
    WaterInOil,
    /// Oil droplets in water, at or above the inversion water cut.
    OilInWater,
}

impl EmulsionType {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WaterInOil => "water_in_oil",
            Self::OilInWater => "oil_in_water",
        }
    }
}

/// Result of `eos.emulsion_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct EmulsionViscosityResult {
    /// The effective emulsion viscosity.
    pub effective_viscosity: DynamicViscosity,
    /// The model's relative viscosity before the tightness and demulsifier corrections.
    pub relative_viscosity: f64,
    /// The effective viscosity over the continuous phase's.
    pub viscosity_ratio: f64,
    /// The water cut at which the phases invert.
    pub inversion_water_cut: f64,
    /// Which phase is continuous at the stated water cut.
    pub emulsion_type: EmulsionType,
    /// Whether the water cut is at or above the inversion point.
    pub is_inverted: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for EmulsionViscosityResult {
    const CALC_ID: &'static str = "eos.emulsion_viscosity";
    const FIELDS: &'static [&'static str] = &[
        "effective_viscosity",
        "relative_viscosity",
        "viscosity_ratio",
        "inversion_water_cut",
        "emulsion_type",
        "is_inverted",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pipeline_cooldown`.
#[derive(Debug, Clone, PartialEq)]
pub struct PipelineCooldownResult {
    /// The time at each march step, the first at zero.
    pub time: Vec<f64>,
    /// The lumped fluid-and-steel temperature at each step.
    pub fluid_temperature: Vec<f64>,
    /// The thermal mass over the per-length conductance.
    pub time_constant: Time,
    /// The layer-resistance U value, which the class's getter always recomputes.
    pub calculated_u_value: HeatTransfer,
    /// The U value the march ran with: the supplied one, or the layer value.
    pub effective_u_value: HeatTransfer,
    /// The interpolated crossing of the target temperature, absent when not reached.
    pub time_to_reach_target: Option<Time>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PipelineCooldownResult {
    const CALC_ID: &'static str = "eos.pipeline_cooldown";
    const FIELDS: &'static [&'static str] = &[
        "time",
        "fluid_temperature",
        "time_constant",
        "calculated_u_value",
        "effective_u_value",
        "time_to_reach_target",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The hydrate risk band one profile point falls in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HydrateRiskLevel {
    /// Inside the hydrate region: a negative subcooling.
    Critical,
    /// Below the high-risk subcooling.
    High,
    /// Below the medium-risk subcooling.
    Medium,
    /// Outside the medium band.
    Low,
    /// No hydrate temperature could be computed.
    Unknown,
}

impl HydrateRiskLevel {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Critical => "critical",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Unknown => "unknown",
        }
    }
}

/// One profile point's hydrate risk.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrateRiskPoint {
    /// The distance from the inlet.
    pub distance: Length,
    /// The point's pressure.
    pub pressure: Pressure,
    /// The point's actual temperature.
    pub actual_temperature: ThermodynamicTemperature,
    /// The hydrate formation temperature, absent where the solve failed.
    pub hydrate_temperature: Option<ThermodynamicTemperature>,
    /// The actual temperature less the hydrate one, absent where it is.
    pub subcooling: Option<TemperatureInterval>,
    /// The risk band's spelling, `unknown` where the point could not be evaluated.
    pub risk_level: String,
}

/// Result of `eos.hydrate_risk_map`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrateRiskMapResult {
    /// One row per profile point, in the order the points were given.
    pub points: Vec<HydrateRiskPoint>,
    /// The worst risk, with UNKNOWN outranking everything but a confirmed CRITICAL.
    pub overall_risk: HydrateRiskLevel,
    /// The smallest subcooling over the evaluated points, absent when none was.
    pub minimum_subcooling: Option<TemperatureInterval>,
    /// The number of points inside the hydrate region.
    pub critical_point_count: u32,
    /// The number of points whose hydrate temperature could not be computed.
    pub unknown_point_count: u32,
    /// The number of profile points.
    pub total_points: u32,
    /// Whether every point produced a hydrate temperature.
    pub all_points_evaluated: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrateRiskMapResult {
    const CALC_ID: &'static str = "eos.hydrate_risk_map";
    const FIELDS: &'static [&'static str] = &[
        "points",
        "overall_risk",
        "minimum_subcooling",
        "critical_point_count",
        "unknown_point_count",
        "total_points",
        "all_points_evaluated",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The screening verdict a surface-cooldown analysis reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CooldownVerdict {
    /// The no-touch time meets the requirement, or no hydrate risk exists.
    Ok,
    /// The no-touch time is at least three-quarters of the requirement, or at least six hours.
    Marginal,
    /// The no-touch time is below the marginal band.
    Critical,
    /// The hydrate temperature is absent or no colder than the seabed, so no touch is bounded.
    NoHydrateRisk,
}

impl CooldownVerdict {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Marginal => "marginal",
            Self::Critical => "critical",
            Self::NoHydrateRisk => "no_hydrate_risk",
        }
    }
}

/// Result of `eos.surf_cooldown`.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfCooldownResult {
    /// The screening verdict.
    pub verdict: CooldownVerdict,
    /// Whether the fluid carries a water component above the class's floor.
    pub water_present: bool,
    /// The water's mole fraction.
    pub water_mole_fraction: f64,
    /// The no-touch time, absent where the class returns positive infinity.
    pub no_touch_time: Option<Time>,
    /// The initial fluid temperature the cooldown ran from.
    pub initial_fluid_temperature: ThermodynamicTemperature,
    /// The hydrate equilibrium temperature at the operating pressure, absent where the solve failed.
    pub hydrate_equilibrium_temperature: Option<ThermodynamicTemperature>,
    /// The margin added above the hydrate temperature.
    pub hydrate_margin: TemperatureInterval,
    /// The ambient temperature.
    pub seabed_temperature: ThermodynamicTemperature,
    /// The U value the cooldown ran with.
    pub overall_u_value: HeatTransfer,
    /// The thermal mass over the per-length conductance.
    pub time_constant: Time,
    /// The fluid density the cooldown used.
    pub fluid_density: MassDensity,
    /// The fluid specific heat the cooldown used.
    pub fluid_specific_heat: SpecificHeatCapacity,
    /// The pipe's internal diameter, an echo of the input.
    pub internal_diameter: Length,
    /// The insulation thickness, an echo of the input.
    pub insulation_thickness: Length,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SurfCooldownResult {
    const CALC_ID: &'static str = "eos.surf_cooldown";
    const FIELDS: &'static [&'static str] = &[
        "verdict",
        "water_present",
        "water_mole_fraction",
        "no_touch_time",
        "initial_fluid_temperature",
        "hydrate_equilibrium_temperature",
        "hydrate_margin",
        "seabed_temperature",
        "overall_u_value",
        "time_constant",
        "fluid_density",
        "fluid_specific_heat",
        "internal_diameter",
        "insulation_thickness",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One evaluated pipe segment's deposition.
#[derive(Debug, Clone, PartialEq)]
pub struct DepositionSegmentRow {
    /// The CaCO3 index at the segment.
    pub saturation_index: f64,
    /// The deposit mass over the segment's wall area and the service time.
    pub deposition_mass: Mass,
    /// The deposit thickness over the segment.
    pub thickness: Length,
}

/// Result of `eos.scale_deposition_accumulator`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleDepositionAccumulatorResult {
    /// One row per evaluated segment, in the profile's order.
    pub segments: Vec<DepositionSegmentRow>,
    /// The mass summed over the segments.
    pub total_deposition_mass: Mass,
    /// The thickest segment, which sets the blockage time.
    pub max_thickness: Length,
    /// The time until the worst segment occludes half the pipe cross-section.
    pub time_to_blockage: Time,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ScaleDepositionAccumulatorResult {
    const CALC_ID: &'static str = "eos.scale_deposition_accumulator";
    const FIELDS: &'static [&'static str] = &[
        "segments",
        "total_deposition_mass",
        "max_thickness",
        "time_to_blockage",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One warning a production-chemical scenario reports.
#[derive(Debug, Clone, PartialEq)]
pub struct ChemicalWarningRow {
    /// The warning's code.
    pub code: String,
    /// The warning's message.
    pub message: String,
}

/// One mineral's index in a scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioIndexRow {
    /// The mineral's formula.
    pub mineral: String,
    /// The index; absent where the equilibrium has no row for it.
    pub saturation_index: Option<f64>,
}

/// One mineral's treated-minus-baseline change.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioChangeRow {
    /// The mineral's formula.
    pub mineral: String,
    /// The change; absent where either side's index is.
    pub change: Option<f64>,
}

/// Result of `eos.production_chemical_scale_scenario`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProductionChemicalScaleScenarioResult {
    /// The pH after the dose.
    pub treated_ph: f64,
    /// The bicarbonate at the treated pH.
    pub treated_bicarbonate: MassDensity,
    /// The summed acid/base equivalents, positive for a base.
    pub base_dose_equivalents: MolarConcentration,
    /// The summed H2S capacity of the dosed scavengers.
    pub scavenger_capacity: MassDensity,
    /// The dissolved H2S the capacity leaves.
    pub residual_dissolved_h2s: MassDensity,
    /// The untreated indices.
    pub baseline_si: Vec<ScenarioIndexRow>,
    /// The treated indices.
    pub treated_si: Vec<ScenarioIndexRow>,
    /// The treated-minus-baseline change.
    pub si_change: Vec<ScenarioChangeRow>,
    /// The class's warning map, in insertion order.
    pub model_warnings: Vec<ChemicalWarningRow>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ProductionChemicalScaleScenarioResult {
    const CALC_ID: &'static str = "eos.production_chemical_scale_scenario";
    const FIELDS: &'static [&'static str] = &[
        "treated_ph",
        "treated_bicarbonate",
        "base_dose_equivalents",
        "scavenger_capacity",
        "residual_dissolved_h2s",
        "baseline_si",
        "treated_si",
        "si_change",
        "model_warnings",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The flow regime a Beggs-and-Brill segment is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeggsBrillRegime {
    /// One phase flows, and the correlation's two-phase map does not apply.
    SinglePhase,
    /// Segregated: stratified, wavy or annular.
    Segregated,
    /// The transition band between segregated and intermittent.
    Transition,
    /// Intermittent: plug or slug.
    Intermittent,
    /// Distributed: bubble or mist.
    Distributed,
}

impl BeggsBrillRegime {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SinglePhase => "single_phase",
            Self::Segregated => "segregated",
            Self::Transition => "transition",
            Self::Intermittent => "intermittent",
            Self::Distributed => "distributed",
        }
    }
}

/// Result of `eos.beggs_brill_segment`.
#[derive(Debug, Clone, PartialEq)]
pub struct BeggsBrillSegmentResult {
    /// The regime the segment's velocities put it in.
    pub regime: BeggsBrillRegime,
    /// The liquid holdup after the inclination correction and the physical bound.
    pub liquid_holdup: f64,
    /// The gas superficial velocity.
    pub superficial_gas_velocity: Velocity,
    /// The liquid superficial velocity.
    pub superficial_liquid_velocity: Velocity,
    /// Their sum.
    pub superficial_mixture_velocity: Velocity,
    /// The volume-weighted no-slip mixture density.
    pub no_slip_density: MassDensity,
    /// The volume-weighted no-slip mixture viscosity.
    pub no_slip_viscosity: DynamicViscosity,
    /// The no-slip Reynolds number.
    pub reynolds: f64,
    /// The single-phase Darcy friction factor.
    pub friction_factor: f64,
    /// `f exp(S)`.
    pub two_phase_friction_factor: f64,
    /// The elevation term over the segment.
    pub hydrostatic_drop: Pressure,
    /// The friction term over the segment.
    pub friction_drop: Pressure,
    /// Their sum.
    pub total_drop: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BeggsBrillSegmentResult {
    const CALC_ID: &'static str = "eos.beggs_brill_segment";
    const FIELDS: &'static [&'static str] = &[
        "regime",
        "liquid_holdup",
        "superficial_gas_velocity",
        "superficial_liquid_velocity",
        "superficial_mixture_velocity",
        "no_slip_density",
        "no_slip_viscosity",
        "reynolds",
        "friction_factor",
        "two_phase_friction_factor",
        "hydrostatic_drop",
        "friction_drop",
        "total_drop",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pipe_beggs_and_brills`.
#[derive(Debug, Clone, PartialEq)]
pub struct PipeBeggsAndBrillsResult {
    /// The pressure at the inlet and each segment's outlet.
    pub pressure_profile: Vec<f64>,
    /// Each segment's drop; the inlet entry is zero.
    pub pressure_drop_profile: Vec<f64>,
    /// One value, the isothermal temperature, as the class's own profile list has.
    pub temperature_profile: Vec<f64>,
    /// The holdup at each segment, one entry per segment.
    pub liquid_holdup_profile: Vec<f64>,
    /// The mixture superficial velocity at each segment.
    pub mixture_superficial_velocity_profile: Vec<f64>,
    /// Each segment's flow regime.
    pub flow_regime_profile: Vec<String>,
    /// The pressure after the last segment.
    pub outlet_pressure: Pressure,
    /// The inlet pressure minus the outlet's.
    pub total_pressure_drop: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PipeBeggsAndBrillsResult {
    const CALC_ID: &'static str = "eos.pipe_beggs_and_brills";
    const FIELDS: &'static [&'static str] = &[
        "pressure_profile",
        "pressure_drop_profile",
        "temperature_profile",
        "liquid_holdup_profile",
        "mixture_superficial_velocity_profile",
        "flow_regime_profile",
        "outlet_pressure",
        "total_pressure_drop",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.transient_pipe`.
#[derive(Debug, Clone, PartialEq)]
pub struct TransientPipeResult {
    /// Each cell's final pressure.
    pub pressure_profile: Vec<f64>,
    /// Each cell's final temperature; the held inlet temperature.
    pub temperature_profile: Vec<f64>,
    /// Each cell's final liquid holdup.
    pub liquid_holdup_profile: Vec<f64>,
    /// Each cell's final gas velocity.
    pub gas_velocity_profile: Vec<f64>,
    /// Each cell's final liquid velocity.
    pub liquid_velocity_profile: Vec<f64>,
    /// The class's allocated pressure-history matrix, unwritten rows zero.
    pub pressure_history: Vec<Vec<f64>>,
    /// The last step's accumulated time.
    pub simulation_time: Time,
    /// The adaptive steps the march took.
    pub total_time_steps: u32,
    /// The class's summed mixture mass, which it calls a residual.
    pub mass_inventory: Mass,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TransientPipeResult {
    const CALC_ID: &'static str = "eos.transient_pipe";
    const FIELDS: &'static [&'static str] = &[
        "pressure_profile",
        "temperature_profile",
        "liquid_holdup_profile",
        "gas_velocity_profile",
        "liquid_velocity_profile",
        "pressure_history",
        "simulation_time",
        "total_time_steps",
        "mass_inventory",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.closed_loop_deposition_solver`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosedLoopDepositionSolverResult {
    /// The number of iterations the loop ran.
    pub iterations_taken: u32,
    /// Whether the loop met the diameter tolerance or detected a blocked line.
    pub converged: bool,
    /// The diameter after deposition; zero when the line is blocked.
    pub final_effective_diameter: Length,
    /// The effective diameter each iteration ran at, oldest first.
    pub diameter_history: Vec<f64>,
    /// The worst segment's thickness after each iteration's accumulator pass.
    pub max_thickness_history: Vec<f64>,
    /// The mean mixture superficial velocity of each iteration's profile.
    pub velocity_history: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ClosedLoopDepositionSolverResult {
    const CALC_ID: &'static str = "eos.closed_loop_deposition_solver";
    const FIELDS: &'static [&'static str] = &[
        "iterations_taken",
        "converged",
        "final_effective_diameter",
        "diameter_history",
        "max_thickness_history",
        "velocity_history",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.scale_saturation_ratio`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleSaturationRatioResult {
    /// `IAP/Ksp`, one at saturation, clamped at `exp(69)` and floored at zero.
    pub saturation_ratio: f64,
    /// The ion activity product, so a divergence can be read as either half.
    pub ion_activity_product: f64,
    /// `Ksp(T, P)` after the override, the hydrogen-ion correction and the pressure term.
    pub solubility_product: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ScaleSaturationRatioResult {
    const CALC_ID: &'static str = "eos.scale_saturation_ratio";
    const FIELDS: &'static [&'static str] = &[
        "saturation_ratio",
        "ion_activity_product",
        "solubility_product",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.tbp_fraction_properties`.
#[derive(Debug, Clone, PartialEq)]
pub struct TbpFractionPropertiesResult {
    /// Critical temperature.
    pub tc: ThermodynamicTemperature,
    /// Critical pressure.
    pub pc: Pressure,
    /// Normal boiling point.
    pub boiling_temperature: ThermodynamicTemperature,
    /// Pitzer's acentric factor.
    pub acentric_factor: f64,
    /// The `m` of the cubic's alpha function, which replaces the acentric-factor
    /// correlation for a pseudo-component.
    pub attraction_exponent: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TbpFractionPropertiesResult {
    const CALC_ID: &'static str = "eos.tbp_fraction_properties";
    const FIELDS: &'static [&'static str] = &[
        "tc",
        "pc",
        "boiling_temperature",
        "acentric_factor",
        "attraction_exponent",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydrate_formation_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrateFormationPressureResult {
    /// The pressure at which the hydrate's water fugacity meets the fluid's.
    pub pressure: Pressure,
    /// The structure that comparison found stable.
    pub structure: HydrateStructure,
    /// Flash evaluations taken, the scan's and the bisection's together.
    pub iterations: u32,
    /// `f_w^hydrate / f_w^fluid - 1` at the reported pressure.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrateFormationPressureResult {
    const CALC_ID: &'static str = "eos.hydrate_formation_pressure";
    const FIELDS: &'static [&'static str] = &[
        "pressure",
        "structure",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydrate_inhibitor_wt`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrateInhibitorWtResult {
    /// The inhibitor's moles at the answer, the feed's own included.
    pub inhibitor_moles: f64,
    /// The **aqueous phase's** inhibitor mass fraction, which is the quantity the secant drives
    /// to the target. Not the feed's own - a gas phase takes some inhibitor with it, and
    /// NeqSim's own entry point reports the feed-based figure instead.
    pub weight_fraction: f64,
    /// How many phases the answer's state has.
    pub phases: u32,
    /// Secant steps taken, with a floor of three.
    pub iterations: u32,
    /// `-(wtp - wt_target)` at the answer.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrateInhibitorWtResult {
    const CALC_ID: &'static str = "eos.hydrate_inhibitor_wt";
    const FIELDS: &'static [&'static str] = &[
        "inhibitor_moles",
        "weight_fraction",
        "phases",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydrate_inhibitor_concentration`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrateInhibitorConcentrationResult {
    /// The inhibitor's moles at the answer, which is the feed's own plus what the secant added.
    pub inhibitor_moles: f64,
    /// The inhibitor's mass fraction of the inhibitor-and-water pair - what a dosing figure
    /// means, and what NeqSim's own entry point reports.
    pub weight_fraction: f64,
    /// The hydrate temperature the answer's composition gives.
    pub hydrate_temperature: ThermodynamicTemperature,
    /// Secant steps taken.
    pub iterations: u32,
    /// `T_hydrate - T_target` at the answer, in kelvin.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrateInhibitorConcentrationResult {
    const CALC_ID: &'static str = "eos.hydrate_inhibitor_concentration";
    const FIELDS: &'static [&'static str] = &[
        "inhibitor_moles",
        "weight_fraction",
        "hydrate_temperature",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydrate_equilibrium_line`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrateEquilibriumLineResult {
    /// The formation temperatures along the grid, in grid order.
    pub temperature: Vec<f64>,
    /// The pressures the points were solved at, parallel to `temperature`.
    pub pressure: Vec<f64>,
    /// Caveats, from every point of the grid.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrateEquilibriumLineResult {
    const CALC_ID: &'static str = "eos.hydrate_equilibrium_line";
    const FIELDS: &'static [&'static str] = &["temperature", "pressure", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pure_saturation`.
#[derive(Debug, Clone, PartialEq)]
pub struct PureSaturationResult {
    /// The saturation pressure.
    pub p_sat: Pressure,
    /// `ln phi` of the **liquid** root at the converged pressure.
    ///
    /// Not an average of the two roots: they are equal there only to the bisection's own
    /// residual, which is the equation being solved rather than a property of the answer.
    pub ln_phi: f64,
    /// Bisection steps taken.
    pub iterations: u32,
    /// The dimensionless half-width of the final bracket - the relative uncertainty
    /// in the reduced pressure, not the fugacity residual.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PureSaturationResult {
    const CALC_ID: &'static str = "eos.pure_saturation";
    const FIELDS: &'static [&'static str] =
        &["p_sat", "ln_phi", "iterations", "residual", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.freezing_point`.
#[derive(Debug, Clone, PartialEq)]
pub struct FreezingPointResult {
    /// The temperature at which the calibrated solid's Gibbs energy meets the fluid's.
    pub temperature: ThermodynamicTemperature,
    /// Which substance's freezing point this is.
    ///
    /// **A fluid can have more than one candidate.** NeqSim solves each component the caller
    /// enabled a solid check for and reports the **highest** freezing point, because that is
    /// the one that controls: a fluid at a temperature where one of its substances freezes has
    /// frozen. So the temperature is the maximum over the candidates and this names the one
    /// that set it.
    pub component: String,
    /// Bracket expansions and bisection steps together, as NeqSim counts them.
    pub iterations: u32,
    /// The dimensionless Gibbs difference at the reported temperature,
    /// `(g_fluid - g_solid)/(R T)`.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FreezingPointResult {
    const CALC_ID: &'static str = "eos.freezing_point";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "component",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// What a converged flash turned out to be.
///
/// A separate type from [`RootStructure`], which counts the roots of a *pure*
/// component's cubic and says nothing about phases. The two are easy to confuse and
/// mean different things: three roots is a mathematical fact about a polynomial,
/// `two_phase` is a physical claim about a mixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// A genuine split: `beta` in `[0, 1]` and the two compositions differ.
    TwoPhase,
    /// The feed is subcooled liquid.
    ///
    /// Reached two ways, and `beta` distinguishes them: either the converged
    /// Rachford-Rice root is negative, in which case `beta` is present as the
    /// negative-flash value and the result carries `OutOfValidRange`; or every
    /// K-value is below one, in which case **no root exists at all** and `beta` is
    /// absent.
    AllLiquid,
    /// The feed is superheated vapour. The same two routes as [`Self::AllLiquid`].
    AllVapour,
    /// The iteration converged to `x = y = z`.
    ///
    /// The feed is single phase, and **this does not say which one** - the
    /// K-values straddled one throughout, so nothing in the model ever proved which
    /// phase the feed is. That is what a tangent-plane stability analysis decides,
    /// and this model has none; see the model spec's assumptions. `beta` is absent,
    /// because at the trivial solution it is indeterminate rather than out of range.
    Trivial,
}

impl Phase {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TwoPhase => "two_phase",
            Self::AllLiquid => "all_liquid",
            Self::AllVapour => "all_vapour",
            Self::Trivial => "trivial",
        }
    }
}

/// Result of `eos.pt_flash`.
///
/// # Why `beta` is optional here and nowhere else in this crate
///
/// At a trivial solution every `K_i` is 1, the Rachford-Rice function is identically
/// zero, and the vapour fraction is **indeterminate** rather than merely outside
/// `[0, 1]`: where a bisection stops on an identically-zero function is a ratio of
/// round-off. Reporting a number there would be reporting a fabrication that looks
/// exactly like a real vapour fraction. `None` is the honest answer, and it is
/// type-level: a caller cannot read it without noticing.
#[derive(Debug, Clone, PartialEq)]
pub struct PtFlashResult {
    /// The vapour fraction, or `None` when the solution is trivial.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i`, the iterate the loop converges on.
    pub k: Vec<f64>,
    /// `ln phi_i` in the liquid phase.
    pub ln_phi_liquid: Vec<f64>,
    /// `ln phi_i` in the vapour phase.
    pub ln_phi_vapour: Vec<f64>,
    /// The liquid root of the cubic, the smallest admissible one.
    pub z_liquid: f64,
    /// The vapour root, the largest admissible one.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// What the converged state is.
    pub phase: Phase,
    /// Successive-substitution steps taken.
    pub iterations: u32,
    /// `rms_i |ln K_i - ln K_i_previous|` at the step that met the tolerance.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PtFlashResult {
    const CALC_ID: &'static str = "eos.pt_flash";
    const FIELDS: &'static [&'static str] = &[
        "vapour_fraction",
        "x",
        "y",
        "k",
        "ln_phi_liquid",
        "ln_phi_vapour",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "phase",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ph_flash`.
///
/// The state a mixture reaches when a duty is applied at a fixed pressure: the
/// temperature that satisfies the energy balance, and the phase split at it. The split
/// is reported in as much detail as [`PtFlashResult`] because it *is* one - the flash
/// evaluated at the answer - and a caller who needs the compositions should not have to
/// run it again to get them.
#[derive(Debug, Clone)]
pub struct PhFlashResult {
    /// The temperature that satisfies the enthalpy. This is the model's answer.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at that temperature, or `None` for a single-phase feed.
    ///
    /// `None` rather than a number outside `[0, 1]`: the flash extrapolates a split
    /// that does not exist, and reporting it would invite a caller to use it.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Bisection steps taken.
    pub iterations: u32,
    /// `|H(T) - H_target| / |H_target|` at the answer.
    ///
    /// Absolute, and relative to the target rather than to `max(|H_target|, 1)`: a target of
    /// exactly zero is refused before the solve rather than divided away, so there is no small
    /// denominator for a floor to protect.
    pub residual: f64,
    /// Caveats, deduplicated - the search evaluates the flash thousands of times.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PhFlashResult {
    const CALC_ID: &'static str = "eos.ph_flash";
    const FIELDS: &'static [&'static str] = &[
        "T",
        "vapour_fraction",
        "x",
        "y",
        "k",
        "phase",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ph_flash_single_comp`.
///
/// The temperature a pure component reaches at a pressure and enthalpy: the saturation
/// temperature with a lever-rule split where the enthalpy is inside the two saturated
/// enthalpies, and the general PH inversion outside them.
#[derive(Debug, Clone)]
pub struct PhFlashSingleCompResult {
    /// The temperature that satisfies the enthalpy. This is the model's answer.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at that temperature, or `None` for a single-phase state.
    pub vapour_fraction: Option<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// Iterations taken by the general inversion; zero on the saturation branch, which is
    /// a saturation-temperature solve and a lever rule rather than a temperature iteration.
    pub iterations: u32,
    /// The enthalpy residual at the answer, zero on the saturation branch by construction.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PhFlashSingleCompResult {
    const CALC_ID: &'static str = "eos.ph_flash_single_comp";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "vapour_fraction",
        "phase",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ps_flash_single_comp`.
///
/// The temperature a pure component reaches at a pressure and entropy: the saturation
/// temperature with a lever-rule split where the entropy is inside the two saturated
/// entropies, and the general PS inversion outside them.
#[derive(Debug, Clone)]
pub struct PsFlashSingleCompResult {
    /// The temperature that satisfies the entropy. This is the model's answer.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at that temperature, or `None` for a single-phase state.
    pub vapour_fraction: Option<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// Iterations taken by the general inversion; zero on the saturation branch.
    pub iterations: u32,
    /// The entropy residual at the answer, zero on the saturation branch by construction.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PsFlashSingleCompResult {
    const CALC_ID: &'static str = "eos.ps_flash_single_comp";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "vapour_fraction",
        "phase",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ps_flash`.
///
/// The state a stream reaches when it is expanded or compressed **isentropically** at a
/// fixed pressure. The same shape as [`PhFlashResult`], deliberately: the two models
/// differ in which property they invert and agree on everything else, so a caller
/// reading one already knows how to read the other.
#[derive(Debug, Clone)]
pub struct PsFlashResult {
    /// The temperature that satisfies the entropy. This is the model's answer.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at that temperature, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Bisection steps taken.
    pub iterations: u32,
    /// `|S(T) - S_target| / max(|S_target|, 1)` at the answer.
    pub residual: f64,
    /// Caveats, deduplicated.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PsFlashResult {
    const CALC_ID: &'static str = "eos.ps_flash";
    const FIELDS: &'static [&'static str] = &[
        "T",
        "vapour_fraction",
        "x",
        "y",
        "k",
        "phase",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.tv_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct TvFlashResult {
    /// The pressure that satisfies the volume. This is the model's answer.
    pub pressure: Pressure,
    /// The vapour fraction at that pressure, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Newton steps taken.
    pub iterations: u32,
    /// `(V(P) - V_target) / |V_target|` at the answer, signed.
    pub residual: f64,
    /// Caveats, deduplicated.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TvFlashResult {
    const CALC_ID: &'static str = "eos.tv_flash";
    const FIELDS: &'static [&'static str] = &[
        "P",
        "vapour_fraction",
        "x",
        "y",
        "k",
        "phase",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pv_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct PvFlashResult {
    /// The temperature that satisfies the volume. This is the model's answer.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at that temperature, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Newton steps taken.
    pub iterations: u32,
    /// `V(T) - V_target` at the answer, signed.
    pub residual: f64,
    /// Caveats, deduplicated.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PvFlashResult {
    const CALC_ID: &'static str = "eos.pv_flash";
    const FIELDS: &'static [&'static str] = &[
        "T",
        "vapour_fraction",
        "x",
        "y",
        "k",
        "phase",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The eleven `System*` selector phases share this shape: a cubic state at one root.
macro_rules! selector_phase_result {
    ($name:ident, $id:literal) => {
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            /// The compressibility factor at the chosen root.
            pub z_factor: f64,
            /// The fugacity coefficients, as logarithms, one per component.
            pub ln_phi: Vec<f64>,
            /// The residual enthalpy, real minus ideal gas at the same state.
            pub h_res: MolarEnergy,
            /// The residual entropy.
            pub s_res: MolarHeatCapacity,
            /// The residual isobaric heat capacity.
            pub cp_res: MolarHeatCapacity,
            /// The phase's molar volume.
            pub molar_volume: MolarVolume,
            /// Caveats.
            pub warnings: Vec<Warning>,
        }

        impl CalcResult for $name {
            const CALC_ID: &'static str = $id;
            const FIELDS: &'static [&'static str] = &[
                "z_factor",
                "ln_phi",
                "h_res",
                "s_res",
                "cp_res",
                "molar_volume",
                "warnings",
            ];

            fn warnings(&self) -> &[Warning] {
                &self.warnings
            }
        }
    };
}

selector_phase_result!(SrkPhaseResult, "eos.srk_phase");
selector_phase_result!(ClassicTPhaseResult, "eos.classic_t_phase");
selector_phase_result!(Pr78PhaseResult, "eos.pr78_phase");
selector_phase_result!(GergWaterPhaseResult, "eos.gerg_water_phase");
selector_phase_result!(PrDelft1998PhaseResult, "eos.pr_delft1998_phase");
selector_phase_result!(PrGassemPhaseResult, "eos.pr_gassem_phase");
selector_phase_result!(PrDaneshPhaseResult, "eos.pr_danesh_phase");
selector_phase_result!(PrMatcopPhaseResult, "eos.pr_matcop_phase");
selector_phase_result!(PrLeeKeslerPhaseResult, "eos.pr_lee_kesler_phase");
selector_phase_result!(SrkMatcopPhaseResult, "eos.srk_matcop_phase");
selector_phase_result!(
    SrkSchwartzentruberPhaseResult,
    "eos.srk_schwartzentruber_phase"
);
selector_phase_result!(SrkTwuCoonPhaseResult, "eos.srk_twucoon_phase");
selector_phase_result!(RkPhaseResult, "eos.rk_phase");

/// The two volume-translated phases add the molar mixture translation to the same shape.
macro_rules! volcor_phase_result {
    ($name:ident, $id:literal) => {
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            /// The compressibility factor on the translated volume.
            pub z_factor: f64,
            /// The fugacity coefficients, as logarithms, on the translated volume.
            pub ln_phi: Vec<f64>,
            /// The residual enthalpy.
            pub h_res: MolarEnergy,
            /// The residual entropy.
            pub s_res: MolarHeatCapacity,
            /// The residual isobaric heat capacity.
            pub cp_res: MolarHeatCapacity,
            /// The translated molar volume, `Z R T / P`.
            pub molar_volume: MolarVolume,
            /// The molar mixture translation `c = C/n`.
            pub translation: MolarVolume,
            /// Caveats.
            pub warnings: Vec<Warning>,
        }

        impl CalcResult for $name {
            const CALC_ID: &'static str = $id;
            const FIELDS: &'static [&'static str] = &[
                "z_factor",
                "ln_phi",
                "h_res",
                "s_res",
                "cp_res",
                "molar_volume",
                "translation",
                "warnings",
            ];

            fn warnings(&self) -> &[Warning] {
                &self.warnings
            }
        }
    };
}

volcor_phase_result!(SrkVolcorPhaseResult, "eos.srk_volcor_phase");
volcor_phase_result!(PrVolcorPhaseResult, "eos.pr_volcor_phase");

/// Result of `eos.cubic_component_constants`.
#[derive(Debug, Clone, PartialEq)]
pub struct CubicComponentConstantsResult {
    /// The attraction parameter `a`, in `Pa*m**6/mol**2`.
    pub a: f64,
    /// The covolume `b`.
    pub b: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CubicComponentConstantsResult {
    const CALC_ID: &'static str = "eos.cubic_component_constants";
    const FIELDS: &'static [&'static str] = &["a", "b", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_surface_tension_influence`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkSurfaceTensionInfluenceResult {
    /// The influence parameter in NeqSim's own unit.
    pub influence_parameter: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkSurfaceTensionInfluenceResult {
    const CALC_ID: &'static str = "eos.srk_surface_tension_influence";
    const FIELDS: &'static [&'static str] = &["influence_parameter", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bns_characterization`: the six slots in the class's fixed order.
#[derive(Debug, Clone, PartialEq)]
pub struct BnsCharacterizationResult {
    /// The number of slots: five, or six when helium is present.
    pub component_count: u32,
    /// The slot mole fractions; the hydrocarbon is the balance.
    pub x: Vec<f64>,
    /// Each slot's critical temperature.
    pub tc: Vec<ThermodynamicTemperature>,
    /// Each slot's critical pressure.
    pub pc: Vec<Pressure>,
    /// Each slot's molar mass.
    pub molar_mass: Vec<MolarMass>,
    /// Each slot's acentric factor; the hydrocarbon keeps the constructor's value.
    pub acentric_factor: Vec<f64>,
    /// Each slot's attraction Omega.
    pub omega_a: Vec<f64>,
    /// Each slot's covolume Omega.
    pub omega_b: Vec<f64>,
    /// Each slot's BNS volume shift.
    pub volume_shift: Vec<f64>,
    /// The constant term of each slot's ideal-gas heat capacity, J/(mol K).
    pub cp_a: Vec<f64>,
    /// The coefficient of `T`, J/(mol K**2).
    pub cp_b: Vec<f64>,
    /// The coefficient of `T**2`, J/(mol K**3).
    pub cp_c: Vec<f64>,
    /// The coefficient of `T**3`, J/(mol K**4).
    pub cp_d: Vec<f64>,
    /// The coefficient of `T**4`, J/(mol K**5).
    pub cp_e: Vec<f64>,
    /// The hydrocarbon fraction's specific gravity.
    pub hydrocarbon_sg: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BnsCharacterizationResult {
    const CALC_ID: &'static str = "eos.bns_characterization";
    const FIELDS: &'static [&'static str] = &[
        "component_count",
        "x",
        "tc",
        "pc",
        "molar_mass",
        "acentric_factor",
        "omega_a",
        "omega_b",
        "volume_shift",
        "cp_a",
        "cp_b",
        "cp_c",
        "cp_d",
        "cp_e",
        "hydrocarbon_sg",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The pressure-specified flashes `eos.th_flash`, `eos.ts_flash` and `eos.tu_flash`
/// share this shape: the pressure is the answer, the rest is the inner flash.
macro_rules! pressure_flash_result {
    ($name:ident, $id:literal) => {
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            /// The pressure that satisfies the property. This is the model's answer.
            pub pressure: Pressure,
            /// The vapour fraction at that pressure, or `None` for a single-phase feed.
            pub vapour_fraction: Option<f64>,
            /// Liquid-phase mole fractions at the answer.
            pub x: Vec<f64>,
            /// Vapour-phase mole fractions at the answer.
            pub y: Vec<f64>,
            /// `K_i = y_i / x_i` at the answer.
            pub k: Vec<f64>,
            /// Which phase the feed is in at the answer.
            pub phase: Phase,
            /// The liquid root of the cubic at the answer.
            pub z_liquid: f64,
            /// The vapour root.
            pub z_vapour: f64,
            /// Newton steps taken.
            pub iterations: u32,
            /// The relative property residual at the answer, signed.
            pub residual: f64,
            /// Caveats, deduplicated.
            pub warnings: Vec<Warning>,
        }

        impl CalcResult for $name {
            const CALC_ID: &'static str = $id;
            const FIELDS: &'static [&'static str] = &[
                "P",
                "vapour_fraction",
                "x",
                "y",
                "k",
                "phase",
                "z_liquid",
                "z_vapour",
                "iterations",
                "residual",
                "warnings",
            ];

            fn warnings(&self) -> &[Warning] {
                &self.warnings
            }
        }
    };
}

pressure_flash_result!(ThFlashResult, "eos.th_flash");
pressure_flash_result!(TsFlashResult, "eos.ts_flash");
pressure_flash_result!(TuFlashResult, "eos.tu_flash");

/// Result of `eos.pu_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct PuFlashResult {
    /// The temperature that satisfies the internal energy. This is the model's answer.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at that temperature, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Newton steps taken.
    pub iterations: u32,
    /// The relative internal-energy residual at the answer, signed.
    pub residual: f64,
    /// Caveats, deduplicated.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PuFlashResult {
    const CALC_ID: &'static str = "eos.pu_flash";
    const FIELDS: &'static [&'static str] = &[
        "T",
        "vapour_fraction",
        "x",
        "y",
        "k",
        "phase",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bubble_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct BubbleTemperatureResult {
    /// The bubble-point temperature.
    pub temperature: ThermodynamicTemperature,
    /// The composition of the vapour that first appears.
    pub incipient: Vec<f64>,
    /// K-values at the converged temperature.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the converged state.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components at the answer.
    pub min_t_over_tc: f64,
    /// Temperature updates taken.
    pub iterations: u32,
    /// `|sum_i x_i K_i - 1|` at the last completed step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BubbleTemperatureResult {
    const CALC_ID: &'static str = "eos.bubble_temperature";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "incipient",
        "k",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bubble_temperature_no_der`.
#[derive(Debug, Clone, PartialEq)]
pub struct BubbleTemperatureNoDerResult {
    /// The bubble-point temperature.
    pub temperature: ThermodynamicTemperature,
    /// The composition of the vapour that first appears.
    pub incipient: Vec<f64>,
    /// K-values at the converged temperature.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the converged state.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components at the answer.
    pub min_t_over_tc: f64,
    /// The class's own supercritical flag.
    pub supercritical: bool,
    /// Temperature updates taken.
    pub iterations: u32,
    /// `|sum_i x_i K_i - 1|` at the last completed step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BubbleTemperatureNoDerResult {
    const CALC_ID: &'static str = "eos.bubble_temperature_no_der";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "incipient",
        "k",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "supercritical",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.dew_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct DewTemperatureResult {
    /// The dew-point temperature.
    pub temperature: ThermodynamicTemperature,
    /// The composition of the liquid that first appears.
    pub incipient: Vec<f64>,
    /// K-values at the converged temperature.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the converged state.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components at the answer.
    pub min_t_over_tc: f64,
    /// Temperature updates taken.
    pub iterations: u32,
    /// `|sum_i x_i / K_i - 1|` at the last completed step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for DewTemperatureResult {
    const CALC_ID: &'static str = "eos.dew_temperature";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "incipient",
        "k",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.dew_temperature_der`.
#[derive(Debug, Clone, PartialEq)]
pub struct DewTemperatureDerResult {
    /// The dew-point temperature.
    pub temperature: ThermodynamicTemperature,
    /// The composition of the liquid that first appears.
    pub incipient: Vec<f64>,
    /// K-values at the converged temperature.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the converged state.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components at the answer.
    pub min_t_over_tc: f64,
    /// The class's own supercritical flag.
    pub supercritical: bool,
    /// Temperature updates taken.
    pub iterations: u32,
    /// `|sum_i x_i / K_i - 1|` at the last completed step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for DewTemperatureDerResult {
    const CALC_ID: &'static str = "eos.dew_temperature_der";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "incipient",
        "k",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "supercritical",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pt_phase_envelope`.
#[derive(Debug, Clone, PartialEq)]
pub struct PtPhaseEnvelopeResult {
    /// The dew-point temperatures along the envelope.
    pub dew_temperature: Vec<f64>,
    /// The dew-point pressures, parallel to `dew_temperature`.
    pub dew_pressure: Vec<f64>,
    /// The bubble-point temperatures along the envelope.
    pub bubble_temperature: Vec<f64>,
    /// The bubble-point pressures, parallel to `bubble_temperature`.
    pub bubble_pressure: Vec<f64>,
    /// The temperature at the cricondenbar.
    pub cricondenbar_temperature: ThermodynamicTemperature,
    /// The cricondenbar pressure.
    pub cricondenbar_pressure: Pressure,
    /// The cricondentherm temperature.
    pub cricondentherm_temperature: ThermodynamicTemperature,
    /// The pressure at the cricondentherm.
    pub cricondentherm_pressure: Pressure,
    /// The critical temperature.
    pub critical_temperature: ThermodynamicTemperature,
    /// The critical pressure.
    pub critical_pressure: Pressure,
    /// The number of continuation points traced.
    pub iterations: u32,
    /// The temperature gap between the two branches' endpoints, in kelvin.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PtPhaseEnvelopeResult {
    const CALC_ID: &'static str = "eos.pt_phase_envelope";
    const FIELDS: &'static [&'static str] = &[
        "dew_temperature",
        "dew_pressure",
        "bubble_temperature",
        "bubble_pressure",
        "cricondenbar_temperature",
        "cricondenbar_pressure",
        "cricondentherm_temperature",
        "cricondentherm_pressure",
        "critical_temperature",
        "critical_pressure",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pt_phase_envelope_grid`.
#[derive(Debug, Clone, PartialEq)]
pub struct PtPhaseEnvelopeGridResult {
    /// The pressure at each refined boundary transition, in bar-order ascent.
    pub boundary_pressure: Vec<f64>,
    /// The temperature at each refined boundary transition, in kelvin.
    pub boundary_temperature: Vec<f64>,
    /// The vapour fraction at each refined boundary transition.
    pub boundary_vapour_fraction: Vec<f64>,
    /// The highest boundary pressure; NaN where the grid found no transition.
    pub cricondenbar_pressure: Pressure,
    /// The highest boundary temperature; NaN where the grid found no transition.
    pub cricondentherm_temperature: ThermodynamicTemperature,
    /// TP flashes evaluated, including the failures the class swallows.
    pub flash_evaluations: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PtPhaseEnvelopeGridResult {
    const CALC_ID: &'static str = "eos.pt_phase_envelope_grid";
    const FIELDS: &'static [&'static str] = &[
        "boundary_pressure",
        "boundary_temperature",
        "boundary_vapour_fraction",
        "cricondenbar_pressure",
        "cricondentherm_temperature",
        "flash_evaluations",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.vu_flash_single_comp`.
#[derive(Debug, Clone, PartialEq)]
pub struct VuFlashSingleCompResult {
    /// The saturation temperature at the pressure asked for - the state's temperature.
    pub t: ThermodynamicTemperature,
    /// The vapour fraction, from the lever rule on the two saturated internal energies.
    pub vapour_fraction: f64,
    /// The molar volume the split implies.
    pub v: MolarVolume,
    /// Always `two_phase`; the other values are reachable only as a refusal's diagnosis.
    pub phase: Phase,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for VuFlashSingleCompResult {
    const CALC_ID: &'static str = "eos.vu_flash_single_comp";
    const FIELDS: &'static [&'static str] = &["T", "vapour_fraction", "V", "phase", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.vs_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct VsFlashResult {
    /// The pressure that satisfies the volume and entropy.
    pub pressure: Pressure,
    /// The temperature that satisfies the volume and entropy.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at the answer, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Newton steps taken.
    pub iterations: u32,
    /// The larger of the relative volume and entropy residuals at the answer.
    pub residual: f64,
    /// Caveats, deduplicated.
    pub warnings: Vec<Warning>,
}

impl CalcResult for VsFlashResult {
    const CALC_ID: &'static str = "eos.vs_flash";
    const FIELDS: &'static [&'static str] = &[
        "P",
        "T",
        "vapour_fraction",
        "x",
        "y",
        "k",
        "phase",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

pub struct VhFlashResult {
    /// The pressure that satisfies the volume and enthalpy.
    pub pressure: Pressure,
    /// The temperature that satisfies the volume and enthalpy.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at the answer, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Newton steps taken.
    pub iterations: u32,
    /// The larger of the relative volume and enthalpy residuals at the answer.
    pub residual: f64,
    /// Caveats, deduplicated.
    pub warnings: Vec<Warning>,
}

impl CalcResult for VhFlashResult {
    const CALC_ID: &'static str = "eos.vh_flash";
    const FIELDS: &'static [&'static str] = &[
        "P",
        "T",
        "vapour_fraction",
        "x",
        "y",
        "k",
        "phase",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.vh_flash_qfunc`.
#[derive(Debug, Clone, PartialEq)]
pub struct VhFlashQfuncResult {
    /// The pressure that closes the volume and enthalpy.
    pub pressure: Pressure,
    /// The temperature that closes the volume and enthalpy.
    pub temperature: ThermodynamicTemperature,
    /// `|V - Vspec| / Vspec` at the answer.
    pub residual_v: f64,
    /// `|H - Hspec| / max(|Hspec|, 1 mol)` at the answer.
    pub residual_h: f64,
    /// Caveats, deduplicated.
    pub warnings: Vec<Warning>,
}

impl CalcResult for VhFlashQfuncResult {
    const CALC_ID: &'static str = "eos.vh_flash_qfunc";
    const FIELDS: &'static [&'static str] = &["P", "T", "residual_V", "residual_H", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pvf_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct PvfFlashResult {
    /// The temperature at which the feed's vapour fraction is the one asked for.
    pub t: ThermodynamicTemperature,
    /// The vapour fraction at the answer, as the iteration measured it.
    pub vapour_fraction: f64,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Illinois steps taken.
    pub iterations: u32,
    /// `|beta(T) - beta_spec|` at the answer.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PvfFlashResult {
    const CALC_ID: &'static str = "eos.pvf_flash";
    const FIELDS: &'static [&'static str] = &[
        "T",
        "vapour_fraction",
        "phase",
        "x",
        "y",
        "k",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pv_reflux_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct PvRefluxFlashResult {
    /// The temperature at which the phase ratio is the one asked for.
    pub t: ThermodynamicTemperature,
    /// The vapour fraction at the answer, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Secant steps taken.
    pub iterations: u32,
    /// `|reflux_ratio(T) - reflux_spec|` at the answer.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PvRefluxFlashResult {
    const CALC_ID: &'static str = "eos.pv_reflux_flash";
    const FIELDS: &'static [&'static str] = &[
        "T",
        "vapour_fraction",
        "phase",
        "x",
        "y",
        "k",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.tv_fraction_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct TvFractionFlashResult {
    /// The pressure at which the volume fraction is the one asked for.
    pub pressure: Pressure,
    /// The temperature the flash was taken at, echoed.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at the answer, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// The gas phase's volume share at the answer.
    pub volume_fraction: f64,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Newton steps taken.
    pub iterations: u32,
    /// `|volume_fraction(P) - fraction|` at the answer.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TvFractionFlashResult {
    const CALC_ID: &'static str = "eos.tv_fraction_flash";
    const FIELDS: &'static [&'static str] = &[
        "P",
        "T",
        "vapour_fraction",
        "volume_fraction",
        "phase",
        "x",
        "y",
        "k",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.vu_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct VuFlashResult {
    /// The pressure that satisfies the volume and internal energy.
    pub pressure: Pressure,
    /// The temperature that satisfies the volume and internal energy.
    pub temperature: ThermodynamicTemperature,
    /// The vapour fraction at the answer, or `None` for a single-phase feed.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions at the answer.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions at the answer.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i` at the answer.
    pub k: Vec<f64>,
    /// Which phase the feed is in at the answer.
    pub phase: Phase,
    /// The liquid root of the cubic at the answer.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// Newton steps taken.
    pub iterations: u32,
    /// The larger of the relative volume and internal-energy residuals at the answer.
    pub residual: f64,
    /// Caveats, deduplicated.
    pub warnings: Vec<Warning>,
}

impl CalcResult for VuFlashResult {
    const CALC_ID: &'static str = "eos.vu_flash";
    const FIELDS: &'static [&'static str] = &[
        "P",
        "T",
        "vapour_fraction",
        "x",
        "y",
        "k",
        "phase",
        "z_liquid",
        "z_vapour",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Whether a feed is stable as a single phase.
///
/// Two values rather than a boolean because the *asymmetry* between them is the
/// point: [`Self::Unstable`] is a proof - a trial reached a stationary point below
/// the tangent plane, so a single phase is not the Gibbs minimum - while
/// [`Self::Stable`] is the absence of one, from two trials that were placed by a
/// gas-liquid correlation. A caller who reads `stable` as "no split exists" has read
/// it wrong, and a bare `true` invites exactly that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StabilityVerdict {
    /// Neither trial found a stationary point below the tangent plane.
    Stable,
    /// At least one trial did. A single phase is not the Gibbs minimum here.
    Unstable,
}

impl StabilityVerdict {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Unstable => "unstable",
        }
    }
}

/// Result of `eos.stability_test`.
///
/// # Why `tm` and `w` are fixed-length vectors rather than "one per phase found"
///
/// Two trials are run, always, so both are length two in a fixed order - the
/// vapour-like trial first. A trial that converges to the feed itself still has a
/// tangent-plane distance, and it is that near-zero number which is the evidence it
/// was trivial; reporting only the trials that found something would make the
/// vector's *index* mean something different on every state.
#[derive(Debug, Clone, PartialEq)]
pub struct StabilityTestResult {
    /// Whether the feed is stable as a single phase.
    pub verdict: StabilityVerdict,
    /// The tangent-plane distance at each trial's stationary point, vapour-like
    /// trial first. Negative means that trial lies below the tangent plane.
    pub tm: Vec<f64>,
    /// The stationary-point composition of each trial, in the same order.
    pub w: Vec<Vec<f64>>,
    /// Iterations each trial took, in the same order.
    pub iterations: Vec<u32>,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for StabilityTestResult {
    const CALC_ID: &'static str = "eos.stability_test";
    const FIELDS: &'static [&'static str] = &[
        "verdict",
        "tm",
        "w",
        "iterations",
        "min_t_over_tc",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Which construct decided the phase count.
///
/// A boolean would say a phase was added; this names the seeding that added a phase which
/// survived the merge, which is the distinction between "this model is [`crate::pt_flash`]"
/// and "this model found a phase by a named mechanism".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TpMultiflashSeed {
    /// The two-phase flash's own split survived: no seeding added a phase that was kept.
    TwoPhaseFlash,
    /// The basic `stabilityAnalysis` added the phase.
    StabilitySeeded,
    /// `stabilityAnalysisEnhanced` added the phase.
    EnhancedSeeded,
    /// `seedAdditionalPhaseFromFeed` added the gas.
    GasSeeded,
    /// `seedHydrocarbonLiquidFromFeed` added the oil.
    OilSeeded,
    /// The inline aqueous seed added the phase.
    AqueousSeeded,
}

impl TpMultiflashSeed {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TwoPhaseFlash => "two_phase_flash",
            Self::StabilitySeeded => "stability_seeded",
            Self::EnhancedSeeded => "enhanced_seeded",
            Self::GasSeeded => "gas_seeded",
            Self::OilSeeded => "oil_seeded",
            Self::AqueousSeeded => "aqueous_seeded",
        }
    }
}

/// Result of `eos.tp_multiflash`.
///
/// The phases are reported in the order the solve kept them, and **no order is promised**:
/// upstream orders its phases by density at the end of the flash, and this does not, so a
/// caller matching phase *k* across two implementations is matching nothing. `z_factor` is
/// what identifies a phase physically - two phases on the same side of the cubic differ in
/// composition and in the root they sit on, and the root is the compressibility.
#[derive(Debug, Clone, PartialEq)]
pub struct TpMultiflashResult {
    /// How many phases the feed splits into: 1, 2 or 3.
    pub phase_count: u32,
    /// The mole fraction of the feed in each phase, summing to one.
    pub phase_fractions: Vec<f64>,
    /// The composition of each phase, one vector per phase, each summing to one.
    pub x: Vec<Vec<f64>>,
    /// The root of the cubic each phase sits on, as the compressibility `Z = PV/RT`.
    ///
    /// This is what tells two liquid phases apart: they share the lower root's *branch* and
    /// differ in composition, and a `CO2`-rich liquid at `Z` of 0.02 beside a hydrocarbon
    /// liquid at 0.13 is two phases where a type alone would say one.
    pub z_factor: Vec<f64>,
    /// `ln phi_i` in each phase, one vector per phase.
    ///
    /// Empty for a phase whose composition the cubic cannot evaluate, which the merge can
    /// leave behind; `z_factor` carries `NaN` there for the same reason.
    pub ln_phi: Vec<Vec<f64>>,
    /// Whether the tangent-plane trial added a phase.
    pub seeded: TpMultiflashSeed,
    /// The tangent-plane distance at each trial's stationary point, in the order
    /// [`crate::stability_test`] reports them.
    pub tm: Vec<f64>,
    /// Fraction-solve steps taken.
    pub iterations: u32,
    /// The norm of the last fraction correction.
    pub residual: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TpMultiflashResult {
    const CALC_ID: &'static str = "eos.tp_multiflash";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "phase_fractions",
        "x",
        "z_factor",
        "ln_phi",
        "seeded",
        "tm",
        "iterations",
        "residual",
        "min_t_over_tc",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.capillary_dew_point`.
///
/// [`DewTemperatureResult`] with one field more, which is the whole of the difference: the
/// Young-Laplace pressure across the curved interface, reported because it is the one quantity
/// this model has that the flat one does not, and because `2 sigma cos(theta)/r` is arithmetic
/// a reader should be able to check without re-deriving the K-value shift.
#[derive(Debug, Clone, PartialEq)]
pub struct CapillaryDewPointResult {
    /// The dew-point temperature.
    pub temperature: ThermodynamicTemperature,
    /// The composition of the liquid that first appears.
    pub incipient: Vec<f64>,
    /// K-values at the converged temperature, **with the Kelvin shift applied**.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the converged state.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The Young-Laplace pressure across the interface, `2 sigma cos(theta) / r`.
    pub capillary_pressure: Pressure,
    /// The smallest `T / Tc_i` over the components at the answer.
    pub min_t_over_tc: f64,
    /// Temperature updates taken.
    pub iterations: u32,
    /// `|sum_i y_i / K_i - 1|` at the last completed step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CapillaryDewPointResult {
    const CALC_ID: &'static str = "eos.capillary_dew_point";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "incipient",
        "k",
        "z_liquid",
        "z_vapour",
        "capillary_pressure",
        "min_t_over_tc",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bubble_pressure`.
///
/// Deliberately sharing a shape with [`DewPressureResult`] rather than one type
/// with a switch: the two differ in *which* composition is the input, and a shared
/// field would have to be named after neither.
#[derive(Debug, Clone, PartialEq)]
pub struct BubblePressureResult {
    /// The bubble-point pressure.
    pub pressure: Pressure,
    /// The composition of the vapour that first appears.
    pub incipient: Vec<f64>,
    /// K-values at the converged pressure.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the converged state.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// Pressure updates taken.
    pub iterations: u32,
    /// `|sum_i x_i K_i - 1|` at the last completed step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BubblePressureResult {
    const CALC_ID: &'static str = "eos.bubble_pressure";
    const FIELDS: &'static [&'static str] = &[
        "pressure",
        "incipient",
        "k",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bubble_pressure_der`.
#[derive(Debug, Clone, PartialEq)]
pub struct BubblePressureDerResult {
    /// The bubble-point pressure.
    pub pressure: Pressure,
    /// The composition of the vapour that first appears.
    pub incipient: Vec<f64>,
    /// K-values at the converged pressure.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the converged state.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// The class's own supercritical flag: the state it returned is not a bubble point.
    pub supercritical: bool,
    /// Pressure updates taken.
    pub iterations: u32,
    /// `|sum_i x_i K_i - 1|` at the last completed step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BubblePressureDerResult {
    const CALC_ID: &'static str = "eos.bubble_pressure_der";
    const FIELDS: &'static [&'static str] = &[
        "pressure",
        "incipient",
        "k",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "supercritical",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.dew_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct DewPressureResult {
    /// The dew-point pressure.
    pub pressure: Pressure,
    /// The composition of the liquid that first appears.
    pub incipient: Vec<f64>,
    /// K-values at the converged pressure.
    pub k: Vec<f64>,
    /// The liquid root of the cubic at the converged state.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// Pressure updates taken.
    pub iterations: u32,
    /// `|sum_i y_i / K_i - 1|` at the last completed step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for DewPressureResult {
    const CALC_ID: &'static str = "eos.dew_pressure";
    const FIELDS: &'static [&'static str] = &[
        "pressure",
        "incipient",
        "k",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.cricondenbar_refinement`.
#[derive(Debug, Clone, PartialEq)]
pub struct CricondenbarRefinementResult {
    /// The refined temperature at the pressure maximum.
    pub temperature: ThermodynamicTemperature,
    /// The refined pressure maximum.
    pub pressure: Pressure,
    /// The liquid composition at the refined state.
    pub liquid_composition: Vec<f64>,
    /// The vapour composition at the refined state.
    pub vapour_composition: Vec<f64>,
    /// K-values at the refined state.
    pub k: Vec<f64>,
    /// The vapour fraction the corrector settled on.
    pub vapour_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CricondenbarRefinementResult {
    const CALC_ID: &'static str = "eos.cricondenbar_refinement";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "pressure",
        "liquid_composition",
        "vapour_composition",
        "k",
        "vapour_fraction",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.cricondentherm_refinement`.
#[derive(Debug, Clone, PartialEq)]
pub struct CricondenthermRefinementResult {
    /// The refined temperature maximum.
    pub temperature: ThermodynamicTemperature,
    /// The pressure at the temperature maximum.
    pub pressure: Pressure,
    /// The liquid composition at the refined state.
    pub liquid_composition: Vec<f64>,
    /// The vapour composition at the refined state.
    pub vapour_composition: Vec<f64>,
    /// K-values at the refined state.
    pub k: Vec<f64>,
    /// The vapour fraction the corrector settled on.
    pub vapour_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CricondenthermRefinementResult {
    const CALC_ID: &'static str = "eos.cricondentherm_refinement";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "pressure",
        "liquid_composition",
        "vapour_composition",
        "k",
        "vapour_fraction",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hc_dew_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct HcDewPressureResult {
    /// The dew-point pressure, or the restored initial pressure when `supercritical`.
    pub pressure: Pressure,
    /// The oil composition; the feed's when `supercritical`.
    pub liquid_composition: Vec<f64>,
    /// The gas composition; the feed's when `supercritical`.
    pub vapour_composition: Vec<f64>,
    /// K-values at the returned state; the failed run's when `supercritical`.
    pub k: Vec<f64>,
    /// The class's own `setSuperCritical` flag.
    pub supercritical: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HcDewPressureResult {
    const CALC_ID: &'static str = "eos.hc_dew_pressure";
    const FIELDS: &'static [&'static str] = &[
        "pressure",
        "liquid_composition",
        "vapour_composition",
        "k",
        "supercritical",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Whether the guideline's Henry constant was evaluated inside the gas's fitted range.
///
/// A returned number rather than a refusal: the equation is defined over the whole of
/// liquid water and the guideline's own extrapolating entry point exists for the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HenryStatus {
    /// The temperature is inside the range the gas's row was fitted over.
    WithinFittedRange,
    /// The equation is defined, but the temperature is outside the row's fitted range.
    GuidelineExtrapolation,
}

impl HenryStatus {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WithinFittedRange => "within_fitted_range",
            Self::GuidelineExtrapolation => "guideline_extrapolation",
        }
    }
}

/// Result of `eos.iapws_henry_law`.
///
/// The standard state is limiting `f/x` at pure-water saturation, so `henry` is a pressure
/// per mole fraction and is large for a sparingly soluble gas. The derivative comes from
/// the guideline's own logarithmic expression rather than from differencing the constant,
/// so a caller differentiating `ln_henry` takes it rather than recomputing one.
#[derive(Debug, Clone, PartialEq)]
pub struct IapwsHenryLawResult {
    /// `kH`, the Henry constant in pascals.
    pub henry: Pressure,
    /// `ln kH`.
    pub ln_henry: f64,
    /// `d(ln kH)/dT`, in `1/K`.
    pub d_ln_henry_d_t: f64,
    /// Whether the temperature is inside the row's fitted range.
    pub status: HenryStatus,
    /// The row's reported root-mean-square residual in `ln kH`.
    pub rms_log_residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for IapwsHenryLawResult {
    const CALC_ID: &'static str = "eos.iapws_henry_law";
    const FIELDS: &'static [&'static str] = &[
        "henry",
        "ln_henry",
        "d_ln_henry_d_t",
        "status",
        "rms_log_residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hybrid_eos_ge_flash`.
///
/// The three roles are **fixed before the fractions are solved** - gas, oil and a GE aqueous
/// phase - so the order of every vector here is the model's and not the answer's, and no
/// `role` output is needed to say which phase is which.
#[derive(Debug, Clone, PartialEq)]
pub struct HybridEosGeFlashResult {
    /// The mole fraction of the feed in each role, in `[gas, oil, aqueous]` order.
    pub phase_fractions: Vec<f64>,
    /// The composition of each role, one vector per role, each summing to one.
    pub x: Vec<Vec<f64>>,
    /// `ln phi_i` in each role, one vector per role.
    pub ln_phi: Vec<Vec<f64>>,
    /// Fraction-solve steps taken.
    pub iterations: u32,
    /// The larger of the last step's norm and the last gradient's, which is the solver's own
    /// convergence measure and not the acceptance contract's.
    pub residual: f64,
    /// The worst `|z_i - sum_k beta_k x_ik|`, which the contract holds to `1e-7`.
    pub max_material_balance_residual: f64,
    /// The worst `|ln(x_i phi_i P)|` spread over the phases that are there, which the contract
    /// holds to `1e-5`. Ions and empty components take no part.
    pub max_log_fugacity_residual: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HybridEosGeFlashResult {
    const CALC_ID: &'static str = "eos.hybrid_eos_ge_flash";
    const FIELDS: &'static [&'static str] = &[
        "phase_fractions",
        "x",
        "ln_phi",
        "iterations",
        "residual",
        "max_material_balance_residual",
        "max_log_fugacity_residual",
        "min_t_over_tc",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ideal_gas_cp`.
///
/// Reports the polynomial's own dimensionless value as well as the dimensioned heat
/// capacity, because the dimensionless form is what a reader checking the arithmetic
/// by hand computes first - and because the multiplication by `R` is then visible as
/// the single step it is, rather than folded into the answer.
#[derive(Debug, Clone, PartialEq)]
pub struct IdealGasCpResult {
    /// The ideal-gas heat capacity. Carries `OutOfValidRange` when it is not
    /// positive, which means the polynomial has been evaluated outside its range.
    pub cp: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// Result of `eos.molar_enthalpy_entropy`.
///
/// Reports the ideal-gas and departure parts separately as well as their sum, because
/// the split is what a caller checking the answer needs: `h_ideal` carries the datum,
/// `h_departure` carries the equation of state, and a single total hides which of the
/// two a disagreement came from.
#[derive(Debug, Clone, PartialEq)]
pub struct MolarEnthalpyEntropyResult {
    /// The molar enthalpy, `h_ideal + h_departure`.
    pub h: MolarEnergy,
    /// The molar entropy, `s_ideal + s_departure`.
    pub s: MolarHeatCapacity,
    /// The ideal-gas part of the enthalpy - the reference values and the integrals.
    pub h_ideal: MolarEnergy,
    /// The ideal-gas part of the entropy.
    pub s_ideal: MolarHeatCapacity,
    /// The residual enthalpy, `R*T*h_dep_rt`.
    pub h_departure: MolarEnergy,
    /// The residual entropy, `R*s_dep_r`. Does **not** include the entropy of mixing.
    pub s_departure: MolarHeatCapacity,
    /// The composition-weighted average of the components' `psi`.
    pub psi_bar: f64,
    /// The molar heat capacity at constant pressure, `cp_ideal + cp_departure`.
    ///
    /// The derivative the isentropic and isenthalpic flashes step on: theirs is
    /// `dS/dT = cp/T`, in the entropy's case, and `dH/d(1/T) = -T**2*cp` in the
    /// enthalpy's.
    pub cp: MolarHeatCapacity,
    /// The ideal-gas part of the heat capacity - the polynomial, evaluated at `T`.
    pub cp_ideal: MolarHeatCapacity,
    /// The residual heat capacity, `R*cp_dep_r`.
    pub cp_departure: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MolarEnthalpyEntropyResult {
    const CALC_ID: &'static str = "eos.molar_enthalpy_entropy";
    const FIELDS: &'static [&'static str] = &[
        "h",
        "s",
        "h_ideal",
        "s_ideal",
        "h_departure",
        "s_departure",
        "psi_bar",
        "cp",
        "cp_ideal",
        "cp_departure",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl CalcResult for IdealGasCpResult {
    const CALC_ID: &'static str = "eos.ideal_gas_cp";
    const FIELDS: &'static [&'static str] = &["cp", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl CalcResult for PrMolarVolumeResult {
    const CALC_ID: &'static str = "eos.pr_molar_volume";
    const FIELDS: &'static [&'static str] = &["v", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr_mass_density`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrMassDensityResult {
    /// Mass density.
    pub rho: MassDensity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrMassDensityResult {
    const CALC_ID: &'static str = "eos.pr_mass_density";
    const FIELDS: &'static [&'static str] = &["rho", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl CalcResult for Vdw1fMixBinaryResult {
    const CALC_ID: &'static str = "eos.vdw1f_mix_binary";
    const FIELDS: &'static [&'static str] = &["a_mix", "b_mix", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.rachford_rice_binary`.
#[derive(Debug, Clone, PartialEq)]
pub struct RachfordRiceBinaryResult {
    /// The vapour fraction that solves the Rachford-Rice equation. Outside `[0, 1]`
    /// the feed is single phase and this is the tangent-plane value rather than a
    /// phase split; the result carries `OutOfValidRange` when so.
    pub vapour_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// Result of `eos.rachford_rice`.
#[derive(Debug, Clone, PartialEq)]
pub struct RachfordRiceResult {
    /// The root of the Rachford-Rice equation, returned as the equation gives it:
    /// outside `[0, 1]` it is the negative flash rather than a phase split, and the
    /// caller decides what that means. A feed whose K-values do not straddle one has
    /// no root, and comes back as NeqSim's `1e-12` clamp at the end it lies towards.
    pub vapour_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for RachfordRiceResult {
    const CALC_ID: &'static str = "eos.rachford_rice";
    const FIELDS: &'static [&'static str] = &["vapour_fraction", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl CalcResult for RachfordRiceBinaryResult {
    const CALC_ID: &'static str = "eos.rachford_rice_binary";
    const FIELDS: &'static [&'static str] = &["vapour_fraction", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl CalcResult for PrDepartureResult {
    const CALC_ID: &'static str = "eos.pr_departure";
    const FIELDS: &'static [&'static str] =
        &["ln_phi", "h_dep_rt", "s_dep_r", "cp_dep_r", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl CalcResult for PrZFactorResult {
    const CALC_ID: &'static str = "eos.pr_z_factor";
    const FIELDS: &'static [&'static str] = &[
        "z_min",
        "z_max",
        "root_structure",
        "iterations",
        "converged",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_kappa`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkKappaResult {
    /// The Soave-Redlich-Kwong alpha-function coefficient. Dimensionless.
    pub kappa: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkKappaResult {
    const CALC_ID: &'static str = "eos.srk_kappa";
    const FIELDS: &'static [&'static str] = &["kappa", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr_peneloux_shift`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrPenelouxShiftResult {
    /// The Peneloux volume-translation parameter.
    pub c: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrPenelouxShiftResult {
    const CALC_ID: &'static str = "eos.pr_peneloux_shift";
    const FIELDS: &'static [&'static str] = &["c", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_peneloux_shift`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkPenelouxShiftResult {
    /// The Peneloux volume-translation parameter.
    pub c: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkPenelouxShiftResult {
    const CALC_ID: &'static str = "eos.srk_peneloux_shift";
    const FIELDS: &'static [&'static str] = &["c", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.heat_of_vaporization`.
#[derive(Debug, Clone, PartialEq)]
pub struct HeatOfVaporizationResult {
    /// The pure-component heat of vaporisation.
    pub hov: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HeatOfVaporizationResult {
    const CALC_ID: &'static str = "eos.heat_of_vaporization";
    const FIELDS: &'static [&'static str] = &["hov", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pure_component_heat_of_vaporization`.
#[derive(Debug, Clone, PartialEq)]
pub struct PureComponentHeatOfVaporizationResult {
    /// The pure-component heat of vaporisation.
    pub hov: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PureComponentHeatOfVaporizationResult {
    const CALC_ID: &'static str = "eos.pure_component_heat_of_vaporization";
    const FIELDS: &'static [&'static str] = &["hov", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.liquid_heat_capacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct LiquidHeatCapacityResult {
    /// The pure-component liquid heat capacity.
    pub cp: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LiquidHeatCapacityResult {
    const CALC_ID: &'static str = "eos.liquid_heat_capacity";
    const FIELDS: &'static [&'static str] = &["cp", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.antoine_vapor_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct AntoineVaporPressureResult {
    /// The pure-component vapour pressure.
    pub p_sat: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AntoineVaporPressureResult {
    const CALC_ID: &'static str = "eos.antoine_vapor_pressure";
    const FIELDS: &'static [&'static str] = &["p_sat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.rackett_molar_volume`.
#[derive(Debug, Clone, PartialEq)]
pub struct RackettMolarVolumeResult {
    /// The saturated liquid molar volume.
    pub v: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for RackettMolarVolumeResult {
    const CALC_ID: &'static str = "eos.rackett_molar_volume";
    const FIELDS: &'static [&'static str] = &["v", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.costald_molar_volume`.
#[derive(Debug, Clone, PartialEq)]
pub struct CostaldMolarVolumeResult {
    /// The saturated liquid molar volume.
    pub v: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CostaldMolarVolumeResult {
    const CALC_ID: &'static str = "eos.costald_molar_volume";
    const FIELDS: &'static [&'static str] = &["v", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.chung_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChungViscosityResult {
    /// The gas dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ChungViscosityResult {
    const CALC_ID: &'static str = "eos.chung_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.kta_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct KtaViscosityResult {
    /// The helium dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for KtaViscosityResult {
    const CALC_ID: &'static str = "eos.kta_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.kta_mod_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct KtaModViscosityResult {
    /// The helium dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for KtaModViscosityResult {
    const CALC_ID: &'static str = "eos.kta_mod_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.letsou_stiel_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct LetsouStielViscosityResult {
    /// The saturated-liquid viscosity estimate.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LetsouStielViscosityResult {
    const CALC_ID: &'static str = "eos.letsou_stiel_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.muzny_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct MuznyViscosityResult {
    /// The hydrogen dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MuznyViscosityResult {
    const CALC_ID: &'static str = "eos.muzny_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.muzny_mod_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct MuznyModViscosityResult {
    /// The corrected hydrogen dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MuznyModViscosityResult {
    const CALC_ID: &'static str = "eos.muzny_mod_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2ViscosityResult {
    /// The pure-CO2 background dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2ViscosityResult {
    const CALC_ID: &'static str = "eos.co2_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.methane_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct MethaneViscosityResult {
    /// The corrected methane dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MethaneViscosityResult {
    const CALC_ID: &'static str = "eos.methane_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.lbc_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct LbcViscosityResult {
    /// The liquid dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LbcViscosityResult {
    const CALC_ID: &'static str = "eos.lbc_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bns_lbc_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct BnsLbcViscosityResult {
    /// The BNS phase dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BnsLbcViscosityResult {
    const CALC_ID: &'static str = "eos.bns_lbc_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pfct_mod86_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct PfctMod86ViscosityResult {
    /// The liquid dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PfctMod86ViscosityResult {
    const CALC_ID: &'static str = "eos.pfct_mod86_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineViscosityResult {
    /// The aqueous amine dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineViscosityResult {
    const CALC_ID: &'static str = "eos.amine_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_system`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineSystemResult {
    /// The built system's temperature.
    pub temperature: ThermodynamicTemperature,
    /// The built system's pressure.
    pub pressure: Pressure,
    /// The slate the class hands its electrolyte-CPA system, in `addComponent` order.
    pub components: Vec<String>,
    /// Each component's added amount, in moles.
    pub component_moles: Vec<AmountOfSubstance>,
    /// The sum of `component_moles`.
    pub total_moles: AmountOfSubstance,
    /// The amine mole fraction the concentration setter stored.
    pub amine_mol_fraction: f64,
    /// The water mole fraction the concentration setter stored.
    pub water_mol_fraction: f64,
    /// The water amount `createSystem` adds, with its 0.7 fallback.
    pub effective_water_mol_fraction: f64,
    /// The CO2 amount the loading setter computed.
    pub co2_mol_fraction: f64,
    /// The H2S amount the loading setter computed.
    pub h2s_mol_fraction: f64,
    /// The piperazine mole fraction the concentration setter computed.
    pub piperazine_mol_fraction: f64,
    /// The mass fraction the heat calculator holds.
    pub heat_amine_mass_fraction: f64,
    /// The loading the heat calculator holds.
    pub heat_co2_loading: f64,
    /// The hardcoded amine molar mass.
    pub amine_molar_mass: MolarMass,
    /// Whether the H2S loading is positive.
    pub has_h2s: bool,
    /// The amine type the Kent-Eisenberg call uses.
    pub ke_amine_type: KentEisenbergAmineType,
    /// The equilibrium CO2 partial pressure, absent where the class's call throws.
    pub co2_partial_pressure: Option<Pressure>,
    /// The differential CO2 heat of absorption.
    pub heat_of_absorption_co2: MolarEnergy,
    /// The H2S heat of absorption.
    pub heat_of_absorption_h2s: MolarEnergy,
    /// The integral heat released up to the loading.
    pub total_heat_released: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineSystemResult {
    const CALC_ID: &'static str = "eos.amine_system";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "pressure",
        "components",
        "component_moles",
        "total_moles",
        "amine_mol_fraction",
        "water_mol_fraction",
        "effective_water_mol_fraction",
        "co2_mol_fraction",
        "h2s_mol_fraction",
        "piperazine_mol_fraction",
        "heat_amine_mass_fraction",
        "heat_co2_loading",
        "amine_molar_mass",
        "has_h2s",
        "ke_amine_type",
        "co2_partial_pressure",
        "heat_of_absorption_co2",
        "heat_of_absorption_h2s",
        "total_heat_released",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.chung_dense_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChungDenseConductivityResult {
    /// The dense-fluid thermal conductivity.
    pub k: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ChungDenseConductivityResult {
    const CALC_ID: &'static str = "eos.chung_dense_conductivity";
    const FIELDS: &'static [&'static str] = &["k", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2ConductivityResult {
    /// The pure-CO2 thermal conductivity.
    pub k: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2ConductivityResult {
    const CALC_ID: &'static str = "eos.co2_conductivity";
    const FIELDS: &'static [&'static str] = &["k", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.water_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterConductivityResult {
    /// The water or steam thermal conductivity.
    pub k: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaterConductivityResult {
    const CALC_ID: &'static str = "eos.water_conductivity";
    const FIELDS: &'static [&'static str] = &["k", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydrogen_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrogenConductivityResult {
    /// The normal-hydrogen thermal conductivity.
    pub k: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrogenConductivityResult {
    const CALC_ID: &'static str = "eos.hydrogen_conductivity";
    const FIELDS: &'static [&'static str] = &["k", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.corresponding_states_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct CorrespondingStatesDiffusivityResult {
    /// The pair's limiting binary diffusion coefficient.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CorrespondingStatesDiffusivityResult {
    const CALC_ID: &'static str = "eos.corresponding_states_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.wilke_lee_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct WilkeLeeDiffusivityResult {
    /// The pair's binary diffusion coefficient.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WilkeLeeDiffusivityResult {
    const CALC_ID: &'static str = "eos.wilke_lee_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.high_pressure_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct HighPressureDiffusivityResult {
    /// The corrected binary matrix.
    pub d_binary: Vec<Vec<f64>>,
    /// The correction the class applied.
    pub pressure_correction_factor: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HighPressureDiffusivityResult {
    const CALC_ID: &'static str = "eos.high_pressure_diffusivity";
    const FIELDS: &'static [&'static str] = &["d_binary", "pressure_correction_factor", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineDiffusivityResult {
    /// The CO2 effective diffusion coefficient.
    pub d_co2: DiffusionCoefficient,
    /// The MDEA effective diffusion coefficient.
    pub d_mdea: DiffusionCoefficient,
    /// The matrix the class builds.
    pub d_binary: Vec<Vec<f64>>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineDiffusivityResult {
    const CALC_ID: &'static str = "eos.amine_diffusivity";
    const FIELDS: &'static [&'static str] = &["d_co2", "d_mdea", "d_binary", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_physical_properties`.
#[derive(Debug, Clone, PartialEq)]
pub struct AminePhysicalPropertiesResult {
    /// The aqueous amine dynamic viscosity.
    pub mu: DynamicViscosity,
    /// The liquid thermal conductivity.
    pub k: ThermalConductivity,
    /// The physical-properties density.
    pub density: MassDensity,
    /// The kinematic viscosity, viscosity over the phase's own density.
    pub kinematic_viscosity: DiffusionCoefficient,
    /// The CO2 effective diffusion coefficient the class overwrites.
    pub d_co2: DiffusionCoefficient,
    /// The MDEA effective diffusion coefficient the class overwrites.
    pub d_mdea: DiffusionCoefficient,
    /// Each component's effective coefficient, the row rule a repeated call answers.
    pub d_effective: Vec<f64>,
    /// The matrix the class builds.
    pub d_binary: Vec<Vec<f64>>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AminePhysicalPropertiesResult {
    const CALC_ID: &'static str = "eos.amine_physical_properties";
    const FIELDS: &'static [&'static str] = &[
        "mu",
        "k",
        "density",
        "kinematic_viscosity",
        "d_co2",
        "d_mdea",
        "d_effective",
        "d_binary",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.wilke_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct WilkeViscosityResult {
    /// The gas mixture dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WilkeViscosityResult {
    const CALC_ID: &'static str = "eos.wilke_viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.chung_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChungConductivityResult {
    /// The gas thermal conductivity.
    pub k: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ChungConductivityResult {
    const CALC_ID: &'static str = "eos.chung_conductivity";
    const FIELDS: &'static [&'static str] = &["k", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.mason_saxena_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct MasonSaxenaConductivityResult {
    /// The gas mixture thermal conductivity.
    pub k: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MasonSaxenaConductivityResult {
    const CALC_ID: &'static str = "eos.mason_saxena_conductivity";
    const FIELDS: &'static [&'static str] = &["k", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_nrtl_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeNrtlPhaseResult {
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The fugacity coefficient of each component: `gamma_i P0_i / P` on the solvent arm
    /// and `(gamma_i / gamma_i^inf) H_i / P` on the Henry arm. Natural logarithm, as every
    /// fugacity coefficient in this library is.
    pub ln_phi: Vec<f64>,
    /// The pure-component saturation pressure of each component, at the state's temperature,
    /// and **zero where the component's arm reads a Henry coefficient instead**.
    ///
    /// Reported beside the coefficients rather than folded into them, so a port can be
    /// checked against the correlation and the arithmetic separately: a wrong `P0` and a
    /// wrong `gamma` produce the same kind of wrong `phi`, and only the parts tell them
    /// apart.
    pub p_sat: Vec<Pressure>,
    /// The Henry coefficient each component's arm read, in pascals, and **zero where the
    /// arm reads none** - which is the solvent arm, whose reference is its own Antoine row.
    pub henry: Vec<Pressure>,
    /// The infinite-dilution activity coefficient each component's Henry arm divided by,
    /// and **one where the arm does not divide by one**.
    pub gamma_inf: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeNrtlPhaseResult {
    const CALC_ID: &'static str = "eos.ge_nrtl_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "ln_phi",
        "p_sat",
        "henry",
        "gamma_inf",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_nrtl_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeNrtlFlashResult {
    /// The vapour fraction, or `None` when the solution is trivial.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i`, the iterate the loop converges on.
    pub k: Vec<f64>,
    /// `ln phi_i` in the liquid, from the NRTL phase: `ln(gamma_i P0_i / P)`.
    pub ln_phi_liquid: Vec<f64>,
    /// `ln phi_i` in the vapour, from the cubic.
    pub ln_phi_vapour: Vec<f64>,
    /// The vapour root of the cubic, the largest admissible one.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// What the converged state is.
    pub phase: Phase,
    /// Successive-substitution steps taken.
    pub iterations: u32,
    /// `rms_i |ln K_i - ln K_i_previous|` at the step that met the tolerance.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeNrtlFlashResult {
    const CALC_ID: &'static str = "eos.ge_nrtl_flash";
    const FIELDS: &'static [&'static str] = &[
        "vapour_fraction",
        "x",
        "y",
        "k",
        "ln_phi_liquid",
        "ln_phi_vapour",
        "z_vapour",
        "min_t_over_tc",
        "phase",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_unifac_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeUnifacPhaseResult {
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The fugacity coefficient of each component: `gamma_i P0_i / P` on the solvent arm
    /// and `(gamma_i / gamma_i^inf) H_i / P` on the Henry arm. Natural logarithm, as every
    /// fugacity coefficient in this library is.
    pub ln_phi: Vec<f64>,
    /// The pure-component saturation pressure of each component, at the state's temperature,
    /// and **zero where the component's arm reads a Henry coefficient instead**.
    ///
    /// Reported beside the coefficients rather than folded into them, so a port can be
    /// checked against the correlation and the arithmetic separately: a wrong `P0` and a
    /// wrong `gamma` produce the same kind of wrong `phi`, and only the parts tell them
    /// apart.
    pub p_sat: Vec<Pressure>,
    /// The Henry coefficient each component's arm read, in pascals, and **zero where the
    /// arm reads none** - which is the solvent arm, whose reference is its own Antoine row.
    pub henry: Vec<Pressure>,
    /// The infinite-dilution activity coefficient each component's Henry arm divided by,
    /// and **one where the arm does not divide by one**.
    pub gamma_inf: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeUnifacPhaseResult {
    const CALC_ID: &'static str = "eos.ge_unifac_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "ln_phi",
        "p_sat",
        "henry",
        "gamma_inf",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_wilson_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeWilsonPhaseResult {
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The fugacity coefficient of each component: `gamma_i P0_i / P` on the solvent arm
    /// and `(gamma_i / gamma_i^inf) H_i / P` on the Henry arm. Natural logarithm, as every
    /// fugacity coefficient in this library is.
    pub ln_phi: Vec<f64>,
    /// The pure-component saturation pressure of each component, at the state's temperature,
    /// and **zero where the component's arm reads a Henry coefficient instead**.
    ///
    /// Reported beside the coefficients rather than folded into them, so a port can be
    /// checked against the correlation and the arithmetic separately: a wrong `P0` and a
    /// wrong `gamma` produce the same kind of wrong `phi`, and only the parts tell them
    /// apart.
    pub p_sat: Vec<Pressure>,
    /// The Henry coefficient each component's arm read, in pascals, and **zero where the
    /// arm reads none** - which is the solvent arm, whose reference is its own Antoine row.
    pub henry: Vec<Pressure>,
    /// The infinite-dilution activity coefficient each component's Henry arm divided by,
    /// and **one where the arm does not divide by one**.
    pub gamma_inf: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeWilsonPhaseResult {
    const CALC_ID: &'static str = "eos.ge_wilson_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "ln_phi",
        "p_sat",
        "henry",
        "gamma_inf",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Which of the two vendored Pitzer datasets answered.
///
/// Reported rather than assumed, because the two give different numbers for a pair they
/// share - Na+/Cl- differs by 16% in `Cphi` - so a coefficient without its dataset is not
/// reproducible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitzerDataset {
    /// The USGS PHREEQC catalogue `PhasePitzer` bundles.
    Phreeqc,
    /// `PitzerParameters.csv`, the table this library has always carried.
    Legacy,
}

impl PitzerDataset {
    /// The name the spec and the Python side use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PitzerDataset::Phreeqc => "phreeqc",
            PitzerDataset::Legacy => "legacy",
        }
    }
}

/// Result of `eos.furst_electrolyte_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct FurstElectrolytePhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FurstElectrolytePhaseResult {
    const CALC_ID: &'static str = "eos.furst_electrolyte_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.electrolyte_cpa_statoil_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct ElectrolyteCpaStatoilPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ElectrolyteCpaStatoilPhaseResult {
    const CALC_ID: &'static str = "eos.electrolyte_cpa_statoil_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_brine_phase_equilibrium`.
///
/// The phase order is the class's and not the solver's: the CO2-rich phase is first where
/// there is one, and the aqueous phase is last. That is the one order the answer has, and
/// [`verify`] refuses a two-phase state that is not in it.
///
/// [`verify`]: crate::co2_brine_phase_equilibrium
#[derive(Debug, Clone, PartialEq)]
pub struct Co2BrinePhaseEquilibriumResult {
    /// How many phases the feed settles into: one aqueous phase, or that and a CO2-rich one.
    pub phase_count: u32,
    /// Which root the first phase was solved on: `gas` or `oil` where a trial found the feed
    /// unstable, and `aqueous` where neither did. The second phase, where there is one, is
    /// the aqueous phase.
    pub accepted_root: String,
    /// The mole fraction of the feed in each phase, summing to one.
    pub phase_fractions: Vec<f64>,
    /// The composition of each phase, one vector per phase, each summing to one.
    pub x: Vec<Vec<f64>>,
    /// `ln phi_i` in each phase, one vector per phase.
    pub ln_phi: Vec<Vec<f64>>,
    /// The more negative of the two trials' tangent-plane distances, or the least positive
    /// where both are stable.
    pub minimum_trial_distance: f64,
    /// Composition steps taken, summed over the two trials and, where a root was unstable,
    /// its split.
    pub iterations: u32,
    /// The worst `|z_i - sum_k beta_k x_ik|`, which the acceptance check holds to `1e-10`.
    pub max_material_balance_residual: f64,
    /// The worst `|ln(f_i^rich / f_i^aqueous)|` over the molecular components, which the
    /// acceptance check holds to `1e-8`. An ion carries no ratio, because it is in one phase.
    pub max_log_fugacity_residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2BrinePhaseEquilibriumResult {
    const CALC_ID: &'static str = "eos.co2_brine_phase_equilibrium";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "accepted_root",
        "phase_fractions",
        "x",
        "ln_phi",
        "minimum_trial_distance",
        "iterations",
        "max_material_balance_residual",
        "max_log_fugacity_residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ionic_aqueous_phase_equilibrium`.
///
/// The same dual-root search as `eos.co2_brine_phase_equilibrium`, on the general
/// water-rich ionic scope: every positive molecular solute is a seed and there is no
/// CO2-rich-phase acceptance check.
#[derive(Debug, Clone, PartialEq)]
pub struct IonicAqueousPhaseEquilibriumResult {
    /// How many phases the feed settles into: one aqueous phase, or that and a solute-rich one.
    pub phase_count: u32,
    /// Which root the first phase was solved on: `gas` or `oil` where a trial found the feed
    /// unstable, and `aqueous` where neither did. The second phase, where there is one, is
    /// the aqueous phase.
    pub accepted_root: String,
    /// The mole fraction of the feed in each phase, summing to one.
    pub phase_fractions: Vec<f64>,
    /// The composition of each phase, one vector per phase, each summing to one.
    pub x: Vec<Vec<f64>>,
    /// `ln phi_i` in each phase, one vector per phase.
    pub ln_phi: Vec<Vec<f64>>,
    /// The least tangent-plane distance over every root and seed.
    pub minimum_trial_distance: f64,
    /// Composition steps taken, summed over the trials and, where a root was unstable, its split.
    pub iterations: u32,
    /// The worst `|z_i - sum_k beta_k x_ik|`, which the acceptance check holds to `1e-10`.
    pub max_material_balance_residual: f64,
    /// The worst `|ln(f_i^rich / f_i^aqueous)|` over the molecular components, held to `1e-8`.
    pub max_log_fugacity_residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for IonicAqueousPhaseEquilibriumResult {
    const CALC_ID: &'static str = "eos.ionic_aqueous_phase_equilibrium";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "accepted_root",
        "phase_fractions",
        "x",
        "ln_phi",
        "minimum_trial_distance",
        "iterations",
        "max_material_balance_residual",
        "max_log_fugacity_residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.calc_ionic_composition`.
///
/// Three columns, one entry per component, in the order the components were given. The
/// class's own table has a header row and a trailing empty one; those are the report and not
/// the answer, and neither is here.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcIonicCompositionResult {
    /// Each component's moles per kilogram of water, in mol/kg.
    pub molality: Vec<f64>,
    /// Kilograms of the component per kilogram of water.
    pub mass_ratio: Vec<f64>,
    /// `gamma_i` at the component's own reference state: symmetric for a `solvent`,
    /// unsymmetric for everything else.
    pub activity_coefficient: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CalcIonicCompositionResult {
    const CALC_ID: &'static str = "eos.calc_ionic_composition";
    const FIELDS: &'static [&'static str] =
        &["molality", "mass_ratio", "activity_coefficient", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.cdft_surface_tension`.
#[derive(Debug, Clone, PartialEq)]
pub struct CdftSurfaceTensionResult {
    /// The interface tension, in N/m.
    pub sigma: SurfaceTension,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CdftSurfaceTensionResult {
    const CALC_ID: &'static str = "eos.cdft_surface_tension";
    const FIELDS: &'static [&'static str] = &["sigma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.saturate_with_water`.
///
/// The phases reported are the water-saturated non-aqueous ones: a residual incipient aqueous
/// phase is dropped, as the class's `removePhase` drops it, and the fractions are renormalised
/// over what is left. `aqueous_present` is whether flooding found a free aqueous phase at all -
/// `false` means the feed was returned unchanged and `warnings` says why.
#[derive(Debug, Clone, PartialEq)]
pub struct SaturateWithWaterResult {
    /// The overall water mole fraction at saturation, which is what the class's own test
    /// asserts on `getComponent("water").getz()`.
    pub water_mole_fraction: f64,
    /// How many phases are reported after the residual aqueous phase is dropped.
    pub phase_count: u32,
    /// The mole fraction of the fluid in each reported phase, summing to one.
    pub phase_fractions: Vec<f64>,
    /// The composition of each reported phase, one vector per phase, each summing to one.
    pub x: Vec<Vec<f64>>,
    /// The compressibility `Z = PV/RT` of each reported phase.
    pub z_factor: Vec<f64>,
    /// Whether the flood produced a free aqueous phase.
    pub aqueous_present: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SaturateWithWaterResult {
    const CALC_ID: &'static str = "eos.saturate_with_water";
    const FIELDS: &'static [&'static str] = &[
        "water_mole_fraction",
        "phase_count",
        "phase_fractions",
        "x",
        "z_factor",
        "aqueous_present",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.furst_electrolyte_mod2004_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct FurstElectrolyteMod2004PhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FurstElectrolyteMod2004PhaseResult {
    const CALC_ID: &'static str = "eos.furst_electrolyte_mod2004_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.soreide_whitson_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SoreideWhitsonPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SoreideWhitsonPhaseResult {
    const CALC_ID: &'static str = "eos.soreide_whitson_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_twucoon_param_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkTwucoonParamPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkTwucoonParamPhaseResult {
    const CALC_ID: &'static str = "eos.srk_twucoon_param_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_twucoon_statoil_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkTwucoonStatoilPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkTwucoonStatoilPhaseResult {
    const CALC_ID: &'static str = "eos.srk_twucoon_statoil_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pitzer_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct PitzerPhaseResult {
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The natural logarithm of each fugacity coefficient.
    ///
    /// `ComponentGePitzer.fugcoef` is the branch structure, and the three arms are
    /// `gamma H (m/x) / P` for a neutral that is not water, `gamma P0 / P` for water, and
    /// `(gamma / gamma_inf) H / P` for an ion, all with the pressure in bar.
    pub ln_phi: Vec<f64>,
    /// The Henry coefficient each component's branch used, in bar, and **zero where the
    /// branch reads none** - which is the water arm, whose reference is its own Antoine
    /// row rather than a Henry constant.
    pub henry: Vec<f64>,
    /// The infinite-dilution activity coefficient each component's branch divided by, and
    /// **one where the branch does not divide by one** - which is every arm but the ionic.
    pub gamma_inf: Vec<f64>,
    /// Each component's molality `n_i / m_water`, in mol/kg.
    ///
    /// Reported beside the coefficients because it is the scale the whole model works in:
    /// a wrong solvent mass moves every coefficient at once, and only the molalities show
    /// which of the two is wrong.
    pub molality: Vec<f64>,
    /// `I = 1/2 sum m_i z_i^2`, in mol/kg.
    pub ionic_strength: f64,
    /// The Pitzer osmotic coefficient of the water, `phi`.
    pub osmotic_coefficient: f64,
    /// The water activity `a_w`.
    pub water_activity: f64,
    /// Which dataset the parameters came from.
    pub dataset: PitzerDataset,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PitzerPhaseResult {
    const CALC_ID: &'static str = "eos.pitzer_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "ln_phi",
        "henry",
        "gamma_inf",
        "molality",
        "ionic_strength",
        "osmotic_coefficient",
        "water_activity",
        "dataset",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.kent_eisenberg_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct KentEisenbergPhaseResult {
    /// The activity coefficient of each component. **Identically one**, which is the
    /// model's defining property rather than a computed column.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient, identically zero.
    pub ln_gamma: Vec<f64>,
    /// The natural logarithm of each fugacity coefficient: `ln(P0_i / P)` for a
    /// `solvent` reference state, `ln(H_i / P)` for a neutral solute, and `ln(1e8)` for an
    /// ion.
    pub ln_phi: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for KentEisenbergPhaseResult {
    const CALC_ID: &'static str = "eos.kent_eisenberg_phase";
    const FIELDS: &'static [&'static str] = &["gamma", "ln_gamma", "ln_phi", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.desmukh_mather_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct DesmukhMatherPhaseResult {
    /// The activity coefficient of each component, in the mole-fraction scale that
    /// `ComponentDesmukhMather.getGamma` converts into.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// Each component's molality `n_i / m_solvent`, in mol/kg.
    pub molality: Vec<f64>,
    /// `I = 1/2 sum m_i z_i^2`, in mol/kg.
    pub ionic_strength: f64,
    /// The mean molar mass of the `solvent`-reference components, in kg/mol.
    ///
    /// **A mixture mean and not water's**, because this model selects its solvent by
    /// `REFERENCESTATETYPE` rather than by the name - so an amine tagged `solvent` joins
    /// the average, and this number multiplies every activity coefficient.
    pub solvent_molar_mass: f64,
    /// The natural logarithm of each component's fugacity coefficient: `ln(gamma P0 / P)`
    /// for a solvent, `ln((gamma / gamma^inf) H / P)` for a neutral solute, and `ln(1e-15)`
    /// for an ion.
    pub ln_phi: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for DesmukhMatherPhaseResult {
    const CALC_ID: &'static str = "eos.desmukh_mather_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "molality",
        "ionic_strength",
        "solvent_molar_mass",
        "ln_phi",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_uniquac_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeUniquacPhaseResult {
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The fugacity coefficient of each component: `gamma_i P0_i / P` on the solvent arm
    /// and `(gamma_i / gamma_i^inf) H_i / P` on the Henry arm. Natural logarithm, as every
    /// fugacity coefficient in this library is.
    pub ln_phi: Vec<f64>,
    /// The pure-component saturation pressure of each component, at the state's temperature,
    /// and **zero where the component's arm reads a Henry coefficient instead**.
    ///
    /// Reported beside the coefficients rather than folded into them, so a port can be
    /// checked against the correlation and the arithmetic separately: a wrong `P0` and a
    /// wrong `gamma` produce the same kind of wrong `phi`, and only the parts tell them
    /// apart.
    pub p_sat: Vec<Pressure>,
    /// The Henry coefficient each component's arm read, in pascals, and **zero where the
    /// arm reads none** - which is the solvent arm, whose reference is its own Antoine row.
    pub henry: Vec<Pressure>,
    /// The infinite-dilution activity coefficient each component's Henry arm divided by,
    /// and **one where the arm does not divide by one**.
    pub gamma_inf: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeUniquacPhaseResult {
    const CALC_ID: &'static str = "eos.ge_uniquac_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "ln_phi",
        "p_sat",
        "henry",
        "gamma_inf",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_van_laar_acid_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeVanLaarAcidPhaseResult {
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The fugacity coefficient of each component, `gamma_i P0_i / P`. Natural
    /// logarithm, as every fugacity coefficient in this library is.
    pub ln_phi: Vec<f64>,
    /// The pure-component saturation pressure of each component, at the state's
    /// temperature.
    ///
    /// Reported beside the coefficients rather than folded into them, so a port can be
    /// checked against the correlation and the arithmetic separately: a wrong `P0` and a
    /// wrong `gamma` produce the same kind of wrong `phi`, and only the parts tell them
    /// apart.
    pub p_sat: Vec<Pressure>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeVanLaarAcidPhaseResult {
    const CALC_ID: &'static str = "eos.ge_van_laar_acid_phase";
    const FIELDS: &'static [&'static str] = &["gamma", "ln_gamma", "ln_phi", "p_sat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.nitric_sulfuric_acid_vapor_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct NitricSulfuricAcidVaporPressureResult {
    /// The pure-component vapour pressure of water.
    pub p_water: Pressure,
    /// The pure-component vapour pressure of nitric acid, from the adjusted Antoine pair.
    pub p_nitric_acid: Pressure,
    /// The pure-component vapour pressure of sulfuric acid.
    pub p_sulfuric_acid: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for NitricSulfuricAcidVaporPressureResult {
    const CALC_ID: &'static str = "eos.nitric_sulfuric_acid_vapor_pressure";
    const FIELDS: &'static [&'static str] =
        &["p_water", "p_nitric_acid", "p_sulfuric_acid", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.nrtl_activity_coefficients`.
#[derive(Debug, Clone, PartialEq)]
pub struct NrtlActivityCoefficientsResult {
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for NrtlActivityCoefficientsResult {
    const CALC_ID: &'static str = "eos.nrtl_activity_coefficients";
    const FIELDS: &'static [&'static str] = &["ln_gamma", "gamma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.unifac_activity_coefficients`.
#[derive(Debug, Clone, PartialEq)]
pub struct UnifacActivityCoefficientsResult {
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UnifacActivityCoefficientsResult {
    const CALC_ID: &'static str = "eos.unifac_activity_coefficients";
    const FIELDS: &'static [&'static str] = &["ln_gamma", "gamma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.uniquac_activity_coefficients`.
#[derive(Debug, Clone, PartialEq)]
pub struct UniquacActivityCoefficientsResult {
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UniquacActivityCoefficientsResult {
    const CALC_ID: &'static str = "eos.uniquac_activity_coefficients";
    const FIELDS: &'static [&'static str] = &["ln_gamma", "gamma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.unifac_umrpru_activity_coefficients`.
#[derive(Debug, Clone, PartialEq)]
pub struct UnifacUmrpruActivityCoefficientsResult {
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UnifacUmrpruActivityCoefficientsResult {
    const CALC_ID: &'static str = "eos.unifac_umrpru_activity_coefficients";
    const FIELDS: &'static [&'static str] = &["ln_gamma", "gamma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.unifac_psrk_activity_coefficients`.
#[derive(Debug, Clone, PartialEq)]
pub struct UnifacPsrkActivityCoefficientsResult {
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UnifacPsrkActivityCoefficientsResult {
    const CALC_ID: &'static str = "eos.unifac_psrk_activity_coefficients";
    const FIELDS: &'static [&'static str] = &["ln_gamma", "gamma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.van_laar_acid_activity_coefficients`.
#[derive(Debug, Clone, PartialEq)]
pub struct VanLaarAcidActivityCoefficientsResult {
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for VanLaarAcidActivityCoefficientsResult {
    const CALC_ID: &'static str = "eos.van_laar_acid_activity_coefficients";
    const FIELDS: &'static [&'static str] = &["ln_gamma", "gamma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.wilson_activity_coefficients`.
#[derive(Debug, Clone, PartialEq)]
pub struct WilsonActivityCoefficientsResult {
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The activity coefficient of each component.
    pub gamma: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WilsonActivityCoefficientsResult {
    const CALC_ID: &'static str = "eos.wilson_activity_coefficients";
    const FIELDS: &'static [&'static str] = &["ln_gamma", "gamma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.tyn_calus_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct TynCalusDiffusivityResult {
    /// The binary diffusion coefficient.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TynCalusDiffusivityResult {
    const CALC_ID: &'static str = "eos.tyn_calus_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.wilke_chang_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct WilkeChangDiffusivityResult {
    /// The binary diffusion coefficient.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WilkeChangDiffusivityResult {
    const CALC_ID: &'static str = "eos.wilke_chang_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.phase_transport`.
#[derive(Debug, Clone, PartialEq)]
pub struct PhaseTransportResult {
    /// The phase's dynamic viscosity.
    pub mu: DynamicViscosity,
    /// The phase's thermal conductivity.
    pub k: ThermalConductivity,
    /// The binary diffusivity matrix, one row per component.
    pub d_binary: Vec<Vec<f64>>,
    /// The effective diffusivity of each component, in the same order.
    pub d_effective: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PhaseTransportResult {
    const CALC_ID: &'static str = "eos.phase_transport";
    const FIELDS: &'static [&'static str] = &["mu", "k", "d_binary", "d_effective", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.liquid_conductivity_polynom`.
#[derive(Debug, Clone, PartialEq)]
pub struct LiquidConductivityPolynomResult {
    /// The mixture's thermal conductivity.
    pub k: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LiquidConductivityPolynomResult {
    const CALC_ID: &'static str = "eos.liquid_conductivity_polynom";
    const FIELDS: &'static [&'static str] = &["k", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.liquid_viscosity_pure`.
#[derive(Debug, Clone, PartialEq)]
pub struct LiquidViscosityPureResult {
    /// The component's pure-liquid viscosity.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LiquidViscosityPureResult {
    const CALC_ID: &'static str = "eos.liquid_viscosity_pure";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.chapman_enskog_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChapmanEnskogDiffusivityResult {
    /// The pair's binary diffusion coefficient.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ChapmanEnskogDiffusivityResult {
    const CALC_ID: &'static str = "eos.chapman_enskog_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.fuller_schettler_giddings_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct FullerSchettlerGiddingsDiffusivityResult {
    /// The binary diffusion coefficient of the pair.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FullerSchettlerGiddingsDiffusivityResult {
    const CALC_ID: &'static str = "eos.fuller_schettler_giddings_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hayduk_minhas_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct HaydukMinhasDiffusivityResult {
    /// The binary diffusion coefficient.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HaydukMinhasDiffusivityResult {
    const CALC_ID: &'static str = "eos.hayduk_minhas_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.siddiqi_lucas_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct SiddiqiLucasDiffusivityResult {
    /// The binary diffusion coefficient.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SiddiqiLucasDiffusivityResult {
    const CALC_ID: &'static str = "eos.siddiqi_lucas_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_water_diffusivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2WaterDiffusivityResult {
    /// The binary diffusion coefficient.
    pub d: DiffusionCoefficient,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2WaterDiffusivityResult {
    const CALC_ID: &'static str = "eos.co2_water_diffusivity";
    const FIELDS: &'static [&'static str] = &["d", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_alpha_ab`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkAlphaAbResult {
    /// The Soave alpha function.
    pub alpha: f64,
    /// `A = a*alpha*P/(R**2*T**2)`, the dimensionless attraction parameter.
    pub a_reduced: f64,
    /// `B = b*P/(R*T)`, the dimensionless repulsion parameter.
    pub b_reduced: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkAlphaAbResult {
    const CALC_ID: &'static str = "eos.srk_alpha_ab";
    const FIELDS: &'static [&'static str] = &["alpha", "a_reduced", "b_reduced", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_z_factor`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkZFactorResult {
    /// The smallest admissible root.
    pub z_min: f64,
    /// The largest admissible root.
    pub z_max: f64,
    /// How many admissible roots there were.
    pub root_structure: RootStructure,
    /// Newton steps the polish took.
    pub iterations: u32,
    /// Whether the polish met its stopping rule.
    pub converged: bool,
    /// The largest `|x_k - x_{k-1}|` at the final polish step.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkZFactorResult {
    const CALC_ID: &'static str = "eos.srk_z_factor";
    const FIELDS: &'static [&'static str] = &[
        "z_min",
        "z_max",
        "root_structure",
        "iterations",
        "converged",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_departure`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkDepartureResult {
    /// The logarithm of the fugacity coefficient.
    pub ln_phi: f64,
    /// The departure enthalpy over `R*T`.
    pub h_dep_rt: f64,
    /// The departure entropy over `R`.
    pub s_dep_r: f64,
    /// The departure heat capacity over `R`.
    pub cp_dep_r: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkDepartureResult {
    const CALC_ID: &'static str = "eos.srk_departure";
    const FIELDS: &'static [&'static str] =
        &["ln_phi", "h_dep_rt", "s_dep_r", "cp_dep_r", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.rk_alpha_ab`.
#[derive(Debug, Clone, PartialEq)]
pub struct RkAlphaAbResult {
    /// The Redlich-Kwong alpha function, `1/sqrt(Tr)`.
    pub alpha: f64,
    /// `A = a*alpha*P/(R**2*T**2)`, the dimensionless attraction parameter.
    pub a_reduced: f64,
    /// `B = b*P/(R*T)`, the dimensionless repulsion parameter.
    pub b_reduced: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for RkAlphaAbResult {
    const CALC_ID: &'static str = "eos.rk_alpha_ab";
    const FIELDS: &'static [&'static str] = &["alpha", "a_reduced", "b_reduced", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.rk_departure`.
#[derive(Debug, Clone, PartialEq)]
pub struct RkDepartureResult {
    /// The logarithm of the fugacity coefficient.
    pub ln_phi: f64,
    /// The departure enthalpy over `R*T`.
    pub h_dep_rt: f64,
    /// The departure entropy over `R`.
    pub s_dep_r: f64,
    /// The departure heat capacity over `R`.
    pub cp_dep_r: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for RkDepartureResult {
    const CALC_ID: &'static str = "eos.rk_departure";
    const FIELDS: &'static [&'static str] =
        &["ln_phi", "h_dep_rt", "s_dep_r", "cp_dep_r", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr78_kappa`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pr78KappaResult {
    /// The 1978 Peng-Robinson alpha-function coefficient. Dimensionless.
    pub kappa: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Pr78KappaResult {
    const CALC_ID: &'static str = "eos.pr78_kappa";
    const FIELDS: &'static [&'static str] = &["kappa", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.twu_kappa`.
#[derive(Debug, Clone, PartialEq)]
pub struct TwuKappaResult {
    /// Twu's alpha-function coefficient. Dimensionless.
    pub kappa: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TwuKappaResult {
    const CALC_ID: &'static str = "eos.twu_kappa";
    const FIELDS: &'static [&'static str] = &["kappa", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.twucoon_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct TwucoonAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TwucoonAlphaResult {
    const CALC_ID: &'static str = "eos.twucoon_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.twucoon_param_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct TwucoonParamAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TwucoonParamAlphaResult {
    const CALC_ID: &'static str = "eos.twucoon_param_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.twucoon_statoil_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct TwucoonStatoilAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for TwucoonStatoilAlphaResult {
    const CALC_ID: &'static str = "eos.twucoon_statoil_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr_danesh_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrDaneshAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrDaneshAlphaResult {
    const CALC_ID: &'static str = "eos.pr_danesh_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr_gassem2001_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrGassem2001AlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrGassem2001AlphaResult {
    const CALC_ID: &'static str = "eos.pr_gassem2001_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.mollerup_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct MollerupAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MollerupAlphaResult {
    const CALC_ID: &'static str = "eos.mollerup_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.critical_point`.
///
/// The four state variables of a mixture critical point. `z_c` is here because it is the
/// quantity that distinguishes this model from the mechanical conditions: a pure
/// component's is `(1 - omega_b)/3`, and a mixture's varies with composition.
#[derive(Debug, Clone, PartialEq)]
pub struct CriticalPointResult {
    /// The critical temperature.
    pub tc: ThermodynamicTemperature,
    /// The critical pressure.
    pub pc: Pressure,
    /// The critical molar volume.
    pub vc: MolarVolume,
    /// `Pc Vc/(R Tc)`.
    pub z_c: f64,
    /// Outer iterations taken.
    pub iterations: u32,
    /// `max(|smallest eigenvalue|, |cubic form|)` at the returned state.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CriticalPointResult {
    const CALC_ID: &'static str = "eos.critical_point";
    const FIELDS: &'static [&'static str] = &[
        "tc",
        "pc",
        "vc",
        "z_c",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parachor_surface_tension`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParachorSurfaceTensionResult {
    /// The surface tension, in N/m.
    pub sigma: SurfaceTension,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParachorSurfaceTensionResult {
    const CALC_ID: &'static str = "eos.parachor_surface_tension";
    const FIELDS: &'static [&'static str] = &["sigma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parachor_mixture_surface_tension`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParachorMixtureSurfaceTensionResult {
    /// The interface's surface tension, in N/m.
    pub sigma: SurfaceTension,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParachorMixtureSurfaceTensionResult {
    const CALC_ID: &'static str = "eos.parachor_mixture_surface_tension";
    const FIELDS: &'static [&'static str] = &["sigma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.firozabadi_ramley_interface_tension`.
#[derive(Debug, Clone, PartialEq)]
pub struct FirozabadiRamleyInterfaceTensionResult {
    /// The interfacial tension, in N/m.
    pub sigma: SurfaceTension,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FirozabadiRamleyInterfaceTensionResult {
    const CALC_ID: &'static str = "eos.firozabadi_ramley_interface_tension";
    const FIELDS: &'static [&'static str] = &["sigma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.filippov_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct FilippovConductivityResult {
    /// The mixture's thermal conductivity.
    pub k: ThermalConductivity,
    /// The Missenard factor actually applied; `1.0` where the correction is off.
    pub pressure_correction: f64,
    /// Each component's polynomial at the state, after the floor.
    pub pure_component_conductivity: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FilippovConductivityResult {
    const CALC_ID: &'static str = "eos.filippov_conductivity";
    const FIELDS: &'static [&'static str] = &[
        "k",
        "pressure_correction",
        "pure_component_conductivity",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.friction_theory_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct FrictionTheoryConductivityResult {
    /// The mixture's thermal conductivity.
    pub conductivity: ThermalConductivity,
    /// Each component's dilute-gas Chung conductivity.
    pub pure_component_conductivity: Vec<f64>,
    /// The Mason-Saxena mixture of the pure values, before the dense term.
    pub dilute_conductivity: ThermalConductivity,
    /// The Eucken-scaled viscosity excess, which the class floors at zero.
    pub dense_conductivity: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FrictionTheoryConductivityResult {
    const CALC_ID: &'static str = "eos.friction_theory_conductivity";
    const FIELDS: &'static [&'static str] = &[
        "conductivity",
        "pure_component_conductivity",
        "dilute_conductivity",
        "dense_conductivity",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.friction_theory_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct FrictionTheoryViscosityResult {
    /// The mixture's dynamic viscosity.
    pub mu: DynamicViscosity,
    /// Each component's Chung baseline viscosity.
    pub pure_component_viscosity: Vec<f64>,
    /// The Wilke mixture of the pure values, before the friction term.
    pub dilute_viscosity: DynamicViscosity,
    /// The friction term's contribution, which may be negative.
    pub friction_viscosity: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FrictionTheoryViscosityResult {
    const CALC_ID: &'static str = "eos.friction_theory_viscosity";
    const FIELDS: &'static [&'static str] = &[
        "mu",
        "pure_component_viscosity",
        "dilute_viscosity",
        "friction_viscosity",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.interface_properties`.
#[derive(Debug, Clone, PartialEq)]
pub struct InterfacePropertiesResult {
    /// The pair's interfacial tension.
    pub sigma: SurfaceTension,
    /// The class the selected slot installed.
    pub selected_model: String,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for InterfacePropertiesResult {
    const CALC_ID: &'static str = "eos.interface_properties";
    const FIELDS: &'static [&'static str] = &["sigma", "selected_model", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.lgt_surface_tension`.
#[derive(Debug, Clone, PartialEq)]
pub struct LgtSurfaceTensionResult {
    /// The interface tension, in N/m.
    pub sigma: SurfaceTension,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LgtSurfaceTensionResult {
    const CALC_ID: &'static str = "eos.lgt_surface_tension";
    const FIELDS: &'static [&'static str] = &["sigma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gt_surface_tension_simple`.
#[derive(Debug, Clone, PartialEq)]
pub struct GtSurfaceTensionSimpleResult {
    /// The interface tension, in N/m.
    pub sigma: SurfaceTension,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GtSurfaceTensionSimpleResult {
    const CALC_ID: &'static str = "eos.gt_surface_tension_simple";
    const FIELDS: &'static [&'static str] = &["sigma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gt_surface_tension`.
#[derive(Debug, Clone, PartialEq)]
pub struct GtSurfaceTensionResult {
    /// The interface tension, in N/m.
    pub sigma: SurfaceTension,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GtSurfaceTensionResult {
    const CALC_ID: &'static str = "eos.gt_surface_tension";
    const FIELDS: &'static [&'static str] = &["sigma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.aqueous_viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct AqueousViscosityResult {
    /// The phase's dynamic viscosity, in Pa·s.
    pub viscosity: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AqueousViscosityResult {
    const CALC_ID: &'static str = "eos.aqueous_viscosity";
    const FIELDS: &'static [&'static str] = &["viscosity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.viscosity`.
#[derive(Debug, Clone, PartialEq)]
pub struct ViscosityResult {
    /// The liquid viscosity, in Pa·s.
    pub mu: DynamicViscosity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ViscosityResult {
    const CALC_ID: &'static str = "eos.viscosity";
    const FIELDS: &'static [&'static str] = &["mu", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.thermal_conductivity`.
#[derive(Debug, Clone, PartialEq)]
pub struct ThermalConductivityResult {
    /// The liquid thermal conductivity, in W/(m·K).
    pub k: ThermalConductivity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ThermalConductivityResult {
    const CALC_ID: &'static str = "eos.thermal_conductivity";
    const FIELDS: &'static [&'static str] = &["k", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.matcop_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct MatcopAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MatcopAlphaResult {
    const CALC_ID: &'static str = "eos.matcop_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.matcop_pr_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct MatcopPrAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MatcopPrAlphaResult {
    const CALC_ID: &'static str = "eos.matcop_pr_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.matcop_prumr_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct MatcopPrumrAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MatcopPrumrAlphaResult {
    const CALC_ID: &'static str = "eos.matcop_prumr_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.matcop5_prumr_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct Matcop5PrumrAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Matcop5PrumrAlphaResult {
    const CALC_ID: &'static str = "eos.matcop5_prumr_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.matcop_prumr_new_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct MatcopPrumrNewAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MatcopPrumrNewAlphaResult {
    const CALC_ID: &'static str = "eos.matcop_prumr_new_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr_lee_kesler_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrLeeKeslerAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrLeeKeslerAlphaResult {
    const CALC_ID: &'static str = "eos.pr_lee_kesler_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr_delft1998_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrDelft1998AlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrDelft1998AlphaResult {
    const CALC_ID: &'static str = "eos.pr_delft1998_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.schwartzentruber_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct SchwartzentruberAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SchwartzentruberAlphaResult {
    const CALC_ID: &'static str = "eos.schwartzentruber_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.soreide_whitson_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct SoreideWhitsonAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SoreideWhitsonAlphaResult {
    const CALC_ID: &'static str = "eos.soreide_whitson_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.umrpr_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct UmrprAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UmrprAlphaResult {
    const CALC_ID: &'static str = "eos.umrpr_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_simplified_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaSimplifiedPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaSimplifiedPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_simplified_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_statoil_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaStatoilPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaStatoilPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_statoil_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_statoil_anderson_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaStatoilAndersonPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaStatoilAndersonPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_statoil_anderson_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_statoil_anderson_reduced_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaStatoilAndersonReducedPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaStatoilAndersonReducedPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_statoil_anderson_reduced_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_statoil_fully_implicit_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaStatoilFullyImplicitPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaStatoilFullyImplicitPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_statoil_fully_implicit_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_statoil_broyden_implicit_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaStatoilBroydenImplicitPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaStatoilBroydenImplicitPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_statoil_broyden_implicit_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_statoil_fully_implicit_reduced_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaStatoilFullyImplicitReducedPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaStatoilFullyImplicitReducedPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_statoil_fully_implicit_reduced_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.srk_cpa_statoil_reduced_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrkCpaStatoilReducedPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SrkCpaStatoilReducedPhaseResult {
    const CALC_ID: &'static str = "eos.srk_cpa_statoil_reduced_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pr_cpa_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrCpaPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PrCpaPhaseResult {
    const CALC_ID: &'static str = "eos.pr_cpa_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.umr_cpa_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct UmrCpaPhaseResult {
    /// The compressibility factor at the chosen root.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, one per component.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy, real minus ideal gas at the same state.
    pub h_res: MolarEnergy,
    /// The residual entropy, real minus ideal gas at the same state.
    pub s_res: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UmrCpaPhaseResult {
    const CALC_ID: &'static str = "eos.umr_cpa_phase";
    const FIELDS: &'static [&'static str] = &["z_factor", "ln_phi", "h_res", "s_res", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.umr_cpa_volcor_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct UmrCpaVolcorPhaseResult {
    /// The compressibility factor on the translated volume.
    pub z_factor: f64,
    /// The fugacity coefficients, as logarithms, on the translated volume.
    pub ln_phi: Vec<f64>,
    /// The residual enthalpy.
    pub h_res: MolarEnergy,
    /// The residual entropy.
    pub s_res: MolarHeatCapacity,
    /// The translated molar volume, `Z R T / P`.
    pub molar_volume: MolarVolume,
    /// The molar mixture translation `c = C/n`.
    pub translation: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UmrCpaVolcorPhaseResult {
    const CALC_ID: &'static str = "eos.umr_cpa_volcor_phase";
    const FIELDS: &'static [&'static str] = &[
        "z_factor",
        "ln_phi",
        "h_res",
        "s_res",
        "molar_volume",
        "translation",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.effective_diffusion`.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveDiffusionResult {
    /// One effective coefficient per component, in `x`'s order, in m²/s.
    pub effective_diffusion: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for EffectiveDiffusionResult {
    const CALC_ID: &'static str = "eos.effective_diffusion";
    const FIELDS: &'static [&'static str] = &["effective_diffusion", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeFlashResult {
    /// The vapour fraction, or `None` when the solution is trivial.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i`, the iterate the loop converges on.
    pub k: Vec<f64>,
    /// `ln phi_i` in the liquid, from the NRTL phase: `ln(gamma_i P0_i / P)`.
    pub ln_phi_liquid: Vec<f64>,
    /// `ln phi_i` in the vapour, from the cubic.
    pub ln_phi_vapour: Vec<f64>,
    /// The vapour root of the cubic, the largest admissible one.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// What the converged state is.
    pub phase: Phase,
    /// Successive-substitution steps taken.
    pub iterations: u32,
    /// `rms_i |ln K_i - ln K_i_previous|` at the step that met the tolerance.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeFlashResult {
    const CALC_ID: &'static str = "eos.ge_flash";
    const FIELDS: &'static [&'static str] = &[
        "vapour_fraction",
        "x",
        "y",
        "k",
        "ln_phi_liquid",
        "ln_phi_vapour",
        "z_vapour",
        "min_t_over_tc",
        "phase",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One mineral of `eos.multi_mineral_scale_equilibrium`'s solid assemblage.
///
/// **A `record_list` output's row, so its fields are the spec's own `fields` block.** The
/// spelling here is the transport's - a `uom` alias for a dimensioned field and a bare number
/// for a dimensionless one - and `tools/gen_python_record_outputs.py` emits the pyclass and the
/// Python dataclass from that same declaration rather than from this struct.
#[derive(Debug, Clone, PartialEq)]
pub struct MineralEquilibriumRow {
    /// The mineral's formula, as the class names it.
    pub name: String,
    /// The mineral's common name.
    pub common_name: String,
    /// The index before anything precipitated.
    pub initial_saturation_index: f64,
    /// The index at the answer.
    pub final_saturation_index: f64,
    /// The product of the two ions' activity coefficients, frozen at the solve's state.
    pub activity_coefficient_product: f64,
    /// The precipitated amount.
    pub precipitated_amount: MolarConcentration,
    /// The precipitated mass per cubic metre of water.
    pub precipitated_mass: MassDensity,
    /// The precipitated mass over the stated water volume.
    pub total_precipitated_mass: Mass,
    /// Whether a limiting ion was exhausted while solid was present.
    pub limiting_ion_exhausted: bool,
}

/// One activity coefficient the solve used.
///
/// **A `record_list` output's row**, declared the same way as [`MineralEquilibriumRow`].
#[derive(Debug, Clone, PartialEq)]
pub struct ActivityCoefficientRow {
    /// The ion, or `divalent` under the models that carry one coefficient.
    pub ion: String,
    /// The coefficient.
    pub activity_coefficient: f64,
}

/// Result of `eos.multi_mineral_scale_equilibrium`.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiMineralScaleEquilibriumResult {
    /// The minerals that were registered, in the class's order.
    pub minerals: Vec<MineralEquilibriumRow>,
    /// The total precipitated mass per cubic metre.
    pub total_mass: MassDensity,
    /// The activity coefficients the solve used.
    pub activity_coefficients: Vec<ActivityCoefficientRow>,
    /// The divalent coefficient the solve used.
    pub divalent_activity_coefficient: f64,
    /// Coordinate-descent steps taken.
    pub iterations: u32,
    /// Whether the loop stopped at its cap rather than at the threshold.
    pub iteration_limit_reached: bool,
    /// The largest complementarity violation over the assemblage.
    pub maximum_complementarity_violation: f64,
    /// The largest `initial - residual - precipitated` over the six ions.
    pub maximum_ion_balance_residual: MolarConcentration,
    /// Residual free calcium.
    pub residual_calcium: MolarConcentration,
    /// Residual free barium.
    pub residual_barium: MolarConcentration,
    /// Residual free strontium.
    pub residual_strontium: MolarConcentration,
    /// Residual free ferrous iron.
    pub residual_ferrous: MolarConcentration,
    /// Residual free sulphate.
    pub residual_sulphate: MolarConcentration,
    /// Residual free carbonate.
    pub residual_carbonate: MolarConcentration,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MultiMineralScaleEquilibriumResult {
    const CALC_ID: &'static str = "eos.multi_mineral_scale_equilibrium";
    const FIELDS: &'static [&'static str] = &[
        "minerals",
        "total_mass",
        "activity_coefficients",
        "divalent_activity_coefficient",
        "iterations",
        "iteration_limit_reached",
        "maximum_complementarity_violation",
        "maximum_ion_balance_residual",
        "residual_calcium",
        "residual_barium",
        "residual_strontium",
        "residual_ferrous",
        "residual_sulphate",
        "residual_carbonate",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One `compsalt` row of `eos.add_ion_to_scale_saturation`'s table.
///
/// **A `record_list` output's row, so its fields are the spec's own `fields` block.** The
/// spelling is the transport's: a `String` for the ion pair and bare numbers for the two
/// dimensionless quantities.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleSaltRow {
    /// The row's ion pair, as `compsalt` spells the two ions.
    pub ions: String,
    /// The row's `IAP/Ksp`.
    pub saturation_ratio: f64,
    /// The row's `Ksp` at the dosed state.
    pub solubility_product: f64,
}

/// Result of `eos.add_ion_to_scale_saturation`.
#[derive(Debug, Clone, PartialEq)]
pub struct AddIonToScaleSaturationResult {
    /// The aqueous phase's mole fractions after the dose.
    pub dosed_z: Vec<f64>,
    /// The signed moles of the ion added per mole of feed, before renormalisation.
    pub dose: f64,
    /// The target's `IAP/Ksp` before any dose.
    pub initial_saturation_ratio: f64,
    /// The target's `IAP/Ksp` at the dosed composition.
    pub achieved_saturation_ratio: f64,
    /// Whether the achieved ratio is within `1e-6` of one.
    pub converged: bool,
    /// Dose trials taken.
    pub iterations: u32,
    /// The applicable `compsalt` rows at the dosed composition, in file order.
    pub salts: Vec<ScaleSaltRow>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AddIonToScaleSaturationResult {
    const CALC_ID: &'static str = "eos.add_ion_to_scale_saturation";
    const FIELDS: &'static [&'static str] = &[
        "dosed_z",
        "dose",
        "initial_saturation_ratio",
        "achieved_saturation_ratio",
        "converged",
        "iterations",
        "salts",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One boundary of `eos.cpa_water_phase_boundary`.
///
/// **A `record_list` output's row, so its fields are the spec's own `fields` block.** The
/// boundary and status carry the spec's enum names; an unavailable boundary omits its
/// temperature, residual and activity, which is the port's form of the class's `NaN`.
#[derive(Debug, Clone, PartialEq)]
pub struct CpaWaterBoundaryRow {
    /// `liquid_water`, `ice` or `hydrate`.
    pub boundary: String,
    /// `converged`, `failed` or `not_applicable`.
    pub status: String,
    /// The boundary temperature, absent when unavailable.
    pub temperature: Option<ThermodynamicTemperature>,
    /// The boundary's dimensionless residual, absent when unavailable.
    pub residual: Option<f64>,
    /// Water fugacity over pure same-CPA liquid water, absent when unavailable.
    pub water_activity: Option<f64>,
    /// The class's success or applicability text; a failure carries the port's error text.
    pub diagnostic: String,
    /// The phases and condensed reference, in the port's deterministic rendering.
    pub phase_reference: String,
}

/// Result of `eos.cpa_water_phase_boundary`.
#[derive(Debug, Clone, PartialEq)]
pub struct CpaWaterPhaseBoundaryResult {
    /// The calculation pressure.
    pub pressure: Pressure,
    /// The fluid model, `"CPAs-SRK-EOS-statoil"`.
    pub model: String,
    /// The CPA mixing rule, `10`.
    pub mixing_rule: f64,
    /// Water's overall mole fraction.
    pub water_mole_fraction: f64,
    /// The overall mole fractions, in caller order.
    pub mole_fractions: Vec<f64>,
    /// The three boundaries, always in `liquid_water`, `ice`, `hydrate` order.
    pub boundaries: Vec<CpaWaterBoundaryRow>,
    /// Whether all three boundaries converged.
    pub complete: bool,
    /// The class's fixed explanation.
    pub explanation: String,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CpaWaterPhaseBoundaryResult {
    const CALC_ID: &'static str = "eos.cpa_water_phase_boundary";
    const FIELDS: &'static [&'static str] = &[
        "pressure",
        "model",
        "mixing_rule",
        "water_mole_fraction",
        "mole_fractions",
        "boundaries",
        "complete",
        "explanation",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One point of `eos.flowline_scale_profile`'s grid.
///
/// **A `record_list` output's row, so its fields are the spec's own `fields` block.** The five
/// indices are absent where the point's ions are.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowlineScaleSegment {
    /// The fraction of the flowline's length, zero at the inlet.
    pub distance_fraction: f64,
    /// The point's absolute temperature.
    pub temperature: ThermodynamicTemperature,
    /// The point's absolute pressure.
    pub pressure: Pressure,
    /// Calcite's index, absent where calcium or carbonate is.
    pub si_caco3: Option<f64>,
    /// Barite's index.
    pub si_baso4: Option<f64>,
    /// Celestite's index.
    pub si_srso4: Option<f64>,
    /// Anhydrite's index.
    pub si_caso4: Option<f64>,
    /// Siderite's index.
    pub si_feco3: Option<f64>,
}

/// Result of `eos.flowline_scale_profile`.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowlineScaleProfileResult {
    /// The `N + 1` points, inlet first.
    pub segments: Vec<FlowlineScaleSegment>,
    /// The largest calcite index, absent where no point defines one.
    pub max_caco3: Option<f64>,
    /// The largest barite index.
    pub max_baso4: Option<f64>,
    /// The largest celestite index.
    pub max_srso4: Option<f64>,
    /// The largest anhydrite index.
    pub max_caso4: Option<f64>,
    /// The largest siderite index.
    pub max_feco3: Option<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FlowlineScaleProfileResult {
    const CALC_ID: &'static str = "eos.flowline_scale_profile";
    const FIELDS: &'static [&'static str] = &[
        "segments",
        "max_caco3",
        "max_baso4",
        "max_srso4",
        "max_caso4",
        "max_feco3",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One injection-water percentage of `eos.water_compatibility`'s grid.
///
/// **A `record_list` output's row**, declared the same way as [`FlowlineScaleSegment`].
#[derive(Debug, Clone, PartialEq)]
pub struct WaterMixingResult {
    /// The injection water's share, in percent.
    pub injection_water_percent: f64,
    /// Calcite's index.
    pub si_caco3: Option<f64>,
    /// Barite's index.
    pub si_baso4: Option<f64>,
    /// Celestite's index.
    pub si_srso4: Option<f64>,
    /// Anhydrite's index.
    pub si_caso4: Option<f64>,
    /// Siderite's index.
    pub si_feco3: Option<f64>,
}

/// Result of `eos.water_compatibility`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterCompatibilityResult {
    /// One row per requested percentage, in the caller's order.
    pub mixtures: Vec<WaterMixingResult>,
    /// The percentage whose worst index is the largest; absent where no mixture defines one.
    pub worst_case_percent: Option<f64>,
    /// The scale that produced it.
    pub worst_case_scale: Option<String>,
    /// The index itself.
    pub worst_case_saturation_index: Option<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaterCompatibilityResult {
    const CALC_ID: &'static str = "eos.water_compatibility";
    const FIELDS: &'static [&'static str] = &[
        "mixtures",
        "worst_case_percent",
        "worst_case_scale",
        "worst_case_saturation_index",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pitzer_hydrate_formation_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct PitzerHydrateFormationTemperatureResult {
    /// The temperature at which the hydrate's water fugacity meets the aqueous phase's.
    pub temperature: ThermodynamicTemperature,
    /// The structure the coefficient comparison chose, or the pinned one.
    pub structure: HydrateStructure,
    /// `f_aq^water / pSat_water(T)` at the answer.
    pub water_activity: f64,
    /// Flash evaluations taken, the scan's and the bisection's together.
    pub iterations: u32,
    /// `ln(f_hydrate^water / f_aq^water)` at the answer.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PitzerHydrateFormationTemperatureResult {
    const CALC_ID: &'static str = "eos.pitzer_hydrate_formation_temperature";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "structure",
        "water_activity",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.pitzer_hydrate_formation_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct PitzerHydrateFormationPressureResult {
    /// The pressure at which the hydrate's water fugacity meets the aqueous phase's.
    pub pressure: Pressure,
    /// The structure the coefficient comparison chose, or the pinned one.
    pub structure: HydrateStructure,
    /// `f_aq^water / pSat_water(T)` at the answer.
    pub water_activity: f64,
    /// Flash evaluations taken, the scan's and the bisection's together.
    pub iterations: u32,
    /// `ln(f_hydrate^water / f_aq^water)` at the answer.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for PitzerHydrateFormationPressureResult {
    const CALC_ID: &'static str = "eos.pitzer_hydrate_formation_pressure";
    const FIELDS: &'static [&'static str] = &[
        "pressure",
        "structure",
        "water_activity",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.sound_speed`.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundSpeedResult {
    /// The speed of sound in the phase the flash puts first, m/s.
    pub sound_speed: Velocity,
    /// `SystemThermo.getSoundSpeed()`: the beta-weighted mean of the phase speeds, m/s.
    pub system_sound_speed: Velocity,
    /// What the flash found at the state.
    pub phase: Phase,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SoundSpeedResult {
    const CALC_ID: &'static str = "eos.sound_speed";
    const FIELDS: &'static [&'static str] =
        &["sound_speed", "system_sound_speed", "phase", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One accepted pressure sample of `eos.equilibrium_sound_speed`.
#[derive(Debug, Clone, PartialEq)]
pub struct EquilibriumSoundSpeedSample {
    /// Absolute pressure.
    pub pressure: Pressure,
    /// Temperature.
    pub temperature: ThermodynamicTemperature,
    /// Mass over EOS total volume, kg/m**3.
    pub density: f64,
    /// Signed specific-entropy error, J/(kg*K).
    pub entropy_residual: f64,
    /// What the flash found.
    pub phase: Phase,
    /// The vapour fraction where the state is two-phase.
    pub vapour_fraction: Option<f64>,
}

/// Result of `eos.equilibrium_sound_speed`.
#[derive(Debug, Clone, PartialEq)]
pub struct EquilibriumSoundSpeedResult {
    /// The acoustic speed, m/s; absent when no step converged.
    pub sound_speed: Option<f64>,
    /// The convergence or failure category.
    pub status: String,
    /// The class's own message for that category.
    pub message: String,
    /// The final pressure step, Pa.
    pub pressure_step: f64,
    /// The successive-derivative difference at that step, relative.
    pub relative_step_error: Option<f64>,
    /// The target specific entropy, J/(kg*K).
    pub specific_entropy: f64,
    /// The accepted stencil.
    pub stencil: String,
    /// Whether any sampled stencil changed the phase assemblage.
    pub phase_boundary_encountered: bool,
    /// `tp`/quality evaluations, including rejected trials.
    pub flash_evaluations: u32,
    /// The final stencil's states: centre first.
    pub samples: Vec<EquilibriumSoundSpeedSample>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for EquilibriumSoundSpeedResult {
    const CALC_ID: &'static str = "eos.equilibrium_sound_speed";
    const FIELDS: &'static [&'static str] = &[
        "sound_speed",
        "status",
        "message",
        "pressure_step",
        "relative_step_error",
        "specific_entropy",
        "stencil",
        "phase_boundary_encountered",
        "flash_evaluations",
        "samples",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.umr_pru_flash`.
///
/// The state the UMR-PRU flash finds: the split, both phases' fugacity coefficients and
/// the cubic roots. The loop is successive substitution only; the UMR rule has no
/// `phase_derivatives`, which the second-order fallback needs.
#[derive(Debug, Clone, PartialEq)]
pub struct UmrPruFlashResult {
    /// The vapour fraction, or `None` when the solution is trivial.
    pub vapour_fraction: Option<f64>,
    /// Liquid-phase mole fractions.
    pub x: Vec<f64>,
    /// Vapour-phase mole fractions.
    pub y: Vec<f64>,
    /// `K_i = y_i / x_i`, the iterate the loop converges on.
    pub k: Vec<f64>,
    /// `ln phi_i` in the liquid phase.
    pub ln_phi_liquid: Vec<f64>,
    /// `ln phi_i` in the vapour phase.
    pub ln_phi_vapour: Vec<f64>,
    /// The liquid root of the cubic.
    pub z_liquid: f64,
    /// The vapour root.
    pub z_vapour: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// What the state is.
    pub phase: Phase,
    /// Outer steps taken.
    pub iterations: u32,
    /// The last step's convergence measure.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UmrPruFlashResult {
    const CALC_ID: &'static str = "eos.umr_pru_flash";
    const FIELDS: &'static [&'static str] = &[
        "vapour_fraction",
        "x",
        "y",
        "k",
        "ln_phi_liquid",
        "ln_phi_vapour",
        "z_liquid",
        "z_vapour",
        "min_t_over_tc",
        "phase",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.umr_pru_mc_flash`: the multiphase split of the UMR-PRU-MC fluid.
///
/// The field set is [`TpMultiflashResult`]'s, because the arithmetic is
/// `eos.tp_multiflash` on a different mixture; only the fluid builder differs.
#[derive(Debug, Clone, PartialEq)]
pub struct UmrPruMcFlashResult {
    /// How many phases the feed splits into: one, two or three.
    pub phase_count: u32,
    /// The mole fraction of the feed in each phase, summing to one.
    pub phase_fractions: Vec<f64>,
    /// The composition of each phase, one vector per phase.
    pub x: Vec<Vec<f64>>,
    /// The compressibility factor each phase sits on.
    pub z_factor: Vec<f64>,
    /// `ln phi_i` in each phase, one vector per phase.
    pub ln_phi: Vec<Vec<f64>>,
    /// Which construct put a phase into the answer.
    pub seeded: TpMultiflashSeed,
    /// The tangent-plane distance at each trial's stationary point.
    pub tm: Vec<f64>,
    /// Fraction-solve steps taken.
    pub iterations: u32,
    /// The norm of the last fraction correction.
    pub residual: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UmrPruMcFlashResult {
    const CALC_ID: &'static str = "eos.umr_pru_mc_flash";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "phase_fractions",
        "x",
        "z_factor",
        "ln_phi",
        "seeded",
        "tm",
        "iterations",
        "residual",
        "min_t_over_tc",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.umr_pru_mc_new_flash`: the term-19 UMR-PRU-MC multiphase split.
#[derive(Debug, Clone, PartialEq)]
pub struct UmrPruMcNewFlashResult {
    /// How many phases the feed splits into: one, two or three.
    pub phase_count: u32,
    /// The mole fraction of the feed in each phase, summing to one.
    pub phase_fractions: Vec<f64>,
    /// The composition of each phase, one vector per phase.
    pub x: Vec<Vec<f64>>,
    /// The compressibility factor each phase sits on.
    pub z_factor: Vec<f64>,
    /// `ln phi_i` in each phase, one vector per phase.
    pub ln_phi: Vec<Vec<f64>>,
    /// Which construct put a phase into the answer.
    pub seeded: TpMultiflashSeed,
    /// The tangent-plane distance at each trial's stationary point.
    pub tm: Vec<f64>,
    /// Fraction-solve steps taken.
    pub iterations: u32,
    /// The norm of the last fraction correction.
    pub residual: f64,
    /// The smallest `T / Tc_i` over the components.
    pub min_t_over_tc: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for UmrPruMcNewFlashResult {
    const CALC_ID: &'static str = "eos.umr_pru_mc_new_flash";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "phase_fractions",
        "x",
        "z_factor",
        "ln_phi",
        "seeded",
        "tm",
        "iterations",
        "residual",
        "min_t_over_tc",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.mercury_phase_equilibrium`.
///
/// The phases are parallel vectors in the solve's order (no order is promised):
/// `phase_kinds` carries `gas`/`oil`/`aqueous`, and the four concentration vectors are
/// the same mercury mole fraction in `ug/Sm3`, `ug/Nm3`, `ug/kg` and `ppb`. The free
/// mercury is a separate condensed phase, not one of the `phase_*` entries.
#[derive(Debug, Clone, PartialEq)]
pub struct MercuryPhaseEquilibriumResult {
    /// How many fluid phases the feed splits into: one, two or three.
    pub phase_count: u32,
    /// Trace-flash attempts the reference mercury content took.
    pub reference_attempts: u32,
    /// Whether the near-saturation mode flip fired once.
    pub mode_changed: bool,
    /// Total moles of the feed, on the `total_moles` basis.
    pub feed_moles: f64,
    /// Mercury moles in the feed.
    pub feed_mercury_moles: f64,
    /// Mercury moles in the separate condensed phase; zero when none forms.
    pub free_mercury_moles: f64,
    /// Mercury moles dissolved in the fluid phases.
    pub dissolved_mercury_moles: f64,
    /// Free mercury moles divided by the feed moles.
    pub free_mercury_fraction: f64,
    /// `none`, `liquid` or `solid`.
    pub free_mercury_state: String,
    /// Fugacity of mercury with all of it dissolved, divided by the pure-mercury
    /// fugacity; above one means a separate phase.
    pub saturation_ratio: f64,
    /// Fugacity of pure condensed mercury at the feed's temperature and pressure.
    pub pure_mercury_fugacity: Pressure,
    /// Mole fraction of the feed in each fluid phase, on the feed basis.
    pub phase_fractions: Vec<f64>,
    /// The phase label of each fluid phase.
    pub phase_kinds: Vec<String>,
    /// The molar mass of each fluid phase.
    pub phase_molar_masses: Vec<MolarMass>,
    /// Mercury moles in each fluid phase, on the feed basis.
    pub phase_mercury_moles: Vec<f64>,
    /// Mercury mole fraction in each fluid phase.
    pub phase_mercury_mole_fractions: Vec<f64>,
    /// Mercury concentration in each phase, `ug/Sm3`.
    pub phase_mercury_ug_sm3: Vec<f64>,
    /// Mercury concentration in each phase, `ug/Nm3`.
    pub phase_mercury_ug_nm3: Vec<f64>,
    /// Mercury concentration in each phase, `ug/kg`.
    pub phase_mercury_ug_per_kg: Vec<f64>,
    /// Mercury concentration in each phase, `ppb` (mole fraction times 1e9).
    pub phase_mercury_ppb: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MercuryPhaseEquilibriumResult {
    const CALC_ID: &'static str = "eos.mercury_phase_equilibrium";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "reference_attempts",
        "mode_changed",
        "feed_moles",
        "feed_mercury_moles",
        "free_mercury_moles",
        "dissolved_mercury_moles",
        "free_mercury_fraction",
        "free_mercury_state",
        "saturation_ratio",
        "pure_mercury_fugacity",
        "phase_fractions",
        "phase_kinds",
        "phase_molar_masses",
        "phase_mercury_moles",
        "phase_mercury_mole_fractions",
        "phase_mercury_ug_sm3",
        "phase_mercury_ug_nm3",
        "phase_mercury_ug_per_kg",
        "phase_mercury_ppb",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.mercury_fluid_converter`.
#[derive(Debug, Clone, PartialEq)]
pub struct MercuryFluidConverterResult {
    /// Components in the source fluid.
    pub source_component_count: u32,
    /// Components in the converted slate.
    pub converted_component_count: u32,
    /// The converted slate's total moles.
    pub converted_moles: f64,
    /// Mercury moles in the converted slate; zero when it carries none.
    pub mercury_moles: f64,
    /// Mercury moles divided by the converted slate's total moles.
    pub mercury_mole_fraction: f64,
    /// Whether the source's mercury was replaced by a stated content.
    pub mercury_replaced: bool,
    /// Whether a zero content removed the source's mercury.
    pub mercury_removed: bool,
    /// The converted components, in source order with an added mercury last.
    pub converted: Vec<MercuryFluidComponentRow>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MercuryFluidConverterResult {
    const CALC_ID: &'static str = "eos.mercury_fluid_converter";
    const FIELDS: &'static [&'static str] = &[
        "source_component_count",
        "converted_component_count",
        "converted_moles",
        "mercury_moles",
        "mercury_mole_fraction",
        "mercury_replaced",
        "mercury_removed",
        "converted",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.gerg_water_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct GergWaterAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GergWaterAlphaResult {
    const CALC_ID: &'static str = "eos.gerg_water_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.cpa_water_caloric_alpha`.
#[derive(Debug, Clone, PartialEq)]
pub struct CpaWaterCaloricAlphaResult {
    /// The temperature-dependent alpha function. Dimensionless.
    pub alpha: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CpaWaterCaloricAlphaResult {
    const CALC_ID: &'static str = "eos.cpa_water_caloric_alpha";
    const FIELDS: &'static [&'static str] = &["alpha", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bukacek_water_in_gas`.
#[derive(Debug, Clone, PartialEq)]
pub struct BukacekWaterInGasResult {
    /// The water mole fraction of the gas at its water dew point. Dimensionless.
    pub water_mole_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BukacekWaterInGasResult {
    const CALC_ID: &'static str = "eos.bukacek_water_in_gas";
    const FIELDS: &'static [&'static str] = &["water_mole_fraction", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bukacek_water_dew_point`.
#[derive(Debug, Clone, PartialEq)]
pub struct BukacekWaterDewPointResult {
    /// The water dew-point temperature. K.
    pub temperature: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BukacekWaterDewPointResult {
    const CALC_ID: &'static str = "eos.bukacek_water_dew_point";
    const FIELDS: &'static [&'static str] = &["temperature", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.chueh_prausnitz_bip`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChuehPrausnitzBipResult {
    /// The estimated binary interaction parameter. Dimensionless.
    pub kij: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ChuehPrausnitzBipResult {
    const CALC_ID: &'static str = "eos.chueh_prausnitz_bip";
    const FIELDS: &'static [&'static str] = &["kij", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.katz_firoozabadi_bip`.
#[derive(Debug, Clone, PartialEq)]
pub struct KatzFiroozabadiBipResult {
    /// The estimated methane-heavy binary interaction parameter. Dimensionless.
    pub kij: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for KatzFiroozabadiBipResult {
    const CALC_ID: &'static str = "eos.katz_firoozabadi_bip";
    const FIELDS: &'static [&'static str] = &["kij", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.mercury_hydrocarbon_bip`.
#[derive(Debug, Clone, PartialEq)]
pub struct MercuryHydrocarbonBipResult {
    /// The estimated mercury-hydrocarbon interaction parameter. Dimensionless.
    pub kij: f64,
    /// Whether the pair satisfies the source's molar-mass and boiling-point gates.
    pub eligible: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MercuryHydrocarbonBipResult {
    const CALC_ID: &'static str = "eos.mercury_hydrocarbon_bip";
    const FIELDS: &'static [&'static str] = &["kij", "eligible", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.soreide_whitson_2026_aqueous_kij`.
#[derive(Debug, Clone, PartialEq)]
pub struct SoreideWhitson2026AqueousKijResult {
    /// The aqueous gas-water interaction parameter. Dimensionless.
    pub kij: f64,
    /// `dkij/dT`. 1/K.
    pub dkij_dt: f64,
    /// `d2kij/dT2`. 1/K**2.
    pub d2kij_dt2: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SoreideWhitson2026AqueousKijResult {
    const CALC_ID: &'static str = "eos.soreide_whitson_2026_aqueous_kij";
    const FIELDS: &'static [&'static str] = &["kij", "dkij_dt", "d2kij_dt2", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.soreide_whitson_2026_non_aqueous_kij`.
#[derive(Debug, Clone, PartialEq)]
pub struct SoreideWhitson2026NonAqueousKijResult {
    /// The published non-aqueous gas-water interaction parameter. Dimensionless.
    pub kij: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SoreideWhitson2026NonAqueousKijResult {
    const CALC_ID: &'static str = "eos.soreide_whitson_2026_non_aqueous_kij";
    const FIELDS: &'static [&'static str] = &["kij", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.seawater_properties`.
#[derive(Debug, Clone, PartialEq)]
pub struct SeawaterPropertiesResult {
    /// The saline part of the Gibbs energy. J/mol.
    pub saline_gibbs: MolarEnergy,
    /// The total Gibbs energy, saline plus IF97 water. J/mol.
    pub gibbs: MolarEnergy,
    /// The specific enthalpy, `g - T*dg/dT`. J/mol.
    pub enthalpy: MolarEnergy,
    /// The isobaric heat capacity, `-T*d2g/dT2`. J/(mol*K).
    pub heat_capacity: MolarHeatCapacity,
    /// Whether the state is inside IAPWS-08's oceanographic pressure-reference range.
    pub within_pressure_reference_range: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SeawaterPropertiesResult {
    const CALC_ID: &'static str = "eos.seawater_properties";
    const FIELDS: &'static [&'static str] = &[
        "saline_gibbs",
        "gibbs",
        "enthalpy",
        "heat_capacity",
        "within_pressure_reference_range",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.cooling_water_transport`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoolingWaterTransportResult {
    /// The dynamic viscosity of the solution. Pa*s.
    pub viscosity: DynamicViscosity,
    /// The thermal conductivity of the solution. W/(m*K).
    pub thermal_conductivity: ThermalConductivity,
    /// The pure-water density IF97 answers at the state. kg/m**3.
    pub reference_water_density: MassDensity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CoolingWaterTransportResult {
    const CALC_ID: &'static str = "eos.cooling_water_transport";
    const FIELDS: &'static [&'static str] = &[
        "viscosity",
        "thermal_conductivity",
        "reference_water_density",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.calcium_sulfate_phase_boundary_qualification`.
#[derive(Debug, Clone, PartialEq)]
pub struct CalciumSulfatePhaseBoundaryQualificationResult {
    /// The pure-water anhydrite/gypsum transition at 1 bara. K.
    pub predicted_pure_water_transition: ThermodynamicTemperature,
    /// The same transition at the evaluated pressure. K.
    pub predicted_transition_at_pressure: ThermodynamicTemperature,
    /// The required water activity at 298.15 K and 1 bara. Dimensionless.
    pub required_water_activity_25: f64,
    /// The required water activity at 313.15 K. Dimensionless.
    pub required_water_activity_40: f64,
    /// The COMPSALT Vdelta of CaSO4_A. m**3/mol.
    pub anhydrite_lumped_volume: MolarVolume,
    /// The COMPSALT Vdelta of CaSO4_G. m**3/mol.
    pub gypsum_lumped_volume: MolarVolume,
    /// The anhydrite logarithmic pressure correction. Dimensionless.
    pub anhydrite_log_ksp_pressure_correction: f64,
    /// The gypsum logarithmic pressure correction. Dimensionless.
    pub gypsum_log_ksp_pressure_correction: f64,
    /// The crystallographic transition volume. m**3/mol.
    pub crystallographic_transition_volume: MolarVolume,
    /// The COMPSALT transition volume. m**3/mol.
    pub compsalt_transition_volume: MolarVolume,
    /// The COMPSALT minus crystallographic transition volume. m**3/mol.
    pub transition_volume_difference: MolarVolume,
    /// The COMPSALT over crystallographic transition volume. Dimensionless.
    pub transition_volume_ratio: f64,
    /// `ACCEPTED` or `REJECTED`, the class's fail-closed decision.
    pub decision: String,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CalciumSulfatePhaseBoundaryQualificationResult {
    const CALC_ID: &'static str = "eos.calcium_sulfate_phase_boundary_qualification";
    const FIELDS: &'static [&'static str] = &[
        "predicted_pure_water_transition",
        "predicted_transition_at_pressure",
        "required_water_activity_25",
        "required_water_activity_40",
        "anhydrite_lumped_volume",
        "gypsum_lumped_volume",
        "anhydrite_log_ksp_pressure_correction",
        "gypsum_log_ksp_pressure_correction",
        "crystallographic_transition_volume",
        "compsalt_transition_volume",
        "transition_volume_difference",
        "transition_volume_ratio",
        "decision",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.seawater_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct SeawaterPhaseResult {
    /// The solution density. kg/m**3.
    pub density: MassDensity,
    /// The molar volume in SI. m**3/mol.
    pub molar_volume: MolarVolume,
    /// `P v_m/(R T)`. Dimensionless.
    pub z_factor: f64,
    /// `(g - T g_T) M`. J/mol.
    pub enthalpy: MolarEnergy,
    /// `-T g_TT M`. J/(mol*K).
    pub heat_capacity: MolarHeatCapacity,
    /// The total Gibbs surface's adiabatic sound speed. m/s.
    pub sound_speed: Velocity,
    /// The class's region label: `aqueous` or `gas`.
    pub phase: String,
    /// The salinity the state was evaluated at. Dimensionless.
    pub salinity: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SeawaterPhaseResult {
    const CALC_ID: &'static str = "eos.seawater_phase";
    const FIELDS: &'static [&'static str] = &[
        "density",
        "molar_volume",
        "z_factor",
        "enthalpy",
        "heat_capacity",
        "sound_speed",
        "phase",
        "salinity",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.seawater_ph_flash`.
///
/// The temperature a fixed-salinity seawater solution reaches at a pressure and enthalpy,
/// inside the class's 273.15-353 K cooling envelope.
#[derive(Debug, Clone, PartialEq)]
pub struct SeawaterPhFlashResult {
    /// The temperature that satisfies the enthalpy. This is the model's answer.
    pub temperature: ThermodynamicTemperature,
    /// The enthalpy at that temperature, J/mol; it agrees with the target to the residual.
    pub enthalpy: MolarEnergy,
    /// The class's region label, `aqueous` or `gas`; inside the envelope it is `aqueous`.
    pub phase: String,
    /// The salinity the state was evaluated at, kg/kg solution.
    pub salinity: f64,
    /// Iterations taken.
    pub iterations: u32,
    /// The enthalpy residual `|h(T) - H| / max(|H|, 1)` at the answer, dimensionless.
    pub residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SeawaterPhFlashResult {
    const CALC_ID: &'static str = "eos.seawater_ph_flash";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "enthalpy",
        "phase",
        "salinity",
        "iterations",
        "residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.brine_salinity_correction`.
#[derive(Debug, Clone, PartialEq)]
pub struct BrineSalinityCorrectionResult {
    /// Brine density over fresh-water density. Dimensionless.
    pub density_ratio: f64,
    /// Brine viscosity over fresh-water viscosity. Dimensionless.
    pub viscosity_ratio: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BrineSalinityCorrectionResult {
    const CALC_ID: &'static str = "eos.brine_salinity_correction";
    const FIELDS: &'static [&'static str] = &["density_ratio", "viscosity_ratio", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.brine_mass_fraction`.
#[derive(Debug, Clone, PartialEq)]
pub struct BrineMassFractionResult {
    /// NaCl mass fraction, kg/kg solution. Dimensionless.
    pub mass_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BrineMassFractionResult {
    const CALC_ID: &'static str = "eos.brine_mass_fraction";
    const FIELDS: &'static [&'static str] = &["mass_fraction", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.genrtl_modified_activity_coefficients`.
#[derive(Debug, Clone, PartialEq)]
pub struct GenrtlModifiedActivityCoefficientsResult {
    /// Each component's activity coefficient.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GenrtlModifiedActivityCoefficientsResult {
    const CALC_ID: &'static str = "eos.genrtl_modified_activity_coefficients";
    const FIELDS: &'static [&'static str] = &["gamma", "ln_gamma", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.genrtl_modified_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct GenrtlModifiedPhaseResult {
    /// Each component's activity coefficient.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The natural logarithm of each fugacity coefficient.
    pub ln_phi: Vec<f64>,
    /// The pure-component saturation pressure, zero on the Henry arm.
    pub p_sat: Vec<Pressure>,
    /// The Henry coefficient each Henry arm read, zero on the solvent arm.
    pub henry: Vec<Pressure>,
    /// The infinite-dilution activity coefficient each Henry arm divided by, one elsewhere.
    pub gamma_inf: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GenrtlModifiedPhaseResult {
    const CALC_ID: &'static str = "eos.genrtl_modified_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "ln_phi",
        "p_sat",
        "henry",
        "gamma_inf",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_unifac_psrk_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeUnifacPsrkPhaseResult {
    /// Each component's activity coefficient.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The natural logarithm of each fugacity coefficient.
    pub ln_phi: Vec<f64>,
    /// The pure-component saturation pressure, zero on the Henry arm.
    pub p_sat: Vec<Pressure>,
    /// The Henry coefficient each Henry arm read, zero on the solvent arm.
    pub henry: Vec<Pressure>,
    /// The infinite-dilution activity coefficient each Henry arm divided by, one elsewhere.
    pub gamma_inf: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeUnifacPsrkPhaseResult {
    const CALC_ID: &'static str = "eos.ge_unifac_psrk_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "ln_phi",
        "p_sat",
        "henry",
        "gamma_inf",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.ge_unifac_umrpru_phase`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeUnifacUmrpruPhaseResult {
    /// Each component's activity coefficient.
    pub gamma: Vec<f64>,
    /// The natural logarithm of each activity coefficient.
    pub ln_gamma: Vec<f64>,
    /// The natural logarithm of each fugacity coefficient.
    pub ln_phi: Vec<f64>,
    /// The pure-component saturation pressure, zero on the Henry arm.
    pub p_sat: Vec<Pressure>,
    /// The Henry coefficient each Henry arm read, zero on the solvent arm.
    pub henry: Vec<Pressure>,
    /// The infinite-dilution activity coefficient each Henry arm divided by, one elsewhere.
    pub gamma_inf: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for GeUnifacUmrpruPhaseResult {
    const CALC_ID: &'static str = "eos.ge_unifac_umrpru_phase";
    const FIELDS: &'static [&'static str] = &[
        "gamma",
        "ln_gamma",
        "ln_phi",
        "p_sat",
        "henry",
        "gamma_inf",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_srk_density`.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2SrkDensityResult {
    /// The stable-root density.
    pub density_kg_per_m3: MassDensity,
    /// The compressibility factor at that root.
    pub z_factor: f64,
    /// The molar volume at that root.
    pub molar_volume: MolarVolume,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2SrkDensityResult {
    const CALC_ID: &'static str = "eos.co2_srk_density";
    const FIELDS: &'static [&'static str] =
        &["density_kg_per_m3", "z_factor", "molar_volume", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_nitric_acid_kij_from_density`.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2NitricAcidKijFromDensityResult {
    /// The fitted interaction parameter.
    pub kij: f64,
    /// The density after the fit's clamp.
    pub clamped_density: MassDensity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2NitricAcidKijFromDensityResult {
    const CALC_ID: &'static str = "eos.co2_nitric_acid_kij_from_density";
    const FIELDS: &'static [&'static str] = &["kij", "clamped_density", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_sulfuric_acid_kij`.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2SulfuricAcidKijResult {
    /// The fitted interaction parameter.
    pub kij: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2SulfuricAcidKijResult {
    const CALC_ID: &'static str = "eos.co2_sulfuric_acid_kij";
    const FIELDS: &'static [&'static str] = &["kij", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.co2_nitric_acid_kij`.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2NitricAcidKijResult {
    /// The fitted interaction parameter.
    pub kij: f64,
    /// The pure-CO2 density the fit read.
    pub density_kg_per_m3: MassDensity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for Co2NitricAcidKijResult {
    const CALC_ID: &'static str = "eos.co2_nitric_acid_kij";
    const FIELDS: &'static [&'static str] = &["kij", "density_kg_per_m3", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.acid_solubility_in_co2_ppm`.
#[derive(Debug, Clone, PartialEq)]
pub struct AcidSolubilityInCo2PpmResult {
    /// The acid's mole fraction in the CO2 carrier, times `1e6`.
    pub ppm: f64,
    /// The liquid source's fugacity.
    pub liquid_fugacity: Pressure,
    /// The carrier's fugacity coefficient.
    pub carrier_fugacity_coefficient: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AcidSolubilityInCo2PpmResult {
    const CALC_ID: &'static str = "eos.acid_solubility_in_co2_ppm";
    const FIELDS: &'static [&'static str] = &[
        "ppm",
        "liquid_fugacity",
        "carrier_fugacity_coefficient",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.component_solubility_in_co2_ppm`.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentSolubilityInCo2PpmResult {
    /// The component's mole fraction in the CO2 carrier, times `1e6`.
    pub ppm: f64,
    /// The liquid source's fugacity.
    pub liquid_fugacity: Pressure,
    /// The carrier's fugacity coefficient.
    pub carrier_fugacity_coefficient: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ComponentSolubilityInCo2PpmResult {
    const CALC_ID: &'static str = "eos.component_solubility_in_co2_ppm";
    const FIELDS: &'static [&'static str] = &[
        "ppm",
        "liquid_fugacity",
        "carrier_fugacity_coefficient",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.electrolyte_phase_boundary_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct ElectrolytePhaseBoundaryPressureResult {
    /// The bracket's lower pressure, Pa.
    pub lower_bound: f64,
    /// The bracket's upper pressure, Pa.
    pub upper_bound: f64,
    /// The midpoint of the final bracket, Pa.
    pub boundary_value: f64,
    /// The final bracket's width, Pa.
    pub bracket_width: f64,
    /// Whether the target role was present at the lower bound.
    pub target_present_at_lower_bound: bool,
    /// The scanned pressure of the retained, target-present endpoint, Pa.
    pub target_present_value: f64,
    /// The target role's fraction at the retained endpoint.
    pub target_phase_fraction: f64,
    /// The target phase's NeqSim name.
    pub target_phase: String,
    /// Bisection steps taken.
    pub iterations: u32,
    /// Flashes taken, including the two bracket evaluations.
    pub flash_evaluations: u32,
    /// The lower bound's present-role topology, in the class's sorted label form.
    pub lower_topology: String,
    /// The upper bound's present-role topology.
    pub upper_topology: String,
    /// The worst material-balance residual at the retained endpoint.
    pub max_material_balance_residual: f64,
    /// The worst phase normalization residual at the retained endpoint.
    pub max_phase_normalization_residual: f64,
    /// The summed ionic charge molality of the aqueous role, mol/kg.
    pub aqueous_charge_molality: f64,
    /// The worst ionic mole fraction outside the aqueous role.
    pub max_ion_mole_fraction_outside_aqueous: f64,
    /// The worst max-minus-min log-fugacity spread across the material roles.
    pub max_log_fugacity_residual: f64,
    /// The class's elemental-balance residual; zero on this route.
    pub max_absolute_element_balance_residual: f64,
    /// The class's reaction-log residual; zero on this route.
    pub max_absolute_reaction_log_residual: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ElectrolytePhaseBoundaryPressureResult {
    const CALC_ID: &'static str = "eos.electrolyte_phase_boundary_pressure";
    const FIELDS: &'static [&'static str] = &[
        "lower_bound",
        "upper_bound",
        "boundary_value",
        "bracket_width",
        "target_present_at_lower_bound",
        "target_present_value",
        "target_phase_fraction",
        "target_phase",
        "iterations",
        "flash_evaluations",
        "lower_topology",
        "upper_topology",
        "max_material_balance_residual",
        "max_phase_normalization_residual",
        "aqueous_charge_molality",
        "max_ion_mole_fraction_outside_aqueous",
        "max_log_fugacity_residual",
        "max_absolute_element_balance_residual",
        "max_absolute_reaction_log_residual",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.won_wax_fugacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct WonWaxFugacityResult {
    /// Each component's solid fugacity coefficient, `1e30` for a non-former.
    pub fugacity_coefficient: Vec<f64>,
    /// Each former's activity coefficient, and one for a non-former.
    pub activity_coefficient: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WonWaxFugacityResult {
    const CALC_ID: &'static str = "eos.won_wax_fugacity";
    const FIELDS: &'static [&'static str] =
        &["fugacity_coefficient", "activity_coefficient", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.wilson_wax_fugacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct WilsonWaxFugacityResult {
    /// Each component's solid fugacity coefficient, `1e30` for a non-former.
    pub fugacity_coefficient: Vec<f64>,
    /// Each former's activity coefficient, and one for a non-former.
    pub activity_coefficient: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WilsonWaxFugacityResult {
    const CALC_ID: &'static str = "eos.wilson_wax_fugacity";
    const FIELDS: &'static [&'static str] =
        &["fugacity_coefficient", "activity_coefficient", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.wax_appearance_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaxAppearanceTemperatureResult {
    /// The warm endpoint of the bracket, where the wax is absent.
    pub wax_temperature: ThermodynamicTemperature,
    /// The cold endpoint, where the wax is present.
    pub bracket_lower: ThermodynamicTemperature,
    /// The warm endpoint.
    pub bracket_upper: ThermodynamicTemperature,
    /// Trial flashes taken.
    pub flash_evaluations: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaxAppearanceTemperatureResult {
    const CALC_ID: &'static str = "eos.wax_appearance_temperature";
    const FIELDS: &'static [&'static str] = &[
        "wax_temperature",
        "bracket_lower",
        "bracket_upper",
        "flash_evaluations",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One point of a wax fraction curve.
#[derive(Debug, Clone, PartialEq)]
pub struct WaxCurvePoint {
    /// The grid temperature.
    pub temperature: ThermodynamicTemperature,
    /// The raw wax mass fraction, absent where the flash failed.
    pub raw_wax_fraction: Option<f64>,
    /// The monotonicity-enforced fraction, absent where the flash failed.
    pub wax_fraction: Option<f64>,
    /// The failure's message, where the point failed.
    pub failure: Option<String>,
}

/// Result of `eos.wax_fraction_curve`.
#[derive(Debug, Clone, PartialEq)]
pub struct WaxFractionCurveResult {
    /// The grid's points, from the warmest to the coldest.
    pub points: Vec<WaxCurvePoint>,
    /// The grid-interpolated appearance temperature, absent where the grid cannot bracket it.
    pub wax_appearance_temperature: Option<ThermodynamicTemperature>,
    /// How many points the flash answered.
    pub successful_points: u32,
    /// How many points the flash refused.
    pub failed_points: u32,
    /// Monotonicity corrections applied.
    pub monotonicity_corrections: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for WaxFractionCurveResult {
    const CALC_ID: &'static str = "eos.wax_fraction_curve";
    const FIELDS: &'static [&'static str] = &[
        "points",
        "wax_appearance_temperature",
        "successful_points",
        "failed_points",
        "monotonicity_corrections",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.coutinho_wax_fugacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoutinhoWaxFugacityResult {
    /// Each component's solid fugacity coefficient, `1e50` for a non-former.
    pub fugacity_coefficient: Vec<f64>,
    /// Each former's activity coefficient, and one for a non-former.
    pub activity_coefficient: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for CoutinhoWaxFugacityResult {
    const CALC_ID: &'static str = "eos.coutinho_wax_fugacity";
    const FIELDS: &'static [&'static str] =
        &["fugacity_coefficient", "activity_coefficient", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.silica_scale_saturation`.
#[derive(Debug, Clone, PartialEq)]
pub struct SilicaScaleSaturationResult {
    /// The decimal-log saturation index; `-inf` when silica is absent.
    pub saturation_index: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SilicaScaleSaturationResult {
    const CALC_ID: &'static str = "eos.silica_scale_saturation";
    const FIELDS: &'static [&'static str] = &["saturation_index", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.silica_dissolution_constant`.
#[derive(Debug, Clone, PartialEq)]
pub struct SilicaDissolutionConstantResult {
    /// The decimal logarithm of the dissolution constant at 1 atm.
    pub log10_dissolution_constant: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SilicaDissolutionConstantResult {
    const CALC_ID: &'static str = "eos.silica_dissolution_constant";
    const FIELDS: &'static [&'static str] = &["log10_dissolution_constant", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The naphthenate risk classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NaphthenateRisk {
    /// The pH is more than 0.5 units below every onset pH.
    NoRisk,
    /// The pH is within 0.5 units below an onset pH.
    LowRisk,
    /// The calcium carboxylate soap of the monoprotic acids is supersaturated.
    SoapRisk,
    /// The ARN calcium naphthenate is supersaturated.
    ArnDepositRisk,
}

impl NaphthenateRisk {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoRisk => "no_risk",
            Self::LowRisk => "low_risk",
            Self::SoapRisk => "soap_risk",
            Self::ArnDepositRisk => "arn_deposit_risk",
        }
    }

    /// The class's own description of the band.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::NoRisk => "No naphthenate or soap formation expected",
            Self::LowRisk => "Close to onset - sensitive to pH increase from CO2 flashing",
            Self::SoapRisk => {
                "Calcium carboxylate soap or sludge formation, emulsion stabilisation"
            }
            Self::ArnDepositRisk => "ARN calcium naphthenate deposition",
        }
    }
}

/// Result of `eos.naphthenate_precipitation_model`.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenatePrecipitationModelResult {
    /// The equilibrium water pH.
    pub water_ph: f64,
    /// The water pH before salt precipitation.
    pub water_ph_before_precipitation: f64,
    /// The ionic strength used for the activity coefficients, mol/m3.
    pub ionic_strength: f64,
    /// The calcium soap's saturation ratio before precipitation.
    pub calcium_soap_saturation_ratio: f64,
    /// The ARN calcium naphthenate's saturation ratio before precipitation.
    pub arn_saturation_ratio: f64,
    /// The calcium soap's saturation ratio after precipitation.
    pub equilibrium_calcium_soap_saturation_ratio: f64,
    /// The ARN calcium naphthenate's saturation ratio after precipitation.
    pub equilibrium_arn_saturation_ratio: f64,
    /// The water pH above which the calcium soap is supersaturated, absent when unreached.
    pub calcium_soap_onset_ph: Option<f64>,
    /// The water pH above which the ARN salt is supersaturated, absent without ARN or calcium.
    pub arn_onset_ph: Option<f64>,
    /// The precipitated calcium soap's mass, kg/m3 oil.
    pub precipitated_calcium_soap_mass: f64,
    /// The precipitated ARN calcium naphthenate's mass, kg/m3 oil.
    pub precipitated_arn_naphthenate_mass: f64,
    /// The fraction of the ARN tetraacid that precipitated.
    pub precipitated_arn_fraction: f64,
    /// The fraction of the monoprotic acid that precipitated as calcium soap.
    pub precipitated_acid_fraction: f64,
    /// The aqueous organic acid concentration, kg/m3 water.
    pub aqueous_organic_acid_concentration: f64,
    /// The free calcium concentration, kg/m3 water.
    pub free_calcium_concentration: f64,
    /// The risk classification.
    pub risk: NaphthenateRisk,
    /// The class's description of the risk band.
    pub risk_description: String,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for NaphthenatePrecipitationModelResult {
    const CALC_ID: &'static str = "eos.naphthenate_precipitation_model";
    const FIELDS: &'static [&'static str] = &[
        "water_ph",
        "water_ph_before_precipitation",
        "ionic_strength",
        "calcium_soap_saturation_ratio",
        "arn_saturation_ratio",
        "equilibrium_calcium_soap_saturation_ratio",
        "equilibrium_arn_saturation_ratio",
        "calcium_soap_onset_ph",
        "arn_onset_ph",
        "precipitated_calcium_soap_mass",
        "precipitated_arn_naphthenate_mass",
        "precipitated_arn_fraction",
        "precipitated_acid_fraction",
        "aqueous_organic_acid_concentration",
        "free_calcium_concentration",
        "risk",
        "risk_description",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// One fitted parameter of the naphthenate regression.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenateFitParameterRow {
    /// The parameter's name.
    pub parameter: String,
    /// Its fitted value.
    pub value: f64,
    /// Its standard error, absent where the data do not determine it.
    pub standard_error: Option<f64>,
}

/// Result of `eos.naphthenate_model_fitting`.
#[derive(Debug, Clone, PartialEq)]
pub struct NaphthenateModelFittingResult {
    /// The fitted parameters, empty when the fit was rejected.
    pub fitted_parameters: Vec<NaphthenateFitParameterRow>,
    /// The number of observations.
    pub observation_count: u32,
    /// The weighted sum of squared residuals, absent when the fit was rejected.
    pub chi_square: Option<f64>,
    /// The root mean square weighted residual, absent when the fit was rejected.
    pub root_mean_square_weighted_residual: Option<f64>,
    /// The model values of the observations after the fit, empty when rejected.
    pub calculated_values: Vec<f64>,
    /// Whether the fit completed and the model gives a value for every observation.
    pub converged: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for NaphthenateModelFittingResult {
    const CALC_ID: &'static str = "eos.naphthenate_model_fitting";
    const FIELDS: &'static [&'static str] = &[
        "fitted_parameters",
        "observation_count",
        "chi_square",
        "root_mean_square_weighted_residual",
        "calculated_values",
        "converged",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.asphaltene_solid_calibration`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneSolidCalibrationResult {
    /// The solid molar volume, m3/mol.
    pub solid_molar_volume: f64,
    /// The effective solid enthalpy, J/mol.
    pub solid_enthalpy: f64,
    /// The asphaltene's reference fugacity, `ln(bar)`.
    pub ln_reference_fugacity: f64,
    /// The reference temperature, K.
    pub reference_temperature: f64,
    /// The reference pressure, Pa.
    pub reference_pressure: f64,
    /// The interaction exponent.
    pub kij_exponent: f64,
    /// The size-asymmetry interaction parameter of each row.
    pub interaction_parameters: Vec<f64>,
    /// The asphaltene component's name.
    pub asphaltene_component: String,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AsphalteneSolidCalibrationResult {
    const CALC_ID: &'static str = "eos.asphaltene_solid_calibration";
    const FIELDS: &'static [&'static str] = &[
        "solid_molar_volume",
        "solid_enthalpy",
        "ln_reference_fugacity",
        "reference_temperature",
        "reference_pressure",
        "kij_exponent",
        "interaction_parameters",
        "asphaltene_component",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.asphaltene_solid_model`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneSolidModelResult {
    /// The asphaltene's fugacity in the fluid, `ln(bar)`.
    pub ln_asphaltene_fugacity: f64,
    /// The solid's fugacity, `ln(bar)`.
    pub ln_solid_fugacity: f64,
    /// `ln(f_L / f_s)`; positive means the asphaltene precipitates.
    pub supersaturation: f64,
    /// The precipitated fraction of the asphaltene.
    pub precipitated_fraction: f64,
    /// Whether a flashed phase is more than half asphaltene by mass.
    pub asphaltene_liquid_split: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AsphalteneSolidModelResult {
    const CALC_ID: &'static str = "eos.asphaltene_solid_model";
    const FIELDS: &'static [&'static str] = &[
        "ln_asphaltene_fugacity",
        "ln_solid_fugacity",
        "supersaturation",
        "precipitated_fraction",
        "asphaltene_liquid_split",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.asphaltene_solid_onset`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneSolidOnsetResult {
    /// The upper onset pressure, Pa, absent when no crossing is found.
    pub upper_onset_pressure: Option<f64>,
    /// The lower onset pressure, Pa, absent when no crossing is found.
    pub lower_onset_pressure: Option<f64>,
    /// Whether the maximum pressure is itself supersaturated.
    pub unstable_at_maximum_pressure: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AsphalteneSolidOnsetResult {
    const CALC_ID: &'static str = "eos.asphaltene_solid_onset";
    const FIELDS: &'static [&'static str] = &[
        "upper_onset_pressure",
        "lower_onset_pressure",
        "unstable_at_maximum_pressure",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.asphaltene_onset_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneOnsetTemperatureResult {
    /// The onset temperature, K, absent when no transition is found.
    pub onset_temperature: Option<f64>,
    /// Whether a transition was found.
    pub onset_found: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AsphalteneOnsetTemperatureResult {
    const CALC_ID: &'static str = "eos.asphaltene_onset_temperature";
    const FIELDS: &'static [&'static str] = &["onset_temperature", "onset_found", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.asphaltene_onset_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneOnsetPressureResult {
    /// The upper onset pressure, Pa, absent when the range holds no transition.
    pub onset_pressure: Option<f64>,
    /// The lower onset pressure where the precipitate re-dissolves, Pa, absent when it
    /// persists to the search's minimum.
    pub lower_onset_pressure: Option<f64>,
    /// Whether an upper onset was found.
    pub onset_found: bool,
    /// The asphaltene inventory's precipitated fraction just below the onset.
    pub precipitated_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AsphalteneOnsetPressureResult {
    const CALC_ID: &'static str = "eos.asphaltene_onset_pressure";
    const FIELDS: &'static [&'static str] = &[
        "onset_pressure",
        "lower_onset_pressure",
        "onset_found",
        "precipitated_fraction",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Which of the onset function's three finite answers a call produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsphalteneOnsetKind {
    /// A solid-stability transition was bracketed and bisected.
    Onset,
    /// The start pressure was already precipitated, so the function answered it.
    StartPrecipitated,
    /// The scan reached its minimum pressure without a transition, so it answered it.
    NoOnset,
}

impl AsphalteneOnsetKind {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Onset => "onset",
            Self::StartPrecipitated => "start_precipitated",
            Self::NoOnset => "no_onset",
        }
    }
}

/// Result of `eos.asphaltene_onset_function`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneOnsetFunctionResult {
    /// The onset pressure, Pa; the start or the minimum when no transition was found.
    pub onset_pressure: f64,
    /// Which of the three finite answers was returned.
    pub kind: AsphalteneOnsetKind,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AsphalteneOnsetFunctionResult {
    const CALC_ID: &'static str = "eos.asphaltene_onset_function";
    const FIELDS: &'static [&'static str] = &["onset_pressure", "kind", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// `AsphalteneStabilityAnalyzer.AsphalteneRisk`, the analyzer's five bands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsphalteneRisk {
    /// No significant risk.
    Stable,
    /// Minor precipitation possible.
    LowRisk,
    /// Asphaltene management may be needed.
    ModerateRisk,
    /// Significant precipitation expected.
    HighRisk,
    /// Extensive mitigation required.
    SevereRisk,
}

impl AsphalteneRisk {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::LowRisk => "low_risk",
            Self::ModerateRisk => "moderate_risk",
            Self::HighRisk => "high_risk",
            Self::SevereRisk => "severe_risk",
        }
    }

    /// The class's own description of the band.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Stable => "Stable - No asphaltene issues expected",
            Self::LowRisk => "Low Risk - Minor precipitation possible",
            Self::ModerateRisk => "Moderate Risk - Consider asphaltene management",
            Self::HighRisk => "High Risk - Significant precipitation expected",
            Self::SevereRisk => "Severe Risk - Extensive mitigation required",
        }
    }
}

/// One point of the asphaltene precipitation envelope.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneEnvelopeRow {
    /// The temperature, K.
    pub temperature: f64,
    /// The upper onset pressure at that temperature, Pa, absent where the search failed.
    pub upper_onset: Option<f64>,
    /// The lower onset pressure, Pa, absent where none was found.
    pub lower_onset: Option<f64>,
    /// The bubble-point pressure at that temperature, Pa.
    pub bubble_point: Option<f64>,
}

/// Result of `eos.asphaltene_stability`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneStabilityResult {
    /// The Colloidal Instability Index, absent when no SARA set was given.
    pub cii: Option<f64>,
    /// The resin-to-asphaltene ratio, absent when no SARA set was given.
    pub resin_ratio: Option<f64>,
    /// The SARA stability band; MODERATE when no SARA set was given.
    pub sara_risk: AsphalteneRisk,
    /// The De Boer band mapped onto the analyzer's five, when its inputs were given.
    pub de_boer_risk: Option<AsphalteneRisk>,
    /// The De Boer risk index, absent when the reservoir is below saturation.
    pub de_boer_index: Option<f64>,
    /// The upper onset pressure at the input temperature, Pa.
    pub onset_pressure: Option<f64>,
    /// The lower onset pressure, Pa.
    pub lower_onset_pressure: Option<f64>,
    /// The onset temperature at the input pressure, K.
    pub onset_temperature: Option<f64>,
    /// The bubble-point pressure at the input temperature, Pa.
    pub bubble_point_pressure: Option<f64>,
    /// The precipitation envelope, empty when its range was not given.
    pub envelope: Vec<AsphalteneEnvelopeRow>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// How the comparison's thermodynamic onset search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsphalteneOnsetStatus {
    /// An upper onset was bracketed.
    Converged,
    /// The scan completed and found no transition.
    NotFound,
    /// The search could not run: no characterized asphaltene, or a state it refused.
    Unavailable,
}

impl AsphalteneOnsetStatus {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Converged => "converged",
            Self::NotFound => "not_found",
            Self::Unavailable => "unavailable",
        }
    }
}

/// The comparison's three-method verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsphalteneComparisonVerdict {
    /// None of the three methods flagged a problem.
    AllLowRisk,
    /// All three did.
    AllHighRisk,
    /// The methods disagree.
    Disagree,
}

impl AsphalteneComparisonVerdict {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AllLowRisk => "all_low_risk",
            Self::AllHighRisk => "all_high_risk",
            Self::Disagree => "disagree",
        }
    }
}

/// The comparison's confidence in its verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsphalteneComparisonConfidence {
    /// The three methods agreed.
    High,
    /// They did not.
    Moderate,
}

impl AsphalteneComparisonConfidence {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Moderate => "moderate",
        }
    }
}

/// Result of `eos.asphaltene_method_comparison`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneMethodComparisonResult {
    /// The bubble-point pressure at the reservoir temperature, Pa.
    pub bubble_point_pressure: Option<f64>,
    /// The in-situ oil density at the reservoir state, kg/m3.
    pub in_situ_density: Option<f64>,
    /// The De Boer API gravity, absent when the density gives no positive specific gravity.
    pub api_gravity: Option<f64>,
    /// The De Boer band mapped onto the analyzer's five.
    pub de_boer_risk: Option<AsphalteneRisk>,
    /// The De Boer risk index.
    pub de_boer_index: Option<f64>,
    /// The Colloidal Instability Index, absent when no SARA set was given.
    pub cii: Option<f64>,
    /// The resin-to-asphaltene ratio, absent when no SARA set was given.
    pub resin_ratio: Option<f64>,
    /// The SARA stability band; MODERATE when no SARA set was given.
    pub sara_risk: AsphalteneRisk,
    /// The thermodynamic onset pressure, Pa, absent unless the search converged.
    pub onset_pressure: Option<f64>,
    /// How the onset search ended.
    pub onset_status: AsphalteneOnsetStatus,
    /// The three-method verdict.
    pub verdict: AsphalteneComparisonVerdict,
    /// Its confidence.
    pub confidence: AsphalteneComparisonConfidence,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AsphalteneMethodComparisonResult {
    const CALC_ID: &'static str = "eos.asphaltene_method_comparison";
    const FIELDS: &'static [&'static str] = &[
        "bubble_point_pressure",
        "in_situ_density",
        "api_gravity",
        "de_boer_risk",
        "de_boer_index",
        "cii",
        "resin_ratio",
        "sara_risk",
        "onset_pressure",
        "onset_status",
        "verdict",
        "confidence",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The benchmark's four screening arms (the class's CPA and Pedersen arms are a caller's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkMethod {
    /// The De Boer undersaturation plot.
    DeBoer,
    /// The SARA Colloidal Instability Index.
    SaraCii,
    /// The refractive-index screen.
    RefractiveIndex,
    /// The Flory-Huggins regular solution.
    FloryHuggins,
}

impl BenchmarkMethod {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeBoer => "de_boer",
            Self::SaraCii => "sara_cii",
            Self::RefractiveIndex => "refractive_index",
            Self::FloryHuggins => "flory_huggins",
        }
    }
}

/// The benchmark's consensus over its method rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkConsensus {
    /// At least 60 % of the methods are stable.
    Stable,
    /// At least 60 % are high risk.
    HighRisk,
    /// Neither reaches 60 %.
    Inconclusive,
}

impl BenchmarkConsensus {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::HighRisk => "high_risk",
            Self::Inconclusive => "inconclusive",
        }
    }
}

/// One arm's row in the benchmark.
#[derive(Debug, Clone, PartialEq)]
pub struct BenchmarkMethodRow {
    /// Which arm.
    pub method: BenchmarkMethod,
    /// The class's own risk name for that arm.
    pub risk: String,
    /// The onset pressure, Pa, where the arm has one.
    pub onset_pressure: Option<f64>,
    /// The bubble-point pressure, Pa, where the arm has one.
    pub bubble_point_pressure: Option<f64>,
    /// The absolute error against the measured onset, Pa.
    pub absolute_error: Option<f64>,
    /// The relative error, per cent.
    pub relative_error: Option<f64>,
}

/// One pair of arms in the agreement matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct BenchmarkAgreementRow {
    /// The first arm.
    pub method_a: BenchmarkMethod,
    /// The second arm.
    pub method_b: BenchmarkMethod,
    /// Whether their risk bands agree in the class's broad sense.
    pub agrees: bool,
}

/// One point of the Flory-Huggins precipitation curve.
#[derive(Debug, Clone, PartialEq)]
pub struct BenchmarkCurveRow {
    /// The arm the curve belongs to.
    pub method: BenchmarkMethod,
    /// The pressure, Pa.
    pub pressure: f64,
    /// The precipitated mass percentage of the oil.
    pub precipitated_wt_percent: f64,
}

/// One of the seven hard-coded literature cases.
#[derive(Debug, Clone, PartialEq)]
pub struct LiteratureCaseRow {
    /// The case's label.
    pub label: String,
    /// Its literature reference.
    pub reference: String,
    /// The reservoir pressure, Pa.
    pub reservoir_pressure: f64,
    /// The reservoir temperature, K.
    pub reservoir_temperature: f64,
    /// The bubble-point pressure, Pa.
    pub bubble_point: f64,
    /// The measured onset pressure, Pa.
    pub measured_onset: f64,
    /// The in-situ density, kg/m3.
    pub in_situ_density: f64,
    /// The SARA saturates fraction.
    pub sara_saturates: f64,
    /// The SARA aromatics fraction.
    pub sara_aromatics: f64,
    /// The SARA resins fraction.
    pub sara_resins: f64,
    /// The SARA asphaltenes fraction.
    pub sara_asphaltenes: f64,
    /// The API gravity.
    pub api_gravity: f64,
    /// The oil's description.
    pub oil_description: String,
    /// The field observation the case records.
    pub field_observation: String,
}

/// Result of `eos.asphaltene_multi_method_benchmark`.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneBenchmarkResult {
    /// The arms the inputs supported, in the class's order.
    pub methods: Vec<BenchmarkMethodRow>,
    /// The pairwise agreement matrix.
    pub agreement: Vec<BenchmarkAgreementRow>,
    /// The Flory-Huggins precipitation curve.
    pub curves: Vec<BenchmarkCurveRow>,
    /// How many rows the class counts as stable.
    pub stable_count: f64,
    /// How many it counts as moderate.
    pub moderate_count: f64,
    /// How many it counts as high risk.
    pub high_risk_count: f64,
    /// The consensus, absent when no arm ran.
    pub consensus: Option<BenchmarkConsensus>,
    /// How many arms produced a finite onset.
    pub methods_with_onset: Option<f64>,
    /// The mean absolute error, Pa.
    pub aad: Option<f64>,
    /// The mean absolute relative error, per cent.
    pub aard: Option<f64>,
    /// The root-mean-square error, Pa.
    pub rmsd: Option<f64>,
    /// The largest absolute error, Pa.
    pub max_error: Option<f64>,
    /// The best arm.
    pub best_method: Option<BenchmarkMethod>,
    /// Its error, Pa.
    pub best_method_error: Option<f64>,
    /// The worst arm.
    pub worst_method: Option<BenchmarkMethod>,
    /// Its error, Pa.
    pub worst_method_error: Option<f64>,
    /// The seven literature cases.
    pub literature_cases: Vec<LiteratureCaseRow>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AsphalteneBenchmarkResult {
    const CALC_ID: &'static str = "eos.asphaltene_multi_method_benchmark";
    const FIELDS: &'static [&'static str] = &[
        "methods",
        "agreement",
        "curves",
        "stable_count",
        "moderate_count",
        "high_risk_count",
        "consensus",
        "methods_with_onset",
        "aad",
        "aard",
        "rmsd",
        "max_error",
        "best_method",
        "best_method_error",
        "worst_method",
        "worst_method_error",
        "literature_cases",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

impl CalcResult for AsphalteneStabilityResult {
    const CALC_ID: &'static str = "eos.asphaltene_stability";
    const FIELDS: &'static [&'static str] = &[
        "cii",
        "resin_ratio",
        "sara_risk",
        "de_boer_risk",
        "de_boer_index",
        "onset_pressure",
        "lower_onset_pressure",
        "onset_temperature",
        "bubble_point_pressure",
        "envelope",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.flory_huggins_asphaltene`.
#[derive(Debug, Clone, PartialEq)]
pub struct FloryHugginsAsphalteneResult {
    /// The flashed oil phase's density.
    pub oil_density: MassDensity,
    /// Its molar volume.
    pub oil_molar_volume: MolarVolume,
    /// The feed's mass over the oil phase's mass.
    pub oil_mass_ratio: f64,
    /// The liquid solubility parameter, in NeqSim's MPa^0.5.
    pub liquid_solubility_parameter: f64,
    /// The Flory-Huggins interaction parameter.
    pub chi: f64,
    /// The dissolved asphaltene volume fraction at the limit.
    pub max_dissolved_volume_fraction: f64,
    /// The precipitated asphaltene mass fraction of the oil.
    pub precipitated_mass_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FloryHugginsAsphalteneResult {
    const CALC_ID: &'static str = "eos.flory_huggins_asphaltene";
    const FIELDS: &'static [&'static str] = &[
        "oil_density",
        "oil_molar_volume",
        "oil_mass_ratio",
        "liquid_solubility_parameter",
        "chi",
        "max_dissolved_volume_fraction",
        "precipitated_mass_fraction",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.flory_huggins_asphaltene_onset`.
#[derive(Debug, Clone, PartialEq)]
pub struct FloryHugginsAsphalteneOnsetResult {
    /// The upper onset pressure, absent when no crossing is found.
    pub onset_pressure: Option<Pressure>,
    /// The lower onset pressure, absent when no crossing is found.
    pub lower_onset_pressure: Option<Pressure>,
    /// Whether an upper onset was found.
    pub onset_found: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FloryHugginsAsphalteneOnsetResult {
    const CALC_ID: &'static str = "eos.flory_huggins_asphaltene_onset";
    const FIELDS: &'static [&'static str] = &[
        "onset_pressure",
        "lower_onset_pressure",
        "onset_found",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The De Boer plot's risk classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeBoerRisk {
    /// No asphaltene problems expected.
    NoProblem,
    /// Minor asphaltene issues possible.
    SlightProblem,
    /// Asphaltene management recommended.
    ModerateProblem,
    /// Significant asphaltene precipitation expected.
    SevereProblem,
}

impl DeBoerRisk {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoProblem => "no_problem",
            Self::SlightProblem => "slight_problem",
            Self::ModerateProblem => "moderate_problem",
            Self::SevereProblem => "severe_problem",
        }
    }

    /// The class's own description of the band.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::NoProblem => "No Problem - Asphaltene precipitation unlikely",
            Self::SlightProblem => "Slight Problem - Minor asphaltene issues possible",
            Self::ModerateProblem => "Moderate Problem - Asphaltene management recommended",
            Self::SevereProblem => "Severe Problem - Significant asphaltene precipitation expected",
        }
    }
}

/// Result of `eos.de_boer_boundaries`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeBoerBoundariesResult {
    /// The no-problem boundary, capped at the slight one.
    pub no_problem_pressure: Pressure,
    /// The slight-problem boundary.
    pub slight_pressure: Pressure,
    /// The severe-problem boundary.
    pub severe_pressure: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for DeBoerBoundariesResult {
    const CALC_ID: &'static str = "eos.de_boer_boundaries";
    const FIELDS: &'static [&'static str] = &[
        "no_problem_pressure",
        "slight_pressure",
        "severe_pressure",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.de_boer_asphaltene_screening`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeBoerAsphalteneScreeningResult {
    /// The reservoir pressure minus the saturation pressure.
    pub undersaturation_pressure: Pressure,
    /// The no-problem boundary at the in-situ density, the risk index's denominator.
    pub critical_undersaturation_pressure: Pressure,
    /// The API gravity, absent when the specific gravity is not positive.
    pub api_gravity: Option<f64>,
    /// The undersaturation over the critical one, scaled by the asphaltene content.
    pub risk_index: f64,
    /// The risk classification.
    pub risk: DeBoerRisk,
    /// The class's description of the risk band.
    pub risk_description: String,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for DeBoerAsphalteneScreeningResult {
    const CALC_ID: &'static str = "eos.de_boer_asphaltene_screening";
    const FIELDS: &'static [&'static str] = &[
        "undersaturation_pressure",
        "critical_undersaturation_pressure",
        "api_gravity",
        "risk_index",
        "risk",
        "risk_description",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The refractive-index stability classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiStability {
    /// A large refractive-index margin; precipitation very unlikely.
    VeryStable,
    /// An adequate margin for normal operations.
    Stable,
    /// A small margin; monitor during pressure changes.
    Marginal,
    /// The refractive index is near or below the onset; precipitation likely.
    Unstable,
    /// The refractive index is well below the onset; severe precipitation expected.
    HighlyUnstable,
}

impl RiStability {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VeryStable => "very_stable",
            Self::Stable => "stable",
            Self::Marginal => "marginal",
            Self::Unstable => "unstable",
            Self::HighlyUnstable => "highly_unstable",
        }
    }

    /// The class's own description of the band.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::VeryStable => "Very Stable - Large RI margin, precipitation very unlikely",
            Self::Stable => "Stable - Adequate RI margin for normal operations",
            Self::Marginal => "Marginal - Small RI margin, monitor during pressure changes",
            Self::Unstable => "Unstable - RI near or below onset, precipitation likely",
            Self::HighlyUnstable => {
                "Highly Unstable - RI well below onset, severe precipitation expected"
            }
        }
    }
}

/// Result of `eos.refractive_index_from_density`.
#[derive(Debug, Clone, PartialEq)]
pub struct RefractiveIndexFromDensityResult {
    /// The refractive index estimated from the density.
    pub refractive_index: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for RefractiveIndexFromDensityResult {
    const CALC_ID: &'static str = "eos.refractive_index_from_density";
    const FIELDS: &'static [&'static str] = &["refractive_index", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.refractive_index_onset_from_sara`.
#[derive(Debug, Clone, PartialEq)]
pub struct RefractiveIndexOnsetFromSaraResult {
    /// The onset refractive index estimated from the SARA fractions.
    pub onset_refractive_index: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for RefractiveIndexOnsetFromSaraResult {
    const CALC_ID: &'static str = "eos.refractive_index_onset_from_sara";
    const FIELDS: &'static [&'static str] = &["onset_refractive_index", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.refractive_index_stability`.
#[derive(Debug, Clone, PartialEq)]
pub struct RefractiveIndexStabilityResult {
    /// The oil's refractive index minus the onset's, absent without both.
    pub stability_margin: Option<f64>,
    /// The stability classification.
    pub stability: RiStability,
    /// The class's description of the band.
    pub stability_description: String,
    /// The critical dilution ratio, absent unless the heptane fraction is inside `(0, 1)`.
    pub critical_dilution_ratio: Option<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for RefractiveIndexStabilityResult {
    const CALC_ID: &'static str = "eos.refractive_index_stability";
    const FIELDS: &'static [&'static str] = &[
        "stability_margin",
        "stability",
        "stability_description",
        "critical_dilution_ratio",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.humid_air_saturation_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct HumidAirSaturationPressureResult {
    /// The saturation pressure of water at `T`. Pa.
    pub p_sat: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HumidAirSaturationPressureResult {
    const CALC_ID: &'static str = "eos.humid_air_saturation_pressure";
    const FIELDS: &'static [&'static str] = &["p_sat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.humid_air_humidity_ratio`.
#[derive(Debug, Clone, PartialEq)]
pub struct HumidAirHumidityRatioResult {
    /// The humidity ratio, kg of water per kg of dry air. Dimensionless.
    pub humidity_ratio: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HumidAirHumidityRatioResult {
    const CALC_ID: &'static str = "eos.humid_air_humidity_ratio";
    const FIELDS: &'static [&'static str] = &["humidity_ratio", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.humid_air_relative_humidity`.
#[derive(Debug, Clone, PartialEq)]
pub struct HumidAirRelativeHumidityResult {
    /// The relative humidity as a fraction. Dimensionless.
    pub relative_humidity: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HumidAirRelativeHumidityResult {
    const CALC_ID: &'static str = "eos.humid_air_relative_humidity";
    const FIELDS: &'static [&'static str] = &["relative_humidity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.humid_air_dew_point`.
#[derive(Debug, Clone, PartialEq)]
pub struct HumidAirDewPointResult {
    /// The water dew-point temperature. K.
    pub dew_point: ThermodynamicTemperature,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HumidAirDewPointResult {
    const CALC_ID: &'static str = "eos.humid_air_dew_point";
    const FIELDS: &'static [&'static str] = &["dew_point", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.humid_air_enthalpy`.
#[derive(Debug, Clone, PartialEq)]
pub struct HumidAirEnthalpyResult {
    /// The specific enthalpy on a dry-air basis. J/kg.
    pub enthalpy: AvailableEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HumidAirEnthalpyResult {
    const CALC_ID: &'static str = "eos.humid_air_enthalpy";
    const FIELDS: &'static [&'static str] = &["enthalpy", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.humid_air_saturated_heat_capacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct HumidAirSaturatedHeatCapacityResult {
    /// The saturated humid-air specific heat capacity. J/(kg*K).
    pub heat_capacity: SpecificHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HumidAirSaturatedHeatCapacityResult {
    const CALC_ID: &'static str = "eos.humid_air_saturated_heat_capacity";
    const FIELDS: &'static [&'static str] = &["heat_capacity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.sulfur_allotrope_distribution`.
#[derive(Debug, Clone, PartialEq)]
pub struct SulfurAllotropeDistributionResult {
    /// The equilibrium mole fraction of S2. Dimensionless.
    pub s2_fraction: f64,
    /// The equilibrium mole fraction of S3. Dimensionless.
    pub s3_fraction: f64,
    /// The equilibrium mole fraction of S4. Dimensionless.
    pub s4_fraction: f64,
    /// The equilibrium mole fraction of S5. Dimensionless.
    pub s5_fraction: f64,
    /// The equilibrium mole fraction of S6. Dimensionless.
    pub s6_fraction: f64,
    /// The equilibrium mole fraction of S7. Dimensionless.
    pub s7_fraction: f64,
    /// The equilibrium mole fraction of S8. Dimensionless.
    pub s8_fraction: f64,
    /// The mean number of sulfur atoms per vapour molecule. Dimensionless.
    pub mean_sulfur_atoms: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SulfurAllotropeDistributionResult {
    const CALC_ID: &'static str = "eos.sulfur_allotrope_distribution";
    const FIELDS: &'static [&'static str] = &[
        "s2_fraction",
        "s3_fraction",
        "s4_fraction",
        "s5_fraction",
        "s6_fraction",
        "s7_fraction",
        "s8_fraction",
        "mean_sulfur_atoms",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.sulfur_vapor_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct SulfurVaporPressureResult {
    /// The equilibrium sulfur vapour pressure. Pa.
    pub vapour_pressure: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SulfurVaporPressureResult {
    const CALC_ID: &'static str = "eos.sulfur_vapor_pressure";
    const FIELDS: &'static [&'static str] = &["vapour_pressure", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.sulfur_dew_point`.
#[derive(Debug, Clone, PartialEq)]
pub struct SulfurDewPointResult {
    /// The sulfur dew-point temperature. K.
    pub dew_point: ThermodynamicTemperature,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SulfurDewPointResult {
    const CALC_ID: &'static str = "eos.sulfur_dew_point";
    const FIELDS: &'static [&'static str] = &["dew_point", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.sulfur_s8_heat_capacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct SulfurS8HeatCapacityResult {
    /// The S8 ideal-gas heat capacity on an S8 molecule basis. J/(mol*K).
    pub heat_capacity: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SulfurS8HeatCapacityResult {
    const CALC_ID: &'static str = "eos.sulfur_s8_heat_capacity";
    const FIELDS: &'static [&'static str] = &["heat_capacity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.sulfur_species_data`.
#[derive(Debug, Clone, PartialEq)]
pub struct SulfurSpeciesDataResult {
    /// The standard formation enthalpy at 298.15 K. J/mol.
    pub enthalpy_298: MolarEnergy,
    /// The absolute ideal-gas entropy at 298.15 K and one bar. J/(mol*K).
    pub entropy_298: MolarHeatCapacity,
    /// The table's constant reference heat capacity. J/(mol*K).
    pub reference_heat_capacity: MolarHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SulfurSpeciesDataResult {
    const CALC_ID: &'static str = "eos.sulfur_species_data";
    const FIELDS: &'static [&'static str] = &[
        "enthalpy_298",
        "entropy_298",
        "reference_heat_capacity",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydride_gravimetric_capacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrideGravimetricCapacityResult {
    /// Hydrogen mass over fully hydrogenated solid mass. Dimensionless.
    pub hydrogen_mass_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrideGravimetricCapacityResult {
    const CALC_ID: &'static str = "eos.hydride_gravimetric_capacity";
    const FIELDS: &'static [&'static str] = &["hydrogen_mass_fraction", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydride_volumetric_capacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrideVolumetricCapacityResult {
    /// Hydrogen mass per cell volume. kg/m**3.
    pub hydrogen_density: MassDensity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrideVolumetricCapacityResult {
    const CALC_ID: &'static str = "eos.hydride_volumetric_capacity";
    const FIELDS: &'static [&'static str] = &["hydrogen_density", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydride_desorption_gibbs_energy`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrideDesorptionGibbsEnergyResult {
    /// The desorption Gibbs energy per mole of H2. J/mol.
    pub gibbs_energy: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrideDesorptionGibbsEnergyResult {
    const CALC_ID: &'static str = "eos.hydride_desorption_gibbs_energy";
    const FIELDS: &'static [&'static str] = &["gibbs_energy", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydride_equilibrium_fugacity`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrideEquilibriumFugacityResult {
    /// The equilibrium hydrogen fugacity. bar.
    pub fugacity: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrideEquilibriumFugacityResult {
    const CALC_ID: &'static str = "eos.hydride_equilibrium_fugacity";
    const FIELDS: &'static [&'static str] = &["fugacity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.hydride_equilibrium_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct HydrideEquilibriumTemperatureResult {
    /// The equilibrium temperature at the stated fugacity. K.
    pub t: ThermodynamicTemperature,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for HydrideEquilibriumTemperatureResult {
    const CALC_ID: &'static str = "eos.hydride_equilibrium_temperature";
    const FIELDS: &'static [&'static str] = &["t", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_equilibrium_fraction`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenEquilibriumFractionResult {
    /// The equilibrium para-hydrogen fraction. Dimensionless.
    pub para_fraction: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenEquilibriumFractionResult {
    const CALC_ID: &'static str = "eos.parahydrogen_equilibrium_fraction";
    const FIELDS: &'static [&'static str] = &["para_fraction", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_normal_conversion_heat`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenNormalConversionHeatResult {
    /// The heat released per kilogram of hydrogen. J/kg.
    pub heat: AvailableEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenNormalConversionHeatResult {
    const CALC_ID: &'static str = "eos.parahydrogen_normal_conversion_heat";
    const FIELDS: &'static [&'static str] = &["heat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_conversion_heat`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenConversionHeatResult {
    /// The heat released per kilogram of hydrogen. J/kg.
    pub heat: AvailableEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenConversionHeatResult {
    const CALC_ID: &'static str = "eos.parahydrogen_conversion_heat";
    const FIELDS: &'static [&'static str] = &["heat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_equilibrium_rotational_cp`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenEquilibriumRotationalCpResult {
    /// The equilibrium rotational heat capacity. J/(kg*K).
    pub heat_capacity: SpecificHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenEquilibriumRotationalCpResult {
    const CALC_ID: &'static str = "eos.parahydrogen_equilibrium_rotational_cp";
    const FIELDS: &'static [&'static str] = &["heat_capacity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_frozen_rotational_cp`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenFrozenRotationalCpResult {
    /// The frozen normal rotational heat capacity. J/(kg*K).
    pub heat_capacity: SpecificHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenFrozenRotationalCpResult {
    const CALC_ID: &'static str = "eos.parahydrogen_frozen_rotational_cp";
    const FIELDS: &'static [&'static str] = &["heat_capacity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_cp_correction`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenCpCorrectionResult {
    /// The equilibrium minus frozen-normal rotational heat capacity. J/(kg*K).
    pub heat_capacity: SpecificHeatCapacity,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenCpCorrectionResult {
    const CALC_ID: &'static str = "eos.parahydrogen_cp_correction";
    const FIELDS: &'static [&'static str] = &["heat_capacity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_conductivity_factor`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenConductivityFactorResult {
    /// The multiplier for normal-hydrogen thermal conductivity. Dimensionless.
    pub factor: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenConductivityFactorResult {
    const CALC_ID: &'static str = "eos.parahydrogen_conductivity_factor";
    const FIELDS: &'static [&'static str] = &["factor", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.parahydrogen_equilibration_time`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParahydrogenEquilibrationTimeResult {
    /// The first-order conversion time constant. s.
    pub time: Time,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ParahydrogenEquilibrationTimeResult {
    const CALC_ID: &'static str = "eos.parahydrogen_equilibration_time";
    const FIELDS: &'static [&'static str] = &["time", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_molarity`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineMolarityResult {
    /// The amine molarity, the class's mol/L times 1000. mol/m3.
    pub molarity: MolarConcentration,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineMolarityResult {
    const CALC_ID: &'static str = "eos.amine_molarity";
    const FIELDS: &'static [&'static str] = &["molarity", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_co2_partial_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineCo2PartialPressureResult {
    /// The equilibrium CO2 partial pressure. bar.
    pub partial_pressure: Pressure,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineCo2PartialPressureResult {
    const CALC_ID: &'static str = "eos.amine_co2_partial_pressure";
    const FIELDS: &'static [&'static str] = &["partial_pressure", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_co2_heat_of_absorption`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineCo2HeatOfAbsorptionResult {
    /// The differential heat of CO2 absorption. J/mol; negative because exothermic.
    pub heat: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineCo2HeatOfAbsorptionResult {
    const CALC_ID: &'static str = "eos.amine_co2_heat_of_absorption";
    const FIELDS: &'static [&'static str] = &["heat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_h2s_heat_of_absorption`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineH2sHeatOfAbsorptionResult {
    /// The heat of H2S absorption. J/mol; negative because exothermic.
    pub heat: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineH2sHeatOfAbsorptionResult {
    const CALC_ID: &'static str = "eos.amine_h2s_heat_of_absorption";
    const FIELDS: &'static [&'static str] = &["heat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_total_heat_released`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineTotalHeatReleasedResult {
    /// The total heat released up to the stated loading. J/mol amine; positive.
    pub total_heat: MolarEnergy,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineTotalHeatReleasedResult {
    const CALC_ID: &'static str = "eos.amine_total_heat_released";
    const FIELDS: &'static [&'static str] = &["total_heat", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.langmuir_adsorption`.
#[derive(Debug, Clone, PartialEq)]
pub struct LangmuirAdsorptionResult {
    /// The amount adsorbed. mol/kg adsorbent.
    pub surface_excess: Molality,
    /// The fractional surface coverage, `q/qmax`.
    pub coverage: f64,
    /// The saturation capacity the row carries. mol/kg.
    pub q_max: Molality,
    /// The heat of adsorption. J/mol; negative for exothermic adsorption.
    pub heat_of_adsorption: MolarEnergy,
    /// The temperature the parameters are referred to. K.
    pub reference_temperature: ThermodynamicTemperature,
    /// Whether the `(component, solid)` pair is a table row.
    pub parameters_found: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for LangmuirAdsorptionResult {
    const CALC_ID: &'static str = "eos.langmuir_adsorption";
    const FIELDS: &'static [&'static str] = &[
        "surface_excess",
        "coverage",
        "q_max",
        "heat_of_adsorption",
        "reference_temperature",
        "parameters_found",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.freundlich_adsorption`.
#[derive(Debug, Clone, PartialEq)]
pub struct FreundlichAdsorptionResult {
    /// The amount adsorbed. mol/kg adsorbent.
    pub surface_excess: Molality,
    /// The table's Freundlich exponent.
    pub n_freundlich: f64,
    /// The heat of adsorption. J/mol; negative for exothermic adsorption.
    pub heat_of_adsorption: MolarEnergy,
    /// The temperature the parameters are referred to. K.
    pub reference_temperature: ThermodynamicTemperature,
    /// Whether the `(component, solid)` pair is a table row.
    pub parameters_found: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for FreundlichAdsorptionResult {
    const CALC_ID: &'static str = "eos.freundlich_adsorption";
    const FIELDS: &'static [&'static str] = &[
        "surface_excess",
        "n_freundlich",
        "heat_of_adsorption",
        "reference_temperature",
        "parameters_found",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.sips_adsorption`.
#[derive(Debug, Clone, PartialEq)]
pub struct SipsAdsorptionResult {
    /// The amount adsorbed. mol/kg adsorbent.
    pub surface_excess: Molality,
    /// The fractional surface coverage, `q/qmax`.
    pub coverage: f64,
    /// The saturation capacity the row carries. mol/kg.
    pub q_max: Molality,
    /// The table's Sips exponent.
    pub n_sips: f64,
    /// The heat of adsorption. J/mol; negative for exothermic adsorption.
    pub heat_of_adsorption: MolarEnergy,
    /// The temperature the parameters are referred to. K.
    pub reference_temperature: ThermodynamicTemperature,
    /// Whether the `(component, solid)` pair is a table row.
    pub parameters_found: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for SipsAdsorptionResult {
    const CALC_ID: &'static str = "eos.sips_adsorption";
    const FIELDS: &'static [&'static str] = &[
        "surface_excess",
        "coverage",
        "q_max",
        "n_sips",
        "heat_of_adsorption",
        "reference_temperature",
        "parameters_found",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.bet_adsorption`.
#[derive(Debug, Clone, PartialEq)]
pub struct BetAdsorptionResult {
    /// The amount adsorbed. mol/kg adsorbent.
    pub surface_excess: Molality,
    /// The number of adsorbed layers, `q/qm`.
    pub number_of_layers: f64,
    /// The monolayer capacity. mol/kg.
    pub q_monolayer: Molality,
    /// The BET constant.
    pub c_bet: f64,
    /// The relative pressure, `P/Psat`.
    pub relative_pressure: f64,
    /// Whether the `(component, solid)` pair is a table row.
    pub parameters_found: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for BetAdsorptionResult {
    const CALC_ID: &'static str = "eos.bet_adsorption";
    const FIELDS: &'static [&'static str] = &[
        "surface_excess",
        "number_of_layers",
        "q_monolayer",
        "c_bet",
        "relative_pressure",
        "parameters_found",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.standard_state_species`.
#[derive(Debug, Clone, PartialEq)]
pub struct StandardStateSpeciesResult {
    /// The standard heat capacity. J/(mol*K).
    pub heat_capacity: MolarHeatCapacity,
    /// `H(T) - H(298.15)`. J/mol.
    pub enthalpy_change: MolarEnergy,
    /// The standard entropy. J/(mol*K).
    pub entropy: MolarHeatCapacity,
    /// The Benson-Helgeson apparent standard Gibbs energy. J/mol.
    pub apparent_gibbs_energy: MolarEnergy,
    /// The integral of the molar volume from 1 bar. J/mol.
    pub pressure_integral: MolarEnergy,
    /// The standard enthalpy of formation at 298.15 K. J/mol.
    pub formation_enthalpy_298: MolarEnergy,
    /// The standard entropy at 298.15 K. J/(mol*K).
    pub entropy_298: MolarHeatCapacity,
    /// The enthalpy-of-formation uncertainty. J/mol; absent if unquantified.
    pub formation_enthalpy_uncertainty: Option<MolarEnergy>,
    /// The entropy uncertainty. J/(mol*K); absent if unquantified.
    pub entropy_uncertainty: Option<MolarHeatCapacity>,
    /// The lowest temperature covered by the heat-capacity data. K.
    pub minimum_temperature: ThermodynamicTemperature,
    /// The highest temperature covered by the heat-capacity data. K.
    pub maximum_temperature: ThermodynamicTemperature,
    /// Whether the temperature is inside the tabulated range.
    pub within_data_range: bool,
    /// Whether the 1-bar liquid-water reference is metastable.
    pub metastable_liquid_reference: bool,
    /// The species' reference phase.
    pub reference_phase: SpeciesPhase,
    /// The model the pressure integral uses.
    pub pressure_model: SpeciesPressureModel,
    /// The row's literature citation.
    pub source: String,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for StandardStateSpeciesResult {
    const CALC_ID: &'static str = "eos.standard_state_species";
    const FIELDS: &'static [&'static str] = &[
        "heat_capacity",
        "enthalpy_change",
        "entropy",
        "apparent_gibbs_energy",
        "pressure_integral",
        "formation_enthalpy_298",
        "entropy_298",
        "formation_enthalpy_uncertainty",
        "entropy_uncertainty",
        "minimum_temperature",
        "maximum_temperature",
        "within_data_range",
        "metastable_liquid_reference",
        "reference_phase",
        "pressure_model",
        "source",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.mineral_h2s_buffer`.
#[derive(Debug, Clone, PartialEq)]
pub struct MineralH2sBufferResult {
    /// `ln K` at 1 bar.
    pub ln_k: f64,
    /// `log10 K`.
    pub log10_k: f64,
    /// The standard uncertainty of `log10 K`.
    pub log10_k_uncertainty: f64,
    /// The standard Gibbs energy of reaction. J/mol.
    pub standard_gibbs_energy: MolarEnergy,
    /// The standard enthalpy of reaction. J/mol.
    pub standard_enthalpy: MolarEnergy,
    /// The standard entropy of reaction. J/(mol*K).
    pub standard_entropy: MolarHeatCapacity,
    /// The condensed-phase pressure correction to `ln K`.
    pub condensed_pressure_correction: f64,
    /// `ln` of the equilibrium gas fugacity quotient.
    pub ln_fugacity_quotient: f64,
    /// `ln` of the target H2S fugacity divided by 1 bar; `None` for a reaction with no H2S.
    pub ln_fugacity: Option<f64>,
    /// The H2S fugacity the buffer fixes. bar; `None` for a reaction with no H2S.
    pub fugacity: Option<Pressure>,
    /// The standard enthalpy of reaction per mole of H2S. J/mol; `None` for a reaction
    /// with no H2S.
    pub enthalpy_per_mole_h2s: Option<MolarEnergy>,
    /// The sum of the gas stoichiometric coefficients.
    pub gas_mole_change: f64,
    /// Whether every species is inside its heat-capacity data range.
    pub within_data_range: bool,
    /// Whether the reaction's water uses the metastable reference.
    pub metastable_liquid_reference: bool,
    /// Whether every species quantifies its uncertainties.
    pub uncertainty_complete: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MineralH2sBufferResult {
    const CALC_ID: &'static str = "eos.mineral_h2s_buffer";
    const FIELDS: &'static [&'static str] = &[
        "ln_k",
        "log10_k",
        "log10_k_uncertainty",
        "standard_gibbs_energy",
        "standard_enthalpy",
        "standard_entropy",
        "condensed_pressure_correction",
        "ln_fugacity_quotient",
        "ln_fugacity",
        "fugacity",
        "enthalpy_per_mole_h2s",
        "gas_mole_change",
        "within_data_range",
        "metastable_liquid_reference",
        "uncertainty_complete",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.mineral_mercury_buffer`.
#[derive(Debug, Clone, PartialEq)]
pub struct MineralMercuryBufferResult {
    /// `ln K` at 1 bar.
    pub ln_k: f64,
    /// `log10 K`.
    pub log10_k: f64,
    /// The standard uncertainty of `log10 K`.
    pub log10_k_uncertainty: f64,
    /// The standard Gibbs energy of reaction. J/mol.
    pub standard_gibbs_energy: MolarEnergy,
    /// The standard enthalpy of reaction. J/mol.
    pub standard_enthalpy: MolarEnergy,
    /// The standard entropy of reaction. J/(mol*K).
    pub standard_entropy: MolarHeatCapacity,
    /// The condensed-phase pressure correction to `ln K`.
    pub condensed_pressure_correction: f64,
    /// `ln` of the equilibrium gas fugacity quotient.
    pub ln_fugacity_quotient: f64,
    /// `ln` of the target mercury fugacity divided by 1 bar.
    pub ln_fugacity: f64,
    /// The mercury fugacity the buffer allows. bar.
    pub fugacity: Pressure,
    /// The standard enthalpy of reaction per mole of mercury. J/mol.
    pub enthalpy_per_mole_mercury: MolarEnergy,
    /// The mercury vapour pressure without the pressure correction. bar.
    pub mercury_vapour_pressure: Pressure,
    /// The sum of the gas stoichiometric coefficients.
    pub gas_mole_change: f64,
    /// Whether every species is inside its heat-capacity data range.
    pub within_data_range: bool,
    /// Whether the reaction's water uses the metastable reference.
    pub metastable_liquid_reference: bool,
    /// Whether every species quantifies its uncertainties.
    pub uncertainty_complete: bool,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for MineralMercuryBufferResult {
    const CALC_ID: &'static str = "eos.mineral_mercury_buffer";
    const FIELDS: &'static [&'static str] = &[
        "ln_k",
        "log10_k",
        "log10_k_uncertainty",
        "standard_gibbs_energy",
        "standard_enthalpy",
        "standard_entropy",
        "condensed_pressure_correction",
        "ln_fugacity_quotient",
        "ln_fugacity",
        "fugacity",
        "enthalpy_per_mole_mercury",
        "mercury_vapour_pressure",
        "gas_mole_change",
        "within_data_range",
        "metastable_liquid_reference",
        "uncertainty_complete",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.reservoir_h2s_estimator`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReservoirH2sEstimatorResult {
    /// The buffered H2S mole fraction of the whole fluid, ppm.
    pub h2s_ppm: f64,
    /// The H2S fugacity at the solution.
    pub h2s_fugacity: Pressure,
    /// `log10(f_CO2 / f_CO2,boundary)`; positive means siderite is stable.
    pub siderite_stability_margin: f64,
    /// `log10(f_H2S / f_H2S,boundary)`; positive means pyrite is stable.
    pub pyrite_stability_margin: f64,
    /// Whether both stability margins are positive.
    pub buffer_consistent: bool,
    /// Whether the H2S solve met its tolerance.
    pub converged: bool,
    /// The FeCO3 activity used.
    pub fe_carbonate_activity: f64,
    /// The water activity used.
    pub water_activity: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ReservoirH2sEstimatorResult {
    const CALC_ID: &'static str = "eos.reservoir_h2s_estimator";
    const FIELDS: &'static [&'static str] = &[
        "h2s_ppm",
        "h2s_fugacity",
        "siderite_stability_margin",
        "pyrite_stability_margin",
        "buffer_consistent",
        "converged",
        "fe_carbonate_activity",
        "water_activity",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.reservoir_h2s_equilibration_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReservoirH2sEquilibrationTemperatureResult {
    /// The temperature at which the buffered H2S equals the measured value; absent when
    /// the measured value lies outside the buffered range between the bounds.
    pub temperature: Option<ThermodynamicTemperature>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ReservoirH2sEquilibrationTemperatureResult {
    const CALC_ID: &'static str = "eos.reservoir_h2s_equilibration_temperature";
    const FIELDS: &'static [&'static str] = &["temperature", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.reservoir_mercury_estimator`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReservoirMercuryEstimatorResult {
    /// The whole-fluid mercury mole fraction at the sulfide limit.
    pub sulfide_limit: f64,
    /// The whole-fluid mercury mole fraction at the liquid-mercury limit.
    pub liquid_limit: f64,
    /// The lower of the sulfide and liquid limits, uncapped.
    pub limit: f64,
    /// `cinnabar`, `metacinnabar` or `liquid_mercury`.
    pub controlling_phase: String,
    /// Whether the fluid was given a positive mercury content.
    pub has_measured: bool,
    /// The given mercury mole fraction; absent when the fluid held no mercury.
    pub measured: Option<f64>,
    /// `log10(measured / sulfide limit)`; absent when no content was given.
    pub sulfide_saturation_index: Option<f64>,
    /// `log10(measured / liquid limit)`; absent when no content was given.
    pub liquid_saturation_index: Option<f64>,
    /// The HgS activity at which the given content would be at equilibrium; absent when
    /// no content was given.
    pub apparent_hgs_activity: Option<f64>,
    /// The mercury fugacity at the sulfide limit.
    pub sulfide_mercury_fugacity: Pressure,
    /// The mercury fugacity at the liquid-mercury limit.
    pub liquid_mercury_fugacity: Pressure,
    /// The trace mercury fugacity coefficient in the reference phase.
    pub mercury_fugacity_coefficient: f64,
    /// The log10 uncertainty of the sulfide limit, divided by the mercury coefficient.
    pub sulfide_limit_log10_uncertainty: f64,
    /// The H2S fugacity used in the sulfide limit.
    pub h2s_fugacity: Pressure,
    /// The H2S content used in the sulfide limit, ppm.
    pub h2s_ppm: f64,
    /// The HgS activity used.
    pub mercury_sulfide_activity: f64,
    /// The sulfide limit as `ug/Sm3`.
    pub sulfide_limit_ug_sm3: f64,
    /// The sulfide limit as `ug/Nm3`.
    pub sulfide_limit_ug_nm3: f64,
    /// The sulfide limit mole fraction times 1e9.
    pub sulfide_limit_ppb: f64,
    /// The liquid limit as `ug/Sm3`.
    pub liquid_limit_ug_sm3: f64,
    /// The liquid limit as `ug/Nm3`.
    pub liquid_limit_ug_nm3: f64,
    /// The liquid limit mole fraction times 1e9.
    pub liquid_limit_ppb: f64,
    /// The controlling limit as `ug/Sm3`.
    pub limit_ug_sm3: f64,
    /// The controlling limit as `ug/Nm3`.
    pub limit_ug_nm3: f64,
    /// The controlling limit mole fraction times 1e9.
    pub limit_ppb: f64,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ReservoirMercuryEstimatorResult {
    const CALC_ID: &'static str = "eos.reservoir_mercury_estimator";
    const FIELDS: &'static [&'static str] = &[
        "sulfide_limit",
        "liquid_limit",
        "limit",
        "controlling_phase",
        "has_measured",
        "measured",
        "sulfide_saturation_index",
        "liquid_saturation_index",
        "apparent_hgs_activity",
        "sulfide_mercury_fugacity",
        "liquid_mercury_fugacity",
        "mercury_fugacity_coefficient",
        "sulfide_limit_log10_uncertainty",
        "h2s_fugacity",
        "h2s_ppm",
        "mercury_sulfide_activity",
        "sulfide_limit_ug_sm3",
        "sulfide_limit_ug_nm3",
        "sulfide_limit_ppb",
        "liquid_limit_ug_sm3",
        "liquid_limit_ug_nm3",
        "liquid_limit_ppb",
        "limit_ug_sm3",
        "limit_ug_nm3",
        "limit_ppb",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.reservoir_mercury_saturation_temperature`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReservoirMercurySaturationTemperatureResult {
    /// The temperature at which the sulfide limit equals the given mercury content;
    /// absent when the content lies outside the limits between the bounds.
    pub temperature: Option<ThermodynamicTemperature>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ReservoirMercurySaturationTemperatureResult {
    const CALC_ID: &'static str = "eos.reservoir_mercury_saturation_temperature";
    const FIELDS: &'static [&'static str] = &["temperature", "warnings"];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The screening band of an operating-temperature alkaline margin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlkalineMarginVerdict {
    /// Margin of 2.0 pH units or more above neutrality.
    Robust,
    /// Margin between 1.5 and 2.0 pH units.
    Adequate,
    /// Margin between 1.0 and 1.5 pH units.
    Marginal,
    /// Margin below 1.0 pH unit.
    Insufficient,
}

impl AlkalineMarginVerdict {
    /// The spec's spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Robust => "robust",
            Self::Adequate => "adequate",
            Self::Marginal => "marginal",
            Self::Insufficient => "insufficient",
        }
    }
}

/// Result of `eos.amine_buffered_ph`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineBufferedPhResult {
    /// The amine pKa at the measurement temperature.
    pub pka_at_measurement: f64,
    /// The amine pKa at the operating temperature.
    pub pka_at_operating: f64,
    /// The pH shift from measurement to operating temperature.
    pub ph_shift: f64,
    /// The in-situ pH at the operating temperature.
    pub operating_ph: f64,
    /// The neutral pH of water at the measurement temperature.
    pub neutral_ph_at_measurement: f64,
    /// The neutral pH of water at the operating temperature.
    pub neutral_ph_at_operating: f64,
    /// The alkaline margin at the measurement temperature.
    pub margin_at_measurement: f64,
    /// The alkaline margin at the operating temperature.
    pub margin_at_operating: f64,
    /// The margin lost between measurement and operating temperature.
    pub margin_loss: f64,
    /// The screening band of the operating-temperature margin.
    pub verdict: AlkalineMarginVerdict,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineBufferedPhResult {
    const CALC_ID: &'static str = "eos.amine_buffered_ph";
    const FIELDS: &'static [&'static str] = &[
        "pka_at_measurement",
        "pka_at_operating",
        "ph_shift",
        "operating_ph",
        "neutral_ph_at_measurement",
        "neutral_ph_at_operating",
        "margin_at_measurement",
        "margin_at_operating",
        "margin_loss",
        "verdict",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Result of `eos.amine_alkaline_reserve`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineAlkalineReserveResult {
    /// The amine pKa at the measurement temperature.
    pub pka_at_measurement: f64,
    /// The laboratory pH at which the operating margin reaches zero.
    pub measured_ph_at_zero_margin: f64,
    /// The free-base fraction at the measured pH.
    pub free_base_fraction_as_found: f64,
    /// The free-base fraction at the zero-margin pH.
    pub free_base_fraction_at_zero_margin: f64,
    /// The consumed fraction of the usable reserve; absent where the denominator is not positive.
    pub reserve_spent_fraction: Option<f64>,
    /// The remaining fraction of the usable reserve; absent with the spent fraction.
    pub reserve_remaining_fraction: Option<f64>,
    /// The further acid load the fluid can absorb; absent without an acid load or a positive guard.
    pub remaining_acid_capacity: Option<MassDensity>,
    /// The remaining capacity on a molar basis; absent additionally without a molar mass.
    pub remaining_acid_capacity_molar: Option<MolarConcentration>,
    /// The amine inventory implied by the acid load; absent under the same conditions.
    pub derived_amine_inventory: Option<MolarConcentration>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineAlkalineReserveResult {
    const CALC_ID: &'static str = "eos.amine_alkaline_reserve";
    const FIELDS: &'static [&'static str] = &[
        "pka_at_measurement",
        "measured_ph_at_zero_margin",
        "free_base_fraction_as_found",
        "free_base_fraction_at_zero_margin",
        "reserve_spent_fraction",
        "reserve_remaining_fraction",
        "remaining_acid_capacity",
        "remaining_acid_capacity_molar",
        "derived_amine_inventory",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}
