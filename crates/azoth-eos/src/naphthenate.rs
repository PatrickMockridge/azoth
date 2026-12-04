//! Shared arithmetic for the naphthenate model and its regression.
//!
//! `NaphthenatePrecipitationModel` and `NaphthenateModelFitting` are one scenario
//! model and its least-squares fit. Both ids read the same state, so the state and
//! every correlation live here once; the id modules only marshal and serialise.
//!
//! **The class's own units are kept internally.** TAN is mg KOH/g, the ions are
//! mg/L, the ionic strength is mol/L and the pressure is bara; the SI values at the
//! id boundary are converted once, here, so the formulas can be read beside the
//! Java they were transcribed from.

use azoth_core::warning::WarningCode;
use azoth_core::{AzothError, Result, Warning};

use crate::results::NaphthenateRisk;

/// The class's gas constant, J/(mol K).
pub(crate) const R_GAS: f64 = 8.314462618;
/// mg KOH per mol, which turns the total acid number into an acid amount.
const KOH_MG_PER_MOL: f64 = 56105.6;
const CALCIUM_MOLAR_MASS: f64 = 40.078;
const SODIUM_MOLAR_MASS: f64 = 22.990;
const BICARBONATE_MOLAR_MASS: f64 = 61.017;
const HYDROGEN_MOLAR_MASS: f64 = 1.008;
const REFERENCE_TEMPERATURE: f64 = 298.15;

/// Which water pH the scenario states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhSource {
    /// The caller's measured or buffered pH.
    Given,
    /// The pH in equilibrium with a CO2 partial pressure and the alkalinity.
    Co2,
}

impl PhSource {
    pub(crate) fn parse(value: &str) -> Result<Self> {
        match value {
            "given" => Ok(Self::Given),
            "co2" => Ok(Self::Co2),
            other => Err(AzothError::invalid_input(
                "ph_source",
                format!("`{other}` is not a pH source; expected `given` or `co2`"),
            )),
        }
    }
}

/// One scenario, in the class's own units.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Scenario {
    pub oil_volume: f64,
    pub water_volume: f64,
    pub oil_density: f64,
    pub total_acid_number: f64,
    pub acid_molar_mass: f64,
    pub arn_concentration: f64,
    pub arn_molar_mass: f64,
    pub calcium: f64,
    pub sodium: f64,
    pub bicarbonate: f64,
    pub user_ionic_strength: Option<f64>,
    pub temperature: f64,
    pub ph_source: PhSource,
    pub water_ph: f64,
    pub co2_partial_pressure: f64,
    pub pka: f64,
    pub log_partition_coefficient: Option<f64>,
    pub pksp_calcium_soap: f64,
    pub pk_arn: f64,
    pub calcium_soap_dissolution_enthalpy: f64,
    pub arn_formation_enthalpy: f64,
    pub calibrated: bool,
}

/// The six adjustable parameters, in the class's enum order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Parameter {
    Pka,
    LogPartitionCoefficient,
    PkspCalciumSoap,
    PkArn,
    CalciumSoapDissolutionEnthalpy,
    ArnFormationEnthalpy,
}

impl Parameter {
    pub(crate) fn parse(value: &str) -> Result<Self> {
        match value {
            "pka" => Ok(Self::Pka),
            "log_partition_coefficient" => Ok(Self::LogPartitionCoefficient),
            "pksp_calcium_soap" => Ok(Self::PkspCalciumSoap),
            "pk_arn" => Ok(Self::PkArn),
            "calcium_soap_dissolution_enthalpy" => Ok(Self::CalciumSoapDissolutionEnthalpy),
            "arn_formation_enthalpy" => Ok(Self::ArnFormationEnthalpy),
            other => Err(AzothError::invalid_input(
                "parameters",
                format!(
                    "`{other}` is not one of the six adjustable parameters: pka, \
                     log_partition_coefficient, pksp_calcium_soap, pk_arn, \
                     calcium_soap_dissolution_enthalpy, arn_formation_enthalpy"
                ),
            )),
        }
    }

