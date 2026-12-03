//! The wax phase's four solid-solution models, and the arithmetic they share.
//!
//! NeqSim's `WaxModelCorrelations` is one package-private class under all four: the
//! Morgan-Kobayashi vaporization enthalpy, the normalisation of the wax phase's composition
//! over its formers, the coefficient guard, and the solid coefficient that adds the fusion,
//! heat-capacity, Poynting and activity terms to the reference liquid's own.
//!
//! # The models
//!
//! `WaxModel::Pedersen` is `ComponentWax`'s and is [`crate::wax_solid_fugacity`]'s answer: the
//! coefficient depends on the state and the component alone. `Won`, `Wilson` and `Coutinho`
//! add an activity coefficient that is a function of the wax phase's own former composition,
//! so their coefficients are rebuilt at every trial of the flash and they are the three
//! component models a caller selects by name.
//!
//! # Units
//!
//! The class's correlations are in g/mol, g/cm3 and calories; the phase state is SI. Each
//! conversion is at the function that reads it, and the two gas constants are the class's own:
//! `8.3144621` J/(mol K) and `1.9858775` cal/(mol K).

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result};

use crate::mixture::{Component, Mixture, RootSide};
use crate::results::TpMultiflashWaxResult;
use crate::{Alpha, Cubic};

/// NeqSim's `ThermodynamicConstantsInterface.R`, which the class's compiled form states.
pub(crate) const GAS_CONSTANT: f64 = 8.314_462_1;

/// The same constant in cal/(mol K), which the Won model's thermal terms use.
pub(crate) const CALORIE_GAS_CONSTANT: f64 = 1.985_877_5;

/// One bar, the solid coefficient's pressure reference.
const REFERENCE_PRESSURE: f64 = 1.0e5;

/// The solid's molar volume over the liquid's, NeqSim's own shortcut.
const SOLID_VOLUME_RATIO: f64 = 0.9;

/// Which of the four solid-solution models a wax phase runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaxModel {
    /// `ComponentWax`, the default `PhaseWax` model.
    Pedersen,
    /// `ComponentWonWax`.
    Won,
    /// `ComponentWaxWilson`.
    Wilson,
    /// `ComponentCoutinhoWax`.
    Coutinho,
}

impl WaxModel {
    /// The model a dispatcher string names, as `PhaseWax.validateWaxComponentModel` reads it.
    ///
    /// # Errors
    /// * [`AzothError::InvalidInput`] for a name the class does not support.
    pub fn parse(name: &str) -> Result<Self> {
        match name.to_ascii_lowercase().as_str() {
            "pedersen" => Ok(Self::Pedersen),
            "won" => Ok(Self::Won),
            "wilson" => Ok(Self::Wilson),
            "coutinho" => Ok(Self::Coutinho),
            _ => Err(AzothError::invalid_input(
                "wax_model",
                format!("`{name}` is not Pedersen, Won, Wilson or Coutinho"),
            )),
        }
    }

    /// The model's canonical name, as the spec's enum spells it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pedersen => "pedersen",
            Self::Won => "won",
            Self::Wilson => "wilson",
            Self::Coutinho => "coutinho",
        }
    }

    /// NeqSim's marker for a component that cannot be in the wax phase.
    ///
    /// `ComponentWax.fugcoef` and `ComponentCoutinhoWax.fugcoef` return `1e50`; the Won and
    /// Wilson classes return `1e30`. The fraction solve turns either into zero to any precision
    /// the answer is read at, and the marker is carried because it is the class's number.
    #[must_use]
    pub(crate) fn non_former_marker(self) -> f64 {
        match self {
            Self::Won | Self::Wilson => 1.0e30,
            Self::Pedersen | Self::Coutinho => 1.0e50,
        }
    }
}

/// The fluid's cubic, refusing one the wax route does not reach.
///
/// NeqSim builds the reference liquid from the host phase's own class, and its wax route is on
/// `PhaseSrkEos` and `PhasePrEos`.
pub(crate) fn model_cubic(mixture: &Mixture) -> Result<Cubic> {
    match mixture.cubic() {
        Cubic::Pr => Ok(Cubic::Pr),
        Cubic::Srk => Ok(Cubic::Srk),
        other => Err(AzothError::invalid_input(
            "eos",
            format!(
                "a wax phase over a {other:?} fluid is not a state this reaches: the reference \
                 liquid is a phase of the host's own class"
            ),
        )),
    }
}

