//! `unit_ops.mercury_removal_bed` - the steady guard bed.
//!
//! The class runs on the inlet stream's `ThermoSystem`; a palette stream carries no EOS, so
//! this kernel takes the cubic and builds its own mixture. `run` reads phase 0, which
//! `TPflash` has sorted to the least dense by `orderByDensity`; the port therefore picks the
//! phase with the smallest corrected mass density rather than trusting the flash's order.
//!
//! **The density is the physical-properties one.** `getDensity("kg/m3")` is
//! `M/(ZRT/P - sum_i x_i c_i)`, the Peneloux translation with the SRK shift, not the cubic's
//! `M/(ZRT/P)`: on the captured gas the two differ by 0.26 %.
//!
//! **The mercury removed is the system total.** `getPhase(0).getComponent(Hg).getNumberOfmoles()`
//! returns the component's total moles across the system, not the phase's share; the
//! two-phase capture is what shows it. The lifetime, by contrast, multiplies the phase-0 mole
//! fraction by the total molar rate - the class's own inconsistency, reproduced.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, Warning, WarningCode};
use azoth_eos::viscosity;
use azoth_eos::{Cubic, Mixture, databank, tp_multiflash};

/// The EOS's gas constant, `8.31446261815324` J/(mol K).
const MOLAR_GAS_CONSTANT: f64 = 8.31446261815324;
/// NeqSim's `ThermodynamicConstantsInterface.R`, `8.3144621`, which is the constant the
/// class's `ComponentSrk.getVolumeCorrection` and its cubic volume use. **The databank's
/// volume shifts are computed with the precise constant**, so the class's density needs
/// both the volume and the translation at this one - they differ by 6.2e-8 relative.
const CLASS_GAS_CONSTANT: f64 = 8.3144621;
/// The class's Arrhenius literal, `8.314`, which is **not** the EOS's constant.
pub(crate) const ARRHENIUS_GAS_CONSTANT: f64 = 8.314;
/// The class's hardcoded mercury molar mass, g/mol.
pub(crate) const MERCURY_MOLAR_MASS_G: f64 = 200.59;
/// One mass-fraction unit in mg/kg.
pub(crate) const MG_PER_KG_PER_FRACTION: f64 = 1.0e6;
/// The removal is capped at this fraction of the inlet mercury.
pub(crate) const REMOVAL_CAP: f64 = 0.9999;
/// Below this the class does not call `addComponent` at all.
pub(crate) const REMOVAL_FLOOR: f64 = 1.0e-20;
/// `max(superficialVelocity * area, 1e-12)`.
const RESIDENCE_FLOOR: f64 = 1.0e-12;

/// The class's cubic, named by the model's `eos` input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BedEos {
    /// Peng-Robinson.
    Pr,
    /// Soave-Redlich-Kwong.
    Srk,
}

impl BedEos {
    /// Parse the model's spelling.
    ///
    /// # Errors
    /// [`AzothError::InvalidInput`] for anything but `pr` or `srk`.
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "pr" => Ok(Self::Pr),
            "srk" => Ok(Self::Srk),
            other => Err(AzothError::invalid_input(
                "eos",
                format!("{other:?} is not a cubic this model has; use 'pr' or 'srk'"),
            )),
        }
    }

    /// The databank's cubic.
    #[must_use]
    pub fn cubic(self) -> Cubic {
        match self {
            Self::Pr => Cubic::Pr,
            Self::Srk => Cubic::Srk,
        }
    }

    /// The component's volume-translation parameter for this cubic, m3/mol.
    fn shift(self, component: &azoth_eos::Component) -> f64 {
        match self {
            Self::Pr => component.volume_shift,
            Self::Srk => component.volume_shift_srk,
        }
    }
}

