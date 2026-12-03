//! `eos.amine_viscosity` - aqueous amine viscosity from NeqSim's `AmineViscosity`.

use azoth_core::units::{ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::{Component, Mixture};
use crate::model_gen;
use crate::results::AmineViscosityResult;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AmineType {
    Mea,
    Dea,
    Mdea,
    Amdea,
    Unknown,
}

/// The class's water viscosity, the DIPPR form.
fn water_viscosity(temperature: f64) -> f64 {
    (-52.843 + 3703.6 / temperature + 5.866 * temperature.ln() - 5.879e-29 * temperature.powf(10.0))
        .exp()
}

fn index_of(names: Option<&[String]>, name: &str) -> Option<usize> {
    names.and_then(|list| {
        list.iter()
            .position(|candidate| candidate.eq_ignore_ascii_case(name))
    })
}

fn has_component(names: Option<&[String]>, x: &[f64], name: &str) -> bool {
    index_of(names, name).is_some_and(|index| x[index] > 1.0e-20)
}

fn weight_fraction(
    components: &[Component],
    names: Option<&[String]>,
    x: &[f64],
    mixture_mass: f64,
    name: &str,
) -> f64 {
    index_of(names, name)
        .and_then(|index| {
            components[index]
                .molar_mass
                .map(|mass| x[index] * mass / mixture_mass)
        })
        .unwrap_or(0.0)
}

fn pair_weight(
    components: &[Component],
    names: Option<&[String]>,
    x: &[f64],
    mixture_mass: f64,
    neutral: &str,
    ion: &str,
) -> f64 {
    weight_fraction(components, names, x, mixture_mass, neutral)
        + weight_fraction(components, names, x, mixture_mass, ion)
}

fn loading(names: Option<&[String]>, x: &[f64], neutral: &str, ion: &str) -> f64 {
    let neutral_x = index_of(names, neutral).map_or(0.0, |index| x[index]);
    let ion_x = index_of(names, ion).map_or(0.0, |index| x[index]);
    let total = neutral_x + ion_x;
    if total < 1.0e-20 { 0.0 } else { ion_x / total }
}

fn weiland(temperature: f64, weight: f64, alpha: f64, b: f64, c: f64, d: f64, e: f64) -> f64 {
    let mu_w = water_viscosity(temperature);
    let exponent = (b * weight / temperature + (alpha * c + d) * weight) * (alpha * e + 1.0);
    mu_w * exponent.exp()
}

fn mea_viscosity(
    components: &[Component],
    names: Option<&[String]>,
    x: &[f64],
    mixture_mass: f64,
    t: f64,
) -> f64 {
    let w = pair_weight(components, names, x, mixture_mass, "MEA", "MEA+");
    if w < 1.0e-10 {
        return water_viscosity(t);
    }
    let alpha = loading(names, x, "MEA", "MEA+");
    weiland(t, w, alpha, 21.186, 2373.0, 0.01015, 0.0093)
}

fn dea_viscosity(
    components: &[Component],
    names: Option<&[String]>,
    x: &[f64],
    mixture_mass: f64,
    t: f64,
) -> f64 {
    let w = pair_weight(components, names, x, mixture_mass, "DEA", "DEA+");
    if w < 1.0e-10 {
        return water_viscosity(t);
    }
    let alpha = loading(names, x, "DEA", "DEA+");
    weiland(t, w, alpha, 24.702, 3271.2, 0.01236, 0.01045)
}

fn mdea_viscosity(
    components: &[Component],
    names: Option<&[String]>,
    x: &[f64],
    mixture_mass: f64,
    t: f64,
) -> f64 {
    let w = pair_weight(components, names, x, mixture_mass, "MDEA", "MDEA+");
    if w < 1.0e-10 {
        return water_viscosity(t);
    }
    let visc_a = -12.197 - 8.905 * w;
    let visc_b = 1438.717 + 4218.749 * w;
    let visc_teng = (visc_a + visc_b / t).exp();
    let alpha = loading(names, x, "MDEA", "MDEA+");
    if alpha > 0.001 {
        // The class's Weiland coefficients here are the MEA set, and its second
        // bracket carries no /T.
        let weiland_visc = weiland(t, w, alpha, 21.186, 2373.0, 0.01015, 0.0093);
        return visc_teng * (1.0 - alpha) + weiland_visc * alpha;
    }
    visc_teng
}

fn amdea_viscosity(
    components: &[Component],
    names: Option<&[String]>,
    x: &[f64],
    mixture_mass: f64,
    t: f64,
) -> f64 {
    let w_mdea = pair_weight(components, names, x, mixture_mass, "MDEA", "MDEA+");
    let w_piperazine = pair_weight(
        components,
        names,
        x,
        mixture_mass,
        "Piperazine",
        "Piperazine+",
    );
    let visc_mdea = mdea_viscosity(components, names, x, mixture_mass, t);
    if w_piperazine < 1.0e-10 {
        return visc_mdea;
    }
    let mu_w = water_viscosity(t);
    let visc_piperazine = mu_w * (21.186 * w_piperazine / t + 0.01015 * w_piperazine).exp();
    let total = w_mdea + w_piperazine;
    if total < 1.0e-10 {
        return mu_w;
    }
    let frac_mdea = w_mdea / total;
    let frac_piperazine = w_piperazine / total;
    (frac_mdea * visc_mdea.ln() + frac_piperazine * visc_piperazine.ln()).exp()
}

/// The aqueous amine viscosity.
///
/// The class's Grunberg-Nissan super call is discarded and is not run; the answer is a
/// function of `T` and the amine/ion weight fractions alone. The type is detected from
/// the mixture's names.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `x` is not a composition or the mixture molar mass
///   is not positive.
/// * [`AzothError::OutOfRange`] if `T` is not positive.
pub fn amine_viscosity(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    x: &[f64],
) -> Result<AmineViscosityResult> {
    let spec = &model_gen::AMINE_VISCOSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;
    let components = mixture.components();
    if x.len() != components.len() {
        return Err(AzothError::invalid_input(
            "x",
            format!(
                "a mixture of {} components needs {} mole fractions, got {}",
                components.len(),
                components.len(),
                x.len()
            ),
        ));
    }
    if x.iter().any(|&value| value < 0.0) || (x.iter().sum::<f64>() - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "x",
            "mole fractions must be non-negative and sum to one",
        ));
    }
    let mut mixture_mass = 0.0;
    for (component, &fraction) in components.iter().zip(x) {
        let mass = component.molar_mass.ok_or_else(|| {
            AzothError::invalid_input("components", "a component carries no molar mass")
        })?;
        mixture_mass += fraction * mass;
    }
    if !mixture_mass.is_finite() || mixture_mass <= 0.0 {
        return Err(AzothError::invalid_input(
            "x",
            "the mixture molar mass is not positive",
        ));
    }

    let names = mixture.names();
    let has_mea = has_component(names, x, "MEA");
    let has_dea = has_component(names, x, "DEA");
    let has_mdea = has_component(names, x, "MDEA");
    let has_piperazine = has_component(names, x, "Piperazine");
    let amine_type = if has_mdea && has_piperazine {
        AmineType::Amdea
    } else if has_mea {
        AmineType::Mea
    } else if has_dea {
        AmineType::Dea
    } else if has_mdea {
        AmineType::Mdea
    } else {
        AmineType::Unknown
    };

    let mu = match amine_type {
        AmineType::Mea => mea_viscosity(components, names, x, mixture_mass, t.value),
        AmineType::Dea => dea_viscosity(components, names, x, mixture_mass, t.value),
        AmineType::Amdea => amdea_viscosity(components, names, x, mixture_mass, t.value),
        AmineType::Mdea | AmineType::Unknown => {
            mdea_viscosity(components, names, x, mixture_mass, t.value)
        }
    };
    Ok(AmineViscosityResult {
        mu: pascal_seconds(mu),
        warnings,
    })
}