/// The reference liquid's own coefficient and molar volume, for one component.
///
/// NeqSim's `ComponentSolid.setSolidRefFluidPhase` clones the host phase's class and adds this
/// component alone; the alpha is that cubic's Soave form at the component's acentric factor.
pub(crate) fn reference_liquid(
    molar_mass: f64,
    tc: ThermodynamicTemperature,
    pc: Pressure,
    omega: f64,
    t: f64,
    p: f64,
    cubic: Cubic,
) -> Result<(f64, f64)> {
    let alpha = match cubic {
        Cubic::Pr => Alpha::Pr,
        _ => Alpha::Srk,
    };
    let reference = Mixture::new(
        vec![
            Component::new(tc, pc, omega)
                .map_err(|_| AzothError::out_of_range("tc/pc", tc.value, "the cut's constants"))?
                .with_molar_mass(Some(molar_mass)),
        ],
        vec![0.0],
    )?
    .with_cubic(cubic)
    .with_alpha(alpha);
    let reduced = reference.reduced_parameters(kelvins(t), pascals(p))?;
    let state = reference.phase_state(&reduced, &[1.0], RootSide::Liquid)?;
    Ok((state.ln_phi[0].exp(), state.z * GAS_CONSTANT * t / p))
}

/// The solid coefficient with a stated logarithmic activity coefficient.
///
/// `phi_liq exp(fusion + heat capacity + Poynting + ln gamma)`, the class's own exponent. The
/// fusion and heat-capacity terms read the component's heat of fusion and triple point; a
/// component the wax model treats as a solid must state both.
pub(crate) fn solid_coefficient(
    component: &Component,
    name: &str,
    t: f64,
    p: f64,
    cubic: Cubic,
    ln_activity: f64,
) -> Result<f64> {
    let molar_mass = component
        .molar_mass
        .filter(|value| value.is_finite() && *value > 0.0);
    let Some(molar_mass) = molar_mass else {
        return Err(AzothError::invalid_input(
            "components",
            format!("{name} is a wax former and carries no molar mass"),
        ));
    };
    let triple_point = component.triple_point_temperature;
    if !(component.heat_of_fusion.is_finite()
        && component.heat_of_fusion > 0.0
        && triple_point.is_finite()
        && triple_point > 0.0)
    {
        return Err(AzothError::invalid_input(
            "components",
            format!("{name} is a wax former and carries no fusion data"),
        ));
    }
    let (phi_liquid, v_liquid) = reference_liquid(
        molar_mass,
        component.tc,
        component.pc,
        component.omega,
        t,
        p,
        cubic,
    )?;
    let v_solid = SOLID_VOLUME_RATIO * v_liquid;
    let pressure_term = -(v_liquid - v_solid) * (p - REFERENCE_PRESSURE) / GAS_CONSTANT / t;
    let molar_mass_grams = molar_mass * 1000.0;
    let delta_cp_sl = (0.3033 * molar_mass_grams - 4.635e-4 * molar_mass_grams * t) * 4.184;
    let triple_point_ratio = triple_point / t;
    let heat_capacity_term =
        delta_cp_sl / GAS_CONSTANT * (triple_point_ratio - 1.0 - triple_point_ratio.ln());
    let fusion_term = -component.heat_of_fusion / (GAS_CONSTANT * t) * (1.0 - t / triple_point);
    coefficient(
        phi_liquid.ln() + fusion_term + heat_capacity_term + pressure_term + ln_activity,
        name,
    )
}

/// `WaxModelCorrelations.coefficient`: an exponential a flash can carry.
pub(crate) fn coefficient(logarithm: f64, name: &str) -> Result<f64> {
    let value = logarithm.exp();
    if !value.is_finite() || value <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!("the wax coefficient for {name} is not finite and positive (ln = {logarithm})"),
        ));
    }
    Ok(value)
}

