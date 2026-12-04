//! Shared arithmetic for the calibrated solid asphaltene model.
//!
//! `AsphalteneSolidModel` is one stateful model with three calculations: a calibration
//! from measured onsets, the observables at a state, and the onset scan. The fluid, the
//! size-asymmetry interaction law and the fugacity evaluation live here once.
//!
//! **The mixture is assembled in this crate, not by `azoth-characterization`** - the
//! dependency runs the other way - so a base row resolves from the databank and a
//! pseudo row states its own constants. The model only flashes, so no heat-capacity
//! polynomial and no Peneloux shift are carried: `SystemSrkEos` leaves volume
//! correction off.

use azoth_core::units::{kelvins, pascals};
use azoth_core::{AzothError, Result};

use crate::alpha_term::Alpha;
use crate::cubic::Cubic;
use crate::databank;
use crate::mixture::{Component, Mixture, RootSide};
use crate::model_gen;
use crate::pt_flash::pt_flash_impl;
use crate::results::{Phase, PtFlashResult};

/// The class's fallback solid density, kg/m3, when the asphaltene row's is out of band.
pub(crate) const DEFAULT_SOLID_DENSITY: f64 = 1150.0;
/// The class's gas constant, J/(mol K).
pub(crate) const R: f64 = 8.314462618;
/// The class's pressure tolerance in the onset bisection, bar.
pub(crate) const PRESSURE_TOLERANCE_BAR: f64 = 0.05;
/// The class's asphaltene-rich mass fraction.
pub(crate) const ASPHALTENE_RICH_MASS_FRACTION: f64 = 0.5;

/// One component of the model's fluid, in SI.
#[derive(Debug, Clone, PartialEq)]
pub struct AsphalteneComponent {
    /// The component's name.
    pub name: String,
    /// Whether the row carries its own constants rather than reading the databank.
    pub pseudo_component: bool,
    /// The mole amount.
    pub moles: f64,
    /// The molar mass, kg/mol.
    pub molar_mass: Option<f64>,
    /// The critical temperature, K.
    pub critical_temperature: Option<f64>,
    /// The critical pressure, Pa.
    pub critical_pressure: Option<f64>,
    /// The acentric factor.
    pub acentric_factor: Option<f64>,
    /// The fitted Soave `m`, where the row states one; read only under SRK.
    pub attractive_m: Option<f64>,
    /// The normal liquid density, kg/m3, which sets the default solid molar volume.
    pub normal_liquid_density: Option<f64>,
}

/// The cubic the model runs.
pub(crate) fn cubic_from(value: &str) -> Result<Cubic> {
    match value {
        "pr" => Ok(Cubic::Pr),
        "srk" => Ok(Cubic::Srk),
        other => Err(AzothError::invalid_input(
            "eos",
            format!("`{other}` is not a cubic the asphaltene model runs; expected `pr` or `srk`"),
        )),
    }
}

/// The class's `AsphalteneComponents.isAsphaltene`: a name containing `asphalten` or
/// starting `asph_`, case-insensitively.
pub(crate) fn is_asphaltene(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("asphalten") || lower.starts_with("asph_")
}

/// The class's `sizeAsymmetryKij`.
///
/// The `Tc/Pc` ratio is scale-invariant inside the cube root, so the class's K/bar
/// and this crate's K/Pa answer the same number.
pub(crate) fn size_asymmetry_kij(
    asphaltene_tc_over_pc: f64,
    component_tc_over_pc: f64,
    exponent: f64,
) -> f64 {
    if asphaltene_tc_over_pc.is_nan()
        || asphaltene_tc_over_pc <= 0.0
        || component_tc_over_pc.is_nan()
        || component_tc_over_pc <= 0.0
    {
        return 0.0;
    }
    let a = asphaltene_tc_over_pc.cbrt();
    let c = component_tc_over_pc.cbrt();
    let ratio = 2.0 * (a * c).sqrt() / (a + c);
    1.0 - ratio.powf(exponent)
}

