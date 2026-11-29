//! `eos.seawater_properties` - the IAPWS-08 saline Gibbs energy over IF97 water.
//!
//! ```text
//! x = sqrt(S/S_scale), tau = (T - 273.15)/40, pi = (P - 101325)/1e8
//! g_saline = sum N x^i tau^j pi^k
//! g = g_saline + g_IF97,  h = g - T g_T,  cp = -T g_TT
//! ```
//!
//! Spec: `specs/calcs/eos/seawater_properties.toml`. The 64 coefficient rows are
//! IAPWS R13-08 Table 2 as NeqSim's `SeawaterProperties.COEFFICIENTS` carries them;
//! the water reference is the same `Iapws_if97.liquidGibbsDerivative` that
//! `eos.water_phase` ports.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, joules_per_mole, joules_per_mole_kelvin,
};
use azoth_core::{Result, apply_checks};

use crate::iapws_if97;
use crate::results::SeawaterPropertiesResult;
use crate::spec_gen;

/// The reduced-salinity scale, `0.03516504*40/35`, from IAPWS R13-08 Table 1.
const SALINITY_SCALE: f64 = 0.035_165_04 * 40.0 / 35.0;

/// The molar mass of water, the single constant that turns the class's specific
/// values into the molar SI this calc reports.
const MOLAR_MASS: f64 = iapws_if97::MOLAR_MASS;

/// IAPWS R13-08 Table 2: `(salinity exponent, temperature exponent, pressure
/// exponent, coefficient J/kg)`.
const COEFFICIENTS: [(i32, i32, i32, f64); 64] = [
    (1, 0, 0, 5812.81456626732),
    (2, 0, 0, 1416.27648484197),
    (3, 0, 0, -2432.14662381794),
    (4, 0, 0, 2025.80115603697),
    (5, 0, 0, -1091.66841042967),
    (6, 0, 0, 374.601237877840),
    (7, 0, 0, -48.5891069025409),
    (1, 1, 0, 851.226734946706),
    (2, 1, 0, 168.072408311545),
    (3, 1, 0, -493.407510141682),
    (4, 1, 0, 543.835333000098),
    (5, 1, 0, -196.028306689776),
    (6, 1, 0, 36.7571622995805),
    (2, 2, 0, 880.031352997204),
    (3, 2, 0, -43.0664675978042),
    (4, 2, 0, -68.5572509204491),
    (2, 3, 0, -225.267649263401),
    (3, 3, 0, -10.0227370861875),
    (4, 3, 0, 49.3667694856254),
    (2, 4, 0, 91.4260447751259),
    (3, 4, 0, 0.875600661808945),
    (4, 4, 0, -17.1397577419788),
    (2, 5, 0, -21.6603240875311),
    (4, 5, 0, 2.49697009569508),
    (2, 6, 0, 2.13016970847183),
    (2, 0, 1, -3310.49154044839),
    (3, 0, 1, 199.459603073901),
    (4, 0, 1, -54.7919133532887),
    (5, 0, 1, 36.0284195611086),
    (2, 1, 1, 729.116529735046),
    (3, 1, 1, -175.292041186547),
    (4, 1, 1, -22.6683558512829),
    (2, 2, 1, -860.764303783977),
    (3, 2, 1, 383.058066002476),
    (2, 3, 1, 694.244814133268),
    (3, 3, 1, -460.319931801257),
    (2, 4, 1, -297.728741987187),
    (3, 4, 1, 234.565187611355),
    (2, 0, 2, 384.794152978599),
    (3, 0, 2, -52.2940909281335),
    (4, 0, 2, -4.08193978912261),
    (2, 1, 2, -343.956902961561),
    (3, 1, 2, 83.1923927801819),
    (2, 2, 2, 337.409530269367),
    (3, 2, 2, -54.1917262517112),
    (2, 3, 2, -204.889641964903),
    (2, 4, 2, 74.7261411387560),
    (2, 0, 3, -96.5324320107458),
    (3, 0, 3, 68.0444942726459),
    (4, 0, 3, -30.1755111971161),
    (2, 1, 3, 124.687671116248),
    (3, 1, 3, -29.4830643494290),
    (2, 2, 3, -178.314556207638),
    (3, 2, 3, 25.6398487389914),
    (2, 3, 3, 113.561697840594),
    (2, 4, 3, -36.4872919001588),
    (2, 0, 4, 15.8408172766824),
    (3, 0, 4, -3.41251932441282),
    (2, 1, 4, -31.6569643860730),
    (2, 2, 4, 44.2040358308000),
    (2, 3, 4, -11.1282734326413),
    (2, 0, 5, -2.62480156590992),
    (2, 1, 5, 7.04658803315449),
    (2, 2, 5, -7.92001547211682),
];