    /// The class's `getParameter`.
    pub(crate) fn get(self, scenario: &Scenario) -> f64 {
        match self {
            Self::Pka => scenario.pka,
            Self::LogPartitionCoefficient => scenario.log_partition(),
            Self::PkspCalciumSoap => scenario.pksp_calcium_soap,
            Self::PkArn => scenario.pk_arn,
            Self::CalciumSoapDissolutionEnthalpy => scenario.calcium_soap_dissolution_enthalpy,
            Self::ArnFormationEnthalpy => scenario.arn_formation_enthalpy,
        }
    }

    /// The class's `setParameter`.
    pub(crate) fn set(self, scenario: &mut Scenario, value: f64) {
        match self {
            Self::Pka => scenario.pka = value,
            Self::LogPartitionCoefficient => scenario.log_partition_coefficient = Some(value),
            Self::PkspCalciumSoap => scenario.pksp_calcium_soap = value,
            Self::PkArn => scenario.pk_arn = value,
            Self::CalciumSoapDissolutionEnthalpy => {
                scenario.calcium_soap_dissolution_enthalpy = value;
            }
            Self::ArnFormationEnthalpy => scenario.arn_formation_enthalpy = value,
        }
    }

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Pka => "pka",
            Self::LogPartitionCoefficient => "log_partition_coefficient",
            Self::PkspCalciumSoap => "pksp_calcium_soap",
            Self::PkArn => "pk_arn",
            Self::CalciumSoapDissolutionEnthalpy => "calcium_soap_dissolution_enthalpy",
            Self::ArnFormationEnthalpy => "arn_formation_enthalpy",
        }
    }
}

/// The measured quantity of one observation, in the class's enum order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ObservationType {
    PrecipitatedCalciumSoap,
    PrecipitatedArnFraction,
    AqueousOrganicAcid,
    WaterPh,
    ArnOnsetPh,
    CalciumSoapOnsetPh,
}

/// The speciation at one pH.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Speciation {
    pub soap_moles: f64,
    pub arn_moles: f64,
    pub naphthenate: f64,
    pub acid_in_water: f64,
    pub calcium: f64,
    pub soap_saturation: f64,
    pub arn_saturation: f64,
    pub equilibrium_soap_saturation: f64,
    pub equilibrium_arn_saturation: f64,
}

/// The equilibrium state `run()` answers with, in class units.
#[derive(Debug, Clone)]
pub(crate) struct Outcome {
    pub water_ph: f64,
    pub water_ph_before_precipitation: f64,
    pub ionic_strength: f64,
    pub calcium_soap_saturation_ratio: f64,
    pub arn_saturation_ratio: f64,
    pub equilibrium_calcium_soap_saturation_ratio: f64,
    pub equilibrium_arn_saturation_ratio: f64,
    pub precipitated_calcium_soap_moles: f64,
    pub precipitated_arn_moles: f64,
    pub aqueous_naphthenate: f64,
    pub aqueous_acid: f64,
    pub free_calcium: f64,
    pub risk: NaphthenateRisk,
    pub warnings: Vec<Warning>,
}

impl Scenario {
    /// The class's `getLogPartitionCoefficient`: the molar-mass correlation when no
    /// value is set.
    pub(crate) fn log_partition(&self) -> f64 {
        self.log_partition_coefficient
            .unwrap_or_else(|| estimate_log_partition_coefficient(self.acid_molar_mass))
    }
}

/// `4.0 + 0.010 (M - 300)`, the class's engineering default.
pub(crate) fn estimate_log_partition_coefficient(molar_mass: f64) -> f64 {
    4.0 + 0.010 * (molar_mass - 300.0)
}

/// The CO2 Henry constant's decimal logarithm, mol/(kg atm).
pub(crate) fn log10_henry_constant_co2(temperature_k: f64) -> f64 {
    108.3865 + 0.01985076 * temperature_k
        - 6919.53 / temperature_k
        - 40.45154 * temperature_k.log10()
        + 669365.0 / (temperature_k * temperature_k)
}

/// The first carbonic-acid dissociation constant's decimal logarithm.
pub(crate) fn log10_first_dissociation_constant_co2(temperature_k: f64) -> f64 {
    -356.3094 - 0.06091964 * temperature_k
        + 21834.37 / temperature_k
        + 126.8339 * temperature_k.log10()
        - 1684915.0 / (temperature_k * temperature_k)
}

