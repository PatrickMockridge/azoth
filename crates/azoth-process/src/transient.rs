//! Gas tank discharging through a control valve: the first transient process step.
//!
//! The tank carries total moles, internal energy and wall temperature in a cylinder of
//! configured diameter and length. Its inventory is sized to that volume before the first
//! step. The valve uses the default NeqSim gas sizing formula. One gas phase is supported.

use azoth_core::units::{kelvins, pascals};
use azoth_core::{AzothError, Result};
use azoth_eos::cubic::Cubic;
use azoth_eos::databank;
use azoth_eos::entropy_state::{flashed_state, molar_mass_of};
use azoth_eos::heat_capacity::phase_capacity;
use azoth_eos::results::Phase;
use serde::Serialize;

use crate::models::vu_flash_route::vu_at;

const N9: f64 = 24.6;
const XT: f64 = 0.137;
const T_STD: f64 = 273.15;
const P_STD_KPA: f64 = 101.325;

#[derive(Debug, Clone)]
struct GasState {
    pressure: f64,
    temperature: f64,
    density: f64,
    molar_volume: f64,
    molar_enthalpy: f64,
    molar_mass: f64,
    compressibility: f64,
    heat_capacity_ratio: f64,
}

/// Tank geometry and initial contents.
#[derive(Debug, Clone)]
pub struct Tank {
    /// Components.
    pub components: Vec<String>,
    /// Initial mole fractions.
    pub composition: Vec<f64>,
    /// Initial temperature, K.
    pub temperature: f64,
    /// Initial pressure, Pa.
    pub pressure: f64,
    /// Cylinder diameter, m.
    pub diameter: f64,
    /// Cylinder length, m.
    pub length: f64,
}

/// A lumped tank wall.
#[derive(Debug, Clone)]
pub struct Wall {
    /// Steel mass, kg. Zero disables heat transfer.
    pub mass: f64,
    /// Wetted area, m2.
    pub area: f64,
    /// Steel specific heat, J/(kg K).
    pub specific_heat: f64,
    /// Wall-to-fluid coefficient, W/(m2 K).
    pub heat_transfer: f64,
    /// Initial wall temperature, K. Absent means the fluid's.
    pub temperature: Option<f64>,
}

/// A valve with its effective `Kv`.
#[derive(Debug, Clone)]
pub struct Valve {
    /// Effective `Kv`, m3/h/bar^0.5.
    pub kv: f64,
    /// Downstream pressure, Pa.
    pub downstream_pressure: f64,
}

/// One recorded state.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Point {
    /// Time, s.
    pub time: f64,
    /// Pressure, Pa.
    pub pressure: f64,
    /// Temperature, K.
    pub temperature: f64,
    /// Wall temperature, K.
    pub wall_temperature: f64,
    /// Inventory, mol.
    pub inventory: f64,
    /// Published outlet flow, mol/s.
    pub outlet_flow: f64,
}

/// The trajectory.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultSet {
    /// Accepted states, starting with the initial one.
    pub points: Vec<Point>,
    /// Final vessel volume, m3.
    pub volume: f64,
}

/// Run a gas tank discharging through a valve.
///
/// # Errors
/// Invalid inputs, an unresolved component, or a flash with more than one gas phase.
pub fn tank_valve_discharge(
    tank: &Tank,
    wall: &Wall,
    valve: &Valve,
    time_step: f64,
    duration: f64,
) -> Result<ResultSet> {
    if time_step <= 0.0 || duration < 0.0 || tank.diameter <= 0.0 || tank.length <= 0.0 {
        return Err(AzothError::invalid_input(
            "time_step",
            "step, diameter and length must be positive and duration non-negative",
        ));
    }
    let volume = std::f64::consts::PI / 4.0 * tank.diameter * tank.diameter * tank.length;
    let names: Vec<&str> = tank.components.iter().map(String::as_str).collect();
    let (mixture, ideal) = databank::mixture_of(&names, Cubic::Pr, None)?;
    azoth_eos::phase_boundary::check_composition(&tank.composition, mixture.len(), "composition")?;

    let state = props(
        &mixture,
        &ideal,
        &tank.composition,
        tank.pressure,
        tank.temperature,
    )?;
    let inventory0 = volume / state.molar_volume;
    let mut amounts: Vec<f64> = tank
        .composition
        .iter()
        .map(|fraction| fraction * inventory0)
        .collect();
    let mut energy = inventory0 * (state.molar_enthalpy - state.pressure * state.molar_volume);
    let mut state = state;
    let mut wall_t = wall.temperature.unwrap_or(tank.temperature);
    let mut pending = valve_flow(&state, valve);
    let mut time = 0.0;
    let mut points = vec![point(time, &state, wall_t, inventory0, pending)];
    let mut stopped_duration = true;

    while time < duration && pending > 0.0 {
        let dt = time_step.min(duration - time);
        let total: f64 = amounts.iter().sum();
        let z: Vec<f64> = amounts.iter().map(|amount| amount / total).collect();
        let q_wall = if wall.mass > 0.0 {
            wall.heat_transfer * wall.area * (wall_t - state.temperature)
        } else {
            0.0
        };
        if wall.mass > 0.0 {
            wall_t -= q_wall * dt / (wall.specific_heat * wall.mass);
        }
        energy += (-pending * state.molar_enthalpy + q_wall) * dt;
        for (amount, fraction) in amounts.iter_mut().zip(&z) {
            *amount -= fraction * pending * dt;
        }
        let total: f64 = amounts.iter().sum();
        if total <= 0.0 {
            stopped_duration = false;
            break;
        }
        let z: Vec<f64> = amounts.iter().map(|amount| amount / total).collect();
        let outcome = vu_at(
            &mixture,
            &ideal,
            state.pressure,
            volume / total,
            energy / total,
            &z,
        )?;
        if outcome.phase == Phase::TwoPhase || outcome.phase == Phase::AllLiquid {
            return Err(AzothError::invalid_input(
                "state",
                "phase change is outside this first transient step",
            ));
        }
        state = props(&mixture, &ideal, &z, outcome.pressure, outcome.temperature)?;
        time += dt;
        pending = valve_flow(&state, valve);
        points.push(point(time, &state, wall_t, total, pending));
        if pending == 0.0 {
            stopped_duration = false;
        }
    }
    let _ = stopped_duration;
    Ok(ResultSet { points, volume })
}