/// `WaxModelCorrelations.composition`: the phase's mole fractions normalised over its formers.
pub(crate) fn former_fractions(mixture: &Mixture, x: &[f64]) -> Result<Vec<f64>> {
    if x.len() != mixture.len() {
        return Err(AzothError::invalid_input(
            "x",
            format!(
                "a wax phase for {} components was given {} fractions",
                mixture.len(),
                x.len()
            ),
        ));
    }
    let mut out = vec![0.0; x.len()];
    let mut sum = 0.0;
    for (index, component) in mixture.components().iter().enumerate() {
        if !component.wax_former {
            continue;
        }
        let value = x[index];
        if !value.is_finite() || value < 0.0 {
            return Err(AzothError::invalid_input(
                "x",
                format!("the wax fraction of component {index} is not a non-negative number"),
            ));
        }
        out[index] = value;
        sum += value;
    }
    if !(sum.is_finite() && sum > 0.0) {
        return Err(AzothError::invalid_input(
            "x",
            "the wax phase carries no wax-former composition",
        ));
    }
    for value in &mut out {
        *value /= sum;
    }
    Ok(out)
}

/// `WaxModelCorrelations.vaporizationEnthalpy`: the Morgan-Kobayashi PERT2 fit, in J/mol.
pub(crate) fn vaporization_enthalpy(t: f64, tc: f64, omega: f64) -> Result<f64> {
    if !t.is_finite() || t <= 0.0 || !tc.is_finite() || t >= tc || !omega.is_finite() {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "the wax vaporization correlation requires 0 < T < Tc and a finite omega: \
                 T = {t}, Tc = {tc}, omega = {omega}"
            ),
        ));
    }
    let tau = 1.0 - t / tc;
    // numerics-ok: NeqSim `WaxModelCorrelations` writes 0.3333 / 0.8333 / 1.2083, not the
    // rationals 1/3, 5/6 and 29/24.
    let tau13 = tau.powf(0.3333);
    // numerics-ok: the class writes 0.8333, not 5/6.
    let tau56 = tau.powf(0.8333);
    // numerics-ok: the class writes 1.2083, not 29/24.
    let tau29 = tau.powf(1.2083);
    let h0 = 5.2804 * tau13
        + 12.865 * tau56
        + 1.171 * tau29
        + tau * (-13.116 + tau * (0.4858 - 1.088 * tau));
    let h1 = 0.080022 * tau13
        + 273.23 * tau56
        + 465.08 * tau29
        + tau * (-638.51 + tau * (-145.12 + 74.049 * tau));
    let h2 = 7.2543 * tau13 - 346.45 * tau56 - 610.48 * tau29
        + tau * (839.89 + tau * (160.05 - 50.711 * tau));
    let enthalpy = GAS_CONSTANT * tc * (h0 + omega * (h1 + omega * h2));
    if !enthalpy.is_finite() || enthalpy <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "the wax vaporization enthalpy is not positive at T = {t}, Tc = {tc}, \
                 omega = {omega}"
            ),
        ));
    }
    Ok(enthalpy)
}

/// One component's molar mass in g/mol, which every correlation in the class reads.
pub(crate) fn grams_per_mole(component: &Component, name: &str) -> Result<f64> {
    component
        .molar_mass
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value * 1000.0)
        .ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                format!("{name} is read by the wax model and carries no molar mass"),
            )
        })
}

/// The class's carbon-number fit for the acentric factor of a pseudo-component.
fn fit_acentric(molar_mass_grams: f64) -> f64 {
    0.0520750 + 0.0448946 * (molar_mass_grams / 14.0)
        - 0.000185397 * (molar_mass_grams / 14.0) * (molar_mass_grams / 14.0)
}

/// The Pedersen fusion temperature of a cut, `374.5 + 0.02617 M - 20172/M`.
fn pedersen_triple_point(molar_mass_grams: f64) -> f64 {
    374.5 + 0.02617 * molar_mass_grams - 20172.0 / molar_mass_grams
}