/// The class's settings, with its defaults.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BedSettings {
    /// The cubic.
    pub eos: BedEos,
    /// The bed diameter, m.
    pub bed_diameter_m: f64,
    /// The bed length, m.
    pub bed_length_m: f64,
    /// The void fraction.
    pub void_fraction: f64,
    /// The sorbent bulk density, kg/m3.
    pub sorbent_bulk_density_kg_m3: f64,
    /// The particle diameter, m.
    pub particle_diameter_m: f64,
    /// The capacity as a mass fraction (100000 mg/kg is 0.1).
    pub max_mercury_capacity_fraction: f64,
    /// The rate constant at the reference temperature, 1/s.
    pub reaction_rate_constant_per_s: f64,
    /// The Arrhenius activation energy, J/mol.
    pub activation_energy_j_mol: f64,
    /// The Arrhenius reference temperature, K.
    pub reference_temperature_k: f64,
    /// The sorbent degradation factor.
    pub degradation_factor: f64,
    /// The bypassed flow fraction.
    pub bypass_fraction: f64,
    /// The utilisation at replacement.
    pub replacement_utilisation: f64,
    /// Whether to compute and apply the Ergun drop.
    pub calculate_pressure_drop: bool,
}

impl Default for BedSettings {
    fn default() -> Self {
        Self {
            eos: BedEos::Srk,
            bed_diameter_m: 1.5,
            bed_length_m: 4.0,
            void_fraction: 0.40,
            sorbent_bulk_density_kg_m3: 1100.0,
            particle_diameter_m: 0.004,
            max_mercury_capacity_fraction: 0.1,
            reaction_rate_constant_per_s: 0.5,
            activation_energy_j_mol: 25000.0,
            reference_temperature_k: 298.15,
            degradation_factor: 1.0,
            bypass_fraction: 0.0,
            replacement_utilisation: 0.50,
            calculate_pressure_drop: true,
        }
    }
}

impl BedSettings {
    /// The setters' clamps: utilisation `[0.01, 1]`, degradation `[0, 1]`, bypass `[0, 0.99]`.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        // numerics-ok: the class's setters clamp these three fields, and the port reproduces them.
        self.replacement_utilisation = self.replacement_utilisation.clamp(0.01, 1.0);
        self.degradation_factor = self.degradation_factor.clamp(0.0, 1.0);
        self.bypass_fraction = self.bypass_fraction.clamp(0.0, 0.99);
        self
    }
}

/// The feed state the bed reads.
pub struct BedFeed<'a> {
    /// The substances, in the databank's names.
    pub components: &'a [String],
    /// The overall composition.
    pub z: &'a [f64],
    /// The molar flow, mol/s.
    pub n: f64,
    /// The inlet temperature.
    pub t: ThermodynamicTemperature,
    /// The inlet pressure.
    pub p: Pressure,
}

/// The flashed inlet state the steady and transient paths share.
pub(crate) struct BedInlet {
    /// The inlet flash.
    pub flash: azoth_eos::results::TpMultiflashResult,
    /// The least-dense phase's index.
    pub phase: usize,
    /// That phase's translated molar density, mol/m3.
    pub gas_density_mol_m3: f64,
    /// That phase's translated mass density, kg/m3.
    pub gas_density_kg_m3: f64,
    /// That phase's dynamic viscosity, Pa s.
    pub viscosity_pa_s: f64,
    /// The inlet's multi-phase caveat, if any.
    pub warnings: Vec<Warning>,
}

/// Flash the inlet and read the least-dense phase's translated properties.
pub(crate) fn prepare_inlet(feed: &BedFeed<'_>, settings: &BedSettings) -> Result<BedInlet> {
    let mut warnings = Vec::new();
    let names: Vec<&str> = feed.components.iter().map(String::as_str).collect();
    let (mixture, _ideal_gas) = databank::mixture_of(&names, settings.eos.cubic(), None)?;
    let flash = tp_multiflash(&mixture, feed.t, feed.p, feed.z)?;
    if flash.phase_count > 1 {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            format!(
                "the inlet splits into {} phases; the bed reads the least dense one, as \
                 `TPflash`'s `orderByDensity` leaves it",
                flash.phase_count
            ),
        ));
    }
    let phase = least_dense_phase(&mixture, &flash, settings.eos, feed.t.value, feed.p.value)?;
    let x0 = &flash.x[phase];
    let z_factor = flash.z_factor[phase];
    let volume = z_factor * CLASS_GAS_CONSTANT * feed.t.value / feed.p.value;
    let shift: f64 = x0
        .iter()
        .zip(mixture.components())
        .map(|(fraction, component)| {
            fraction * settings.eos.shift(component) * (CLASS_GAS_CONSTANT / MOLAR_GAS_CONSTANT)
        })
        .sum();
    let molar_volume = volume - shift;
    if !(molar_volume.is_finite() && molar_volume > 0.0) {
        return Err(AzothError::out_of_range(
            "molar_volume",
            molar_volume,
            "the translated phase-0 molar volume is not positive",
        ));
    }
    let gas_density_mol = 1.0 / molar_volume;
    let molar_mass = molar_mass_of(&mixture, x0)?;
    let gas_density = gas_density_mol * molar_mass;
    let viscosity_pa_s = viscosity::viscosity(&mixture, feed.t, feed.p, x0)?.mu.value;
    Ok(BedInlet {
        flash,
        phase,
        gas_density_mol_m3: gas_density_mol,
        gas_density_kg_m3: gas_density,
        viscosity_pa_s,
        warnings,
    })
}

