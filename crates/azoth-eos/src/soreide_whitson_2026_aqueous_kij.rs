//! `eos.soreide_whitson_2026_aqueous_kij` - the Burgoyne-Nielsen (2026) aqueous kij.
//!
//! ```text
//! kij = freshwater_kij(T) + (A0 + A1*Tr + A2*Tr**2)*S + (B0 + B1*Tr)*S**2
//! ```
//!
//! Spec: `specs/calcs/eos/soreide_whitson_2026_aqueous_kij.toml`, which records the
//! eight-gas table and the source's analytic first and second temperature derivatives.

use std::str::FromStr;

use azoth_core::units::ThermodynamicTemperature;
use azoth_core::{Result, apply_checks};

use crate::results::SoreideWhitson2026AqueousKijResult;
use crate::spec_gen;

const CO2_LINEAR: f64 = 0.009_322_719_516_912_797;
const CO2_QUADRATIC: f64 = -1.977_702_057_788_579e-5;
const CO2_CUBIC: f64 = 1.527_732_067_553_674e-8;
const H2S_INVERSE_TEMPERATURE: f64 = -82.780_980_134_024_87;
const H2S_EXPONENTIAL_SCALE: f64 = 1_739_490.514_355_016_4;
const H2S_EXPONENTIAL_TEMPERATURE: f64 = 8_585.063_329_478_664;
const N2_SLOPE: f64 = 0.003_295_272_503_921_554;

/// One gas of the refit's eight supported water-gas pairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gas {
    /// Carbon dioxide.
    Co2,
    /// Hydrogen sulfide.
    H2s,
    /// Methane.
    Methane,
    /// Nitrogen.
    Nitrogen,
    /// Hydrogen.
    Hydrogen,
    /// Ethane.
    Ethane,
    /// Propane.
    Propane,
    /// n-Butane.
    NButane,
}

impl FromStr for Gas {
    type Err = String;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        match value {
            "co2" => Ok(Self::Co2),
            "h2s" => Ok(Self::H2s),
            "methane" => Ok(Self::Methane),
            "nitrogen" => Ok(Self::Nitrogen),
            "hydrogen" => Ok(Self::Hydrogen),
            "ethane" => Ok(Self::Ethane),
            "propane" => Ok(Self::Propane),
            "n_butane" => Ok(Self::NButane),
            other => Err(format!(
                "unknown gas `{other}`; expected `co2`, `h2s`, `methane`, `nitrogen`, \
                 `hydrogen`, `ethane`, `propane` or `n_butane`"
            )),
        }
    }
}

/// One row of the source's `Gas` enum.
#[derive(Debug, Clone, Copy)]
struct GasRow {
    critical_temperature: f64,
    salinity_a0: f64,
    salinity_a1: f64,
    salinity_a2: f64,
    salinity_b0: f64,
    salinity_b1: f64,
}

