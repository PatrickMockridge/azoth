//! `process.lng_heat_exchanger` - the brazed aluminium LNG exchanger's run path.
//!
//! Spec: `specs/models/process/lng_heat_exchanger.toml`. NeqSim's `LNGHeatExchanger.run`
//! calls the parent `MultiStreamHeatExchanger2.run` for the outlet temperatures and then
//! `computeRigorousZoneData` for the zone-by-zone pass. This module reproduces both: the
//! one- and two-unknown outlet solves, the boundary flashes, the composite curves and the
//! per-zone MITA, UA, exergy, freeze-out flag and thermal gradient, adaptive refinement,
//! the Manglik-Bergles j/f and Lockhart-Martinelli drop, `sizeCore`, the cool-down transient
//! and `assessMercuryRisk`.
//!
//! **The class works in Celsius, bara and kW.** Internally this kernel keeps the same units
//! so the literals (-56.6 C, 0.01 bara, 1e-3 kW) are the class's own; the model converts to
//! SI at its boundary.
//!
//! **Two deliberate determinisms replace the parent's randomness.** `resetOfExtremesAndStalls`
//! restarts from `ThreadLocalRandom` temperatures; this kernel restarts from the midpoint of
//! the same bounds, and where the parent would keep drawing random starts it stops and
//! reports the best energy-balanced state (`FALLBACK`). The captured scenarios converge on
//! the deterministic passes, so the random path is never entered.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, Warning};
use azoth_eos::molar_enthalpy_entropy::{IdealGasModel, molar_enthalpy_entropy};
use azoth_eos::results::Phase;
use azoth_eos::{Cubic, Mixture, RootSide, databank, pt_flash, viscosity};

/// The parent's solver tolerance, in kW for the energy residual and C for the pinch.
pub const SOLVER_TOLERANCE: f64 = 1.0e-3;
/// The parent's iteration cap.
pub const MAX_ITERATIONS: usize = 1000;
/// The parent's finite-difference step, in C.
const JACOBIAN_DELTA: f64 = 1.0e-4;
/// The class's zone pressure floor, in bara.
const PRESSURE_FLOOR_BARA: f64 = 0.01;
/// `CO2_FREEZE_TEMP_C`.
pub const CO2_FREEZE_TEMPERATURE_C: f64 = -56.6;
/// `MERCURY_SAFE_LIMIT_PPB`.
pub const MERCURY_SAFE_LIMIT_PPB: f64 = 10.0;
/// The parent's initial outlet guess offset from the inlet, in C.
const INITIAL_GUESS_OFFSET_C: f64 = 5.0;
/// The two-unknown guard: a demanded approach cannot exceed the inlet span by more than this.
const FEASIBILITY_MARGIN: f64 = 1.0e-3;
/// NeqSim's gas constant, `8.3144621`, as the density's volume and shift both use it.
const CLASS_GAS_CONSTANT: f64 = 8.3144621;
/// The EOS's gas constant, which the databank's volume shifts were computed with.
const MOLAR_GAS_CONSTANT: f64 = 8.31446261815324;
/// The number of segments the parent's energy-manifold scan samples.
const SCAN_SEGMENTS: usize = 32;
/// The parent's bisection and golden-section caps.
const SEARCH_ITERATIONS: usize = 80;
/// The parent's thermal-stress core aspect ratio, L:W:H.
const CORE_ASPECT_RATIO: f64 = 6.0;
/// The class's sizing heat-transfer coefficient, W/(m2 K).
const SIZING_HEAT_TRANSFER_COEFFICIENT: f64 = 400.0;
/// The class's aluminium density, kg/m3.
const ALUMINIUM_DENSITY: f64 = 2730.0;
/// The class's metal fraction.
const CORE_METAL_FRACTION: f64 = 0.30;
/// The class's aluminium heat capacity, kJ/(kg K).
const ALUMINIUM_HEAT_CAPACITY: f64 = 0.9;

/// The fin geometry a stream carries.
#[derive(Debug, Clone, PartialEq)]
pub struct FinGeometry {
    /// `finHeight`, m.
    pub fin_height: f64,
    /// `finThickness`, m.
    pub fin_thickness: f64,
    /// `finPitch`, m.
    pub fin_pitch: f64,
    /// `stripLength`, m.
    pub strip_length: f64,
    /// `plateThickness`, m.
    pub plate_thickness: f64,
    /// `finConductivity`, W/(m K); nothing in this id reads it.
    pub fin_conductivity: f64,
    /// `type`; nothing in this id reads it.
    pub fin_type: String,
}

impl Default for FinGeometry {
    fn default() -> Self {
        Self {
            fin_height: 0.006,
            fin_thickness: 0.0003,
            fin_pitch: 0.0016,
            strip_length: 0.003,
            plate_thickness: 0.0016,
            fin_conductivity: 170.0,
            fin_type: "offset-strip".to_string(),
        }
    }
}

impl FinGeometry {
    /// `getHydraulicDiameter()`, m.
    #[must_use]
    pub fn hydraulic_diameter(&self) -> f64 {
        let s = self.fin_pitch - self.fin_thickness;
        let h = self.fin_height - self.fin_thickness;
        4.0 * s * h * self.strip_length
            / (2.0
                * (s * self.strip_length
                    + h * self.strip_length
                    + self.fin_thickness * h * s / self.strip_length)
                + self.fin_thickness * s)
    }

    /// `getSigma()`, the free-flow area per unit frontal area.
    #[must_use]
    pub fn sigma(&self) -> f64 {
        let s = self.fin_pitch - self.fin_thickness;
        let h = self.fin_height - self.fin_thickness;
        s * h / (self.fin_pitch * (self.fin_height + self.plate_thickness))
    }

    /// `getBeta()`, the surface area per core volume, 1/m.
    #[must_use]
    pub fn beta(&self) -> f64 {
        4.0 * self.sigma() / self.hydraulic_diameter()
    }
}

/// The core's configured or sized geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreGeometry {
    /// `length`, m.
    pub length: f64,
    /// `width`, m.
    pub width: f64,
    /// `height`, m.
    pub height: f64,
    /// `numberOfLayers`.
    pub number_of_layers: u32,
    /// `weight`, kg.
    pub weight: f64,
}

impl Default for CoreGeometry {
    fn default() -> Self {
        Self {
            length: 0.0,
            width: 0.0,
            height: 0.0,
            number_of_layers: 10,
            weight: 0.0,
        }
    }
}

impl CoreGeometry {
    /// `getVolume()`, m3.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.length * self.width * self.height
    }
}

/// One inlet stream, as the class's `Stream` carries it.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamInput {
    /// The inlet temperature, K.
    pub inlet_t: ThermodynamicTemperature,
    /// The inlet pressure, Pa.
    pub inlet_p: Pressure,
    /// The mass flow, kg/s.
    pub mass_flow: f64,
    /// The explicit hot/cold type; absent lets the class's mean-temperature rule decide.
    pub is_hot: Option<bool>,
    /// The zone pressure drop, Pa.
    pub pressure_drop: f64,
    /// A pinned outlet temperature, K; absent is an unknown the solve determines.
    pub outlet_t: Option<ThermodynamicTemperature>,
    /// The fin geometry; absent is the class's no-fin stream.
    pub fin: Option<FinGeometry>,
}

/// The cool-down call's four arguments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cooldown {
    /// `targetTempC`, K.
    pub target_t: ThermodynamicTemperature,
    /// `ambientTempC`, K.
    pub ambient_t: ThermodynamicTemperature,
    /// `timeSteps`.
    pub steps: usize,
    /// `totalTimeHours`, h.
    pub total_hours: f64,
}

/// The exchanger's settings, with the class's defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The cubic.
    pub eos: Cubic,
    /// `numberOfZones`.
    pub number_of_zones: usize,
    /// `approachTemperature`, K.
    pub temperature_approach: f64,
    /// `referenceTemperatureK`, K.
    pub reference_temperature: f64,
    /// `adaptiveRefinement`.
    pub adaptive_refinement: bool,
    /// `maxAdaptiveZones`.
    pub max_adaptive_zones: usize,
    /// `adaptiveThresholdFactor`.
    pub adaptive_threshold_factor: f64,
    /// `reuseZoneFlashState`; warm starts never change the arithmetic, so it is not read.
    pub reuse_zone_flash_state: bool,
    /// `flowMaldistributionFactor`.
    pub flow_maldistribution_factor: f64,
    /// `maxAllowableThermalGradient`, K/m.
    pub max_allowable_thermal_gradient: f64,
    /// The configured core geometry.
    pub core: CoreGeometry,
    /// `coreThermalMassKJK`, J/K.
    pub core_thermal_mass: f64,
    /// `exchangerType`.
    pub exchanger_type: String,
    /// Whether to call `sizeCore`.
    pub size_core: bool,
    /// The cool-down call, when given.
    pub cooldown: Option<Cooldown>,
    /// `assessMercuryRisk`'s argument, when given.
    pub mercury_ppb: Option<f64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            eos: Cubic::Srk,
            number_of_zones: 20,
            temperature_approach: INITIAL_GUESS_OFFSET_C,
            reference_temperature: 288.15,
            adaptive_refinement: false,
            max_adaptive_zones: 100,
            adaptive_threshold_factor: 2.0,
            reuse_zone_flash_state: true,
            flow_maldistribution_factor: 1.0,
            max_allowable_thermal_gradient: 5.0,
            core: CoreGeometry::default(),
            core_thermal_mass: 0.0,
            exchanger_type: "BAHX".to_string(),
            size_core: false,
            cooldown: None,
            mercury_ppb: None,
        }
    }
}