/// The Davies activity coefficient, with the strength clamped to `[0, 1]`.
pub(crate) fn davies_activity_coefficient(
    charge: i32,
    ionic_strength_molar: f64,
    temperature_k: f64,
) -> f64 {
    let limited = ionic_strength_molar.clamp(0.0, 1.0);
    let debye_huckel_a = 0.4883 + 8.074e-4 * (temperature_k - 273.15);
    let root = limited.sqrt();
    let z = f64::from(charge);
    10f64.powf(-debye_huckel_a * z * z * (root / (1.0 + root) - 0.3 * limited))
}

impl Scenario {
    /// The class's `validateInput`.
    fn validate(&self) -> Result<()> {
        let selected_ph = match self.ph_source {
            PhSource::Co2 => self.co2_partial_pressure,
            PhSource::Given => self.water_ph,
        };
        let values = [
            self.oil_volume,
            self.water_volume,
            self.oil_density,
            self.total_acid_number,
            self.acid_molar_mass,
            self.arn_concentration,
            self.arn_molar_mass,
            self.calcium,
            self.sodium,
            self.bicarbonate,
            self.temperature,
            self.pka,
            self.log_partition(),
            self.pksp_calcium_soap,
            self.pk_arn,
            self.calcium_soap_dissolution_enthalpy,
            self.arn_formation_enthalpy,
            selected_ph,
        ];
        if values.iter().any(|value| !value.is_finite()) {
            return Err(AzothError::invalid_input(
                "input",
                "input and parameter values must be finite numbers",
            ));
        }
        if let Some(value) = self.user_ionic_strength {
            if value < 0.0 || !value.is_finite() {
                return Err(AzothError::invalid_input(
                    "ionic_strength",
                    "ionic strength must be zero or positive",
                ));
            }
        }
        if self.oil_volume.is_nan()
            || self.oil_volume <= 0.0
            || self.water_volume.is_nan()
            || self.water_volume <= 0.0
        {
            return Err(AzothError::invalid_input(
                "oil_volume",
                "oil and water volumes must be positive",
            ));
        }
        if self.oil_density.is_nan()
            || self.oil_density <= 0.0
            || self.acid_molar_mass.is_nan()
            || self.acid_molar_mass <= 0.0
            || self.arn_molar_mass.is_nan()
            || self.arn_molar_mass <= 0.0
            || self.temperature.is_nan()
            || self.temperature <= 0.0
        {
            return Err(AzothError::invalid_input(
                "oil_density",
                "oil density, molar masses and temperature must be positive",
            ));
        }
        if self.total_acid_number < 0.0
            || self.arn_concentration < 0.0
            || self.calcium < 0.0
            || self.sodium < 0.0
            || self.bicarbonate < 0.0
        {
            return Err(AzothError::invalid_input(
                "concentrations",
                "concentrations must not be negative",
            ));
        }
        if self.ph_source == PhSource::Co2
            && (self.co2_partial_pressure.is_nan()
                || self.co2_partial_pressure <= 0.0
                || self.bicarbonate.is_nan()
                || self.bicarbonate <= 0.0)
        {
            return Err(AzothError::invalid_input(
                "co2_partial_pressure",
                "CO2 partial pressure and bicarbonate alkalinity must be positive when the \
                 pH is calculated from CO2",
            ));
        }
        Ok(())
    }

    /// The class's `calculateIonicStrength`, mol/L.
    fn calculate_ionic_strength(&self) -> f64 {
        if let Some(value) = self.user_ionic_strength {
            return value;
        }
        let sodium = self.sodium / 1000.0 / SODIUM_MOLAR_MASS;
        let calcium = self.calcium / 1000.0 / CALCIUM_MOLAR_MASS;
        let bicarbonate = self.bicarbonate / 1000.0 / BICARBONATE_MOLAR_MASS;
        let chloride = (sodium + 2.0 * calcium - bicarbonate).max(0.0);
        0.5 * (sodium + 4.0 * calcium + bicarbonate + chloride)
    }

    /// The class's `totalAcidMoles`, mol.
    fn total_acid_moles(&self) -> f64 {
        self.total_acid_number / KOH_MG_PER_MOL * 1000.0 * self.oil_density * self.oil_volume
    }

    /// The class's `totalArnMoles`, mol.
    fn total_arn_moles(&self) -> f64 {
        self.arn_concentration * 1.0e-3 / self.arn_molar_mass * self.oil_density * self.oil_volume
    }