/// The Won model's volume and solubility parameter for one former.
///
/// `V = M/d25` in cm3/mol with `d25 = 0.8155 + 6.273e-5 M - 13.06/M`, and
/// `delta = sqrt((dHvap + Hf - R T)/V)` in (cal/cm3)^0.5.
fn won_volume_and_param(molar_mass_grams: f64, tc: f64, t: f64) -> Result<(f64, f64)> {
    let d25 = 0.8155 + 6.273e-5 * molar_mass_grams - 13.06 / molar_mass_grams;
    let volume = molar_mass_grams / d25;
    if !(volume.is_finite() && volume > 0.0) {
        return Err(AzothError::invalid_input(
            "components",
            format!("the Won molar volume of {molar_mass_grams} g/mol is not positive"),
        ));
    }
    let triple_point = pedersen_triple_point(molar_mass_grams);
    let heat_of_fusion = 0.1426 * molar_mass_grams * triple_point;
    let omega = fit_acentric(molar_mass_grams);
    let vaporization = vaporization_enthalpy(t, tc, omega)? / 4.184;
    let cohesive = (vaporization + heat_of_fusion - CALORIE_GAS_CONSTANT * t) / volume;
    if !cohesive.is_finite() || cohesive <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!("the Won solid cohesive energy of {molar_mass_grams} g/mol is not positive"),
        ));
    }
    Ok((volume, cohesive.sqrt()))
}

/// The Won model's logarithmic activity coefficient for every component.
pub(crate) fn won_activity(
    mixture: &Mixture,
    fractions: &[f64],
    names: &[String],
    t: f64,
) -> Result<Vec<f64>> {
    let mut volume = vec![0.0; mixture.len()];
    let mut param = vec![0.0; mixture.len()];
    let mut volume_sum = 0.0;
    let mut weighted = 0.0;
    for (index, component) in mixture.components().iter().enumerate() {
        if !component.wax_former {
            continue;
        }
        let molar_mass_grams = grams_per_mole(component, &names[index])?;
        let (v, delta) = won_volume_and_param(molar_mass_grams, component.tc.value, t)?;
        volume[index] = v;
        param[index] = delta;
        volume_sum += fractions[index] * v;
        weighted += fractions[index] * v * delta;
    }
    if !(volume_sum.is_finite() && volume_sum > 0.0) {
        return Err(AzothError::invalid_input(
            "x",
            "the Won mixture volume is not positive",
        ));
    }
    let mixed = weighted / volume_sum;
    let mut out = vec![0.0; mixture.len()];
    for (index, component) in mixture.components().iter().enumerate() {
        if !component.wax_former {
            continue;
        }
        let difference = mixed - param[index];
        out[index] = volume[index] * difference * difference / (CALORIE_GAS_CONSTANT * t);
    }
    Ok(out)
}

/// The Wilson model's self interaction energy, `lambda_ii`, in J/mol.
///
/// `-2/z (dHsub - R T)` with `z = 6`, the sublimation enthalpy the vaporization enthalpy plus
/// the fusion and the solid-solid transition enthalpies.
fn wilson_self_energy(molar_mass_grams: f64, tc: f64, t: f64) -> Result<f64> {
    let carbon_number = molar_mass_grams / 14.0;
    let omega = fit_acentric(molar_mass_grams);
    let vaporization = vaporization_enthalpy(t, tc, omega)?;
    let triple_point = pedersen_triple_point(molar_mass_grams);
    let heat_of_fusion = 0.1426 * molar_mass_grams * triple_point * 4.184;
    let transition = ((3.7791 * carbon_number - 12.654) * 1000.0 - heat_of_fusion).max(0.0);
    let sublimation = vaporization + heat_of_fusion + transition;
    Ok(-2.0 / 6.0 * (sublimation - GAS_CONSTANT * t))
}

/// The Wilson model's logarithmic activity coefficient for every component.
pub(crate) fn wilson_activity(
    mixture: &Mixture,
    fractions: &[f64],
    names: &[String],
    t: f64,
) -> Result<Vec<f64>> {
    let mut self_energy = vec![0.0; mixture.len()];
    let mut molar_mass = vec![0.0; mixture.len()];
    for (index, component) in mixture.components().iter().enumerate() {
        if !component.wax_former {
            continue;
        }
        molar_mass[index] = grams_per_mole(component, &names[index])?;
        self_energy[index] = wilson_self_energy(molar_mass[index], component.tc.value, t)?;
    }

    // `Lambda(a, b)`: comp1 is the reference, and the cross energy is the shorter chain's own.
    let lambda = |a: usize, b: usize| -> Result<f64> {
        let shorter = if molar_mass[a] <= molar_mass[b] { a } else { b };
        coefficient(
            -(self_energy[shorter] - self_energy[a]) / (GAS_CONSTANT * t),
            &names[a],
        )
    };

    let mut out = vec![0.0; mixture.len()];
    for (this, component) in mixture.components().iter().enumerate() {
        if !component.wax_former {
            continue;
        }
        let mut sum1 = 0.0;
        for (i, fraction) in fractions.iter().enumerate() {
            if *fraction != 0.0 {
                sum1 += fraction * lambda(this, i)?;
            }
        }
        let mut sum2 = 0.0;
        for (i, fraction) in fractions.iter().enumerate() {
            if *fraction == 0.0 {
                continue;
            }
            let mut temp_sum = 0.0;
            for (j, other) in fractions.iter().enumerate() {
                if *other != 0.0 {
                    temp_sum += other * lambda(i, j)?;
                }
            }
            sum2 += fraction * lambda(i, this)? / temp_sum;
        }
        out[this] = coefficient(1.0 - sum1.ln() - sum2, &names[this])?.ln();
    }
    Ok(out)
}