/// The steady bed's answer.
#[derive(Debug, Clone)]
pub struct BedOutcome {
    /// Outlet molar flow, mol/s.
    pub outlet_n: f64,
    /// Outlet composition.
    pub outlet_z: Vec<f64>,
    /// Outlet pressure, Pa.
    pub outlet_p: f64,
    /// Outlet temperature, K.
    pub outlet_t: f64,
    /// The NTU efficiency; absent on a transient step.
    pub efficiency: Option<f64>,
    /// The class's removal-efficiency getter, capped at 0.9999; absent where it returns -1.
    pub removal_efficiency: Option<f64>,
    /// The number of transfer units; absent on a transient step.
    pub ntu: Option<f64>,
    /// The mercury moles removed, mol/s.
    pub removed_moles: f64,
    /// The Ergun drop, Pa.
    pub pressure_drop: f64,
    /// Phase-0 mass density with the translation, kg/m3.
    pub gas_density_kg_m3: f64,
    /// Phase-0 molar density with the translation, mol/m3.
    pub gas_density_mol_m3: f64,
    /// Phase-0 dynamic viscosity, Pa s.
    pub viscosity_pa_s: f64,
    /// The superficial velocity, m/s.
    pub superficial_velocity_m_s: f64,
    /// The gas residence time, s; absent on a transient step.
    pub residence_time_s: Option<f64>,
    /// The Arrhenius rate constant, 1/s.
    pub rate_constant_per_s: f64,
    /// The bed volume, m3.
    pub bed_volume_m3: f64,
    /// The sorbent mass, kg.
    pub sorbent_mass_kg: f64,
    /// The system-total mercury moles the removal reads, mol/s.
    pub inlet_mercury_moles: f64,
    /// The class's lifetime, hours; absent where it returns -1.
    pub bed_lifetime_hours: Option<f64>,
    /// The mean cell loading; zero in the steady path.
    pub average_loading: f64,
    /// The bed utilisation; zero in the steady path.
    pub bed_utilisation: f64,
    /// The mass-transfer-zone length; zero in the steady path.
    pub mass_transfer_zone_length_m: f64,
    /// Whether breakthrough occurred; false in the steady path.
    pub breakthrough_occurred: bool,
    /// The breakthrough time; absent in the steady path.
    pub breakthrough_time_hours: Option<f64>,
    /// The transient elapsed time; zero in the steady path.
    pub elapsed_time_hours: f64,
    /// The transient grid's loading, mg/kg; empty in the steady path.
    pub cell_loading_mg_per_kg: Vec<f64>,
    /// The transient grid's gas-phase mercury concentration, µg/m3; empty in the steady path.
    pub cell_concentration_ug_per_m3: Vec<f64>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

/// One steady `run`.
///
/// # Errors
/// * [`AzothError::InvalidInput`] for a non-positive diameter, length, particle diameter,
///   bulk density, capacity or rate constant, a void fraction outside `(0, 1)`, or a
///   composition the mixture cannot resolve.
/// * Whatever the flash, the viscosity model or the cubic root raises.
pub fn mercury_removal_bed(feed: &BedFeed<'_>, settings: &BedSettings) -> Result<BedOutcome> {
    let settings = settings.clamped();
    check_settings(&settings)?;

    let inlet = prepare_inlet(feed, &settings)?;
    let mut warnings = inlet.warnings;
    let x0 = &inlet.flash.x[inlet.phase];
    let gas_density_mol = inlet.gas_density_mol_m3;
    let gas_density = inlet.gas_density_kg_m3;
    let viscosity_pa_s = inlet.viscosity_pa_s;

    let area = std::f64::consts::PI / 4.0 * settings.bed_diameter_m * settings.bed_diameter_m;
    let bed_volume = area * settings.bed_length_m;
    let sorbent_mass =
        bed_volume * (1.0 - settings.void_fraction) * settings.sorbent_bulk_density_kg_m3;
    let superficial_velocity = feed.n / (gas_density_mol * area);
    let residence_time =
        settings.void_fraction * bed_volume / (superficial_velocity * area).max(RESIDENCE_FLOOR);
    let rate_constant = settings.reaction_rate_constant_per_s
        * (-settings.activation_energy_j_mol / ARRHENIUS_GAS_CONSTANT
            * (1.0 / feed.t.value - 1.0 / settings.reference_temperature_k))
            .exp();
    let ntu = rate_constant * residence_time * settings.degradation_factor;
    let efficiency = (1.0 - settings.bypass_fraction) * (1.0 - (-ntu).exp());

    let mercury = mercury_index(feed.components);
    let inlet_mercury = mercury.map_or(0.0, |index| feed.z[index] * feed.n);
    let (removed, removal_efficiency, outlet_n, outlet_z) = match mercury {
        Some(index) if inlet_mercury > 0.0 => {
            let requested = (efficiency * inlet_mercury).min(REMOVAL_CAP * inlet_mercury);
            let removed = if requested > REMOVAL_FLOOR {
                requested
            } else {
                0.0
            };
            let output = if removed > 0.0 {
                feed.n - removed
            } else {
                feed.n
            };
            let mut composition = feed.z.to_vec();
            if removed > 0.0 {
                for (value, overall) in composition.iter_mut().zip(feed.z) {
                    *value = overall * feed.n / output;
                }
                composition[index] = (feed.z[index] * feed.n - removed) / output;
            }
            let efficiency = 1.0 - (inlet_mercury - removed) / inlet_mercury;
            (removed, Some(efficiency), output, composition)
        }
        _ => {
            if mercury.is_none() {
                warnings.push(Warning::new(
                    WarningCode::MissingEvidence,
                    "the fluid carries no mercury; the removal efficiency and lifetime are absent",
                ));
            }
            (0.0, None, feed.n, feed.z.to_vec())
        }
    };

    let pressure_drop = if settings.calculate_pressure_drop {
        ergun_drop(
            viscosity_pa_s,
            gas_density,
            superficial_velocity,
            settings.void_fraction,
            settings.particle_diameter_m,
            settings.bed_length_m,
        )
    } else {
        0.0
    };
    let outlet_p = if settings.calculate_pressure_drop && feed.p.value - pressure_drop > 0.0 {
        feed.p.value - pressure_drop
    } else {
        if settings.calculate_pressure_drop {
            warnings.push(Warning::new(
                WarningCode::FallbackToInput,
                format!(
                    "the {pressure_drop} Pa Ergun drop reaches zero pressure; the outlet is \
                     held at the inlet pressure, as `MercuryRemovalBed.run` does"
                ),
            ));
        }
        feed.p.value
    };

    let bed_lifetime_hours = match mercury {
        Some(index) if x0[index] > 0.0 => {
            let feed_rate = x0[index] * feed.n * MERCURY_MOLAR_MASS_G * 1.0e3;
            if feed_rate > 0.0 {
                let capacity = settings.max_mercury_capacity_fraction
                    * MG_PER_KG_PER_FRACTION
                    * settings.degradation_factor
                    * sorbent_mass
                    * settings.replacement_utilisation;
                Some(capacity / feed_rate / 3600.0)
            } else {
                None
            }
        }
        _ => None,
    };

    Ok(BedOutcome {
        outlet_n,
        outlet_z,
        outlet_p,
        outlet_t: feed.t.value,
        efficiency: Some(efficiency),
        removal_efficiency,
        ntu: Some(ntu),
        removed_moles: removed,
        pressure_drop,
        gas_density_kg_m3: gas_density,
        gas_density_mol_m3: gas_density_mol,
        viscosity_pa_s,
        superficial_velocity_m_s: superficial_velocity,
        residence_time_s: Some(residence_time),
        rate_constant_per_s: rate_constant,
        bed_volume_m3: bed_volume,
        sorbent_mass_kg: sorbent_mass,
        inlet_mercury_moles: inlet_mercury,
        bed_lifetime_hours,
        average_loading: 0.0,
        bed_utilisation: 0.0,
        mass_transfer_zone_length_m: 0.0,
        breakthrough_occurred: false,
        breakthrough_time_hours: None,
        elapsed_time_hours: 0.0,
        cell_loading_mg_per_kg: Vec::new(),
        cell_concentration_ug_per_m3: Vec::new(),
        warnings,
    })
}

/// The phase `TPflash`'s `orderByDensity` leaves first: the smallest corrected mass density.
pub(crate) fn least_dense_phase(
    mixture: &Mixture,
    flash: &azoth_eos::results::TpMultiflashResult,
    eos: BedEos,
    temperature: f64,
    pressure: f64,
) -> Result<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (index, (composition, z_factor)) in flash.x.iter().zip(&flash.z_factor).enumerate() {
        if !(z_factor.is_finite() && *z_factor > 0.0) {
            continue;
        }
        let volume = z_factor * CLASS_GAS_CONSTANT * temperature / pressure;
        let shift: f64 = composition
            .iter()
            .zip(mixture.components())
            .map(|(fraction, component)| {
                fraction * eos.shift(component) * (CLASS_GAS_CONSTANT / MOLAR_GAS_CONSTANT)
            })
            .sum();
        let corrected = volume - shift;
        if !(corrected.is_finite() && corrected > 0.0) {
            continue;
        }
        let density = molar_mass_of(mixture, composition)? / corrected;
        if density.is_finite() && density > 0.0 && best.is_none_or(|(_, least)| density < least) {
            best = Some((index, density));
        }
    }
    best.map(|(index, _)| index).ok_or_else(|| {
        AzothError::property_unavailable(
            "tp_multiflash",
            "phase density",
            "no phase carries a finite corrected mass density",
        )
    })
}