    /// The class's `vantHoff`, a log10 constant at 298.15 K moved to the scenario's T.
    fn van_t_hoff(&self, log10_at_reference: f64, enthalpy: f64) -> f64 {
        log10_at_reference
            - enthalpy / (R_GAS * std::f64::consts::LN_10)
                * (1.0 / self.temperature - 1.0 / REFERENCE_TEMPERATURE)
    }

    /// The class's `calculateSpeciation` at a given pH and ionic strength.
    fn calculate_speciation(
        &self,
        ionic_strength: f64,
        ph: f64,
        allow_precipitation: bool,
    ) -> Speciation {
        let gamma1 = davies_activity_coefficient(1, ionic_strength, self.temperature);
        let gamma2 = davies_activity_coefficient(2, ionic_strength, self.temperature);
        let hydrogen_activity = 10f64.powf(-ph);
        let oil_litres = self.oil_volume * 1000.0;
        let water_litres = self.water_volume * 1000.0;
        let partition = 10f64.powf(self.log_partition());
        let dissociation = 10f64.powf(-self.pka) / (hydrogen_activity * gamma1);
        let acid_capacity = oil_litres + water_litres / partition * (1.0 + dissociation);
        let soap_solubility_product = 10f64.powf(self.van_t_hoff(
            -self.pksp_calcium_soap,
            self.calcium_soap_dissolution_enthalpy,
        ));
        let arn_constant = 10f64.powf(self.van_t_hoff(-self.pk_arn, self.arn_formation_enthalpy));
        let acid_moles = self.total_acid_moles();
        let arn_moles = self.total_arn_moles();
        let calcium_moles = self.calcium / 1000.0 / CALCIUM_MOLAR_MASS * water_litres;
        let naphthenate_per_acid = dissociation / partition / acid_capacity;
        let arn_driving = gamma2 * gamma2 * arn_constant / hydrogen_activity.powi(4);

        let mut state = Speciation {
            soap_saturation: gamma2
                * (calcium_moles / water_litres)
                * (gamma1 * naphthenate_per_acid * acid_moles).powi(2)
                / soap_solubility_product,
            arn_saturation: arn_moles / oil_litres
                * (calcium_moles / water_litres).powi(2)
                * arn_driving,
            ..Speciation::default()
        };

        let soap_driving = gamma2 * gamma1 * gamma1 * naphthenate_per_acid * naphthenate_per_acid
            / soap_solubility_product;
        let mut soap = 0.0;
        let mut arn = 0.0;
        if allow_precipitation {
            let upper = arn_moles.min(calcium_moles / 2.0);
            if upper > 0.0
                && coupled_arn_saturation(
                    0.0,
                    arn_moles,
                    acid_moles,
                    calcium_moles,
                    oil_litres,
                    water_litres,
                    arn_driving,
                    soap_driving,
                ) > 1.0
            {
                let mut lower = 0.0;
                let mut upper = upper;
                for _ in 0..100 {
                    let mid = 0.5 * (lower + upper);
                    if coupled_arn_saturation(
                        mid,
                        arn_moles,
                        acid_moles,
                        calcium_moles,
                        oil_litres,
                        water_litres,
                        arn_driving,
                        soap_driving,
                    ) > 1.0
                    {
                        lower = mid;
                    } else {
                        upper = mid;
                    }
                    if upper - lower <= 1.0e-15 * upper {
                        break;
                    }
                }
                arn = 0.5 * (lower + upper);
            }
            soap = solve_soap_precipitation(
                acid_moles,
                calcium_moles - 2.0 * arn,
                water_litres,
                soap_driving,
            );
        }
        state.equilibrium_soap_saturation = soap_saturation_at(
            soap,
            acid_moles,
            calcium_moles - 2.0 * arn,
            water_litres,
            soap_driving,
        );
        state.equilibrium_arn_saturation = arn_saturation_at(
            arn,
            arn_moles,
            calcium_moles - soap,
            oil_litres,
            water_litres,
            arn_driving,
        );
        state.soap_moles = soap;
        state.arn_moles = arn;
        state.calcium = (calcium_moles - soap - 2.0 * arn).max(0.0) / water_litres;
        state.naphthenate = naphthenate_per_acid * (acid_moles - 2.0 * soap);
        state.acid_in_water = (acid_moles - 2.0 * soap) / acid_capacity / partition;
        state
    }