/// The single asphaltene row's index, from the rows and an optional caller-named one.
pub(crate) fn asphaltene_index(rows: &[AsphalteneComponent], named: Option<&str>) -> Result<usize> {
    if rows.is_empty() {
        return Err(AzothError::invalid_input(
            "components",
            "a fluid of zero components has no asphaltene",
        ));
    }
    let found: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| is_asphaltene(&row.name))
        .map(|(index, _)| index)
        .collect();
    if found.is_empty() {
        return Err(AzothError::invalid_input(
            "components",
            "the fluid has no asphaltene component (name containing 'asphalten')",
        ));
    }
    let index = match named {
        Some(name) => rows
            .iter()
            .position(|row| row.name == name)
            .filter(|index| is_asphaltene(&rows[*index].name))
            .ok_or_else(|| {
                AzothError::invalid_input(
                    "asphaltene_component",
                    format!("`{name}` is not an asphaltene row of the fluid"),
                )
            })?,
        None if found.len() == 1 => found[0],
        None => {
            return Err(AzothError::invalid_input(
                "components",
                "the fluid has several asphaltene components; name the one the model is for",
            ));
        }
    };
    if rows[index].moles <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "the asphaltene row `{}` has no positive inventory",
                rows[index].name
            ),
        ));
    }
    if found.len() > 1 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "the fluid has {} asphaltene components; the model supports one",
                found.len()
            ),
        ));
    }
    Ok(index)
}

/// The solid molar volume the constructor derives, m3/mol.
pub(crate) fn default_solid_molar_volume(molar_mass: f64, density: Option<f64>) -> f64 {
    let density = match density {
        Some(value) if (900.0..=1400.0).contains(&value) => value,
        _ => DEFAULT_SOLID_DENSITY,
    };
    molar_mass / density
}

/// A fluid's mixture and the molar masses every phase's asphaltene mass fraction reads.
pub(crate) struct Built {
    pub mixture: Mixture,
    pub masses: Vec<f64>,
    pub asphaltene: usize,
    pub zinc: Vec<f64>,
}

/// Build the mixture: the databank for a base row, the row's own constants for a
/// pseudo one, zero kij plus the size-asymmetry asphaltene pairs.
///
/// The class's `applyInteractionParameters` skips water; here the pair is computed and
/// left at its zero, which is the value the class's mixing rule keeps for it.
pub(crate) fn build(
    rows: &[AsphalteneComponent],
    cubic: Cubic,
    exponent: f64,
    asphaltene: usize,
) -> Result<Built> {
    let mut components = Vec::with_capacity(rows.len());
    let mut names = Vec::with_capacity(rows.len());
    let mut masses = Vec::with_capacity(rows.len());
    for row in rows {
        names.push(row.name.clone());
        let (mut component, molar_mass) = if row.pseudo_component {
            let tc = row
                .critical_temperature
                .ok_or_else(|| missing(row, "critical_temperature"))?;
            let pc = row
                .critical_pressure
                .ok_or_else(|| missing(row, "critical_pressure"))?;
            let omega = row
                .acentric_factor
                .ok_or_else(|| missing(row, "acentric_factor"))?;
            let molar_mass = row.molar_mass.ok_or_else(|| missing(row, "molar_mass"))?;
            let component =
                Component::new(kelvins(tc), pascals(pc), omega)?.with_molar_mass(Some(molar_mass));
            (component, molar_mass)
        } else {
            let entry = databank::entry(&row.name, None)?;
            let molar_mass = entry.molar_mass.ok_or_else(|| {
                AzothError::property_unavailable(
                    row.name.clone(),
                    "molar mass".to_owned(),
                    "the asphaltene mass fraction reads every component's molar mass".to_owned(),
                )
            })?;
            (entry.component()?, molar_mass)
        };
        if matches!(cubic, Cubic::Srk) {
            let fitted = match row.attractive_m {
                Some(value) => value,
                None => crate::srk_kappa(component.omega)?.kappa,
            };
            component = component.with_alpha_params(vec![fitted]);
        }
        components.push(component);
        masses.push(molar_mass);
    }

    let n = components.len();
    let mut kij = vec![0.0; n * n];
    // NeqSim's `setMixingRule("classic")` is rule 2, the database's pairs; a pseudo row
    // has no database row, so its non-asphaltene pairs stay at zero.
    for first in 0..n {
        for second in (first + 1)..n {
            if rows[first].pseudo_component || rows[second].pseudo_component {
                continue;
            }
            let value = databank::kij(&rows[first].name, &rows[second].name, cubic, None);
            kij[first * n + second] = value;
            kij[second * n + first] = value;
        }
    }
    let asph = &rows[asphaltene];
    let asph_tc = asph
        .critical_temperature
        .ok_or_else(|| missing(asph, "critical_temperature"))?;
    let asph_pc = asph
        .critical_pressure
        .ok_or_else(|| missing(asph, "critical_pressure"))?;
    for k in 0..n {
        if k == asphaltene || rows[k].name.eq_ignore_ascii_case("water") {
            continue;
        }
        let tc = rows[k]
            .critical_temperature
            .or_else(|| databank::entry(&rows[k].name, None).ok().map(|e| e.tc))
            .ok_or_else(|| missing(&rows[k], "critical_temperature"))?;
        let pc = rows[k]
            .critical_pressure
            .or_else(|| databank::entry(&rows[k].name, None).ok().map(|e| e.pc))
            .ok_or_else(|| missing(&rows[k], "critical_pressure"))?;
        let value = size_asymmetry_kij(asph_tc / asph_pc, tc / pc, exponent);
        kij[asphaltene * n + k] = value;
        kij[k * n + asphaltene] = value;
    }

    let mut mixture = Mixture::new(components, kij)?
        .with_names(names)
        .with_cubic(cubic);
    if matches!(cubic, Cubic::Srk) {
        mixture = mixture.with_alpha(Alpha::SrkFitted);
    }
    let total: f64 = rows.iter().map(|row| row.moles).sum();
    let zinc = rows.iter().map(|row| row.moles / total).collect();
    Ok(Built {
        mixture,
        masses,
        asphaltene,
        zinc,
    })
}