/// One Coutinho component's UNIQUAC r and q, from its carbon number.
fn uniqac_rq(molar_mass_grams: f64) -> (f64, f64) {
    let carbon_number = ((molar_mass_grams - 2.016) / 14.027).max(1.0);
    (
        0.6744 * carbon_number + 0.4534,
        0.5400 * carbon_number + 0.6160,
    )
}

/// One Coutinho component's sublimation enthalpy, in J/mol.
fn coutinho_sublimation(component: &Component, name: &str, t: f64) -> Result<f64> {
    let molar_mass_grams = grams_per_mole(component, name)?;
    let carbon_number = ((molar_mass_grams - 2.016) / 14.027).max(1.0);
    let triple_point = if component.triple_point_temperature > 0.0 {
        component.triple_point_temperature
    } else {
        pedersen_triple_point(molar_mass_grams)
    };
    let heat_of_fusion = if component.heat_of_fusion > 0.0 {
        component.heat_of_fusion
    } else {
        0.1426 * molar_mass_grams * triple_point / 0.238845
    };
    let transition = ((3.7791 * carbon_number - 12.654) * 1000.0 - heat_of_fusion).max(0.0);
    // **The Coutinho carbon number, not `M/14`**: the class fits its acentric factor from
    // `getCarbonNumber`, `(M - 2.016)/14.027`, where Won and Wilson use `M/14`.
    let omega = 0.0520750 + 0.0448946 * carbon_number - 0.000185397 * carbon_number * carbon_number;
    Ok(vaporization_enthalpy(t, component.tc.value, omega)? + heat_of_fusion + transition)
}