    /// The class's `carbonatePH`.
    fn carbonate_ph(&self, ionic_strength: f64, bicarbonate_molarity: f64) -> f64 {
        let gamma1 = davies_activity_coefficient(1, ionic_strength, self.temperature);
        -(log10_first_dissociation_constant_co2(self.temperature)
            + log10_henry_constant_co2(self.temperature)
            + (self.co2_partial_pressure / 1.01325).log10())
            + (gamma1 * bicarbonate_molarity).log10()
    }

    /// The class's `solveCO2BufferedPH`.
    fn solve_co2_buffered_ph(&self, ionic_strength: f64, allow_precipitation: bool) -> f64 {
        let alkalinity = self.bicarbonate / 1000.0 / BICARBONATE_MOLAR_MASS;
        let water_litres = self.water_volume * 1000.0;
        let mut low = 0.0;
        let mut high = self.carbonate_ph(ionic_strength, alkalinity);
        for _ in 0..100 {
            let mid = 0.5 * (low + high);
            let state = self.calculate_speciation(ionic_strength, mid, allow_precipitation);
            let consumed =
                state.naphthenate + (2.0 * state.soap_moles + 4.0 * state.arn_moles) / water_litres;
            let free_bicarbonate = alkalinity - consumed;
            if free_bicarbonate <= 0.0 || mid > self.carbonate_ph(ionic_strength, free_bicarbonate)
            {
                high = mid;
            } else {
                low = mid;
            }
            if high - low < 1.0e-10 {
                break;
            }
        }
        0.5 * (low + high)
    }

    /// The class's `calculateArnOnsetPH`.
    pub(crate) fn arn_onset_ph(&self) -> Option<f64> {
        self.validate().ok()?;
        let arn_molarity = self.total_arn_moles() / (self.oil_volume * 1000.0);
        let calcium = self.calcium / 1000.0 / CALCIUM_MOLAR_MASS;
        if arn_molarity.is_nan() || arn_molarity <= 0.0 || calcium.is_nan() || calcium <= 0.0 {
            return None;
        }
        let gamma2 =
            davies_activity_coefficient(2, self.calculate_ionic_strength(), self.temperature);
        Some(
            0.25 * (-self.van_t_hoff(-self.pk_arn, self.arn_formation_enthalpy)
                - arn_molarity.log10()
                - 2.0 * (gamma2 * calcium).log10()),
        )
    }

