//! `eos.eos_cg_vu_flash` - the pure-component EOS-CG volume/internal-energy flash.
//!
//! Spec: `specs/models/eos/eos_cg_vu_flash.toml`. The branch order is
//! `VUflashPureEOSCG.run`: a fixed-density single-phase solve outside the saturation
//! envelope, then a saturation-line solve, then a refusal.

use azoth_core::units::{MolarEnergy, MolarVolume, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::eos_cg;
use crate::model_gen;
use crate::results::EosCgVuFlashResult;

const TOLERANCE: f64 = 1.0e-8;
const MAX_ROOT_ITERATIONS: usize = 80;
const BRACKET_SEARCH_ITERATIONS: usize = 24;
const T_SCAN_POINTS: usize = 60;

#[derive(Debug, Clone, Copy)]
struct Root {
    density: f64,
    u: f64,
    g: f64,
}

#[derive(Debug, Clone, Copy)]
struct Saturation {
    temperature: f64,
    gas: Root,
    liquid: Root,
}

#[derive(Debug, Clone, Copy)]
struct SingleCandidate {
    temperature: f64,
    pressure_bar: f64,
    energy_residual: f64,
}

#[derive(Debug, Clone, Copy)]
struct SatCandidate {
    pressure_bar: f64,
    temperature: f64,
    vapor_fraction: f64,
    volume_residual: f64,
    energy_residual: f64,
    physical: bool,
}

fn eos_properties(t: f64, density: f64, x: &[f64]) -> Option<eos_cg::Properties> {
    if !(t > 0.0 && t.is_finite() && density > 0.0 && density.is_finite()) {
        return None;
    }
    let props = eos_cg::properties(t, density, x);
    if !props.pressure_kpa.is_finite()
        || !props.dpdd.is_finite()
        || !props.u.is_finite()
        || !props.g.is_finite()
    {
        return None;
    }
    Some(props)
}

fn root_from_density(t: f64, density: f64, x: &[f64]) -> Option<Root> {
    let props = eos_properties(t, density, x)?;
    Some(Root {
        density,
        u: props.u,
        g: props.g,
    })
}

fn roots_at(t: f64, pressure_bar: f64, x: &[f64], gas_scan: bool) -> Vec<Root> {
    let target = pressure_bar * 100.0;
    if gas_scan {
        let (density, ierr) = eos_cg::density_eoscg(0, t, target, x);
        if !ierr && density > 0.0 && density.is_finite() {
            let (p, dp) = eos_cg::pressure_at(t, density, x);
            if (p - target).abs() <= 1.0e-6 * target.max(1.0) && dp > 0.0 {
                if let Some(root) = root_from_density(t, density, x) {
                    return vec![root];
                }
            }
        }
    } else {
        let (density, ierr) = eos_cg::density_eoscg(2, t, target, x);
        if !ierr && density > 5.0 && density.is_finite() {
            let (p, dp) = eos_cg::pressure_at(t, density, x);
            if (p - target).abs() <= 1.0e-6 * target.max(1.0) && dp > 0.0 {
                if let Some(root) = root_from_density(t, density, x) {
                    return vec![root];
                }
            }
        }
    }
    let mut densities = Vec::with_capacity(40);
    if gas_scan {
        for index in 0..40 {
            let exponent = -3.0 + 3.698_970_004_336_408 * f64::from(index) / 39.0;
            densities.push(10.0_f64.powf(exponent));
        }
    } else {
        for index in 0..40 {
            densities.push(5.0 + 55.0 * f64::from(index) / 39.0);
        }
    }
    let mut roots = Vec::new();
    let mut previous: Option<(f64, f64)> = None;
    for density in densities {
        let Some((p, _)) = (|| {
            let (p, dp) = eos_cg::pressure_at(t, density, x);
            (p.is_finite() && dp.is_finite()).then_some((p, dp))
        })() else {
            previous = None;
            continue;
        };
        let residual = p - target;
        if let Some((prev_density, prev_residual)) = previous {
            if residual * prev_residual < 0.0 {
                let (mut lo, mut hi) = (prev_density, density);
                let mut f_lo = prev_residual;
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    let (p_mid, _) = eos_cg::pressure_at(t, mid, x);
                    let f_mid = p_mid - target;
                    if f_lo * f_mid <= 0.0 {
                        hi = mid;
                    } else {
                        lo = mid;
                        f_lo = f_mid;
                    }
                }
                let root_density = 0.5 * (lo + hi);
                let (_, dp) = eos_cg::pressure_at(t, root_density, x);
                if dp > 0.0 {
                    if let Some(root) = root_from_density(t, root_density, x) {
                        roots.push(root);
                    }
                }
            }
        }
        previous = Some((density, residual));
    }
    roots
}