/// One inlet stream's solved row.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamOutcome {
    /// The class's classification.
    pub is_hot: bool,
    /// The inlet temperature, C.
    pub inlet_t_c: f64,
    /// The outlet temperature, C.
    pub outlet_t_c: f64,
    /// The inlet pressure, bara.
    pub inlet_p_bara: f64,
    /// `(h_out - h_in) * massFlow`, kW.
    pub load_kw: f64,
    /// `getComputedStreamDP`, bar.
    pub computed_dp_bar: f64,
    /// `getStreamJFactor`, the zone average.
    pub j_factor: f64,
    /// `getStreamFFactor`, the zone average.
    pub f_factor: f64,
    /// `(dh, sigma, beta)` when the stream carries fin geometry.
    pub fin: Option<(f64, f64, f64)>,
}

/// One cool-down step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientPoint {
    /// `timeHours`.
    pub time_hours: f64,
    /// `metalTempC`.
    pub metal_temperature_c: f64,
    /// `fluidOutTempC`.
    pub fluid_outlet_temperature_c: f64,
    /// `dutyKW`.
    pub duty_kw: f64,
}

/// The run's whole answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// `SolverStatus`'s name.
    pub solver_status: String,
    /// `getSolverMessage`.
    pub solver_message: String,
    /// `getDuty`, W.
    pub duty_w: f64,
    /// `energyDiff`, kW.
    pub energy_residual_kw: f64,
    /// `pinch`, C.
    pub pinch_c: f64,
    /// `getMaximumFeasibleApproach`, C; absent below two unknowns.
    pub maximum_feasible_approach_c: Option<f64>,
    /// `getUA`, W/K.
    pub ua_w_per_k: f64,
    /// `outletTemps`, C.
    pub outlet_t_c: Vec<f64>,
    /// The stream rows.
    pub streams: Vec<StreamOutcome>,
    /// `uaPerZone`, W/K.
    pub ua_per_zone: Vec<f64>,
    /// `mitaPerZone`, C.
    pub mita_per_zone: Vec<f64>,
    /// `exergyDestructionPerZone`, kW.
    pub exergy_per_zone: Vec<f64>,
    /// `thermalGradientPerZone`, C/m.
    pub gradient_per_zone: Vec<f64>,
    /// `freezeOutRiskPerZone`.
    pub freeze_risk: Vec<bool>,
    /// `getMITA`, C.
    pub mita_c: f64,
    /// `getMITAZoneIndex`.
    pub mita_zone_index: i64,
    /// `getTotalExergyDestruction`, kW.
    pub total_exergy_kw: f64,
    /// `getSecondLawEfficiency`.
    pub second_law_efficiency: f64,
    /// `hasThermalStressWarning`.
    pub stress_warning: bool,
    /// `getZoneTempProfileHotC`.
    pub zone_hot_c: Vec<f64>,
    /// `getZoneTempProfileColdC`.
    pub zone_cold_c: Vec<f64>,
    /// `getHotCompositeCurve`'s (load kW, temperature C) points.
    pub hot_curve: Vec<(f64, f64)>,
    /// `getColdCompositeCurve`'s points.
    pub cold_curve: Vec<(f64, f64)>,
    /// The configured or sized core.
    pub core: CoreGeometry,
    /// `getCoreThermalMass`, J/K.
    pub core_thermal_mass: f64,
    /// `getTransientResults`.
    pub transient: Vec<TransientPoint>,
    /// `isMercuryRiskPresent`.
    pub mercury_risk_present: bool,
    /// `getMercuryRiskMessage`.
    pub mercury_risk_message: String,
    /// `getExchangerType`.
    pub exchanger_type: String,
    /// Caveats; the class carries none, so this is empty.
    pub warnings: Vec<Warning>,
}

/// The request the model hands the kernel.
pub struct Request<'a> {
    /// The union component slate.
    pub components: &'a [String],
    /// Each stream's composition on the slate.
    pub stream_z: &'a [Vec<f64>],
    /// The stream rows.
    pub streams: &'a [StreamInput],
    /// The settings.
    pub settings: &'a Settings,
}

/// The solved state of one stream at a temperature.
struct State {
    h_kj_kg: f64,
    s_kj_kg_k: f64,
    density_kg_m3: f64,
    vapour_fraction: f64,
    viscosity_pa_s: f64,
}

/// The mixture's molar mass for a composition on its slate, kg/mol.
fn molar_mass(mixture: &Mixture, composition: &[f64]) -> Result<f64> {
    let mut total = 0.0;
    for (component, fraction) in mixture.components().iter().zip(composition) {
        let mass = component.molar_mass.ok_or_else(|| {
            AzothError::property_unavailable(
                "an LNG exchanger's fluid",
                "molar mass",
                "the databank has no molar mass for one of the stream's components",
            )
        })?;
        total += fraction * mass;
    }
    Ok(total)
}

/// The cubic's volume-shift parameter for a component, m3/mol.
fn shift(cubic: Cubic, component: &azoth_eos::Component) -> f64 {
    match cubic {
        Cubic::Pr => component.volume_shift,
        Cubic::Srk => component.volume_shift_srk,
        // Unreachable: the model admits only PR and SRK.
        Cubic::Rk | Cubic::Tst => 0.0,
    }
}

/// The corrected molar volume of one phase, m3/mol: `ZRT/P - sum x_i c_i`.
fn corrected_volume(
    mixture: &Mixture,
    composition: &[f64],
    z_factor: f64,
    cubic: Cubic,
    t: f64,
    p: f64,
) -> f64 {
    let volume = z_factor * CLASS_GAS_CONSTANT * t / p;
    let translation: f64 = composition
        .iter()
        .zip(mixture.components())
        .map(|(fraction, component)| {
            fraction * shift(cubic, component) * (CLASS_GAS_CONSTANT / MOLAR_GAS_CONSTANT)
        })
        .sum();
    volume - translation
}

/// The feed's own cubic root in a single-phase state.
fn feed_root(mixture: &Mixture, t: f64, p: f64, z: &[f64], phase: Phase) -> Result<f64> {
    let side = if phase == Phase::AllLiquid {
        RootSide::Liquid
    } else {
        RootSide::Vapour
    };
    let reduced = mixture.reduced_parameters(kelvins(t), pascals(p))?;
    Ok(mixture.phase_state(&reduced, z, side)?.z)
}

/// One zone state. The class's `getEnthalpy`, `getEntropy`, `getDensity`, the gas beta and
/// phase 0's `getViscosity`, from one flash.
fn state_at(
    mixture: &Mixture,
    ideal_gas: &IdealGasModel,
    cubic: Cubic,
    t_c: f64,
    p_bara: f64,
    z: &[f64],
) -> Result<State> {
    let t = t_c + 273.15;
    let p = p_bara * 1.0e5;
    let flash = pt_flash(mixture, kelvins(t), pascals(p), z)?;
    let molar = molar_mass(mixture, z)?;
    let (h, s, density, vapour_fraction, phase_zero) = match flash.phase {
        Phase::TwoPhase => {
            let liquid = molar_enthalpy_entropy(
                mixture,
                ideal_gas,
                kelvins(t),
                pascals(p),
                &flash.x,
                flash.z_liquid,
            )?;
            let vapour = molar_enthalpy_entropy(
                mixture,
                ideal_gas,
                kelvins(t),
                pascals(p),
                &flash.y,
                flash.z_vapour,
            )?;
            let beta = flash.vapour_fraction.unwrap_or(0.0);
            let liquid_v = corrected_volume(mixture, &flash.x, flash.z_liquid, cubic, t, p);
            let vapour_v = corrected_volume(mixture, &flash.y, flash.z_vapour, cubic, t, p);
            let volume = beta * vapour_v + (1.0 - beta) * liquid_v;
            (
                beta * vapour.h.value + (1.0 - beta) * liquid.h.value,
                beta * vapour.s.value + (1.0 - beta) * liquid.s.value,
                molar / volume,
                beta,
                flash.y.as_slice(),
            )
        }
        _ => {
            let root = feed_root(mixture, t, p, z, flash.phase)?;
            let state =
                molar_enthalpy_entropy(mixture, ideal_gas, kelvins(t), pascals(p), z, root)?;
            let volume = corrected_volume(mixture, z, root, cubic, t, p);
            let vapour_fraction = if flash.phase == Phase::AllVapour {
                1.0
            } else {
                0.0
            };
            (
                state.h.value,
                state.s.value,
                molar / volume,
                vapour_fraction,
                z,
            )
        }
    };
    let phase_viscosity = viscosity::viscosity(mixture, kelvins(t), pascals(p), phase_zero)?
        .mu
        .value;
    Ok(State {
        h_kj_kg: h / 1000.0 / molar,
        s_kj_kg_k: s / 1000.0 / molar,
        density_kg_m3: density,
        vapour_fraction,
        viscosity_pa_s: phase_viscosity,
    })
}

/// The smallest approach and the curves it was taken on: the compressed common loads, and
/// both curves' temperatures there.
type PinchProfile = (f64, Vec<f64>, Vec<f64>, Vec<f64>);