    /// The class's `calculateCalciumSoapOnsetPH`.
    pub(crate) fn calcium_soap_onset_ph(&self) -> Option<f64> {
        self.validate().ok()?;
        if self.total_acid_number.is_nan()
            || self.total_acid_number <= 0.0
            || self.calcium.is_nan()
            || self.calcium <= 0.0
        {
            return None;
        }
        let ionic_strength = self.calculate_ionic_strength();
        let mut low = 0.0;
        let mut high = 14.0;
        if self
            .calculate_speciation(ionic_strength, high, false)
            .soap_saturation
            < 1.0
        {
            return None;
        }
        if self
            .calculate_speciation(ionic_strength, low, false)
            .soap_saturation
            >= 1.0
        {
            return Some(low);
        }
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            if self
                .calculate_speciation(ionic_strength, mid, false)
                .soap_saturation
                >= 1.0
            {
                high = mid;
            } else {
                low = mid;
            }
        }
        Some(0.5 * (low + high))
    }

    /// The class's `calculateCalciumSoapSaturationRatio`.
    pub(crate) fn calcium_soap_saturation_ratio(&self, ph: f64) -> Option<f64> {
        self.validate().ok()?;
        let ionic_strength = self.calculate_ionic_strength();
        Some(
            self.calculate_speciation(ionic_strength, ph, false)
                .soap_saturation,
        )
    }

    /// The class's `run`.
    pub(crate) fn run(&self) -> Result<Outcome> {
        self.validate()?;
        let ionic_strength = self.calculate_ionic_strength();
        let mut warnings = Vec::new();
        if ionic_strength > 0.5 {
            warnings.push(Warning::new(
                WarningCode::OutOfValidRange,
                format!(
                    "Ionic strength {} mol/L is above the validity of the Davies equation \
                     (0.5 mol/L); activity coefficients are approximate.",
                    round(ionic_strength, 3)
                ),
            ));
        }
        if !self.calibrated {
            warnings.push(Warning::new(
                WarningCode::MissingEvidence,
                "Default screening parameters in use; regress the parameters to bottle-test \
                 or field data with NaphthenateModelFitting before quantitative use.",
            ));
        }

        let (water_ph_before_precipitation, water_ph, initial, equilibrium) =
            if self.ph_source == PhSource::Co2 {
                let before = self.solve_co2_buffered_ph(ionic_strength, false);
                let initial = self.calculate_speciation(ionic_strength, before, false);
                let ph = self.solve_co2_buffered_ph(ionic_strength, true);
                let equilibrium = self.calculate_speciation(ionic_strength, ph, true);
                (before, ph, initial, equilibrium)
            } else {
                let initial = self.calculate_speciation(ionic_strength, self.water_ph, false);
                let equilibrium = self.calculate_speciation(ionic_strength, self.water_ph, true);
                (self.water_ph, self.water_ph, initial, equilibrium)
            };

        let risk = if initial.arn_saturation > 1.0 {
            NaphthenateRisk::ArnDepositRisk
        } else if initial.soap_saturation > 1.0 {
            NaphthenateRisk::SoapRisk
        } else {
            let arn_onset = self.arn_onset_ph();
            let soap_onset = self.calcium_soap_onset_ph();
            let near_arn =
                arn_onset.is_some_and(|onset| water_ph_before_precipitation > onset - 0.5);
            let near_soap =
                soap_onset.is_some_and(|onset| water_ph_before_precipitation > onset - 0.5);
            if near_arn || near_soap {
                NaphthenateRisk::LowRisk
            } else {
                NaphthenateRisk::NoRisk
            }
        };

        Ok(Outcome {
            water_ph,
            water_ph_before_precipitation,
            ionic_strength,
            calcium_soap_saturation_ratio: initial.soap_saturation,
            arn_saturation_ratio: initial.arn_saturation,
            equilibrium_calcium_soap_saturation_ratio: equilibrium.equilibrium_soap_saturation,
            equilibrium_arn_saturation_ratio: equilibrium.equilibrium_arn_saturation,
            precipitated_calcium_soap_moles: equilibrium.soap_moles,
            precipitated_arn_moles: equilibrium.arn_moles,
            aqueous_naphthenate: equilibrium.naphthenate,
            aqueous_acid: equilibrium.acid_in_water,
            free_calcium: equilibrium.calcium,
            risk,
            warnings,
        })
    }

    /// The mass of precipitated calcium soap, kg/m³ oil.
    pub(crate) fn precipitated_calcium_soap_mass(&self, outcome: &Outcome) -> f64 {
        let molar_mass = 2.0 * (self.acid_molar_mass - HYDROGEN_MOLAR_MASS) + CALCIUM_MOLAR_MASS;
        outcome.precipitated_calcium_soap_moles * molar_mass / 1000.0 / self.oil_volume
    }

    /// The mass of precipitated ARN calcium naphthenate, kg/m³ oil.
    pub(crate) fn precipitated_arn_mass(&self, outcome: &Outcome) -> f64 {
        let molar_mass = self.arn_molar_mass - 4.0 * HYDROGEN_MOLAR_MASS + 2.0 * CALCIUM_MOLAR_MASS;
        outcome.precipitated_arn_moles * molar_mass / 1000.0 / self.oil_volume
    }

    /// The precipitated ARN fraction, zero without ARN.
    pub(crate) fn precipitated_arn_fraction(&self, outcome: &Outcome) -> f64 {
        let total = self.total_arn_moles();
        if total > 0.0 {
            outcome.precipitated_arn_moles / total
        } else {
            0.0
        }
    }

    /// The precipitated monoprotic-acid fraction, zero without acid.
    pub(crate) fn precipitated_acid_fraction(&self, outcome: &Outcome) -> f64 {
        let total = self.total_acid_moles();
        if total > 0.0 {
            2.0 * outcome.precipitated_calcium_soap_moles / total
        } else {
            0.0
        }
    }

    /// The aqueous organic acid concentration, mg/L water.
    pub(crate) fn aqueous_organic_acid(&self, outcome: &Outcome) -> f64 {
        (outcome.aqueous_naphthenate + outcome.aqueous_acid) * self.acid_molar_mass * 1000.0
    }

    /// The free calcium concentration, mg/L.
    pub(crate) fn free_calcium(&self, outcome: &Outcome) -> f64 {
        outcome.free_calcium * CALCIUM_MOLAR_MASS * 1000.0
    }
}