impl Gas {
    /// The row's constants, `SoreideWhitson2026ParameterSet.java:31-39`.
    fn row(self) -> GasRow {
        match self {
            Self::Co2 => GasRow {
                critical_temperature: 304.20,
                salinity_a0: 0.040_848_126_476_732_5,
                salinity_a1: -0.078_986_099_405_717_02,
                salinity_a2: 0.050_275_716_341_630_625,
                salinity_b0: 0.006_766_107_309_550_113,
                salinity_b1: -0.007_355_686_498_441_823,
            },
            Self::H2s => GasRow {
                critical_temperature: 373.20,
                salinity_a0: 0.047_437_977_742_280_06,
                salinity_a1: -0.091_613_939_787_988_85,
                salinity_a2: 0.049_823_955_842_864_476,
                salinity_b0: 0.0,
                salinity_b1: 0.0,
            },
            Self::Methane => GasRow {
                critical_temperature: 190.60,
                salinity_a0: 0.134_390_899_984_573_4,
                salinity_a1: -0.134_258_288_987_476_77,
                salinity_a2: 0.040_842_761_446_578_946,
                salinity_b0: 0.0,
                salinity_b1: 0.0,
            },
            Self::Nitrogen => GasRow {
                critical_temperature: 126.10,
                salinity_a0: 0.219_483_507_976_825_3,
                salinity_a1: -0.148_599_508_987_538_65,
                salinity_a2: 0.030_616_725_180_758_284,
                salinity_b0: 0.0,
                salinity_b1: 0.0,
            },
            Self::Hydrogen => GasRow {
                critical_temperature: 33.145,
                salinity_a0: 0.376_712_251_007_060_46,
                salinity_a1: -0.064_730_442_357_816_23,
                salinity_a2: 0.003_155_414_040_185_903_3,
                salinity_b0: 0.0,
                salinity_b1: 0.0,
            },
            Self::Ethane => GasRow {
                critical_temperature: 305.40,
                salinity_a0: 0.077_769_551_675_564_54,
                salinity_a1: -0.123_360_291_307_157_84,
                salinity_a2: 0.062_586_616_012_437_26,
                salinity_b0: 0.0,
                salinity_b1: 0.0,
            },
            Self::Propane => GasRow {
                critical_temperature: 369.80,
                salinity_a0: 0.058_056_691_634_356_54,
                salinity_a1: -0.111_054_701_171_508_09,
                salinity_a2: 0.069_226_617_505_527_8,
                salinity_b0: 0.0,
                salinity_b1: 0.0,
            },
            Self::NButane => GasRow {
                critical_temperature: 425.20,
                salinity_a0: 0.045_641_605_932_976_39,
                salinity_a1: -0.100_089_310_896_826_49,
                salinity_a2: 0.072_926_702_183_346_89,
                salinity_b0: 0.0,
                salinity_b1: 0.0,
            },
        }
    }
}

/// `(n + Tr)/(d0 + d1*Tr)`.
fn rational(tr: f64, n: f64, d0: f64, d1: f64) -> f64 {
    (n + tr) / (d0 + d1 * tr)
}

/// The derivative of [`rational`] with respect to `Tr`.
fn rational_first(tr: f64, n: f64, d0: f64, d1: f64) -> f64 {
    let denominator = d0 + d1 * tr;
    (d0 - d1 * n) / (denominator * denominator)
}

/// The second derivative of [`rational`] with respect to `Tr`.
fn rational_second(tr: f64, n: f64, d0: f64, d1: f64) -> f64 {
    let denominator = d0 + d1 * tr;
    -2.0 * d1 * (d0 - d1 * n) / (denominator * denominator * denominator)
}

/// The freshwater kij's n-butane coefficients, `(a0, a1, a2)` at `omega = 0.1931`.
fn n_butane_coefficients() -> (f64, f64, f64) {
    let omega = 0.1931_f64;
    (
        1.1120 - 1.7369 * omega.powf(-0.1),
        1.1001 + 0.8360 * omega,
        -0.15742 - 1.0988 * omega,
    )
}

/// The freshwater kij, `SoreideWhitson2026ParameterSet.java:93-121`.
fn freshwater_kij(gas: Gas, temperature: f64) -> f64 {
    let row = gas.row();
    let tr = temperature / row.critical_temperature;
    match gas {
        Gas::Co2 => {
            -1.550_210_583_545_876_2
                + CO2_LINEAR * temperature
                + CO2_QUADRATIC * temperature * temperature
                + CO2_CUBIC * temperature * temperature * temperature
        }
        Gas::H2s => {
            H2S_INVERSE_TEMPERATURE / temperature
                + H2S_EXPONENTIAL_SCALE * (-H2S_EXPONENTIAL_TEMPERATURE / temperature).exp()
                + 0.251_830_622_808_251_5
        }
        Gas::Methane => rational(
            tr,
            -2.197_678_237_411_878_4,
            0.715_015_366_976_111_9,
            0.894_502_963_923_054_6,
        ),
        Gas::Nitrogen => -1.621_096_396_798_131_8 + N2_SLOPE * temperature,
        Gas::Hydrogen => rational(
            tr,
            -16.019_825_767_516_267,
            0.731_236_283_465_188_2,
            0.681_361_968_017_291_4,
        ),
        Gas::Ethane => rational(
            tr,
            -1.271_347_888_293_827,
            -0.029_271_366_246_993_85,
            1.637_183_453_518_002_8,
        ),
        Gas::Propane => rational(
            tr,
            -1.156_777_873_628_217_7,
            0.208_945_967_469_566_5,
            1.810_662_871_078_36,
        ),
        Gas::NButane => {
            let (a0, a1, a2) = n_butane_coefficients();
            a0 + a1 * tr + a2 * tr * tr
        }
    }
}

