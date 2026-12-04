//! `eos.asphaltene_solid_calibration` - the calibration stages of NeqSim's solid
//! asphaltene model.
//!
//! Spec: `specs/models/eos/asphaltene_solid_calibration.toml`. The anchor, the lower
//! onset's solid-volume fit, the second temperature's enthalpy fit and the
//! golden-section fit of the interaction exponent, in the class's own order.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};

use crate::asphaltene_solid::{
    AsphalteneComponent, R, build, cubic_from, ln_asphaltene_fugacity, onset_pressures,
    same_composition, size_asymmetry_kij,
};
use crate::cubic::Cubic;
use crate::databank;
use crate::results::AsphalteneSolidCalibrationResult;

/// The class's `calibrate`, `calibrateLowerOnset`, `calibrateTemperature` and
/// `fitKijExponent`, over a stateless fluid.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a fluid without exactly one asphaltene, an
/// unstated constant, a lower onset that gives a non-positive solid volume, a second
/// temperature within 0.5 K of the first, or an exponent fit on the calibration
/// fluid itself.
#[allow(clippy::too_many_arguments)] // the signature is the spec's inputs
pub fn asphaltene_solid_calibration(
    components: &[AsphalteneComponent],
    eos: &str,
    asphaltene_component: Option<&str>,
    kij_exponent: Option<f64>,
    reference_temperature: ThermodynamicTemperature,
    reference_pressure: Pressure,
    lower_onset_pressure: Option<Pressure>,
    second_temperature: Option<ThermodynamicTemperature>,
    second_onset_pressure: Option<Pressure>,
    fit_components: Option<&[AsphalteneComponent]>,
    fit_temperature: Option<ThermodynamicTemperature>,
    fit_measured_onset_pressure: Option<Pressure>,
    fit_maximum_pressure: Option<Pressure>,
    fit_minimum_pressure: Option<Pressure>,
) -> Result<AsphalteneSolidCalibrationResult> {
    let cubic = cubic_from(eos)?;
    let mut exponent = kij_exponent.unwrap_or(1.0);
    if exponent <= 0.0 || !exponent.is_finite() {
        return Err(AzothError::invalid_input(
            "kij_exponent",
            "the interaction exponent must be finite and positive",
        ));
    }
    let asphaltene = crate::asphaltene_solid::asphaltene_index(components, asphaltene_component)?;
    let reference_t = reference_temperature.value;
    let reference_p = reference_pressure.value;

    let molar_mass = components[asphaltene].molar_mass.ok_or_else(|| {
        AzothError::invalid_input("components", "the asphaltene row states no molar mass")
    })?;
    let density = match components[asphaltene].normal_liquid_density {
        Some(value) => Some(value),
        None => databank::entry(&components[asphaltene].name, None)
            .ok()
            .map(|entry| entry.liquid_density_kg_per_m3),
    };
    let initial_volume = crate::asphaltene_solid::default_solid_molar_volume(molar_mass, density);

    let lower = lower_onset_pressure.map(|pressure| pressure.value);
    let second = match (second_temperature, second_onset_pressure) {
        (Some(temperature), Some(pressure)) => Some((temperature.value, pressure.value)),
        (None, None) => None,
        _ => {
            return Err(AzothError::invalid_input(
                "second_temperature",
                "the second temperature and its onset pressure go together",
            ));
        }
    };

    if let Some(fit_rows) = fit_components {
        let (Some(fit_t), Some(measured), Some(max_p), Some(min_p)) = (
            fit_temperature,
            fit_measured_onset_pressure,
            fit_maximum_pressure,
            fit_minimum_pressure,
        ) else {
            return Err(AzothError::invalid_input(
                "fit_components",
                "the exponent fit needs its temperature, measured onset and pressure range",
            ));
        };
        let fit_t = fit_t.value;
        if (fit_t - reference_t).abs() < 0.5 && same_composition(fit_rows, components) {
            return Err(AzothError::invalid_input(
                "fit_components",
                "the exponent fit needs a different fluid (a blend or gas-injected oil) or a "
                    .to_owned()
                    + "different temperature: on the calibration fluid the model is re-anchored "
                    + "to the measured onset for every exponent",
            ));
        }
        let fit_asphaltene =
            crate::asphaltene_solid::asphaltene_index(fit_rows, asphaltene_component)?;
        let error = |exponent: f64| -> Result<f64> {
            onset_error(
                fit_rows,
                cubic,
                exponent,
                fit_asphaltene,
                fit_t,
                measured.value,
                max_p.value,
                min_p.value,
                components,
                asphaltene,
                reference_t,
                reference_p,
                initial_volume,
                lower,
                second,
            )
        };
        let ratio = 0.5 * (5f64.sqrt() - 1.0);
        let mut a = 0.3;
        let mut b = 3.5;
        let mut c = b - ratio * (b - a);
        let mut d = a + ratio * (b - a);
        let mut fc = error(c)?;
        let mut fd = error(d)?;
        for _ in 0..25 {
            if b - a <= 0.01 {
                break;
            }
            if fc < fd {
                b = d;
                d = c;
                fd = fc;
                c = b - ratio * (b - a);
                fc = error(c)?;
            } else {
                a = c;
                c = d;
                fc = fd;
                d = a + ratio * (b - a);
                fd = error(d)?;
            }
        }
        exponent = 0.5 * (a + b);
    } else if fit_temperature.is_some()
        || fit_measured_onset_pressure.is_some()
        || fit_maximum_pressure.is_some()
        || fit_minimum_pressure.is_some()
    {
        return Err(AzothError::invalid_input(
            "fit_components",
            "the exponent fit needs its fluid beside its temperature, measured onset and range",
        ));
    }

    let (solid_volume, solid_enthalpy, ln_reference) = calibrate_at(
        components,
        cubic,
        exponent,
        asphaltene,
        reference_t,
        reference_p,
        initial_volume,
        lower,
        second,
    )?;

    let asph = &components[asphaltene];
    let asph_tc = asph.critical_temperature.ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "the asphaltene row states no critical temperature",
        )
    })?;
    let asph_pc = asph.critical_pressure.ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "the asphaltene row states no critical pressure",
        )
    })?;
    let mut interaction_parameters = Vec::with_capacity(components.len());
    for row in components {
        let tc = row
            .critical_temperature
            .or_else(|| databank::entry(&row.name, None).ok().map(|entry| entry.tc))
            .ok_or_else(|| {
                AzothError::invalid_input("components", format!("`{}` states no Tc", row.name))
            })?;
        let pc = row
            .critical_pressure
            .or_else(|| databank::entry(&row.name, None).ok().map(|entry| entry.pc))
            .ok_or_else(|| {
                AzothError::invalid_input("components", format!("`{}` states no Pc", row.name))
            })?;
        interaction_parameters.push(size_asymmetry_kij(asph_tc / asph_pc, tc / pc, exponent));
    }

    Ok(AsphalteneSolidCalibrationResult {
        solid_molar_volume: solid_volume,
        solid_enthalpy,
        ln_reference_fugacity: ln_reference,
        reference_temperature: reference_t,
        reference_pressure: reference_p,
        kij_exponent: exponent,
        interaction_parameters,
        asphaltene_component: asph.name.clone(),
        warnings: Vec::new(),
    })
}