/// The outlet solve's working state: the class's `energyDiff`, `pinch` and their inputs.
struct Solver<'a> {
    mixtures: Vec<Mixture>,
    ideal_gas: Vec<IdealGasModel>,
    cubic: Cubic,
    z: Vec<Vec<f64>>,
    streams: &'a [StreamInput],
    is_hot: Vec<bool>,
    inlet_t_c: Vec<f64>,
    inlet_p_bara: Vec<f64>,
    mass_flow: Vec<f64>,
    outlet_t_c: Vec<f64>,
    loads: Vec<f64>,
    hot_load: f64,
    cold_load: f64,
    approach: f64,
    /// Whether a fixed outlet limits the attainable approach.
    fixed_outlet_limits_approach: bool,
    maximum_feasible_approach: Option<f64>,
}

impl<'a> Solver<'a> {
    /// The overall molar enthalpy at a state, kJ/kg the way the class reads it.
    fn enthalpy(&self, index: usize, t_c: f64) -> Result<f64> {
        let state = state_at(
            &self.mixtures[index],
            &self.ideal_gas[index],
            self.cubic,
            t_c,
            self.inlet_p_bara[index],
            &self.z[index],
        )?;
        Ok(state.h_kj_kg)
    }

    /// `energyDiff`: the summed stream loads at the current outlets, kW.
    fn energy_diff(&mut self) -> Result<f64> {
        self.hot_load = 0.0;
        self.cold_load = 0.0;
        for index in 0..self.streams.len() {
            let h_in = self.enthalpy(index, self.inlet_t_c[index])?;
            let h_out = self.enthalpy(index, self.outlet_t_c[index])?;
            let load = (h_out - h_in) * self.mass_flow[index];
            self.loads[index] = load;
            if self.is_hot[index] {
                self.hot_load += load;
            } else {
                self.cold_load += load;
            }
        }
        Ok(self.hot_load + self.cold_load)
    }

    /// `restartBounds(index)`, C.
    fn restart_bounds(&self, index: usize) -> (f64, f64) {
        let coldest_cold = self
            .inlet_t_c
            .iter()
            .zip(&self.is_hot)
            .filter(|(_, hot)| !**hot)
            .map(|(t, _)| *t)
            .fold(f64::INFINITY, f64::min);
        let hottest_hot = self
            .inlet_t_c
            .iter()
            .zip(&self.is_hot)
            .filter(|(_, hot)| **hot)
            .map(|(t, _)| *t)
            .fold(f64::NEG_INFINITY, f64::max);
        if self.is_hot[index] {
            (coldest_cold + self.approach, self.inlet_t_c[index])
        } else {
            (self.inlet_t_c[index], hottest_hot - self.approach)
        }
    }

    /// The inset bounds the class bisects within.
    fn inset_bounds(&self, index: usize) -> Option<(f64, f64)> {
        let (lower, upper) = self.restart_bounds(index);
        let span = upper - lower;
        if !span.is_finite() {
            return None;
        }
        let inset = (1.0e-6_f64).max(span * 1.0e-8);
        let lower = lower + inset;
        let upper = upper - inset;
        (lower < upper).then_some((lower, upper))
    }