/// The freshwater kij's first temperature derivative, `:123-146`.
fn freshwater_dkij_dt(gas: Gas, temperature: f64) -> f64 {
    let row = gas.row();
    let tr = temperature / row.critical_temperature;
    match gas {
        Gas::Co2 => {
            CO2_LINEAR
                + 2.0 * CO2_QUADRATIC * temperature
                + 3.0 * CO2_CUBIC * temperature * temperature
        }
        Gas::H2s => {
            -H2S_INVERSE_TEMPERATURE / (temperature * temperature)
                + H2S_EXPONENTIAL_SCALE
                    * (-H2S_EXPONENTIAL_TEMPERATURE / temperature).exp()
                    * H2S_EXPONENTIAL_TEMPERATURE
                    / (temperature * temperature)
        }
        Gas::Methane => {
            rational_first(
                tr,
                -2.197_678_237_411_878_4,
                0.715_015_366_976_111_9,
                0.894_502_963_923_054_6,
            ) / row.critical_temperature
        }
        Gas::Nitrogen => N2_SLOPE,
        Gas::Hydrogen => {
            rational_first(
                tr,
                -16.019_825_767_516_267,
                0.731_236_283_465_188_2,
                0.681_361_968_017_291_4,
            ) / row.critical_temperature
        }
        Gas::Ethane => {
            rational_first(
                tr,
                -1.271_347_888_293_827,
                -0.029_271_366_246_993_85,
                1.637_183_453_518_002_8,
            ) / row.critical_temperature
        }
        Gas::Propane => {
            rational_first(
                tr,
                -1.156_777_873_628_217_7,
                0.208_945_967_469_566_5,
                1.810_662_871_078_36,
            ) / row.critical_temperature
        }
        Gas::NButane => {
            let (_, a1, a2) = n_butane_coefficients();
            (a1 + 2.0 * a2 * tr) / row.critical_temperature
        }
    }
}

/// The freshwater kij's second temperature derivative, `:148-186`.
fn freshwater_d2kij_dt2(gas: Gas, temperature: f64) -> f64 {
    let row = gas.row();
    let tr = temperature / row.critical_temperature;
    match gas {
        Gas::Co2 => 2.0 * CO2_QUADRATIC + 6.0 * CO2_CUBIC * temperature,
        Gas::H2s => {
            let exponential = (-H2S_EXPONENTIAL_TEMPERATURE / temperature).exp();
            2.0 * H2S_INVERSE_TEMPERATURE / (temperature * temperature * temperature)
                + H2S_EXPONENTIAL_SCALE
                    * exponential
                    * (H2S_EXPONENTIAL_TEMPERATURE * H2S_EXPONENTIAL_TEMPERATURE
                        / (temperature * temperature * temperature * temperature)
                        - 2.0 * H2S_EXPONENTIAL_TEMPERATURE
                            / (temperature * temperature * temperature))
        }
        Gas::Methane => {
            rational_second(
                tr,
                -2.197_678_237_411_878_4,
                0.715_015_366_976_111_9,
                0.894_502_963_923_054_6,
            ) / (row.critical_temperature * row.critical_temperature)
        }
        Gas::Nitrogen => 0.0,
        Gas::Hydrogen => {
            rational_second(
                tr,
                -16.019_825_767_516_267,
                0.731_236_283_465_188_2,
                0.681_361_968_017_291_4,
            ) / (row.critical_temperature * row.critical_temperature)
        }
        Gas::Ethane => {
            rational_second(
                tr,
                -1.271_347_888_293_827,
                -0.029_271_366_246_993_85,
                1.637_183_453_518_002_8,
            ) / (row.critical_temperature * row.critical_temperature)
        }
        Gas::Propane => {
            rational_second(
                tr,
                -1.156_777_873_628_217_7,
                0.208_945_967_469_566_5,
                1.810_662_871_078_36,
            ) / (row.critical_temperature * row.critical_temperature)
        }
        Gas::NButane => {
            let (_, _, a2) = n_butane_coefficients();
            2.0 * a2 / (row.critical_temperature * row.critical_temperature)
        }
    }
}