fn stable_pair(t: f64, pressure_bar: f64, x: &[f64]) -> Option<(Root, Root)> {
    let gas_roots = roots_at(t, pressure_bar, x, true);
    let liquid_roots = roots_at(t, pressure_bar, x, false);
    let gas = *gas_roots.first()?;
    let liquid = *liquid_roots.last()?;
    if gas.density >= 0.5 * liquid.density {
        return None;
    }
    Some((gas, liquid))
}

fn bisect_saturation(
    pressure_bar: f64,
    t_a: f64,
    f_a: f64,
    t_b: f64,
    x: &[f64],
) -> Option<Saturation> {
    let (mut lo, mut hi) = (t_a, t_b);
    let mut f_lo = f_a;
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        let Some((mid_gas, mid_liquid)) = stable_pair(mid, pressure_bar, x) else {
            break;
        };
        let f_mid = mid_liquid.g - mid_gas.g;
        if f_lo * f_mid <= 0.0 {
            hi = mid;
        } else {
            lo = mid;
            f_lo = f_mid;
        }
    }
    let t = 0.5 * (lo + hi);
    let (gas, liquid) = stable_pair(t, pressure_bar, x)?;
    Some(Saturation {
        temperature: t,
        gas,
        liquid,
    })
}

fn saturation_at(pressure_bar: f64, x: &[f64], t_triple: f64, t_crit: f64) -> Option<Saturation> {
    if !(pressure_bar > 0.0 && t_crit > t_triple) {
        return None;
    }
    let span = t_crit - 0.05 - t_triple;
    if span <= 0.0 {
        return None;
    }
    let step = (span / f64::from(T_SCAN_POINTS as u32)).max(1.0);
    let mut temperature = t_crit - 0.05;
    let mut previous: Option<(f64, f64)> = None;
    for _ in 0..=T_SCAN_POINTS {
        if temperature <= t_triple {
            break;
        }
        if let Some((gas, liquid)) = stable_pair(temperature, pressure_bar, x) {
            let f = liquid.g - gas.g;
            if let Some((prev_t, prev_f)) = previous {
                if f * prev_f < 0.0 {
                    return bisect_saturation(pressure_bar, prev_t, prev_f, temperature, x);
                }
            }
            previous = Some((temperature, f));
        }
        temperature -= step;
    }
    None
}

fn saturation_near(
    pressure_bar: f64,
    guess: f64,
    x: &[f64],
    t_triple: f64,
    t_crit: f64,
) -> Option<Saturation> {
    let span = t_crit - 0.05 - t_triple;
    let step = (span / f64::from(T_SCAN_POINTS as u32)).max(1.0);
    let mut previous: Option<(f64, f64)> = None;
    for index in -7..=7 {
        let temperature = (guess + f64::from(index) * step).clamp(t_triple, t_crit - 0.05);
        let Some((gas, liquid)) = stable_pair(temperature, pressure_bar, x) else {
            continue;
        };
        let f = liquid.g - gas.g;
        if let Some((prev_t, prev_f)) = previous {
            if f * prev_f < 0.0 {
                return bisect_saturation(pressure_bar, prev_t, prev_f, temperature, x);
            }
        }
        previous = Some((temperature, f));
    }
    saturation_at(pressure_bar, x, t_triple, t_crit)
}

fn outside_envelope(
    target_molar_volume: f64,
    pressure_bar: f64,
    x: &[f64],
    triple_pressure_bar: f64,
    critical_pressure_bar: f64,
    triple_t: f64,
    t_crit: f64,
) -> bool {
    if pressure_bar >= critical_pressure_bar {
        return true;
    }
    if pressure_bar <= triple_pressure_bar {
        return false;
    }
    let Some(saturation) = saturation_at(pressure_bar, x, triple_t, t_crit) else {
        return false;
    };
    let gas_volume = 1.0 / (saturation.gas.density * 1000.0);
    let liquid_volume = 1.0 / (saturation.liquid.density * 1000.0);
    if gas_volume - liquid_volume <= TOLERANCE * gas_volume.max(1.0e-30) {
        return false;
    }
    let tolerance = TOLERANCE * target_molar_volume.abs().max(gas_volume.abs()).max(1.0e-30);
    target_molar_volume < liquid_volume - tolerance || target_molar_volume > gas_volume + tolerance
}

