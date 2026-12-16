//! `eos.solid_density` - NeqSim's solid physical-properties `Density.calcDensity`.
//!
//! Spec: `specs/models/eos/solid_density.toml`. The solid subclass of the `Density`
//! calculators returns the phase's own density for `ASPHALTENE` and `PhaseHydrate`, and
//! otherwise divides `molar_mass` by `molar_volume - sum_i x_i dv_i` with the `288.15 K`
//! volume-correction reference and the `1e5` internal molar-volume scale.

use azoth_core::units::{MassDensity, MolarVolume, kilograms_per_cubic_meter};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::SolidDensityResult;

/// One solid phase's density by `neqsim.physicalproperties.methods.solidphysicalproperties.density.Density`.
///
/// `volume_correction` is each component's summand
/// `getVolumeCorrection() + getVolumeCorrectionT() * (T - 288.15)`, evaluated at the
/// state; `use_volume_correction` gates the weighted sum. For `asphaltene` and `hydrate`
/// the class returns `phase.getDensity()`, which this model carries as the required
/// `phase_density` input.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the component and `z` vectors disagree or `z` is not
///   a composition, if `phase_kind` is unknown, or if the early-return kind has no
///   `phase_density`.
/// * [`AzothError::PropertyUnavailable`] if a component is absent from the databank or
///   has no molar mass.
/// * [`AzothError::OutOfRange`] if the density denominator is not positive.
#[allow(non_snake_case)] // the chemistry's symbol
pub fn solid_density(
    components: &[String],
    z: &[f64],
    molar_volume: MolarVolume,
    volume_correction: &[MolarVolume],
    use_volume_correction: bool,
    phase_kind: &str,
    phase_density: Option<MassDensity>,
) -> Result<SolidDensityResult> {
    let spec = &model_gen::SOLID_DENSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "molar_volume" => Some(molar_volume.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let n = components.len();
    if z.len() != n || volume_correction.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a solid phase of {n} component(s) needs {n} mole fraction(s) and {n} \
                 volume correction(s), got {} and {}",
                z.len(),
                volume_correction.len()
            ),
        ));
    }
    if z.iter().any(|&value| value < 0.0) || (z.iter().sum::<f64>() - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "z",
            "mole fractions must be non-negative and sum to one",
        ));
    }

    let early_return = match phase_kind {
        "asphaltene" | "hydrate" => true,
        "solid" | "wax" | "solid_complex" => false,
        other => {
            return Err(AzothError::invalid_input(
                "phase_kind",
                format!(
                    "`{other}` is not one of the solid phase kinds this dispatches: solid, \
                     wax, solid_complex, asphaltene, hydrate"
                ),
            ));
        }
    };
    if early_return {
        let density = phase_density.ok_or_else(|| {
            AzothError::invalid_input(
                "phase_density",
                format!(
                    "`{phase_kind}` returns the phase's own density in NeqSim; supply it as \
                     `phase_density`"
                ),
            )
        })?;
        return Ok(SolidDensityResult { density, warnings });
    }

    let mut molar_mass = 0.0;
    for (name, &fraction) in components.iter().zip(z) {
        let entry = crate::databank::entry(name, None)?;
        let mass = entry.molar_mass.ok_or_else(|| {
            AzothError::property_unavailable(
                entry.name.clone(),
                "molar mass",
                "the density is phase molar mass over the corrected molar volume",
            )
        })?;
        molar_mass += fraction * mass;
    }

    let correction: f64 = if use_volume_correction {
        z.iter()
            .zip(volume_correction)
            .map(|(&x, value)| x * value.value)
            .sum()
    } else {
        0.0
    };
    let denominator = molar_volume.value - correction;
    if !denominator.is_finite() || denominator <= 0.0 {
        return Err(AzothError::out_of_range(
            "molar_volume",
            molar_volume.value,
            format!(
                "the density denominator V - sum x_i dv_i is {denominator}; the class \
                 divides by it unchecked and this refuses the state"
            ),
        ));
    }

    Ok(SolidDensityResult {
        density: kilograms_per_cubic_meter(molar_mass / denominator),
        warnings,
    })
}