/// The Coutinho predictive-UNIQUAC logarithmic activity coefficient for every component.
pub(crate) fn coutinho_activity(
    mixture: &Mixture,
    fractions: &[f64],
    names: &[String],
    t: f64,
) -> Result<Vec<f64>> {
    let count = mixture.len();
    let mut r = vec![0.0; count];
    let mut q = vec![0.0; count];
    let mut sum_r = 0.0;
    let mut sum_q = 0.0;
    for (index, component) in mixture.components().iter().enumerate() {
        if !component.wax_former {
            continue;
        }
        let molar_mass_grams = grams_per_mole(component, &names[index])?;
        (r[index], q[index]) = uniqac_rq(molar_mass_grams);
        sum_r += fractions[index] * r[index];
        sum_q += fractions[index] * q[index];
    }
    if !(sum_r > 0.0 && sum_q > 0.0) {
        return Err(AzothError::invalid_input(
            "x",
            "the Coutinho volume and area fractions are not positive",
        ));
    }

    let mut l = vec![0.0; count];
    for index in 0..count {
        if mixture.components()[index].wax_former {
            l[index] = 10.0 / 2.0 * (r[index] - q[index]) - (r[index] - 1.0);
        }
    }

    // `lambda_ij = -(2/Z)(dHsub - R T)` on the shorter chain, and `tau_ij` from it.
    let lambda = |a: usize, b: usize| -> Result<f64> {
        let shorter = if r[a] <= r[b] { a } else { b };
        let cohesive = coutinho_sublimation(&mixture.components()[shorter], &names[shorter], t)?
            - GAS_CONSTANT * t;
        if !cohesive.is_finite() || cohesive <= 0.0 {
            return Err(AzothError::invalid_input(
                "components",
                "the UNIQUAC solid cohesive energy is not positive",
            ));
        }
        Ok(-2.0 / 10.0 * cohesive)
    };

    let mut theta = vec![0.0; count];
    for index in 0..count {
        if mixture.components()[index].wax_former {
            theta[index] = fractions[index] * q[index] / sum_q;
        }
    }
    let mut sum_x_l = 0.0;
    for index in 0..count {
        sum_x_l += fractions[index] * l[index];
    }

    let mut out = vec![0.0; count];
    for (this, component) in mixture.components().iter().enumerate() {
        if !component.wax_former {
            continue;
        }
        let phi = r[this] / sum_r;
        let theta_this = q[this] / sum_q;
        let mut ln_gamma = 0.0;
        if phi > 0.0 && theta_this > 0.0 {
            ln_gamma +=
                phi.ln() + 10.0 / 2.0 * q[this] * (theta_this / phi).ln() + l[this] - phi * sum_x_l;
        }
        let mut sum1 = 0.0;
        let mut sum2 = 0.0;
        for j in 0..count {
            if fractions[j] == 0.0 {
                continue;
            }
            // **The subtrahend is the column's self energy**, `calcLambdaIJ(j, this)` and
            // `calcLambdaIJ(this, this)` in the class's `tau[j][this]`.
            let tau_j_this = coefficient(
                -(lambda(j, this)? - lambda(this, this)?) / (GAS_CONSTANT * t),
                &names[j],
            )?;
            sum1 += theta[j] * tau_j_this;
            let mut denominator = 0.0;
            for k in 0..count {
                if fractions[k] == 0.0 {
                    continue;
                }
                denominator += theta[k]
                    * coefficient(
                        -(lambda(k, j)? - lambda(j, j)?) / (GAS_CONSTANT * t),
                        &names[k],
                    )?;
            }
            if denominator > 0.0 {
                let tau_this_j = coefficient(
                    -(lambda(this, j)? - lambda(j, j)?) / (GAS_CONSTANT * t),
                    &names[this],
                )?;
                sum2 += theta[j] * tau_this_j / denominator;
            }
        }
        if sum1 > 0.0 {
            ln_gamma += q[this] * (1.0 - sum1.ln() - sum2);
        }
        out[this] = ln_gamma;
    }
    Ok(out)
}

/// The coefficient vector and the activity vector a model answers with.
///
/// A component that is not a wax former takes its model's marker and an activity coefficient
/// of one, which is what the class's `fugcoef` and its activity getter each return.
pub(crate) fn model_coefficients(
    mixture: &Mixture,
    t: f64,
    p: f64,
    x: &[f64],
    model: WaxModel,
) -> Result<(Vec<f64>, Vec<f64>)> {
    if model == WaxModel::Pedersen {
        return Err(AzothError::invalid_input(
            "wax_model",
            "Pedersen's coefficient is `eos.wax_solid_fugacity`'s and is not built here",
        ));
    }
    let cubic = model_cubic(mixture)?;
    let names: Vec<String> = mixture.names().map(<[String]>::to_vec).unwrap_or_else(|| {
        (0..mixture.len())
            .map(|index| format!("component {index}"))
            .collect()
    });
    let fractions = former_fractions(mixture, x)?;
    let ln_gamma = match model {
        WaxModel::Won => won_activity(mixture, &fractions, &names, t)?,
        WaxModel::Wilson => wilson_activity(mixture, &fractions, &names, t)?,
        WaxModel::Coutinho => coutinho_activity(mixture, &fractions, &names, t)?,
        // claim-ok: the_won_model_reproduces_its_capture
        WaxModel::Pedersen => unreachable!("Pedersen returns before this"),
    };
    let marker = model.non_former_marker();
    let mut coefficients = vec![0.0; mixture.len()];
    let mut activity = vec![1.0; mixture.len()];
    for (index, component) in mixture.components().iter().enumerate() {
        if !component.wax_former {
            coefficients[index] = marker;
            continue;
        }
        coefficients[index] =
            solid_coefficient(component, &names[index], t, p, cubic, ln_gamma[index])?;
        activity[index] = coefficient(ln_gamma[index], &names[index])?;
    }
    Ok((coefficients, activity))
}