/// The salinity term and its two temperature derivatives, `:188-193`.
fn salinity_correction(row: &GasRow, temperature: f64, salinity: f64) -> f64 {
    let tr = temperature / row.critical_temperature;
    (row.salinity_a0 + row.salinity_a1 * tr + row.salinity_a2 * tr * tr) * salinity
        + (row.salinity_b0 + row.salinity_b1 * tr) * salinity * salinity
}

fn salinity_dkij_dt(row: &GasRow, temperature: f64, salinity: f64) -> f64 {
    let tr = temperature / row.critical_temperature;
    (row.salinity_a1 + 2.0 * row.salinity_a2 * tr) * salinity / row.critical_temperature
        + row.salinity_b1 * salinity * salinity / row.critical_temperature
}

fn salinity_d2kij_dt2(row: &GasRow, salinity: f64) -> f64 {
    2.0 * row.salinity_a2 * salinity / (row.critical_temperature * row.critical_temperature)
}

/// The aqueous gas-water interaction parameter and its first two temperature derivatives.
///
/// `salinity` is the salt molality in mol/kg water; zero is fresh water.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] if `T` is not positive or the salinity is
///   negative.
///
/// # Example
/// ```
/// use azoth_core::units::kelvins;
/// use azoth_eos::soreide_whitson_2026_aqueous_kij::{Gas, soreide_whitson_2026_aqueous_kij};
///
/// let r = soreide_whitson_2026_aqueous_kij(Gas::Co2, kelvins(353.15), 0.0)?;
/// assert!((r.kij - (-0.05152159630824915)).abs() < 2e-15);
/// assert!((r.dkij_dt - 0.0010701394749236997).abs() < 2e-15);
/// assert!((r.d2kij_dt2 - (-7.182926376376786e-6)).abs() < 2e-15);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn soreide_whitson_2026_aqueous_kij(
    gas: Gas,
    t: ThermodynamicTemperature,
    salinity: f64,
) -> Result<SoreideWhitson2026AqueousKijResult> {
    let spec = &spec_gen::SOREIDE_WHITSON_2026_AQUEOUS_KIJ_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "salinity" => Some(salinity),
            _ => None,
        },
        &mut warnings,
    )?;

    let row = gas.row();
    let kij = freshwater_kij(gas, t.value) + salinity_correction(&row, t.value, salinity);
    let dkij_dt = freshwater_dkij_dt(gas, t.value) + salinity_dkij_dt(&row, t.value, salinity);
    let d2kij_dt2 = freshwater_d2kij_dt2(gas, t.value) + salinity_d2kij_dt2(&row, salinity);

    apply_checks(
        spec.derived_checks(),
        |name| match name {
            "kij" => Some(kij),
            "dkij_dt" => Some(dkij_dt),
            "d2kij_dt2" => Some(d2kij_dt2),
            _ => None,
        },
        &mut warnings,
    )?;

    Ok(SoreideWhitson2026AqueousKijResult {
        kij,
        dkij_dt,
        d2kij_dt2,
        warnings,
    })
}
