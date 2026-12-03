//! `eos.methane_viscosity` - pure-methane viscosity from NeqSim's corrected LBC
//! correlation.

use azoth_core::units::{
    MolarMass, MolarVolume, Pressure, ThermodynamicTemperature, pascal_seconds,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::MethaneViscosityResult;
use crate::spec_gen;

const DENSE: [f64; 5] = [0.10230, 0.023364, 0.058533, -0.040758, 0.0093324];

/// The pure-methane viscosity, the class's LBC base plus its four corrections.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `component` is not methane.
/// * [`AzothError::OutOfRange`] if `T`, `P` or the critical volume is not positive.
#[allow(non_snake_case)] // `T`, `P`, `Tc`, `Pc` and `Vc` are the published symbols
#[allow(clippy::too_many_arguments)] // The signature is the spec's declared inputs.
pub fn methane_viscosity(
    component: &str,
    T: ThermodynamicTemperature,
    P: Pressure,
    density: f64,
    tc: ThermodynamicTemperature,
    pc: Pressure,
    molar_mass: MolarMass,
    critical_volume: MolarVolume,
) -> Result<MethaneViscosityResult> {
    let spec = &spec_gen::METHANE_VISCOSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            "critical_volume" => Some(critical_volume.value),
            _ => None,
        },
        &mut warnings,
    )?;
    if !component.eq_ignore_ascii_case("methane") {
        return Err(AzothError::invalid_input(
            "component",
            format!(
                "`{component}` is not methane; the methane viscosity model supports pure methane only"
            ),
        ));
    }
    let temperature = T.value;
    let pressure = P.value / 1.0e5; // bara
    let pressure_mpa = pressure / 10.0;
    let tc_k = tc.value;
    let pc_bar = pc.value / 1.0e5;
    let m_g = molar_mass.value * 1000.0;
    let vc_cm3 = critical_volume.value * 1.0e6;

    let tr = temperature / tc_k;
    let temp2 = tc_k.powf(1.0 / 6.0) / (m_g.powf(1.0 / 2.0) * pc_bar.powf(2.0 / 3.0));
    let low_pressure = if tr < 1.5 {
        34.0e-5 / temp2 * tr.powf(0.94)
    } else {
        17.78e-5 / temp2 * (4.58 * tr - 1.67).powf(5.0 / 8.0)
    };
    let crit_density = 1.0 / vc_cm3;
    let eps = tc_k.powf(1.0 / 6.0) * m_g.powf(-1.0 / 2.0) * pc_bar.powf(-2.0 / 3.0);
    let reduced_density = density / molar_mass.value / crit_density / 1.0e6;
    let numb = DENSE[0]
        + DENSE[1] * reduced_density
        + DENSE[2] * reduced_density.powi(2)
        + DENSE[3] * reduced_density.powi(3)
        + DENSE[4] * reduced_density.powi(4);
    let viscosity_lbc = ((-1.0e-4 + numb.powi(4)) / eps + low_pressure) / 1.0e3;

    let term_a = if temperature >= 345.0 {
        1.1 * (temperature / 345.0 - 1.0).powf(1.2)
    } else {
        0.64 * (temperature / 345.0 - 1.0)
            * (1.0
                - 0.4 * (-(temperature - 298.15).powi(2) / 100.0).exp()
                    / (1.0 + (-(pressure_mpa - 21.0)).exp()))
    };
    let a = 1.0e-6
        * (term_a
            + 0.27
                * (-(temperature - 430.0).powi(2) / 9000.0).exp()
                * (-(pressure_mpa - 21.0).powi(2) / 35.0).exp()
                / (1.0 + (-(pressure_mpa - 15.0)).exp()));
    let b = 1.0e-8
        * (1.2 * (300.0 / temperature).powi(3) * pressure_mpa.powf(1.2)
            / (1.0 + (-0.6 * (pressure_mpa - 20.0)).exp())
            + 30.0 * (1.0 - temperature / 400.0) * (-(pressure_mpa - 15.0).powi(2) / 20.0).exp()
            + 13.0 * (-(pressure_mpa - 12.8).powi(2) / 7.0).exp());
    let c = 1.0e-8
        * (1.0 / (1.0 + (pressure_mpa - 15.0).exp())
            * (2.0 * pressure_mpa * (-(temperature - 375.0).powi(2) / 10000.0).exp()
                + 8.0 * (pressure_mpa / 4.0 - 1.0))
            + 10.0 * (-(temperature - 260.0).powi(2) / 300.0).exp()
                / (1.0 + (0.9 * (pressure_mpa - 12.0)).exp()));
    let d = 1.0e-6
        * (0.62 * (1.0 - temperature / 430.0) / (1.0 + (-0.5 * (pressure_mpa - 26.0)).exp())
            + 0.306 * (-(temperature - 270.0).powi(2) / 50.0).exp()
                / (1.0 + (-(pressure_mpa - 25.0)).exp())
            - (265.2 / temperature) * (-(temperature - 270.0).powi(2) / 160.0).exp()
                / (1.0 + (-0.5 * (pressure_mpa - 25.0)).exp()));
    Ok(MethaneViscosityResult {
        mu: pascal_seconds(viscosity_lbc + a - b + c - d),
        warnings,
    })
}