fn missing(row: &AsphalteneComponent, field: &str) -> AzothError {
    AzothError::invalid_input(
        "components",
        format!("the row `{}` states no {field}", row.name),
    )
}

/// The phase compositions a flash leaves: two for a split, and **the feed** for a
/// single-phase answer.
///
/// The flash's `x` is the liquid-end incipient composition, which a negative-flash
/// `beta` leaves different from the feed; NeqSim's TPflash sets a single phase's
/// composition to the feed, so the fugacity coefficients are re-evaluated at `z`.
fn phase_candidates(
    result: &PtFlashResult,
    mixture: &Mixture,
    temperature_k: f64,
    pressure_pa: f64,
    zinc: &[f64],
) -> Result<Vec<(Vec<f64>, Vec<f64>)>> {
    match result.phase {
        Phase::TwoPhase => Ok(vec![
            (result.x.clone(), result.ln_phi_liquid.clone()),
            (result.y.clone(), result.ln_phi_vapour.clone()),
        ]),
        Phase::AllVapour => Ok(vec![(
            zinc.to_vec(),
            at_root(mixture, temperature_k, pressure_pa, zinc, RootSide::Vapour)?.ln_phi,
        )]),
        Phase::AllLiquid | Phase::Trivial => Ok(vec![(
            zinc.to_vec(),
            at_root(mixture, temperature_k, pressure_pa, zinc, RootSide::Liquid)?.ln_phi,
        )]),
    }
}

fn at_root(
    mixture: &Mixture,
    temperature_k: f64,
    pressure_pa: f64,
    x: &[f64],
    side: RootSide,
) -> Result<crate::mixture::PhaseState> {
    let reduced = mixture.reduced_parameters(kelvins(temperature_k), pascals(pressure_pa))?;
    mixture.phase_state(&reduced, x, side)
}

