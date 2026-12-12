//! `process.mercury_removal_bed` - the condensable-contaminant screen.
//!
//! The class flashes the stored outlet, reads the least-dense phase's mole fraction of the
//! contaminant, and compares it with the pore's Kelvin onset or, below the Kelvin-validity
//! radius, the Dubinin-Radushkevich micropore filling. The saturation-mole-fraction basis is
//! the only one the bed sets, and on it the class's saturation pressure and total pore volume
//! are never read: this kernel computes the two correlations that are read - the modified
//! Rackett liquid molar volume and the Macleod-Sugden surface tension - and no saturation
//! pressure.

use azoth_core::units::{kelvins, kilograms_per_cubic_meter, kilograms_per_mole, pascals};
use azoth_core::{AzothError, Result};
use azoth_eos::{databank, parachor_surface_tension, tp_multiflash};

use crate::kernels::mercury_removal_bed::{BedEos, least_dense_phase};

/// NeqSim's `ThermodynamicConstantsInterface.R`.
const CLASS_GAS_CONSTANT: f64 = 8.3144621;
/// `CapillaryCondensationModel.KELVIN_VALIDITY_RADIUS_NM`.
const KELVIN_VALIDITY_RADIUS_NM: f64 = 2.0;
/// `MercuryRemovalBed.MICROPORE_BLOCKING_FRACTION`.
const MICROPORE_BLOCKING_FRACTION: f64 = 0.05;

/// The pore geometry's Kelvin factor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoreType {
    /// Cylindrical pores: factor 2.
    Cylindrical,
    /// Slit pores: factor 1.
    Slit,
    /// Spherical pores: factor 2.
    Spherical,
    /// Ink-bottle pores: factor 2.
    InkBottle,
}

impl PoreType {
    /// Parse the model's spelling.
    ///
    /// # Errors
    /// [`AzothError::InvalidInput`] for anything but the four names.
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "cylindrical" => Ok(Self::Cylindrical),
            "slit" => Ok(Self::Slit),
            "spherical" => Ok(Self::Spherical),
            "ink_bottle" => Ok(Self::InkBottle),
            other => Err(AzothError::invalid_input(
                "pore_type",
                format!(
                    "{other:?} is not a pore geometry; use cylindrical, slit, spherical or ink_bottle"
                ),
            )),
        }
    }

    fn geometry_factor(self) -> f64 {
        match self {
            Self::Slit => 1.0,
            Self::Cylindrical | Self::Spherical | Self::InkBottle => 2.0,
        }
    }
}

/// Which mechanism governs the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanism {
    /// The Kelvin equation above the validity radius.
    Kelvin,
    /// The Dubinin-Radushkevich micropore filling below it.
    MicroporeFilling,
}

impl Mechanism {
    /// The class's JSON spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Kelvin => "kelvin",
            Self::MicroporeFilling => "micropore-filling",
        }
    }
}

/// The screen's request.
pub struct ContaminantRequest<'a> {
    /// The fluid's substances.
    pub components: &'a [String],
    /// The cubic the outlet is flashed on.
    pub eos: BedEos,
    /// The outlet composition.
    pub outlet_z: &'a [f64],
    /// The outlet temperature, K.
    pub outlet_t: f64,
    /// The outlet pressure, Pa.
    pub outlet_p: f64,
    /// The contaminant's exact component name.
    pub contaminant: &'a str,
    /// The bulk saturation mole fraction, in `(0, 1]`.
    pub saturation_mole_fraction: f64,
    /// The representative pore radius, m.
    pub pore_radius_m: f64,
    /// The pore geometry.
    pub pore_type: PoreType,
    /// The Dubinin characteristic energy, J/mol.
    pub dubinin_energy_j_mol: f64,
    /// The Dubinin affinity coefficient.
    pub dubinin_affinity: f64,
}