#[allow(clippy::too_many_arguments)] // the class's own scalar coupling
fn coupled_arn_saturation(
    precipitated: f64,
    arn_moles: f64,
    acid_moles: f64,
    calcium_moles: f64,
    oil_litres: f64,
    water_litres: f64,
    arn_driving: f64,
    soap_driving: f64,
) -> f64 {
    let soap = solve_soap_precipitation(
        acid_moles,
        calcium_moles - 2.0 * precipitated,
        water_litres,
        soap_driving,
    );
    arn_saturation_at(
        precipitated,
        arn_moles,
        calcium_moles - soap,
        oil_litres,
        water_litres,
        arn_driving,
    )
}

fn arn_saturation_at(
    precipitated: f64,
    arn_moles: f64,
    calcium_moles: f64,
    oil_litres: f64,
    water_litres: f64,
    arn_driving: f64,
) -> f64 {
    let calcium = (calcium_moles - 2.0 * precipitated) / water_litres;
    (arn_moles - precipitated) / oil_litres * calcium * calcium * arn_driving
}

fn solve_soap_precipitation(
    acid_moles: f64,
    calcium_moles: f64,
    water_litres: f64,
    soap_driving: f64,
) -> f64 {
    let mut upper = (acid_moles / 2.0).min(calcium_moles);
    if upper.is_nan() || upper <= 0.0 {
        return 0.0;
    }
    let mut lower = 0.0;
    if soap_saturation_at(lower, acid_moles, calcium_moles, water_litres, soap_driving) <= 1.0 {
        return 0.0;
    }
    for _ in 0..100 {
        let mid = 0.5 * (lower + upper);
        if soap_saturation_at(mid, acid_moles, calcium_moles, water_litres, soap_driving) > 1.0 {
            lower = mid;
        } else {
            upper = mid;
        }
        if upper - lower <= 1.0e-14 * upper {
            break;
        }
    }
    0.5 * (lower + upper)
}

fn soap_saturation_at(
    precipitated: f64,
    acid_moles: f64,
    calcium_moles: f64,
    water_litres: f64,
    soap_driving: f64,
) -> f64 {
    let acid = acid_moles - 2.0 * precipitated;
    (calcium_moles - precipitated) / water_litres * acid * acid * soap_driving
}

/// The class's message rounding, `Math.round(value * scale) / scale`.
fn round(value: f64, decimals: i32) -> f64 {
    let scale = 10f64.powi(decimals);
    (value * scale).round() / scale
}

/// The class's `calculate`, in the units of the observation type.
///
/// `extrapolate_onset` makes a soap onset the parameters do not reach answer a
/// parameter-dependent value above pH 14, so the search has a slope towards
/// parameters that do.
pub(crate) fn observation_value(
    scenario: &Scenario,
    kind: ObservationType,
    extrapolate_onset: bool,
) -> Option<f64> {
    match kind {
        ObservationType::ArnOnsetPh => scenario.arn_onset_ph(),
        ObservationType::CalciumSoapOnsetPh => {
            let onset = scenario.calcium_soap_onset_ph();
            if onset.is_none() && extrapolate_onset {
                let saturation = scenario.calcium_soap_saturation_ratio(14.0)?;
                Some(if saturation > 0.0 {
                    14.0 - 0.5 * saturation.log10()
                } else {
                    return None;
                })
            } else {
                onset
            }
        }
        _ => {
            let outcome = scenario.run().ok()?;
            Some(match kind {
                ObservationType::PrecipitatedCalciumSoap => {
                    scenario.precipitated_calcium_soap_mass(&outcome)
                }
                ObservationType::PrecipitatedArnFraction => {
                    scenario.precipitated_arn_fraction(&outcome)
                }
                ObservationType::AqueousOrganicAcid => {
                    scenario.aqueous_organic_acid(&outcome) * 1.0e-3
                }
                ObservationType::WaterPh => outcome.water_ph,
                // claim-ok: the_fit_refuses_its_guards
                _ => unreachable!("the onset kinds are handled above"),
            })
        }
    }
}