fn point(time: f64, state: &GasState, wall: f64, inventory: f64, flow: f64) -> Point {
    Point {
        time,
        pressure: state.pressure,
        temperature: state.temperature,
        wall_temperature: wall,
        inventory,
        outlet_flow: flow,
    }
}

fn valve_flow(state: &GasState, valve: &Valve) -> f64 {
    let p1 = state.pressure / 1.0e5;
    let p2 = valve.downstream_pressure / 1.0e5;
    if valve.kv <= 0.0 || p1 <= p2 || p1 <= 0.0 {
        return 0.0;
    }
    let p1_kpa = p1 * 100.0;
    let x = (p1 - p2) * 100.0 / p1_kpa;
    let gamma = state.heat_capacity_ratio / 1.40;
    let y = (1.0 - x / (3.0 * gamma * XT)).max(2.0 / 3.0);
    let denominator =
        (state.molar_mass * 1000.0 * state.temperature * state.compressibility / x).sqrt();
    let standard = valve.kv * N9 * p1_kpa * y / denominator;
    let actual =
        standard * (P_STD_KPA / p1_kpa) * (state.temperature / T_STD) * state.compressibility
            / 3600.0;
    actual * state.density / state.molar_mass
}

fn props(
    mixture: &azoth_eos::mixture::Mixture,
    ideal: &azoth_eos::molar_enthalpy_entropy::IdealGasModel,
    z: &[f64],
    pressure: f64,
    temperature: f64,
) -> Result<GasState> {
    let molar_mass = molar_mass_of(mixture, z)?;
    let mut evaluations = 0;
    let state = flashed_state(
        mixture,
        ideal,
        z,
        molar_mass,
        pressure,
        temperature,
        &mut evaluations,
    )
    .map_err(|error| AzothError::invalid_input("state", error.to_string()))?;
    let p = pascals(pressure);
    let t = kelvins(temperature);
    let reduced = mixture.reduced_parameters(t, p)?;
    let raw_volume = molar_mass / state.density;
    let compressibility =
        pressure * molar_mass / (state.density * azoth_eos::MOLAR_GAS_CONSTANT * temperature);
    let corrected = raw_volume - mixture.volume_shift(z);
    let capacity = phase_capacity(mixture, ideal, &reduced, t, p, z, compressibility)?;
    let volume = compressibility * azoth_eos::MOLAR_GAS_CONSTANT * temperature / pressure;
    let heat_capacity_ratio = -(capacity.cp / capacity.cv) * (volume / pressure) * capacity.d_p_d_v;
    Ok(GasState {
        pressure,
        temperature,
        density: molar_mass / corrected,
        molar_volume: raw_volume,
        molar_enthalpy: state.molar_enthalpy,
        molar_mass,
        compressibility,
        heat_capacity_ratio,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case() -> (Tank, Wall, Valve) {
        (
            Tank {
                components: vec!["methane".to_string()],
                composition: vec![1.0],
                temperature: 300.0,
                pressure: 5.0e6,
                diameter: 2.0,
                length: 5.0,
            },
            Wall {
                mass: 0.0,
                area: 0.0,
                specific_heat: 470.0,
                heat_transfer: 0.0,
                temperature: None,
            },
            Valve {
                kv: 0.01,
                downstream_pressure: 1.0e5,
            },
        )
    }

    #[test]
    fn pinned_tank_capture() {
        let (tank, wall, valve) = case();
        let result = tank_valve_discharge(&tank, &wall, &valve, 5.0, 5.0).unwrap();
        println!(
            "V={} N0={} P1={} T1={} N1={}",
            result.volume,
            result.points[0].inventory,
            result.points[1].pressure / 1e5,
            result.points[1].temperature,
            result.points[1].inventory
        );
        assert!((result.volume - 15.707963267949465).abs() < 1e-9);
        assert!((result.points[0].inventory - 34914.06531).abs() < 0.01);
        assert!((result.points[1].inventory - 34913.31045).abs() < 0.01);
        assert!((result.points[1].pressure / 1e5 - 49.998551).abs() < 1e-4);
    }
}