/// The wax phase's mass fraction of the whole fluid at a flashed state.
///
/// Zero where the wax did not survive; the class reads `getWtFraction` of the phase the
/// flash labels `wax`, which is the last row of a three-phase answer.
pub(crate) fn wax_mass_fraction(mixture: &Mixture, result: &TpMultiflashWaxResult) -> Result<f64> {
    let masses: Vec<f64> = mixture
        .components()
        .iter()
        .map(|component| component.molar_mass.unwrap_or(0.0))
        .collect();
    let phase_mass = |phase: &Vec<f64>| -> f64 {
        phase
            .iter()
            .zip(&masses)
            .map(|(fraction, mass)| fraction * mass)
            .sum()
    };
    let total: f64 = result
        .x
        .iter()
        .zip(&result.phase_fractions)
        .map(|(phase, fraction)| fraction * phase_mass(phase))
        .sum();
    if !(total.is_finite() && total > 0.0) {
        return Err(AzothError::invalid_input(
            "z",
            "the flashed state carries no positive mass",
        ));
    }
    if result.phase_count < 3 {
        return Ok(0.0);
    }
    let wax = result.x.last().map_or(0.0, phase_mass);
    let fraction = result.phase_fractions.last().map_or(0.0, |beta| beta * wax) / total;
    if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
        return Err(AzothError::invalid_input(
            "z",
            format!("the wax mass fraction is {fraction}, which is not a fraction"),
        ));
    }
    Ok(fraction)
}

/// NeqSim's wax tangent-plane trial: the wax composition an unstable candidate converges to.
///
/// `TPmultiflashWAX.stabilityAnalysis` tests each candidate from the heaviest down, iterating
/// `ln W_i = ln x_i^feed + ln phi_i^feed - ln phi_i^wax(x)` to a stationary point; the first
/// candidate whose tangent-plane distance is below `-1e-8` seeds the wax phase with that
/// composition and its own feed fraction. **A model whose coefficients read the phase's own
/// composition needs the seed**: started at the feed's composition, its fraction Newton has no
/// path to the wax state. Pedersen's coefficient does not, and the flash keeps its own seed
/// there.
pub(crate) fn stability_seed(
    mixture: &Mixture,
    t: f64,
    p: f64,
    feed: &[f64],
    liquid_x: &[f64],
    liquid_ln_phi: &[f64],
    model: WaxModel,
) -> Result<Option<(Vec<f64>, f64)>> {
    let n = mixture.len();
    let active = |index: usize| feed[index] > 1.0e-100;
    let d: Vec<f64> = (0..n)
        .map(|index| {
            if active(index) {
                liquid_x[index].ln() + liquid_ln_phi[index]
            } else {
                0.0
            }
        })
        .collect();

    for candidate in (0..n).rev() {
        if !mixture.components()[candidate].wax_former || !active(candidate) {
            continue;
        }
        let mut trial = vec![0.0; n];
        for (index, value) in trial.iter_mut().enumerate() {
            if active(index) {
                *value = if index == candidate { 1.0 } else { 1.0e-12 };
            }
        }
        let total: f64 = trial.iter().sum();
        for value in &mut trial {
            *value /= total;
        }
        let mut ln_w: Vec<f64> = (0..n)
            .map(|index| if active(index) { 1.0 } else { -10_000.0 })
            .collect();
        let mut sum = 0.0;
        for _ in 0..100 {
            let (phi, _) = model_coefficients(mixture, t, p, &trial, model)?;
            let mut err = 0.0;
            for (index, (log_w, liquid)) in ln_w.iter_mut().zip(&phi).enumerate() {
                let old = *log_w;
                *log_w = if active(index) {
                    d[index] - liquid.ln()
                } else {
                    -10_000.0
                };
                err += (*log_w - old).abs();
            }
            sum = ln_w.iter().map(|log_w| log_w.exp()).sum();
            if !(sum.is_finite() && sum > 0.0) {
                break;
            }
            for (value, log_w) in trial.iter_mut().zip(&ln_w) {
                *value = log_w.exp() / sum;
            }
            if err < 1.0e-9 {
                break;
            }
        }
        // `tm = 1 - sum_i exp(ln W_i)` at the trial's stationary point.
        if 1.0 - sum < -1.0e-8 {
            return Ok(Some((trial, feed[candidate])));
        }
    }
    Ok(None)
}