/// The screen's answer.
#[derive(Debug, Clone)]
pub struct Assessment {
    /// The contaminant's name.
    pub component: String,
    /// Its mole fraction in the flashed outlet's least-dense phase.
    pub mole_fraction: f64,
    /// The bulk saturation mole fraction.
    pub saturation_mole_fraction: f64,
    /// `mole_fraction / saturation_mole_fraction`.
    pub relative_saturation: f64,
    /// The Kelvin onset relative saturation.
    pub kelvin_onset: f64,
    /// The limit on the basis the bed sets.
    pub max_allowable_mole_fraction: f64,
    /// The pore volume fraction the contaminant fills.
    pub pore_filling_fraction: f64,
    /// The governing mechanism.
    pub mechanism: Mechanism,
    /// Whether the filling crosses the class's blocking fraction.
    pub condensation_expected: bool,
    /// `1 - pore_filling_fraction`.
    pub applied_degradation: f64,
}

/// One contaminant screen on an outlet state.
///
/// # Errors
/// * [`AzothError::InvalidInput`] for a saturation fraction outside `(0, 1]`, a non-positive
///   pore radius, energy or affinity, or a contaminant not in the fluid.
/// * [`AzothError::PropertyUnavailable`] where the databank entry carries no critical volume
///   or molar mass.
/// * Whatever the flash or the least-dense-phase read raises.
pub fn assess(request: &ContaminantRequest<'_>) -> Result<Assessment> {
    if !(request.saturation_mole_fraction > 0.0 && request.saturation_mole_fraction <= 1.0) {
        return Err(AzothError::invalid_input(
            "contaminant_saturation_mole_fraction",
            format!(
                "a saturation mole fraction is in (0, 1], and {} is not",
                request.saturation_mole_fraction
            ),
        ));
    }
    if !(request.pore_radius_m.is_finite() && request.pore_radius_m > 0.0) {
        return Err(AzothError::invalid_input(
            "pore_radius",
            format!(
                "a pore radius is positive, and {} is not",
                request.pore_radius_m
            ),
        ));
    }
    if !(request.dubinin_energy_j_mol.is_finite() && request.dubinin_energy_j_mol > 0.0) {
        return Err(AzothError::invalid_input(
            "dubinin_energy",
            "a Dubinin characteristic energy is positive",
        ));
    }
    if !(request.dubinin_affinity.is_finite() && request.dubinin_affinity > 0.0) {
        return Err(AzothError::invalid_input(
            "dubinin_affinity",
            "a Dubinin affinity coefficient is positive",
        ));
    }

    let names: Vec<&str> = request.components.iter().map(String::as_str).collect();
    let (mixture, _ideal_gas) = databank::mixture_of(&names, request.eos.cubic(), None)?;
    let flash = tp_multiflash(
        &mixture,
        kelvins(request.outlet_t),
        pascals(request.outlet_p),
        request.outlet_z,
    )?;
    let phase = least_dense_phase(
        &mixture,
        &flash,
        request.eos,
        request.outlet_t,
        request.outlet_p,
    )?;
    let composition = &flash.x[phase];
    let index = request
        .components
        .iter()
        .position(|name| name == request.contaminant)
        .ok_or_else(|| {
            AzothError::invalid_input(
                "contaminant",
                format!(
                    "the component {:?} is not present in the fluid",
                    request.contaminant
                ),
            )
        })?;
    let mole_fraction = composition[index];
    let relative_saturation = mole_fraction / request.saturation_mole_fraction;

    let component = &mixture.components()[index];
    let critical_temperature = component.tc.value;
    let critical_volume = component.critical_volume.ok_or_else(|| {
        AzothError::property_unavailable(
            "a mercury bed's contaminant",
            "critical_volume",
            "the databank entry carries no critical volume, which the Rackett volume reads",
        )
    })?;
    let molar_mass = component.molar_mass.ok_or_else(|| {
        AzothError::property_unavailable(
            "a mercury bed's contaminant",
            "molar_mass",
            "the databank entry carries no molar mass, which the surface tension reads",
        )
    })?;
    let reduced_temperature = request.outlet_t / critical_temperature;
    let rackett = 0.29056 - 0.08775 * component.omega;
    let liquid_molar_volume = if reduced_temperature < 1.0 {
        critical_volume * rackett.powf((1.0 - reduced_temperature).powf(2.0 / 7.0))
    } else {
        critical_volume
    };
    let surface_tension =
        if component.parachor > 0.0 && reduced_temperature < 1.0 && liquid_molar_volume > 1.0e-20 {
            parachor_surface_tension(
                component.parachor,
                kilograms_per_cubic_meter(molar_mass / liquid_molar_volume),
                kilograms_per_cubic_meter(0.0),
                kilograms_per_mole(molar_mass),
            )?
            .sigma
            .value
        } else {
            0.02 * (1.0 - reduced_temperature).max(0.0).powf(1.26)
        };

    let radius_nm = request.pore_radius_m * 1.0e9;
    let kelvin_onset = if radius_nm <= 0.0 {
        0.0
    } else {
        let geometry = request.pore_type.geometry_factor();
        let exponent = -geometry * surface_tension * liquid_molar_volume
            / (CLASS_GAS_CONSTANT * request.outlet_t * radius_nm * 1.0e-9);
        exponent.exp()
    };
    let mut max_allowable = if kelvin_onset <= 0.0 || kelvin_onset >= 1.0 {
        1.0
    } else {
        kelvin_onset * request.saturation_mole_fraction
    };

    let (pore_filling_fraction, mechanism, condensation_expected) =
        if radius_nm < KELVIN_VALIDITY_RADIUS_NM {
            let filling = micropore_filling(
                relative_saturation,
                request.outlet_t,
                request.dubinin_energy_j_mol,
                request.dubinin_affinity,
            )?;
            let limiting = (-request.dubinin_affinity * request.dubinin_energy_j_mol
                / (CLASS_GAS_CONSTANT * request.outlet_t)
                * (-MICROPORE_BLOCKING_FRACTION.ln()).sqrt())
            .exp();
            max_allowable = request.saturation_mole_fraction * limiting;
            (
                filling,
                Mechanism::MicroporeFilling,
                filling > MICROPORE_BLOCKING_FRACTION,
            )
        } else {
            let filling = if relative_saturation >= kelvin_onset {
                1.0
            } else {
                0.0
            };
            (
                filling,
                Mechanism::Kelvin,
                relative_saturation >= kelvin_onset,
            )
        };

    Ok(Assessment {
        component: request.contaminant.to_string(),
        mole_fraction,
        saturation_mole_fraction: request.saturation_mole_fraction,
        relative_saturation,
        kelvin_onset,
        max_allowable_mole_fraction: max_allowable,
        pore_filling_fraction,
        mechanism,
        condensation_expected,
        // numerics-ok: `setDegradationFactor` clamps its argument to [0, 1], and the filling is
        // already a fraction; the clamp reproduces the class's setter.
        applied_degradation: (1.0 - pore_filling_fraction).clamp(0.0, 1.0),
    })
}

/// The Dubinin-Radushkevich micropore volume filling fraction.
fn micropore_filling(
    relative_saturation: f64,
    temperature: f64,
    characteristic_energy: f64,
    affinity: f64,
) -> Result<f64> {
    if !(temperature > 0.0 && characteristic_energy > 0.0 && affinity > 0.0) {
        return Err(AzothError::invalid_input(
            "dubinin_energy",
            "temperature, characteristic energy and affinity are all positive",
        ));
    }
    if relative_saturation <= 0.0 {
        return Ok(0.0);
    }
    if relative_saturation >= 1.0 {
        return Ok(1.0);
    }
    let potential = CLASS_GAS_CONSTANT * temperature * (1.0 / relative_saturation).ln();
    let exponent = potential / (affinity * characteristic_energy);
    Ok((-exponent * exponent).exp())
}