/// The anchor, then the optional lower-onset and second-temperature refinements.
#[allow(clippy::too_many_arguments)]
fn calibrate_at(
    rows: &[AsphalteneComponent],
    cubic: Cubic,
    exponent: f64,
    asphaltene: usize,
    reference_t: f64,
    reference_p: f64,
    initial_volume: f64,
    lower: Option<f64>,
    second: Option<(f64, f64)>,
) -> Result<(f64, f64, f64)> {
    let built = build(rows, cubic, exponent, asphaltene)?;
    let (ln_reference, _) = ln_asphaltene_fugacity(&built, reference_t, reference_p)?;
    let mut solid_volume = initial_volume;
    let mut solid_enthalpy = 0.0;
    if let Some(lower_p) = lower {
        if lower_p.is_nan() || lower_p <= 0.0 || lower_p >= reference_p {
            return Err(AzothError::invalid_input(
                "lower_onset_pressure",
                "the lower onset must be positive and below the upper onset",
            ));
        }
        let (ln_lower, _) = ln_asphaltene_fugacity(&built, reference_t, lower_p)?;
        solid_volume = (ln_lower - ln_reference) * R * reference_t / (lower_p - reference_p);
        if solid_volume <= 0.0 || !solid_volume.is_finite() {
            return Err(AzothError::invalid_input(
                "lower_onset_pressure",
                "the lower onset gives a non-positive solid molar volume; the fluid model "
                    .to_owned()
                    + "cannot reproduce both onsets",
            ));
        }
    }
    if let Some((t2, p2)) = second {
        if (t2 - reference_t).abs() < 0.5 {
            return Err(AzothError::invalid_input(
                "second_temperature",
                "the second temperature must differ from the calibration temperature",
            ));
        }
        let (ln_second, _) = ln_asphaltene_fugacity(&built, t2, p2)?;
        let residual = ln_second - ln_reference - solid_volume * (p2 - reference_p) / (R * t2);
        solid_enthalpy = -R * residual / (1.0 / t2 - 1.0 / reference_t);
    }
    Ok((solid_volume, solid_enthalpy, ln_reference))
}

#[allow(clippy::too_many_arguments)]
fn onset_error(
    fit_rows: &[AsphalteneComponent],
    cubic: Cubic,
    exponent: f64,
    fit_asphaltene: usize,
    fit_t: f64,
    measured: f64,
    maximum_p: f64,
    minimum_p: f64,
    calibration_rows: &[AsphalteneComponent],
    calibration_asphaltene: usize,
    reference_t: f64,
    reference_p: f64,
    initial_volume: f64,
    lower: Option<f64>,
    second: Option<(f64, f64)>,
) -> Result<f64> {
    let (volume, enthalpy, ln_reference) = calibrate_at(
        calibration_rows,
        cubic,
        exponent,
        calibration_asphaltene,
        reference_t,
        reference_p,
        initial_volume,
        lower,
        second,
    )?;
    let step = ((maximum_p - minimum_p) / 60.0).max(1.0e5);
    let (upper, _, unstable) = onset_pressures(
        fit_rows,
        cubic,
        exponent,
        fit_asphaltene,
        fit_t,
        maximum_p,
        minimum_p,
        step,
        ln_reference,
        volume,
        enthalpy,
        reference_t,
        reference_p,
    )?;
    let penalty = 1.0e3 * 1.0e5;
    if unstable {
        Ok(penalty + (maximum_p - measured))
    } else if let Some(upper) = upper {
        Ok((upper - measured).abs())
    } else {
        Ok(penalty + (measured - minimum_p))
    }
}