/// The saline Gibbs energy or one of its derivatives, J/kg with temperature
/// derivatives per K and pressure derivatives per Pa.
fn saline_gibbs_derivative(
    temperature: f64,
    pressure_bara: f64,
    salinity_g_per_kg: f64,
    temperature_order: u32,
    pressure_order: u32,
) -> f64 {
    if salinity_g_per_kg == 0.0 {
        return 0.0;
    }
    let x = (salinity_g_per_kg / 1000.0 / SALINITY_SCALE).sqrt();
    let tau = (temperature - 273.15) / 40.0;
    let pi = (pressure_bara * 1.0e5 - 101_325.0) / 1.0e8;
    let mut sum = 0.0;
    for &(i, j, k, n) in &COEFFICIENTS {
        if (j as u32) < temperature_order || (k as u32) < pressure_order {
            continue;
        }
        let mut term = n * if i == 1 { x * x * x.ln() } else { x.powi(i) };
        for order in 0..temperature_order {
            term *= (j as f64 - order as f64) / 40.0;
        }
        for order in 0..pressure_order {
            term *= (k as f64 - order as f64) / 1.0e8;
        }
        sum += term * tau.powi(j - temperature_order as i32) * pi.powi(k - pressure_order as i32);
    }
    sum
}

/// The IF97 Region 1 Gibbs derivative, the same expression as NeqSim's
/// `Iapws_if97.liquidGibbsDerivative`, J/kg with pressure derivatives per Pa.
fn if97_liquid_gibbs_derivative(
    pressure_mpa: f64,
    temperature: f64,
    temperature_order: u32,
    pressure_order: u32,
) -> f64 {
    let pi = pressure_mpa / 16.53;
    let tau = 1386.0 / temperature;
    let g = iapws_if97::gamma1(pi, tau);
    let r = iapws_if97::R;
    match (temperature_order, pressure_order) {
        (0, 0) => r * temperature * g.gamma * 1000.0,
        (1, 0) => r * (g.gamma - tau * g.gamma_tau) * 1000.0,
        (2, 0) => r * tau * tau / temperature * g.gamma_tautau * 1000.0,
        (0, 1) => r * temperature / 16530.0 * g.gamma_pi,
        (1, 1) => r / 16530.0 * (g.gamma_pi - tau * g.gamma_pitau),
        (0, 2) => r * temperature / (16.53 * 16.53 * 1.0e9) * g.gamma_pipi,
        // claim-ok: every_case_in_the_spec
        _ => unreachable!("the calc reads only derivative orders up to two"),
    }
}

/// The total Gibbs derivative, saline plus the IF97 water reference.
pub(crate) fn gibbs_derivative(
    temperature: f64,
    pressure_bara: f64,
    salinity_g_per_kg: f64,
    temperature_order: u32,
    pressure_order: u32,
) -> f64 {
    saline_gibbs_derivative(
        temperature,
        pressure_bara,
        salinity_g_per_kg,
        temperature_order,
        pressure_order,
    ) + if97_liquid_gibbs_derivative(
        pressure_bara / 10.0,
        temperature,
        temperature_order,
        pressure_order,
    )
}

/// The `SeawaterProperties.isWithinPressureReferenceRange` predicate.
fn within_pressure_reference_range(temperature: f64, salinity_g_per_kg: f64) -> bool {
    temperature.is_finite()
        && salinity_g_per_kg.is_finite()
        && temperature >= 273.15
        && temperature <= 353.0
        && salinity_g_per_kg >= 0.0
        && (salinity_g_per_kg == 0.0 || (temperature <= 313.0 && salinity_g_per_kg <= 42.0))
}

/// The seawater Gibbs energy, enthalpy and heat capacity on the IAPWS-08 surface.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] for a state outside the cooling
///   envelope 273.15-353 K, 1e5-1.2e7 Pa, 0-0.12 kg/kg, or a non-finite input.
///
/// # Example
/// ```
/// use azoth_core::units::{kelvins, pascals};
/// use azoth_eos::seawater_properties;
///
/// let r = seawater_properties(kelvins(273.15), pascals(101_325.0), 0.03516504)?;
/// assert!((r.saline_gibbs.value - (-1.825717868222664)).abs() < 1e-12);
/// assert!(r.within_pressure_reference_range);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn seawater_properties(
    t: ThermodynamicTemperature,
    p: Pressure,
    salinity: f64,
) -> Result<SeawaterPropertiesResult> {
    let spec = &spec_gen::SEAWATER_PROPERTIES_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "salinity" => Some(salinity),
            _ => None,
        },
        &mut warnings,
    )?;

    let pressure_bara = p.value / 1.0e5;
    let salinity_g_per_kg = salinity * 1000.0;
    let saline = saline_gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 0, 0);
    let gibbs = gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 0, 0);
    let enthalpy =
        gibbs - t.value * gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 1, 0);
    let heat_capacity =
        -t.value * gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 2, 0);

    Ok(SeawaterPropertiesResult {
        saline_gibbs: joules_per_mole(saline * MOLAR_MASS),
        gibbs: joules_per_mole(gibbs * MOLAR_MASS),
        enthalpy: joules_per_mole(enthalpy * MOLAR_MASS),
        heat_capacity: joules_per_mole_kelvin(heat_capacity * MOLAR_MASS),
        within_pressure_reference_range: within_pressure_reference_range(
            t.value,
            salinity_g_per_kg,
        ),
        warnings,
    })
}