fn single_evaluate(t: f64, density: f64, target_u: f64, x: &[f64]) -> Option<SingleCandidate> {
    let props = eos_properties(t, density, x)?;
    if props.pressure_kpa <= 0.0 {
        return None;
    }
    Some(SingleCandidate {
        temperature: t,
        pressure_bar: props.pressure_kpa / 100.0,
        energy_residual: props.u - target_u,
    })
}

fn meets_energy(residual: f64, target_u: f64) -> bool {
    residual.abs() <= TOLERANCE * target_u.abs().max(1.0)
}

fn bracket_single(
    initial: SingleCandidate,
    direction: f64,
    density: f64,
    target_u: f64,
    x: &[f64],
) -> Option<(SingleCandidate, SingleCandidate)> {
    let mut previous = initial;
    let mut step = (0.02 * initial.temperature).max(1.0);
    for _ in 0..BRACKET_SEARCH_ITERATIONS {
        let temperature = (initial.temperature + direction * step).clamp(50.0, 5000.0);
        if temperature == previous.temperature {
            break;
        }
        match single_evaluate(temperature, density, target_u, x) {
            None => {
                let mut valid = previous;
                let mut invalid = temperature;
                for _ in 0..MAX_ROOT_ITERATIONS {
                    let mid = 0.5 * (valid.temperature + invalid);
                    if mid == valid.temperature || mid == invalid {
                        break;
                    }
                    match single_evaluate(mid, density, target_u, x) {
                        None => invalid = mid,
                        Some(candidate) => valid = candidate,
                    }
                }
                if (valid.energy_residual > 0.0) != (initial.energy_residual > 0.0) {
                    return Some((initial, valid));
                }
                break;
            }
            Some(candidate) => {
                if (candidate.energy_residual > 0.0) != (initial.energy_residual > 0.0) {
                    return Some((initial, candidate));
                }
                previous = candidate;
                step *= 1.8;
            }
        }
    }
    None
}

fn interpolate_temperature(lower: SingleCandidate, upper: SingleCandidate) -> f64 {
    let range = upper.temperature - lower.temperature;
    let residual_range = upper.energy_residual - lower.energy_residual;
    if residual_range == 0.0 {
        return 0.5 * (lower.temperature + upper.temperature);
    }
    let temperature = lower.temperature - lower.energy_residual * range / residual_range;
    let margin = 1.0e-12 * range.abs().max(1.0);
    if !temperature.is_finite()
        || temperature <= lower.temperature + margin
        || temperature >= upper.temperature - margin
    {
        0.5 * (lower.temperature + upper.temperature)
    } else {
        temperature
    }
}

fn single_phase(
    density: f64,
    target_v: f64,
    target_u: f64,
    initial_temperature: f64,
    x: &[f64],
    triple_pressure_bar: f64,
    critical_pressure_bar: f64,
    triple_t: f64,
    t_crit: f64,
) -> Option<(SingleCandidate, f64)> {
    let initial_temperature = initial_temperature.clamp(50.0, 5000.0);
    let initial = single_evaluate(initial_temperature, density, target_u, x)?;
    let stable = |candidate: &SingleCandidate| {
        meets_energy(candidate.energy_residual, target_u)
            && outside_envelope(
                target_v,
                candidate.pressure_bar,
                x,
                triple_pressure_bar,
                critical_pressure_bar,
                triple_t,
                t_crit,
            )
    };
    if meets_energy(initial.energy_residual, target_u) && stable(&initial) {
        return Some((
            initial,
            initial.energy_residual.abs() / target_u.abs().max(1.0),
        ));
    }
    let preferred = if initial.energy_residual > 0.0 {
        -1.0
    } else {
        1.0
    };
    let bracket = bracket_single(initial, preferred, density, target_u, x)
        .or_else(|| bracket_single(initial, -preferred, density, target_u, x))?;
    let (mut lower, mut upper) = bracket;
    let mut best = if lower.energy_residual.abs() <= upper.energy_residual.abs() {
        lower
    } else {
        upper
    };
    for _ in 0..MAX_ROOT_ITERATIONS {
        let temperature = interpolate_temperature(lower, upper);
        let Some(candidate) = single_evaluate(temperature, density, target_u, x) else {
            return None;
        };
        if candidate.energy_residual.abs() < best.energy_residual.abs() {
            best = candidate;
        }
        if meets_energy(candidate.energy_residual, target_u) && stable(&candidate) {
            return Some((
                candidate,
                candidate.energy_residual.abs() / target_u.abs().max(1.0),
            ));
        }
        if (candidate.energy_residual > 0.0) == (lower.energy_residual > 0.0) {
            lower = candidate;
        } else {
            upper = candidate;
        }
    }
    if meets_energy(best.energy_residual, target_u) && stable(&best) {
        Some((best, best.energy_residual.abs() / target_u.abs().max(1.0)))
    } else {
        None
    }
}

