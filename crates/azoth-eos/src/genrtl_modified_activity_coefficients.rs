//! `eos.genrtl_modified_activity_coefficients` - the modified-NRTL gamma of a GE rule.
//!
//! Spec: `specs/models/eos/genrtl_modified_activity_coefficients.toml`. Oracle:
//! `validation/neqsim/captures/ge_gamma_probe.tsv`.
//!
//! The activity coefficient is the co-volume-weighted NRTL in [`crate::hv_ge`], fed either
//! the Huron-Vidal rule's matrices or the Wong-Sandler rule's. The rule resolver is the
//! databank's, so this id and the mixing-rule flash read the same table rows.

use azoth_core::units::{kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::cubic::Cubic;
use crate::databank;
use crate::hv_ge::hv_ln_gamma;
use crate::mixing_rule::MixingRule;
use crate::model_gen;
use crate::results::GenrtlModifiedActivityCoefficientsResult;

/// The reference pressure the reduced pair is evaluated at. Every ratio the gamma reads is
/// homogeneous of degree zero in the reduced pair, so the value does not depend on it.
const REFERENCE_PRESSURE_PA: f64 = 1.0e5;

/// Which modified-NRTL rule supplies the matrices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GenrtlRule {
    /// The Huron-Vidal rule, `HV` pairs from `HVTYPE`.
    #[default]
    HuronVidal,
    /// The Wong-Sandler rule, `WS` pairs from `WSTYPE`.
    WongSandler,
}

impl std::str::FromStr for GenrtlRule {
    type Err = std::convert::Infallible;

    /// An unrecognised name is the Huron-Vidal rule; the spec's vocabulary refuses it first.
    fn from_str(text: &str) -> std::result::Result<Self, Self::Err> {
        Ok(match text.trim() {
            "wong_sandler" => Self::WongSandler,
            _ => Self::HuronVidal,
        })
    }
}

/// The modified-NRTL activity coefficients of a GE-to-EOS mixing rule.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the component list is empty, `x` is not a composition,
///   or `x` and the components differ in length.
/// * [`AzothError::PropertyUnavailable`] if a name is not in the databank.
/// * [`AzothError::OutOfRange`] if `T` is not positive.
#[allow(non_snake_case)] // `T` is the symbol in the chemistry
pub fn genrtl_modified_activity_coefficients(
    components: &[String],
    rule: GenrtlRule,
    T: f64,
    x: &[f64],
) -> Result<GenrtlModifiedActivityCoefficientsResult> {
    let spec = &model_gen::GENRTL_MODIFIED_ACTIVITY_COEFFICIENTS_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T),
            _ => None,
        },
        &mut warnings,
    )?;

    if components.is_empty() {
        return Err(AzothError::invalid_input(
            "components",
            "a mixture of zero components has no activity coefficient",
        ));
    }
    let n = components.len();
    if x.len() != n {
        return Err(AzothError::invalid_input(
            "x",
            format!(
                "the mixture has {n} component(s) but `x` has {} entries",
                x.len()
            ),
        ));
    }
    if let Some(bad) = x.iter().position(|value| *value < 0.0) {
        return Err(AzothError::invalid_input(
            "x",
            format!(
                "x[{bad}] is {} but a mole fraction cannot be negative",
                x[bad]
            ),
        ));
    }
    let sum: f64 = x.iter().sum();
    if (sum - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "x",
            format!(
                "the mole fractions sum to {sum}, not to one. Renormalising them here would \
                 make a composition error invisible in every number downstream, so it is \
                 refused instead"
            ),
        ));
    }

    let ln_gamma = modified_ln_gamma(components, rule, T, x)?;
    let gamma = ln_gamma.iter().map(|value| value.exp()).collect();
    Ok(GenrtlModifiedActivityCoefficientsResult {
        gamma,
        ln_gamma,
        warnings,
    })
}

/// The same gamma without the public function's checks, for a phase that has already made
/// them and for the reference subsets the Henry arm evaluates.
pub(crate) fn modified_ln_gamma(
    components: &[String],
    rule: GenrtlRule,
    t: f64,
    x: &[f64],
) -> Result<Vec<f64>> {
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (base, _) = databank::mixture_of(&names, Cubic::Srk, None)?;
    let temperature = kelvins(t);
    let pressure = pascals(REFERENCE_PRESSURE_PA);
    match rule {
        GenrtlRule::HuronVidal => {
            let parameters = databank::huron_vidal_parameters(&names, Cubic::Srk, None)?;
            let mixture = base.with_mixing_rule(MixingRule::HuronVidal {
                kij: parameters.kij.clone(),
                hv_gij: parameters.hv_gij.clone(),
                hv_gij_t: parameters.hv_gij_t.clone(),
                hv_alpha: parameters.hv_alpha.clone(),
                hv_pairs: parameters.hv_pairs.clone(),
            });
            let reduced = mixture.reduced_parameters(temperature, pressure)?;
            Ok(hv_ln_gamma(
                x,
                reduced.t_kelvin,
                &reduced.a,
                &reduced.b,
                &parameters.kij,
                &parameters.hv_gij,
                &parameters.hv_gij_t,
                &parameters.hv_alpha,
                &parameters.hv_pairs,
                Cubic::Srk.hv_constant(),
            ))
        }
        GenrtlRule::WongSandler => {
            let parameters = databank::wong_sandler_parameters(&names, None)?;
            let mixture = base.with_mixing_rule(MixingRule::WongSandler {
                kij: parameters.kij.clone(),
                hv_gij: parameters.hv_gij.clone(),
                hv_gij_t: parameters.hv_gij_t.clone(),
                hv_alpha: parameters.hv_alpha.clone(),
                hv_pairs: parameters.hv_pairs.clone(),
            });
            let reduced = mixture.reduced_parameters(temperature, pressure)?;
            Ok(hv_ln_gamma(
                x,
                reduced.t_kelvin,
                &reduced.a,
                &reduced.b,
                &parameters.kij,
                &parameters.hv_gij,
                &parameters.hv_gij_t,
                &parameters.hv_alpha,
                &parameters.hv_pairs,
                Cubic::Srk.hv_constant(),
            ))
        }
    }
}