/// The class's `lnAsphalteneFugacity`: the phase with the largest asphaltene mole
/// fraction supplies `ln(x phi P)`, and a phase more than half asphaltene by mass is
/// the liquid split the model warns about.
pub(crate) fn ln_asphaltene_fugacity(
    built: &Built,
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<(f64, bool)> {
    // The class's TPflash does not raise on a non-converged iterate; it reads the phases
    // anyway, so the scan can pass through a state a strict flash would refuse.
    let (result, _converged) = pt_flash_impl(
        &built.mixture,
        kelvins(temperature_k),
        pascals(pressure_pa),
        &built.zinc,
        &model_gen::PT_FLASH_SPEC,
        None,
        Some(false),
    )?;
    let candidates = phase_candidates(
        &result,
        &built.mixture,
        temperature_k,
        pressure_pa,
        &built.zinc,
    )?;
    let mut split = false;
    let mut best_x = -1.0;
    let mut ln_f = f64::NAN;
    for (x, ln_phi) in &candidates {
        let total_mass: f64 = x
            .iter()
            .zip(&built.masses)
            .map(|(fraction, mass)| fraction * mass)
            .sum();
        let asphaltene_mass = x[built.asphaltene] * built.masses[built.asphaltene];
        if candidates.len() > 1
            && total_mass > 0.0
            && asphaltene_mass / total_mass > ASPHALTENE_RICH_MASS_FRACTION
        {
            split = true;
        }
        let x_asph = x[built.asphaltene];
        let phi = ln_phi[built.asphaltene].exp();
        if x_asph > best_x && x_asph > 0.0 && phi > 0.0 && phi.is_finite() {
            best_x = x_asph;
            ln_f = x_asph.ln() + phi.ln() + (pressure_pa / 1.0e5).ln();
        }
    }
    if !ln_f.is_finite() {
        return Err(AzothError::property_unavailable(
            "asphaltene".to_owned(),
            "fugacity".to_owned(),
            format!("no finite asphaltene fugacity at {temperature_k} K and {pressure_pa} Pa"),
        ));
    }
    Ok((ln_f, split))
}

/// The class's `lnSolidFugacity`, SI pressures, Pa.
pub(crate) fn ln_solid_fugacity(
    ln_reference_fugacity: f64,
    solid_molar_volume: f64,
    solid_enthalpy: f64,
    temperature_k: f64,
    pressure_pa: f64,
    reference_temperature: f64,
    reference_pressure: f64,
) -> f64 {
    ln_reference_fugacity
        + solid_molar_volume * (pressure_pa - reference_pressure) / (R * temperature_k)
        - solid_enthalpy / R * (1.0 / temperature_k - 1.0 / reference_temperature)
}

/// The supersaturation `ln(f_L / f_s)` at a state.
#[allow(clippy::too_many_arguments)] // the fluid's state and the calibrated constants
pub(crate) fn supersaturation(
    rows: &[AsphalteneComponent],
    cubic: Cubic,
    exponent: f64,
    asphaltene: usize,
    temperature_k: f64,
    pressure_pa: f64,
    ln_reference_fugacity: f64,
    solid_molar_volume: f64,
    solid_enthalpy: f64,
    reference_temperature: f64,
    reference_pressure: f64,
) -> Result<(f64, f64, f64, bool)> {
    let built = build(rows, cubic, exponent, asphaltene)?;
    let (ln_fluid, split) = ln_asphaltene_fugacity(&built, temperature_k, pressure_pa)?;
    let ln_solid = ln_solid_fugacity(
        ln_reference_fugacity,
        solid_molar_volume,
        solid_enthalpy,
        temperature_k,
        pressure_pa,
        reference_temperature,
        reference_pressure,
    );
    Ok((ln_fluid, ln_solid, ln_fluid - ln_solid, split))
}

/// The class's `precipitatedFraction`: the fraction of the asphaltene that precipitates
/// as a pure solid, by bisecting the amount removed from the feed until its fugacity
/// meets the solid's.
#[allow(clippy::too_many_arguments)] // the calibrated state plus the model's own
pub(crate) fn precipitated_fraction(
    rows: &[AsphalteneComponent],
    cubic: Cubic,
    exponent: f64,
    asphaltene: usize,
    temperature_k: f64,
    pressure_pa: f64,
    ln_reference_fugacity: f64,
    solid_molar_volume: f64,
    solid_enthalpy: f64,
    reference_temperature: f64,
    reference_pressure: f64,
) -> Result<f64> {
    let (_, ln_solid, supersaturation_value, _) = supersaturation(
        rows,
        cubic,
        exponent,
        asphaltene,
        temperature_k,
        pressure_pa,
        ln_reference_fugacity,
        solid_molar_volume,
        solid_enthalpy,
        reference_temperature,
        reference_pressure,
    )?;
    if supersaturation_value <= 0.0 {
        return Ok(0.0);
    }
    let total = rows[asphaltene].moles;
    let mut low = 0.0;
    let mut high = total;
    for _ in 0..50 {
        if high - low <= 1.0e-6 * total {
            break;
        }
        let mid = 0.5 * (low + high);
        let mut trial = rows.to_vec();
        trial[asphaltene].moles -= mid;
        let built = build(&trial, cubic, exponent, asphaltene)?;
        let (ln_fluid, _) = ln_asphaltene_fugacity(&built, temperature_k, pressure_pa)?;
        if ln_fluid > ln_solid {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(0.5 * (low + high) / total)
}

/// The class's `onsetPressures`: the first `<= 0 -> > 0` crossing of the supersaturation
/// scanning down from the maximum, then the first `> 0 -> <= 0` after it.
#[allow(clippy::too_many_arguments)] // the calibrated state plus the scan's bounds
pub(crate) fn onset_pressures(
    rows: &[AsphalteneComponent],
    cubic: Cubic,
    exponent: f64,
    asphaltene: usize,
    temperature_k: f64,
    maximum_pressure: f64,
    minimum_pressure: f64,
    step: f64,
    ln_reference_fugacity: f64,
    solid_molar_volume: f64,
    solid_enthalpy: f64,
    reference_temperature: f64,
    reference_pressure: f64,
) -> Result<(Option<f64>, Option<f64>, bool)> {
    if step.is_nan() || step <= 0.0 {
        return Err(AzothError::invalid_input(
            "pressure_step",
            "the pressure step must be positive",
        ));
    }
    if minimum_pressure.is_nan() || minimum_pressure <= 0.0 {
        return Err(AzothError::invalid_input(
            "minimum_pressure",
            "the minimum pressure must be positive",
        ));
    }
    if maximum_pressure.is_nan()
        || minimum_pressure.is_nan()
        || maximum_pressure <= minimum_pressure
    {
        return Err(AzothError::invalid_input(
            "maximum_pressure",
            "the maximum pressure must exceed the minimum",
        ));
    }
    let sat = |pressure: f64| -> Result<f64> {
        let (_, _, value, _) = supersaturation(
            rows,
            cubic,
            exponent,
            asphaltene,
            temperature_k,
            pressure,
            ln_reference_fugacity,
            solid_molar_volume,
            solid_enthalpy,
            reference_temperature,
            reference_pressure,
        )?;
        Ok(value)
    };
    let mut previous_pressure = maximum_pressure;
    let mut previous = sat(previous_pressure)?;
    let unstable_at_maximum = previous > 0.0;
    let mut upper = None;
    let mut lower = None;
    while previous_pressure > minimum_pressure {
        let pressure = (previous_pressure - step).max(minimum_pressure);
        let value = sat(pressure)?;
        if previous <= 0.0 && value > 0.0 && upper.is_none() {
            upper = Some(bisect(&sat, temperature_k, pressure, previous_pressure)?);
        } else if previous > 0.0 && value <= 0.0 && (upper.is_some() || unstable_at_maximum) {
            lower = Some(bisect(&sat, temperature_k, pressure, previous_pressure)?);
            break;
        }
        previous = value;
        previous_pressure = pressure;
    }
    Ok((upper, lower, unstable_at_maximum))
}

fn bisect(
    sat: &impl Fn(f64) -> Result<f64>,
    _temperature_k: f64,
    mut low: f64,
    mut high: f64,
) -> Result<f64> {
    let low_positive = sat(low)? > 0.0;
    let tolerance = PRESSURE_TOLERANCE_BAR * 1.0e5;
    for _ in 0..60 {
        if high - low <= tolerance {
            break;
        }
        let mid = 0.5 * (low + high);
        if (sat(mid)? > 0.0) == low_positive {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(0.5 * (low + high))
}

/// The class's `sameComposition`: names and mole fractions agreeing to `1e-9`.
pub(crate) fn same_composition(a: &[AsphalteneComponent], b: &[AsphalteneComponent]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let total_a: f64 = a.iter().map(|row| row.moles).sum();
    let total_b: f64 = b.iter().map(|row| row.moles).sum();
    a.iter().zip(b).all(|(left, right)| {
        left.name == right.name && (left.moles / total_a - right.moles / total_b).abs() <= 1.0e-9
    })
}