fn saturation_candidate(
    pressure_bar: f64,
    target_v: f64,
    target_u: f64,
    x: &[f64],
    triple_t: f64,
    t_crit: f64,
    guess: Option<f64>,
) -> Option<SatCandidate> {
    let saturation = match guess {
        Some(t) => saturation_near(pressure_bar, t, x, triple_t, t_crit)
            .or_else(|| saturation_at(pressure_bar, x, triple_t, t_crit))?,
        None => saturation_at(pressure_bar, x, triple_t, t_crit)?,
    };
    let energy_difference = saturation.gas.u - saturation.liquid.u;
    let scale = saturation
        .gas
        .u
        .abs()
        .max(saturation.liquid.u.abs())
        .max(1.0);
    if !energy_difference.is_finite() || energy_difference.abs() < TOLERANCE * scale {
        return None;
    }
    let vapor_fraction = (target_u - saturation.liquid.u) / energy_difference;
    if !vapor_fraction.is_finite() {
        return None;
    }
    let gas_volume = 1.0 / (saturation.gas.density * 1000.0);
    let liquid_volume = 1.0 / (saturation.liquid.density * 1000.0);
    let molar_volume = vapor_fraction * gas_volume + (1.0 - vapor_fraction) * liquid_volume;
    if !molar_volume.is_finite() || molar_volume <= 0.0 {
        return None;
    }
    Some(SatCandidate {
        pressure_bar,
        temperature: saturation.temperature,
        vapor_fraction,
        volume_residual: molar_volume - target_v,
        energy_residual: vapor_fraction * saturation.gas.u
            + (1.0 - vapor_fraction) * saturation.liquid.u
            - target_u,
        physical: (0.0..=1.0).contains(&vapor_fraction),
    })
}

fn saturation_phase(
    target_v: f64,
    target_u: f64,
    x: &[f64],
    triple_pressure_bar: f64,
    critical_pressure_bar: f64,
    triple_t: f64,
    t_crit: f64,
) -> Option<(SatCandidate, f64, f64)> {
    let lower_pressure = (triple_pressure_bar + 1.0e-6).max(0.01);
    let upper_pressure = critical_pressure_bar - (critical_pressure_bar * 1.0e-8).max(1.0e-6);
    if !(lower_pressure < upper_pressure) {
        return None;
    }
    let mut previous: Option<SatCandidate> = None;
    let mut bracket: Option<(SatCandidate, SatCandidate)> = None;
    let mut guess: Option<f64> = None;
    for index in 0..=32 {
        let pressure = lower_pressure + (upper_pressure - lower_pressure) * f64::from(index) / 32.0;
        let candidate =
            saturation_candidate(pressure, target_v, target_u, x, triple_t, t_crit, guess);
        let Some(candidate) = candidate else {
            continue;
        };
        guess = Some(candidate.temperature);
        if candidate.physical && candidate.volume_residual.abs() <= TOLERANCE * target_v.abs() {
            let energy_residual = candidate.energy_residual.abs() / target_u.abs().max(1.0);
            return Some((
                candidate,
                candidate.volume_residual.abs() / target_v.abs().max(1.0e-30),
                energy_residual,
            ));
        }
        if let Some(prev) = previous {
            if (prev.volume_residual > 0.0) != (candidate.volume_residual > 0.0) {
                bracket = Some((prev, candidate));
                break;
            }
            if candidate.physical {
                previous = Some(candidate);
            }
        } else if candidate.physical {
            previous = Some(candidate);
        }
    }
    let (mut lower, mut upper) = bracket?;
    let mut best = if lower.volume_residual.abs() <= upper.volume_residual.abs() {
        lower
    } else {
        upper
    };
    for _ in 0..MAX_ROOT_ITERATIONS {
        let pressure = 0.5 * (lower.pressure_bar + upper.pressure_bar);
        let Some(candidate) =
            saturation_candidate(pressure, target_v, target_u, x, triple_t, t_crit, guess)
        else {
            return None;
        };
        guess = Some(candidate.temperature);
        if candidate.physical && candidate.volume_residual.abs() < best.volume_residual.abs() {
            best = candidate;
        }
        if candidate.physical && candidate.volume_residual.abs() <= TOLERANCE * target_v.abs() {
            let energy_residual = candidate.energy_residual.abs() / target_u.abs().max(1.0);
            return Some((
                candidate,
                candidate.volume_residual.abs() / target_v.abs().max(1.0e-30),
                energy_residual,
            ));
        }
        if (candidate.volume_residual > 0.0) == (lower.volume_residual > 0.0) {
            lower = candidate;
        } else {
            upper = candidate;
        }
    }
    if best.physical && best.volume_residual.abs() <= TOLERANCE * target_v.abs() {
        let energy_residual = best.energy_residual.abs() / target_u.abs().max(1.0);
        Some((
            best,
            best.volume_residual.abs() / target_v.abs().max(1.0e-30),
            energy_residual,
        ))
    } else {
        None
    }
}