    /// One side's linear composite curve: (cumulative load kW, temperature C).
    fn composite_curve(&mut self, hot_side: bool) -> Result<Vec<(f64, f64)>> {
        let mut temperatures: Vec<f64> = Vec::new();
        for index in 0..self.streams.len() {
            if self.is_hot[index] == hot_side {
                temperatures.push(self.inlet_t_c[index]);
                temperatures.push(self.outlet_t_c[index]);
            }
        }
        temperatures.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        temperatures.dedup_by(|a, b| (*a - *b).abs() < f64::EPSILON);

        let mut minimum = f64::INFINITY;
        for index in 0..self.streams.len() {
            if self.is_hot[index] == hot_side {
                let candidate = if hot_side {
                    self.outlet_t_c[index]
                } else {
                    self.inlet_t_c[index]
                };
                minimum = minimum.min(candidate);
            }
        }
        if !minimum.is_finite() && !temperatures.is_empty() {
            minimum = temperatures[0];
        }

        let mut curve = vec![(0.0, minimum)];
        let mut cumulative = 0.0;
        for pair in temperatures.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let mut interval = 0.0;
            for index in 0..self.streams.len() {
                if self.is_hot[index] != hot_side {
                    continue;
                }
                let inlet = self.inlet_t_c[index];
                let outlet = self.outlet_t_c[index];
                let low = inlet.min(outlet);
                let high = inlet.max(outlet);
                if start >= low && end <= high {
                    let full = (inlet - outlet).abs();
                    if full >= 1.0e-8 {
                        let factor = (end - start).abs() / full;
                        interval += self.loads[index].abs() * factor;
                    }
                }
            }
            cumulative += interval;
            curve.push((cumulative, end));
        }
        Ok(curve)
    }

    /// The temperature a curve reaches at a load, interpolated between its neighbours.
    fn interpolate(curve: &[(f64, f64)], load: f64) -> f64 {
        let below: Vec<&(f64, f64)> = curve.iter().filter(|(l, _)| *l < load).collect();
        let above: Vec<&(f64, f64)> = curve.iter().filter(|(l, _)| *l > load).collect();
        if let Some(first) = above.first() {
            if below.is_empty() {
                return first.1;
            }
        }
        let (Some(low), Some(high)) = (below.last(), above.first()) else {
            return below.last().map_or(0.0, |point| point.1);
        };
        let span = high.0 - low.0;
        if span.abs() < f64::EPSILON {
            return low.1;
        }
        low.1 + (high.1 - low.1) * (load - low.0).abs() / span.abs()
    }

    /// `pinch()` and the arrays it builds: the compressed common loads and both curves'
    /// temperatures there.
    fn pinch_details(&mut self) -> Result<PinchProfile> {
        self.energy_diff()?;
        let hot = self.composite_curve(true)?;
        let cold = self.composite_curve(false)?;

        let mut loads: Vec<f64> = hot.iter().chain(&cold).map(|(load, _)| *load).collect();
        loads.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        loads.dedup();
        let mut compressed = Vec::with_capacity(loads.len());
        for load in loads {
            if compressed
                .last()
                .is_none_or(|previous: &f64| (load - *previous).abs() > 1.0e-3)
            {
                compressed.push(load);
            }
        }

        let exact = |curve: &[(f64, f64)], load: f64| -> Option<f64> {
            curve
                .iter()
                .find(|(value, _)| (value - load).abs() < 1.0e-3)
                .map(|(_, temperature)| *temperature)
        };
        let hot_temperatures: Vec<f64> = compressed
            .iter()
            .map(|load| exact(&hot, *load).unwrap_or_else(|| Self::interpolate(&hot, *load)))
            .collect();
        let cold_temperatures: Vec<f64> = compressed
            .iter()
            .map(|load| exact(&cold, *load).unwrap_or_else(|| Self::interpolate(&cold, *load)))
            .collect();
        let minimum = hot_temperatures
            .iter()
            .zip(&cold_temperatures)
            .map(|(hot, cold)| hot - cold)
            .fold(f64::INFINITY, f64::min);
        Ok((minimum, compressed, hot_temperatures, cold_temperatures))
    }

    /// `pinch()`: the smallest hot-minus-cold composite temperature difference, C.
    fn pinch(&mut self) -> Result<f64> {
        Ok(self.pinch_details()?.0)
    }

    /// `balanceEnergyForIndex`: bisect one outlet onto the energy balance at the others.
    fn balance_energy_for_index(&mut self, index: usize) -> Result<bool> {
        let original = self.outlet_t_c[index];
        let Some((lower, upper)) = self.inset_bounds(index) else {
            return Ok(false);
        };
        self.outlet_t_c[index] = lower;
        let mut lower_residual = self.energy_diff()?;
        if lower_residual.abs() < SOLVER_TOLERANCE {
            return Ok(true);
        }
        self.outlet_t_c[index] = upper;
        let upper_residual = self.energy_diff()?;
        if upper_residual.abs() < SOLVER_TOLERANCE {
            return Ok(true);
        }
        if !lower_residual.is_finite()
            || !upper_residual.is_finite()
            || !opposite_signs(lower_residual, upper_residual)
        {
            self.outlet_t_c[index] = original;
            return Ok(false);
        }
        for _ in 0..SEARCH_ITERATIONS {
            let midpoint = 0.5 * (lower + upper);
            self.outlet_t_c[index] = midpoint;
            let residual = self.energy_diff()?;
            if !residual.is_finite() {
                self.outlet_t_c[index] = original;
                return Ok(false);
            }
            if residual.abs() < SOLVER_TOLERANCE {
                return Ok(true);
            }
            if opposite_signs(lower_residual, residual) {
                // The bracket narrows; no clamp is involved, the bound is the previous trial.
            } else {
                lower_residual = residual;
            }
        }
        self.outlet_t_c[index] = original;
        Ok(false)
    }

    /// The energy and pinch residuals of the two-unknown problem.
    fn residuals_two(&mut self) -> Result<(f64, f64)> {
        let energy = self.energy_diff()?;
        let pinch = self.pinch()? - self.approach;
        Ok((energy, pinch))
    }

    /// `residualsConverged`.
    fn converged(residuals: &[f64]) -> bool {
        residuals
            .iter()
            .all(|residual| residual.is_finite() && residual.abs() < SOLVER_TOLERANCE)
    }

    /// `solveTwoUnknownsOnEnergyManifold`'s scan, one ordering.
    fn scan_energy_manifold(&mut self, outer: usize, inner: usize) -> Result<bool> {
        let Some((lower, upper)) = self.inset_bounds(outer) else {
            return Ok(false);
        };
        let mut previous_temperature = f64::NAN;
        let mut previous_residual = f64::NAN;
        let mut best: Option<(f64, f64, f64, usize)> = None;
        let mut samples = [0.0; SCAN_SEGMENTS + 1];
        let mut valid = [false; SCAN_SEGMENTS + 1];

        for segment in 0..=SCAN_SEGMENTS {
            let trial = lower + (upper - lower) * segment as f64 / SCAN_SEGMENTS as f64;
            samples[segment] = trial;
            self.outlet_t_c[outer] = trial;
            if !self.balance_energy_for_index(inner)? {
                continue;
            }
            let residual = self.pinch()? - self.approach;
            if !residual.is_finite() {
                continue;
            }
            valid[segment] = true;
            if best.is_none_or(|(_, _, current, _)| residual.abs() < current.abs()) {
                best = Some((
                    self.outlet_t_c[outer],
                    self.outlet_t_c[inner],
                    residual,
                    segment,
                ));
            }
            if residual.abs() < SOLVER_TOLERANCE {
                return Ok(true);
            }
            if previous_residual.is_finite()
                && opposite_signs(previous_residual, residual)
                && self.bisect_pinch(
                    outer,
                    inner,
                    previous_temperature,
                    trial,
                    previous_residual,
                )?
            {
                return Ok(true);
            }
            previous_temperature = trial;
            previous_residual = residual;
        }

        let Some((best_outer, best_inner, _, best_segment)) = best else {
            return Ok(false);
        };
        let mut lower_segment = best_segment;
        while lower_segment > 0 && !valid[lower_segment - 1] {
            lower_segment -= 1;
        }
        lower_segment = lower_segment.saturating_sub(1);
        let mut upper_segment = best_segment;
        while upper_segment < SCAN_SEGMENTS && !valid[upper_segment + 1] {
            upper_segment += 1;
        }
        if upper_segment < SCAN_SEGMENTS {
            upper_segment += 1;
        }
        if lower_segment < upper_segment && valid[lower_segment] && valid[upper_segment] {
            return self.minimize_pinch(
                outer,
                inner,
                samples[lower_segment],
                samples[upper_segment],
            );
        }
        self.outlet_t_c[outer] = best_outer;
        self.outlet_t_c[inner] = best_inner;
        Ok(false)
    }

    /// The pinch root's bisection along the energy manifold.
    fn bisect_pinch(
        &mut self,
        outer: usize,
        inner: usize,
        mut lower: f64,
        mut upper: f64,
        mut lower_residual: f64,
    ) -> Result<bool> {
        for _ in 0..SEARCH_ITERATIONS {
            let midpoint = 0.5 * (lower + upper);
            self.outlet_t_c[outer] = midpoint;
            if !self.balance_energy_for_index(inner)? {
                return Ok(false);
            }
            let residual = self.pinch()? - self.approach;
            if !residual.is_finite() {
                return Ok(false);
            }
            if residual.abs() < SOLVER_TOLERANCE {
                return Ok(true);
            }
            if opposite_signs(lower_residual, residual) {
                upper = midpoint;
            } else {
                lower = midpoint;
                lower_residual = residual;
            }
        }
        Ok(false)
    }

    /// The golden-section refinement of the best bracket.
    fn minimize_pinch(
        &mut self,
        outer: usize,
        inner: usize,
        lower: f64,
        upper: f64,
    ) -> Result<bool> {
        let golden = 0.5 * (5.0_f64.sqrt() - 1.0);
        let evaluate = |solver: &mut Self, value: f64| -> Result<f64> {
            solver.outlet_t_c[outer] = value;
            if !solver.balance_energy_for_index(inner)? {
                return Ok(f64::NAN);
            }
            Ok(solver.pinch()? - solver.approach)
        };

        let mut left = lower;
        let mut right = upper;
        let mut left_interior = right - golden * (right - left);
        let mut right_interior = left + golden * (right - left);
        let left_residual = evaluate(self, left_interior)?;
        let mut left_objective = if left_residual.is_finite() {
            left_residual.abs()
        } else {
            f64::INFINITY
        };
        let mut left_balanced = self.outlet_t_c[inner];
        let right_residual = evaluate(self, right_interior)?;
        let mut right_objective = if right_residual.is_finite() {
            right_residual.abs()
        } else {
            f64::INFINITY
        };
        let mut right_balanced = self.outlet_t_c[inner];

        let mut best_objective = f64::INFINITY;
        let mut best_outer = left_interior;
        let mut best_inner = left_balanced;

        for _ in 0..SEARCH_ITERATIONS {
            if left_objective.is_finite() && left_objective < best_objective {
                best_objective = left_objective;
                best_outer = left_interior;
                best_inner = left_balanced;
            }
            if right_objective.is_finite() && right_objective < best_objective {
                best_objective = right_objective;
                best_outer = right_interior;
                best_inner = right_balanced;
            }
            if best_objective < SOLVER_TOLERANCE {
                self.outlet_t_c[outer] = best_outer;
                self.outlet_t_c[inner] = best_inner;
                return Ok(true);
            }
            if left_objective <= right_objective {
                right = right_interior;
                right_interior = left_interior;
                right_objective = left_objective;
                right_balanced = left_balanced;
                left_interior = right - golden * (right - left);
                let residual = evaluate(self, left_interior)?;
                left_objective = if residual.is_finite() {
                    residual.abs()
                } else {
                    f64::INFINITY
                };
                left_balanced = self.outlet_t_c[inner];
            } else {
                left = left_interior;
                left_interior = right_interior;
                left_objective = right_objective;
                left_balanced = right_balanced;
                right_interior = left + golden * (right - left);
                let residual = evaluate(self, right_interior)?;
                right_objective = if residual.is_finite() {
                    residual.abs()
                } else {
                    f64::INFINITY
                };
                right_balanced = self.outlet_t_c[inner];
            }
        }
        self.outlet_t_c[outer] = best_outer;
        self.outlet_t_c[inner] = best_inner;
        Ok(false)
    }

    /// The parent's safeguarded Newton on the two residuals.
    fn refine_two_unknowns(&mut self, unknowns: &[usize]) -> Result<bool> {
        let (first, second) = (unknowns[0], unknowns[1]);
        for _ in 0..MAX_ITERATIONS {
            let (energy, pinch) = self.residuals_two()?;
            if Self::converged(&[energy, pinch]) {
                return Ok(true);
            }
            let energy_scale = 1.0_f64.max(self.hot_load.abs()).max(self.cold_load.abs());
            let base = [self.outlet_t_c[first], self.outlet_t_c[second]];
            let mut jacobian = [[0.0_f64; 2]; 2];
            let mut failed = false;
            for (column, index) in [first, second].into_iter().enumerate() {
                let (lower, upper) = self.restart_bounds(index);
                let room_below = base[column] - lower;
                let room_above = upper - base[column];
                let perturbation = if room_above >= room_below {
                    JACOBIAN_DELTA.min(0.5 * room_above)
                } else {
                    -JACOBIAN_DELTA.min(0.5 * room_below)
                };
                if !perturbation.is_finite() || perturbation.abs() < 1.0e-12 {
                    failed = true;
                    break;
                }
                self.outlet_t_c[index] = base[column] + perturbation;
                let (perturbed_energy, perturbed_pinch) = self.residuals_two()?;
                jacobian[0][column] = (perturbed_energy - energy) / perturbation;
                jacobian[1][column] = (perturbed_pinch - pinch) / perturbation;
                self.outlet_t_c[index] = base[column];
            }
            if failed {
                return Ok(false);
            }
            let Some(delta) = solve_two_by_two(jacobian, [energy, pinch]) else {
                return Ok(false);
            };

            let current_merit = two_unknown_merit(energy, pinch, energy_scale);
            let largest = delta[0].abs().max(delta[1].abs());
            let mut step_scale = if largest > 25.0 { 25.0 / largest } else { 1.0 };
            let mut step_applied = false;
            for _ in 0..16 {
                let mut changed = false;
                for (position, index) in [first, second].into_iter().enumerate() {
                    let (lower, upper) = self.restart_bounds(index);
                    let candidate =
                        (base[position] - step_scale * delta[position]).clamp(lower, upper); // numerics-ok: the parent clamps the step to its restart bounds
                    changed |= (candidate - base[position]).abs() > 1.0e-12;
                    self.outlet_t_c[index] = candidate;
                }
                if changed {
                    if let Ok((trial_energy, trial_pinch)) = self.residuals_two() {
                        let trial_merit =
                            two_unknown_merit(trial_energy, trial_pinch, energy_scale);
                        if trial_merit.is_finite() && trial_merit < current_merit {
                            step_applied = true;
                            break;
                        }
                    }
                }
                self.outlet_t_c[first] = base[0];
                self.outlet_t_c[second] = base[1];
                step_scale *= 0.5;
            }
            if !step_applied {
                return Ok(false);
            }
        }
        Ok(false)
    }

    /// The one-unknown pass: Newton on the energy balance.
    fn one_unknown(&mut self, index: usize) -> Result<String> {
        self.outlet_t_c[index] = if self.is_hot[index] {
            self.inlet_t_c[index] - self.approach
        } else {
            self.inlet_t_c[index] + self.approach
        };
        for _ in 0..MAX_ITERATIONS {
            if !self.direction_and_ratio_ok(&[index])? {
                let Some((lower, upper)) = self.inset_bounds(index) else {
                    return Ok("FALLBACK".to_string());
                };
                self.outlet_t_c[index] = 0.5 * (lower + upper);
                self.balance_energy_for_index(index)?;
            }
            let residual = self.energy_diff()?;
            if residual.abs() < SOLVER_TOLERANCE {
                return Ok("CONVERGED".to_string());
            }
            let base = self.outlet_t_c[index];
            self.outlet_t_c[index] = base + JACOBIAN_DELTA;
            let perturbed = self.energy_diff()?;
            self.outlet_t_c[index] = base;
            let derivative = (perturbed - residual) / JACOBIAN_DELTA;
            if !derivative.is_finite() || derivative.abs() < 1.0e-12 {
                return Ok("FALLBACK".to_string());
            }
            self.outlet_t_c[index] = base - residual / derivative;
        }
        Ok("FALLBACK".to_string())
    }

    /// The direction, energy-ratio and heat-feasibility checks `resetOfExtremes` runs.
    fn direction_and_ratio_ok(&mut self, unknowns: &[usize]) -> Result<bool> {
        for index in unknowns {
            if self.is_hot[*index] && self.outlet_t_c[*index] >= self.inlet_t_c[*index] {
                return Ok(false);
            }
            if !self.is_hot[*index] && self.outlet_t_c[*index] <= self.inlet_t_c[*index] {
                return Ok(false);
            }
        }
        self.energy_diff()?;
        if self.cold_load.abs() < f64::EPSILON {
            return Ok(false);
        }
        let ratio = (self.hot_load / self.cold_load).abs();
        if !(0.7..=1.3).contains(&ratio) {
            return Ok(false);
        }
        let (_, _, hot_temperatures, cold_temperatures) = self.pinch_details()?;
        for (hot, cold) in hot_temperatures.iter().zip(&cold_temperatures) {
            if hot - cold <= SOLVER_TOLERANCE {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `checkApproachFeasibility`.
    fn check_approach_feasibility(&mut self) {
        let hottest_hot = self
            .inlet_t_c
            .iter()
            .zip(&self.is_hot)
            .filter(|(_, hot)| **hot)
            .map(|(t, _)| *t)
            .fold(f64::NEG_INFINITY, f64::max);
        let coldest_cold = self
            .inlet_t_c
            .iter()
            .zip(&self.is_hot)
            .filter(|(_, hot)| !**hot)
            .map(|(t, _)| *t)
            .fold(f64::INFINITY, f64::min);
        let mut limit = hottest_hot - coldest_cold;
        self.fixed_outlet_limits_approach = false;
        for index in 0..self.streams.len() {
            if self.streams[index].outlet_t.is_none() {
                continue;
            }
            let room = if self.is_hot[index] {
                self.outlet_t_c[index] - coldest_cold
            } else {
                hottest_hot - self.outlet_t_c[index]
            };
            if room <= limit {
                limit = room;
                self.fixed_outlet_limits_approach = true;
            }
        }
        self.maximum_feasible_approach = Some(limit);
    }
}

fn opposite_signs(first: f64, second: f64) -> bool {
    (first < 0.0 && second > 0.0) || (first > 0.0 && second < 0.0)
}

fn two_unknown_merit(energy: f64, pinch: f64, energy_scale: f64) -> f64 {
    ((energy / energy_scale).powi(2) + (pinch / INITIAL_GUESS_OFFSET_C).powi(2)).sqrt()
}

/// The parent's 2x2 solve with its diagonal regularisation.
fn solve_two_by_two(matrix: [[f64; 2]; 2], rhs: [f64; 2]) -> Option<[f64; 2]> {
    let mut a = matrix;
    let mut determinant = a[0][0] * a[1][1] - a[0][1] * a[1][0];
    if determinant.abs() < 1e-12 {
        a[0][0] += 1.0e-8;
        a[1][1] += 1.0e-8;
        determinant = a[0][0] * a[1][1] - a[0][1] * a[1][0];
        if determinant.abs() < 1e-12 {
            return None;
        }
    }
    let dx = rhs[0] * a[1][1] - rhs[1] * a[0][1];
    let dy = a[0][0] * rhs[1] - a[1][0] * rhs[0];
    Some([dx / determinant, dy / determinant])
}

/// The class's `compositeTempAdaptive`: the side's mass-weighted boundary temperature.
fn composite_temperature(
    temperatures: &[Vec<f64>],
    mass_flow: &[f64],
    is_hot: &[bool],
    hot_side: bool,
    effective_zones: usize,
    position: usize,
) -> f64 {
    let mut weighted = 0.0;
    let mut mass = 0.0;
    for index in 0..temperatures.len() {
        if is_hot[index] != hot_side {
            continue;
        }
        let zone = if hot_side {
            effective_zones - position
        } else {
            position
        };
        weighted += mass_flow[index] * temperatures[index][zone];
        mass += mass_flow[index];
    }
    if mass > 0.0 { weighted / mass } else { 0.0 }
}

/// The uniform fraction grid, `z / zones`.
fn uniform_fractions(zones: usize) -> Vec<f64> {
    (0..=zones).map(|z| z as f64 / zones as f64).collect()
}

/// `computeAdaptiveFractions`: bisect intervals whose enthalpy gradient exceeds the factors.
fn adaptive_fractions(
    solver: &Solver<'_>,
    uniform: &[f64],
    threshold_factor: f64,
    max_adaptive_zones: usize,
) -> Result<Vec<f64>> {
    let points = uniform.len();
    let intervals = points - 1;
    let mut refine = vec![false; intervals];
    for (index, stream) in solver.streams.iter().enumerate() {
        let inlet = solver.inlet_t_c[index];
        let outlet = solver.outlet_t_c[index];
        let drop = stream.pressure_drop / 1.0e5;
        let mut enthalpy = vec![0.0; points];
        for (z, fraction) in uniform.iter().enumerate() {
            let temperature = inlet + fraction * (outlet - inlet);
            let pressure = (solver.inlet_p_bara[index] - fraction * drop).max(PRESSURE_FLOOR_BARA); // numerics-ok: the class floors the zone pressure at 0.01 bara
            enthalpy[z] = solver.enthalpy_at(index, temperature, pressure)?.h_kj_kg;
        }
        let gradients: Vec<f64> = enthalpy
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .collect();
        let average = gradients.iter().sum::<f64>() / intervals as f64;
        if average <= 1.0e-12 {
            continue;
        }
        for (z, gradient) in gradients.iter().enumerate() {
            if *gradient > threshold_factor * average {
                refine[z] = true;
            }
        }
    }

    let mut refined = vec![uniform[0]];
    for z in 0..intervals {
        let required = refined.len() + points - z;
        if refine[z] && required <= max_adaptive_zones + 1 {
            refined.push(0.5 * (uniform[z] + uniform[z + 1]));
        }
        refined.push(uniform[z + 1]);
    }
    Ok(refined)
}

impl Solver<'_> {
    fn enthalpy_at(&self, index: usize, t_c: f64, p_bara: f64) -> Result<State> {
        state_at(
            &self.mixtures[index],
            &self.ideal_gas[index],
            self.cubic,
            t_c,
            p_bara,
            &self.z[index],
        )
    }
}

/// The Manglik-Bergles offset-strip j and f.
fn manglik_bergles(reynolds: f64, fin: &FinGeometry) -> (f64, f64) {
    let re = reynolds.max(1.0); // numerics-ok: the class floors the Reynolds number at 1
    let s = fin.fin_pitch - fin.fin_thickness;
    let h = fin.fin_height - fin.fin_thickness;
    let t = fin.fin_thickness;
    let ls = fin.strip_length;
    let alpha = s / h;
    let delta = t / ls;
    let gamma = t / s;

    let j = 0.6522
        * re.powf(-0.5403)
        * alpha.powf(-0.1541)
        * delta.powf(0.1499)
        * gamma.powf(-0.0678)
        * (1.0
            + 5.269e-5
                * re.powf(1.340)
                * alpha.powf(0.504)
                * delta.powf(0.456)
                * gamma.powf(-1.055))
        .powf(0.1);
    let f = 9.6243
        * re.powf(-0.7422)
        * alpha.powf(-0.1856)
        * delta.powf(0.3053)
        * gamma.powf(-0.2659)
        * (1.0
            + 7.669e-8
                * re.powf(4.429)
                * alpha.powf(0.920)
                * delta.powf(3.767)
                * gamma.powf(0.236))
        .powf(0.1);
    (j, f)
}

/// The Lockhart-Martinelli multiplier, single-phase outside the quality band.
fn lockhart_martinelli(x: f64, rho_l: f64, rho_g: f64, mu_l: f64, mu_g: f64) -> f64 {
    if x <= 0.001 || x >= 0.999 {
        return 1.0;
    }
    if rho_g < 0.01 || mu_g < 1e-10 || mu_l < 1e-10 {
        return 1.0;
    }
    let xtt = ((1.0 - x) / x).powf(0.9) * (rho_g / rho_l).powf(0.5) * (mu_l / mu_g).powf(0.1);
    1.0 + 20.0 / xtt + 1.0 / (xtt * xtt)
}

/// The zone pass's working arrays.
struct ZoneData {
    ua: Vec<f64>,
    mita: Vec<f64>,
    exergy: Vec<f64>,
    gradient: Vec<f64>,
    freeze: Vec<bool>,
    zone_hot: Vec<f64>,
    zone_cold: Vec<f64>,
    hot_curve: Vec<(f64, f64)>,
    cold_curve: Vec<(f64, f64)>,
    mita_c: f64,
    mita_zone: i64,
    total_exergy: f64,
    second_law: f64,
    stress_warning: bool,
    computed_dp_bar: Vec<f64>,
    j_factor: Vec<f64>,
    f_factor: Vec<f64>,
}

/// `computeRigorousZoneData` and `computeDetailedPressureDrop`.
#[allow(clippy::too_many_arguments)] // one per array the class threads through
fn zone_pass(
    solver: &mut Solver<'_>,
    settings: &Settings,
    stream_flow: &[f64],
) -> Result<ZoneData> {
    let count = solver.streams.len();
    let uniform = uniform_fractions(settings.number_of_zones);
    let mut fractions = uniform.clone();
    if settings.adaptive_refinement {
        let refined = adaptive_fractions(
            solver,
            &uniform,
            settings.adaptive_threshold_factor,
            settings.max_adaptive_zones,
        )?;
        if refined.len() - 1 <= settings.max_adaptive_zones {
            fractions = refined;
        }
    }
    let effective_zones = fractions.len() - 1;
    let points = fractions.len();

    let mut enthalpy = vec![vec![0.0; points]; count];
    let mut entropy = vec![vec![0.0; points]; count];
    let mut temperatures = vec![vec![0.0; points]; count];
    let mut vapour_fraction = vec![vec![0.0; points]; count];
    let mut density = vec![vec![0.0; points]; count];
    let mut viscosity = vec![vec![0.0; points]; count];

    for index in 0..count {
        let inlet = solver.inlet_t_c[index];
        let outlet = solver.outlet_t_c[index];
        let drop = solver.streams[index].pressure_drop / 1.0e5;
        for (z, fraction) in fractions.iter().enumerate() {
            let temperature = inlet + fraction * (outlet - inlet);
            let pressure = (solver.inlet_p_bara[index] - fraction * drop).max(PRESSURE_FLOOR_BARA); // numerics-ok: the class floors the zone pressure at 0.01 bara
            let state = solver.enthalpy_at(index, temperature, pressure)?;
            enthalpy[index][z] = state.h_kj_kg;
            entropy[index][z] = state.s_kj_kg_k;
            temperatures[index][z] = temperature;
            vapour_fraction[index][z] = state.vapour_fraction;
            density[index][z] = state.density_kg_m3;
            viscosity[index][z] = state.viscosity_pa_s;
        }
    }

    let mut zone_hot = vec![0.0; points];
    let mut zone_cold = vec![0.0; points];
    let mut hot_curve = vec![(0.0, 0.0); points];
    let mut cold_curve = vec![(0.0, 0.0); points];
    zone_hot[0] = composite_temperature(
        &temperatures,
        stream_flow,
        &solver.is_hot,
        true,
        effective_zones,
        0,
    );
    zone_cold[0] = composite_temperature(
        &temperatures,
        stream_flow,
        &solver.is_hot,
        false,
        effective_zones,
        0,
    );
    hot_curve[0] = (0.0, zone_hot[0]);
    cold_curve[0] = (0.0, zone_cold[0]);

    let mut cumulative_hot = 0.0;
    let mut cumulative_cold = 0.0;
    for position in 1..=effective_zones {
        let hot_previous = effective_zones - position + 1;
        let hot_current = effective_zones - position;
        let cold_previous = position - 1;
        let cold_current = position;
        let mut hot_zone = 0.0;
        let mut cold_zone = 0.0;
        for index in 0..count {
            if solver.is_hot[index] {
                hot_zone += stream_flow[index]
                    * (enthalpy[index][hot_current] - enthalpy[index][hot_previous]);
            } else {
                cold_zone += stream_flow[index]
                    * (enthalpy[index][cold_current] - enthalpy[index][cold_previous]);
            }
        }
        cumulative_hot += hot_zone;
        cumulative_cold += cold_zone;
        zone_hot[position] = composite_temperature(
            &temperatures,
            stream_flow,
            &solver.is_hot,
            true,
            effective_zones,
            position,
        );
        zone_cold[position] = composite_temperature(
            &temperatures,
            stream_flow,
            &solver.is_hot,
            false,
            effective_zones,
            position,
        );
        hot_curve[position] = (cumulative_hot, zone_hot[position]);
        cold_curve[position] = (cumulative_cold, zone_cold[position]);
    }

    let mut ua = vec![0.0; effective_zones];
    let mut mita = vec![0.0; effective_zones];
    let mut exergy = vec![0.0; effective_zones];
    let mut gradient = vec![0.0; effective_zones];
    let mut freeze = vec![false; effective_zones];
    let mut mita_c = f64::INFINITY;
    let mut mita_zone: i64 = -1;
    let mut stress_warning = false;

    for zone in 0..effective_zones {
        let (hot1, cold1) = (hot_curve[zone].1, cold_curve[zone].1);
        let (hot2, cold2) = (hot_curve[zone + 1].1, cold_curve[zone + 1].1);
        let dt1 = hot1 - cold1;
        let dt2 = hot2 - cold2;
        let mut approach = dt1.min(dt2);
        if settings.flow_maldistribution_factor < 1.0 {
            approach *= settings.flow_maldistribution_factor;
        }
        mita[zone] = approach;
        if approach < mita_c {
            mita_c = approach;
            mita_zone = zone as i64;
        }
        let zone_duty = hot_curve[zone + 1].0 - hot_curve[zone].0;
        if dt1 > 0.01 && dt2 > 0.01 {
            let lmtd = if (dt1 - dt2).abs() < 0.01 {
                0.5 * (dt1 + dt2)
            } else {
                (dt1 - dt2) / (dt1 / dt2).ln()
            };
            ua[zone] = zone_duty.abs() * 1000.0 / lmtd * settings.flow_maldistribution_factor;
        }
        let mut entropy_generation = 0.0;
        for index in 0..count {
            let (from, to) = if solver.is_hot[index] {
                (effective_zones - zone - 1, effective_zones - zone)
            } else {
                (zone, zone + 1)
            };
            entropy_generation += stream_flow[index] * (entropy[index][to] - entropy[index][from]);
        }
        exergy[zone] = settings.reference_temperature * entropy_generation.abs();
        let minimum = hot1.min(hot2).min(cold1).min(cold2);
        freeze[zone] = minimum < CO2_FREEZE_TEMPERATURE_C;
        if settings.core.length > 0.0 {
            let zone_length = settings.core.length / effective_zones as f64;
            let maximum = (hot2 - hot1).abs().max((cold2 - cold1).abs());
            gradient[zone] = maximum / zone_length;
            if gradient[zone] > settings.max_allowable_thermal_gradient {
                stress_warning = true;
            }
        }
    }

    let mut exergy_input = 0.0;
    let mut exergy_output = 0.0;
    for index in 0..count {
        let dh = enthalpy[index][points - 1] - enthalpy[index][0];
        let ds = entropy[index][points - 1] - entropy[index][0];
        let change = stream_flow[index] * (dh - settings.reference_temperature * ds);
        if change < 0.0 {
            exergy_input += change.abs();
        } else {
            exergy_output += change;
        }
    }
    let second_law = if exergy_input > 1e-6 {
        exergy_output / exergy_input
    } else {
        0.0
    };

    // ── computeDetailedPressureDrop ──
    let mut computed_dp_bar = vec![0.0; count];
    let mut j_factor = vec![0.0; count];
    let mut f_factor = vec![0.0; count];
    let frontal = if settings.core.width > 0.0 && settings.core.height > 0.0 {
        settings.core.width * settings.core.height
    } else {
        1.0
    };
    for index in 0..count {
        let Some(fin) = &solver.streams[index].fin else {
            continue;
        };
        let dh = fin.hydraulic_diameter();
        let sigma = fin.sigma();
        let free_flow = sigma * frontal;
        let mass_velocity = stream_flow[index] / free_flow;
        let mut total = 0.0;
        let mut j_sum = 0.0;
        let mut f_sum = 0.0;
        for zone in 0..effective_zones {
            let rho = 0.5 * (density[index][zone] + density[index][zone + 1]);
            let mu = 0.5 * (viscosity[index][zone] + viscosity[index][zone + 1]);
            if rho < 0.01 || mu < 1e-12 {
                continue;
            }
            let reynolds = mass_velocity * dh / mu;
            let (j, f) = manglik_bergles(reynolds, fin);
            j_sum += j;
            f_sum += f;
            let zone_length = if settings.core.length > 0.0 {
                settings.core.length / effective_zones as f64
            } else {
                1.0 / effective_zones as f64
            };
            let mut drop = 2.0 * f * (zone_length / dh) * mass_velocity * mass_velocity / rho;
            let quality = 0.5 * (vapour_fraction[index][zone] + vapour_fraction[index][zone + 1]);
            if quality > 0.001 && quality < 0.999 {
                let rho_l = rho / (1.0 - quality + 0.001);
                let rho_g = rho * 0.1;
                let mu_l = mu;
                let mu_g = mu * 0.05;
                drop *= lockhart_martinelli(quality, rho_l, rho_g, mu_l, mu_g);
            }
            total += drop;
        }
        computed_dp_bar[index] = total / 1.0e5;
        j_factor[index] = j_sum / effective_zones as f64;
        f_factor[index] = f_sum / effective_zones as f64;
    }

    let total_exergy: f64 = exergy.iter().sum();
    Ok(ZoneData {
        ua,
        mita,
        exergy,
        gradient,
        freeze,
        zone_hot,
        zone_cold,
        hot_curve,
        cold_curve,
        mita_c,
        mita_zone,
        total_exergy,
        second_law,
        stress_warning,
        computed_dp_bar,
        j_factor,
        f_factor,
    })
}

/// The class's sizing of the core from the total UA.
fn size_core(settings: &Settings, zone: &ZoneData, streams: &[StreamInput]) -> (CoreGeometry, f64) {
    let total_ua: f64 = zone.ua.iter().sum();
    if total_ua <= 0.0 {
        return (settings.core.clone(), settings.core_thermal_mass);
    }
    let (reference_index, reference_fin) = streams
        .iter()
        .enumerate()
        .find_map(|(index, stream)| stream.fin.as_ref().map(|fin| (index, fin.clone())))
        .map_or((usize::MAX, FinGeometry::default()), |found| found);
    // The class reads this j-factor average and then never uses it, sizing with the fixed
    // coefficient below. The dead read is reproduced.
    let _j_average = if reference_index < zone.j_factor.len() {
        zone.j_factor[reference_index]
    } else {
        0.003
    };
    let required_area = total_ua / SIZING_HEAT_TRANSFER_COEFFICIENT;
    let mut beta = reference_fin.beta();
    if beta < 1.0 {
        beta = 1000.0;
    }
    let volume = required_area / beta;
    let wh = (volume / CORE_ASPECT_RATIO).cbrt();
    let length = CORE_ASPECT_RATIO * wh;
    let width = wh;
    let height = wh;
    let weight = volume * CORE_METAL_FRACTION * ALUMINIUM_DENSITY;
    let layers =
        ((height / (reference_fin.fin_height + reference_fin.plate_thickness)) as u32).max(1);
    let core = CoreGeometry {
        length,
        width,
        height,
        number_of_layers: layers,
        weight,
    };
    let thermal_mass = weight * ALUMINIUM_HEAT_CAPACITY * 1000.0;
    (core, thermal_mass)
}

/// The cool-down transient, or a typed refusal when its inputs are not there.
fn cooldown(
    ua_per_zone: &[f64],
    core_thermal_mass: f64,
    call: &Cooldown,
) -> Result<Vec<TransientPoint>> {
    if core_thermal_mass <= 0.0 {
        return Err(AzothError::invalid_input(
            "core_thermal_mass",
            "the cool-down needs a positive core thermal mass",
        ));
    }
    let total_ua_w_per_k: f64 = ua_per_zone.iter().sum();
    if total_ua_w_per_k <= 0.0 {
        return Err(AzothError::property_unavailable(
            "lng_heat_exchanger",
            "UA",
            "the cool-down needs the steady-state zone UA, and no zone carries any",
        ));
    }
    let total_ua_kw_per_k = total_ua_w_per_k / 1000.0;
    let dt_hours = call.total_hours / call.steps as f64;
    let dt_seconds = dt_hours * 3600.0;
    let mut metal = call.ambient_t.value - 273.15;
    let fluid = call.target_t.value - 273.15;
    let target = fluid;
    let mut points = vec![TransientPoint {
        time_hours: 0.0,
        metal_temperature_c: metal,
        fluid_outlet_temperature_c: fluid,
        duty_kw: 0.0,
    }];
    for step in 1..=call.steps {
        let duty = total_ua_kw_per_k * (metal - fluid);
        let change = -duty * dt_seconds / (core_thermal_mass / 1000.0);
        metal += change;
        let fluid_out = fluid + duty / (total_ua_kw_per_k + 1e-10);
        points.push(TransientPoint {
            time_hours: step as f64 * dt_hours,
            metal_temperature_c: metal,
            fluid_outlet_temperature_c: fluid_out,
            duty_kw: duty,
        });
        if metal <= target + 1.0 {
            break;
        }
    }
    Ok(points)
}

/// `assessMercuryRisk`.
fn assess_mercury(exchanger_type: &str, ppb: f64) -> (bool, String) {
    if exchanger_type.eq_ignore_ascii_case("BAHX") && ppb > MERCURY_SAFE_LIMIT_PPB {
        (
            true,
            format!(
                "CRITICAL: Mercury concentration {ppb:.1} ppb exceeds safe limit \
                 {MERCURY_SAFE_LIMIT_PPB:.1} ppb for aluminium BAHX. Risk of liquid metal \
                 embrittlement (LME). Install mercury removal unit (activated carbon or metal \
                 sulfide bed) upstream, or consider stainless steel PCHE alternative."
            ),
        )
    } else {
        (false, String::new())
    }
}

/// Mercury through one brazed aluminium exchanger.
///
/// # Errors
/// [`AzothError::InvalidInput`] for fewer than two streams, a composition that does not sum
/// to one, more than two unknown outlets, a zone count below one, or cool-down inputs that
/// cannot run; whatever the databank or the flashes raise.
pub fn run(request: &Request<'_>) -> Result<Outcome> {
    let settings = request.settings;
    if request.streams.len() < 2 {
        return Err(AzothError::invalid_input(
            "streams",
            "a heat exchanger needs at least two streams",
        ));
    }
    if settings.number_of_zones < 1 {
        return Err(AzothError::invalid_input(
            "number_of_zones",
            "the zone count is at least one",
        ));
    }
    if request.stream_z.len() != request.streams.len() {
        return Err(AzothError::invalid_input(
            "stream_z",
            format!(
                "{} compositions for {} streams",
                request.stream_z.len(),
                request.streams.len()
            ),
        ));
    }

    let mut mixtures = Vec::with_capacity(request.streams.len());
    let mut ideal_gases = Vec::with_capacity(request.streams.len());
    let mut z_rows = Vec::with_capacity(request.streams.len());
    for (index, row) in request.stream_z.iter().enumerate() {
        if row.len() != request.components.len() {
            return Err(AzothError::invalid_input(
                "stream_z",
                format!(
                    "stream {index} has {} entries for {} components",
                    row.len(),
                    request.components.len()
                ),
            ));
        }
        if row.iter().any(|value| !value.is_finite() || *value < 0.0) {
            return Err(AzothError::invalid_input(
                "stream_z",
                format!("stream {index} carries a negative or non-finite mole fraction"),
            ));
        }
        let total: f64 = row.iter().sum();
        if (total - 1.0).abs() > 1.0e-9 {
            return Err(AzothError::invalid_input(
                "stream_z",
                format!("stream {index} sums to {total} rather than one"),
            ));
        }
        // The class's stream fluid carries only the components the stream has; a zero on
        // the union slate is not part of its mixture, so the row is filtered to match.
        let names: Vec<&str> = request
            .components
            .iter()
            .zip(row)
            .filter(|(_, fraction)| **fraction != 0.0)
            .map(|(name, _)| name.as_str())
            .collect();
        let filtered: Vec<f64> = row
            .iter()
            .copied()
            .filter(|fraction| *fraction != 0.0)
            .collect();
        let (mixture, ideal_gas) = databank::mixture_of(&names, settings.eos, None)?;
        mixtures.push(mixture);
        ideal_gases.push(ideal_gas);
        z_rows.push(filtered);
    }

    let inlet_t_c: Vec<f64> = request
        .streams
        .iter()
        .map(|stream| stream.inlet_t.value - 273.15)
        .collect();
    let mean = inlet_t_c.iter().sum::<f64>() / inlet_t_c.len() as f64;
    let two_tie = request.streams.len() == 2 && (inlet_t_c[0] - inlet_t_c[1]).abs() < 0.01;
    let mut is_hot = Vec::with_capacity(request.streams.len());
    for (index, stream) in request.streams.iter().enumerate() {
        let hot = match stream.is_hot {
            Some(value) => value,
            None => {
                let assigned = inlet_t_c[index] >= mean;
                if two_tie { index == 0 } else { assigned }
            }
        };
        is_hot.push(hot);
    }

    let mut outlet_t_c = Vec::with_capacity(request.streams.len());
    let mut unknown = Vec::new();
    for (index, stream) in request.streams.iter().enumerate() {
        match stream.outlet_t {
            Some(value) => outlet_t_c.push(value.value - 273.15),
            None => {
                outlet_t_c.push(f64::NAN);
                unknown.push(index);
            }
        }
    }
    if unknown.len() > 2 {
        return Err(AzothError::invalid_input(
            "streams.outlet_t",
            format!(
                "{} unknown outlet temperatures; at most two can be solved",
                unknown.len()
            ),
        ));
    }

    let mut solver = Solver {
        mixtures,
        ideal_gas: ideal_gases,
        cubic: settings.eos,
        z: z_rows,
        streams: request.streams,
        is_hot,
        inlet_t_c,
        inlet_p_bara: request
            .streams
            .iter()
            .map(|stream| stream.inlet_p.value / 1.0e5)
            .collect(),
        mass_flow: request
            .streams
            .iter()
            .map(|stream| stream.mass_flow)
            .collect(),
        outlet_t_c,
        loads: vec![0.0; request.streams.len()],
        hot_load: 0.0,
        cold_load: 0.0,
        approach: settings.temperature_approach,
        fixed_outlet_limits_approach: false,
        maximum_feasible_approach: None,
    };

    let mut solver_status = "NOT_RUN".to_string();
    let mut solver_message = String::new();
    match unknown.len() {
        0 => {
            let residual = solver.energy_diff()?;
            if residual.abs() < SOLVER_TOLERANCE {
                solver_status = "CONVERGED".to_string();
            } else {
                solver_status = "FALLBACK".to_string();
                solver_message = format!(
                    "active specifications were not met (energy residual {residual:.3e} kW). \
                     Returning a best-effort result; energy balance is not guaranteed."
                );
            }
        }
        1 => {
            solver_status = solver.one_unknown(unknown[0])?;
            if solver_status == "FALLBACK" {
                solver_message = format!(
                    "active specifications were not met (energy residual {:.3e} kW). Returning a \
                     best-effort result; energy balance is not guaranteed.",
                    solver.energy_diff()?
                );
            }
        }
        _ => {
            solver.check_approach_feasibility();
            if let Some(limit) = solver.maximum_feasible_approach {
                if solver.approach > limit + FEASIBILITY_MARGIN {
                    solver_status = "INFEASIBLE".to_string();
                    solver_message = format!(
                        "specified approach temperature {:.3} C cannot be met; the hottest hot \
                         inlet and the coldest cold inlet, with the fixed outlets, leave only \
                         {:.3} C. Maximum feasible approach is at most {:.3} C.",
                        solver.approach, limit, limit
                    );
                }
            }
            let mut converged = solver.scan_energy_manifold(unknown[0], unknown[1])?;
            if !converged {
                converged = solver.scan_energy_manifold(unknown[1], unknown[0])?;
            }
            let best = [solver.outlet_t_c[unknown[0]], solver.outlet_t_c[unknown[1]]];
            if !converged && solver_status != "INFEASIBLE" {
                converged = solver.refine_two_unknowns(&unknown)?;
            }
            if !converged {
                solver.outlet_t_c[unknown[0]] = best[0];
                solver.outlet_t_c[unknown[1]] = best[1];
                solver.balance_energy_for_index(unknown[1])?;
            }
            let (energy, pinch) = solver.residuals_two()?;
            if solver_status == "INFEASIBLE" {
                solver_message.push_str(&format!(
                    " Best-effort result: achieved approach {:.3} C, energy residual {:.3e} kW.",
                    pinch + solver.approach,
                    energy
                ));
            } else if !Solver::converged(&[energy, pinch]) {
                solver_status = "FALLBACK".to_string();
                solver_message = format!(
                    "solver did not meet the specified approach temperature {:.3} C (achieved \
                     {:.3} C, energy residual {:.3e} kW). Returning a best-effort result; inspect \
                     both residuals.",
                    solver.approach,
                    pinch + solver.approach,
                    energy
                );
            } else if solver.fixed_outlet_limits_approach
                && solver
                    .maximum_feasible_approach
                    .is_some_and(|limit| (limit - solver.approach).abs() < SOLVER_TOLERANCE)
                && pinch_set_by_fixed_streams(&mut solver, &unknown)?
            {
                solver_status = "DEGENERATE".to_string();
                solver_message = format!(
                    "the approach temperature {:.3} C is limited by fixed outlets and locally \
                     insensitive along the energy balance; the solved outlet temperatures are not \
                     unique within numerical tolerance.",
                    solver.approach
                );
            } else {
                solver_status = "CONVERGED".to_string();
            }
        }
    }

    let energy_residual_kw = solver.energy_diff()?;
    let duty_w = solver.hot_load.abs().max(solver.cold_load.abs()) * 1000.0;
    let pinch_c = solver.pinch()?;
    let ua_w_per_k = solver_ua(&mut solver)?;
    let outlet_t_c = solver.outlet_t_c.clone();
    let loads = solver.loads.clone();
    let is_hot = solver.is_hot.clone();

    let stream_flow: Vec<f64> = solver.mass_flow.clone();
    let zone = zone_pass(&mut solver, settings, &stream_flow)?;

    let mut core = settings.core.clone();
    let mut core_thermal_mass = settings.core_thermal_mass;
    if settings.size_core {
        let (sized, mass) = size_core(settings, &zone, request.streams);
        core = sized;
        core_thermal_mass = mass;
    }

    let transient = match &settings.cooldown {
        Some(call) => cooldown(&zone.ua, core_thermal_mass, call)?,
        None => Vec::new(),
    };

    let (mercury_risk_present, mercury_risk_message) = match settings.mercury_ppb {
        Some(ppb) => assess_mercury(&settings.exchanger_type, ppb),
        None => (false, String::new()),
    };

    let streams: Vec<StreamOutcome> = request
        .streams
        .iter()
        .enumerate()
        .map(|(index, stream)| StreamOutcome {
            is_hot: is_hot[index],
            inlet_t_c: solver.inlet_t_c[index],
            outlet_t_c: outlet_t_c[index],
            inlet_p_bara: solver.inlet_p_bara[index],
            load_kw: loads[index],
            computed_dp_bar: zone.computed_dp_bar[index],
            j_factor: zone.j_factor[index],
            f_factor: zone.f_factor[index],
            fin: stream
                .fin
                .as_ref()
                .map(|fin| (fin.hydraulic_diameter(), fin.sigma(), fin.beta())),
        })
        .collect();

    Ok(Outcome {
        solver_status,
        solver_message,
        duty_w,
        energy_residual_kw,
        pinch_c,
        maximum_feasible_approach_c: solver.maximum_feasible_approach,
        ua_w_per_k,
        outlet_t_c,
        streams,
        ua_per_zone: zone.ua,
        mita_per_zone: zone.mita,
        exergy_per_zone: zone.exergy,
        gradient_per_zone: zone.gradient,
        freeze_risk: zone.freeze,
        mita_c: zone.mita_c,
        mita_zone_index: zone.mita_zone,
        total_exergy_kw: zone.total_exergy,
        second_law_efficiency: zone.second_law,
        stress_warning: zone.stress_warning,
        zone_hot_c: zone.zone_hot,
        zone_cold_c: zone.zone_cold,
        hot_curve: zone.hot_curve,
        cold_curve: zone.cold_curve,
        core,
        core_thermal_mass,
        transient,
        mercury_risk_present,
        mercury_risk_message,
        exchanger_type: settings.exchanger_type.clone(),
        warnings: Vec::new(),
    })
}

/// The pinch-set-by-fixed-streams probe the parent runs before calling a result degenerate.
fn pinch_set_by_fixed_streams(solver: &mut Solver<'_>, unknowns: &[usize]) -> Result<bool> {
    let base_pinch = solver.pinch()?;
    let temperatures = [
        solver.outlet_t_c[unknowns[0]],
        solver.outlet_t_c[unknowns[1]],
    ];
    for position in 0..2 {
        let index = unknowns[position];
        let balanced = unknowns[1 - position];
        let (lower, upper) = solver.restart_bounds(index);
        let step = (1.0e-2_f64).max((upper - lower) * 1.0e-4);
        for direction in [-1.0, 1.0] {
            solver.outlet_t_c[unknowns[0]] = temperatures[0];
            solver.outlet_t_c[unknowns[1]] = temperatures[1];
            let trial = temperatures[position] + direction * step;
            if trial <= lower || trial >= upper {
                continue;
            }
            solver.outlet_t_c[index] = trial;
            if solver.balance_energy_for_index(balanced)? {
                let (energy, pinch) = solver.residuals_two()?;
                if Solver::converged(&[energy, pinch])
                    && (solver.pinch()? - base_pinch).abs() < 1.0e-6
                {
                    solver.outlet_t_c[unknowns[0]] = temperatures[0];
                    solver.outlet_t_c[unknowns[1]] = temperatures[1];
                    return Ok(true);
                }
            }
        }
    }
    solver.outlet_t_c[unknowns[0]] = temperatures[0];
    solver.outlet_t_c[unknowns[1]] = temperatures[1];
    Ok(false)
}

/// `getUA`: the LMTD sum over the parent's composite-curve intervals, W/K.
fn solver_ua(solver: &mut Solver<'_>) -> Result<f64> {
    let (_, loads, hot_temperatures, cold_temperatures) = solver.pinch_details()?;
    let mut total = 0.0;
    for interval in 1..loads.len() {
        let delta_t1 = hot_temperatures[interval - 1] - cold_temperatures[interval - 1];
        let delta_t2 = hot_temperatures[interval] - cold_temperatures[interval];
        let delta_q = loads[interval] - loads[interval - 1];
        if (delta_t1 - delta_t2).abs() < 1e-4 {
            let lmtd = 0.5 * (delta_t1 + delta_t2);
            if lmtd != 0.0 {
                total += 1000.0 * delta_q / lmtd;
            }
        } else if delta_t2 != 0.0 {
            let lmtd = (delta_t1 - delta_t2) / (delta_t1 / delta_t2).ln();
            if lmtd >= 0.01 {
                total += 1000.0 * delta_q / lmtd;
            }
        }
    }
    Ok(total.abs())
}