/// The mixture's molar mass, kg/mol.
fn molar_mass_of(mixture: &Mixture, composition: &[f64]) -> Result<f64> {
    let mut total = 0.0;
    for (component, fraction) in mixture.components().iter().zip(composition) {
        let mass = component.molar_mass.ok_or_else(|| {
            AzothError::property_unavailable(
                "a mercury bed's fluid",
                "molar_mass",
                "a component of this stream carries no molar mass",
            )
        })?;
        total += fraction * mass;
    }
    Ok(total)
}

/// The Ergun drop, Pa.
pub(crate) fn ergun_drop(
    viscosity: f64,
    density: f64,
    velocity: f64,
    void_fraction: f64,
    particle_diameter: f64,
    length: f64,
) -> f64 {
    let void_cubed = void_fraction.powi(3);
    let viscous = 150.0 * viscosity * velocity * (1.0 - void_fraction).powi(2)
        / (void_cubed * particle_diameter.powi(2));
    let inertial = 1.75 * density * velocity.powi(2) * (1.0 - void_fraction)
        / (void_cubed * particle_diameter);
    (viscous + inertial) * length
}

/// The mercury component's index in the feed names.
pub(crate) fn mercury_index(components: &[String]) -> Option<usize> {
    components
        .iter()
        .position(|name| name.eq_ignore_ascii_case("mercury") || name.eq_ignore_ascii_case("Hg"))
}

fn check_positive(name: &str, value: f64) -> Result<()> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(AzothError::invalid_input(
            name,
            format!("a mercury bed's {name} is positive, and {value} is not"),
        ))
    }
}

pub(crate) fn check_settings(settings: &BedSettings) -> Result<()> {
    check_positive("bed_diameter", settings.bed_diameter_m)?;
    check_positive("bed_length", settings.bed_length_m)?;
    if settings.void_fraction.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
        || settings.void_fraction.partial_cmp(&1.0) != Some(std::cmp::Ordering::Less)
    {
        return Err(AzothError::invalid_input(
            "void_fraction",
            format!(
                "a bed's void fraction is strictly between zero and one, and {} is not",
                settings.void_fraction
            ),
        ));
    }
    check_positive("particle_diameter", settings.particle_diameter_m)?;
    check_positive("sorbent_bulk_density", settings.sorbent_bulk_density_kg_m3)?;
    check_positive(
        "max_mercury_capacity",
        settings.max_mercury_capacity_fraction,
    )?;
    check_positive(
        "reaction_rate_constant",
        settings.reaction_rate_constant_per_s,
    )?;
    check_positive("reference_temperature", settings.reference_temperature_k)?;
    Ok(())
}