/// The pure-component EOS-CG volume and internal-energy flash.
#[allow(non_snake_case)]
pub fn eos_cg_vu_flash(
    component: &str,
    molar_volume: MolarVolume,
    molar_internal_energy: MolarEnergy,
    initial_temperature: ThermodynamicTemperature,
) -> Result<EosCgVuFlashResult> {
    let spec = &model_gen::EOS_CG_VU_FLASH_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "molar_volume" => Some(molar_volume.value),
            "initial_temperature" => Some(initial_temperature.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let index = eos_cg::component_index(component).ok_or_else(|| {
        AzothError::invalid_input(
            "component",
            format!("{component:?} is not an EOS-CG component"),
        )
    })?;
    let mut x = [0.0; eos_cg::NCOMP + 1];
    x[index] = 1.0;
    let entry = crate::databank::entry(component, None).map_err(|e| {
        AzothError::invalid_input(
            "component",
            format!("{component:?} is not in the databank: {e}"),
        )
    })?;
    let t_crit = entry.tc;
    let critical_pressure_bar = entry.pc / 1.0e5;
    let triple_t = if entry.triple_point_temperature > 0.0 {
        entry.triple_point_temperature
    } else {
        50.0
    };
    let triple_pressure_bar = if entry.triple_point_pressure > 0.0 {
        entry.triple_point_pressure / 1.0e5
    } else {
        0.01
    };
    let target_v = molar_volume.value;
    let target_u = molar_internal_energy.value;

    if target_v <= 0.0 {
        return Err(AzothError::invalid_input(
            "molar_volume",
            "must be positive",
        ));
    }
    let density = 1.0 / (target_v * 1000.0);
    if let Some((candidate, _)) = single_phase(
        density,
        target_v,
        target_u,
        initial_temperature.value,
        &x,
        triple_pressure_bar,
        critical_pressure_bar,
        triple_t,
        t_crit,
    ) {
        let rho_crit = entry
            .critical_volume
            .map(|volume| 1.0 / (volume * 1000.0))
            .unwrap_or(10.0);
        let liquid = density > rho_crit;
        return Ok(EosCgVuFlashResult {
            branch: "single_phase".to_string(),
            phase_type: if liquid { "liquid" } else { "gas" }.to_string(),
            temperature: kelvins(candidate.temperature),
            pressure: pascals(candidate.pressure_bar * 1.0e5),
            gas_fraction: if liquid { 0.0 } else { 1.0 },
            warnings,
        });
    }

    if let Some((candidate, _, _)) = saturation_phase(
        target_v,
        target_u,
        &x,
        triple_pressure_bar,
        critical_pressure_bar,
        triple_t,
        t_crit,
    ) {
        return Ok(EosCgVuFlashResult {
            branch: "two_phase".to_string(),
            phase_type: "two_phase".to_string(),
            temperature: kelvins(candidate.temperature),
            pressure: pascals(candidate.pressure_bar * 1.0e5),
            gas_fraction: candidate.vapor_fraction,
            warnings,
        });
    }

    Err(AzothError::SolverNotConverged {
        iterations: MAX_ROOT_ITERATIONS as u32,
        residual: f64::NAN,
        tolerance: TOLERANCE,
    })
}
