//! `eos.furst_electrolyte_phase` - the phase state of a Fürst electrolyte fluid.
//!
//! Spec: `specs/models/eos/furst_electrolyte_phase.toml`. A *direct* model: the root is
//! solved by the shared cubic-plus-pressure iteration and there is no outer loop, so no
//! `algorithm` block.
//!
//! NeqSim's `SystemFurstElectrolyteEos`, which is an SRK cubic with Schwartzentruber's
//! attractive term for every component, carrying **three additive Helmholtz terms** whose
//! pressure moves the root:
//!
//! ```text
//! F = F_SRK + FSR2 sr2On + FLR lrOn + FBorn bornOn
//! ```
//!
//! the short-range `W` term, the MSA long-range term, and the Born solvation term. The
//! arithmetic is [`crate::furst_electrolyte`]'s; this module is the databank resolution, the
//! mixing rule the system installs, and the root.
//!
//! # What this model does not have
//!
//! **No flash.** `eos.pt_flash`'s Jacobian is `d ln phi / d n`, which the Huron-Vidal mixing
//! rule this system installs refuses - that derivative is the excess Gibbs energy's second
//! derivative. The boundary is the one `eos.umr_cpa_phase` and `eos.soreide_whitson_phase`
//! sit behind, so the cases record phase states at compositions NeqSim reports.
//!
//! **The caloric departure includes the electrolyte terms.** `h_dep_rt` adds the negative
//! `T d(F_FSR2 + F_FLR + F_FBorn)/dT` at constant volume, and `s_dep_r` follows from the
//! Gibbs identity.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::model_gen;
use crate::results::FurstElectrolytePhaseResult;

/// The same state as [`furst_electrolyte_phase`], with the caloric departure from the
/// same Helmholtz evaluation.
///
/// **This is an explicit azoth extension surface, not a registered calculation output.**
/// It is declared by `specs/extensions/electrolyte_contract.toml` and exists for the
/// reactive-electrolyte contract, which needs caloric departure alongside fugacities.
/// The registered `eos.furst_electrolyte_phase` result remains the public ported
/// calculation and does not carry these fields.
///
/// The electrolyte contribution to `cp` is not differentiated yet, so
/// [`FurstElectrolyteState::cp_departure_r`] is `None` rather than a cubic-only number
/// presented as the whole departure.
#[derive(Debug, Clone, PartialEq)]
pub struct FurstElectrolyteState {
    /// Compressibility factor at the chosen root.
    pub z_factor: f64,
    /// Fugacity coefficients, as logarithms.
    pub ln_phi: Vec<f64>,
    /// Molar volume `Z R T / P`, in m3/mol.
    pub molar_volume: f64,
    /// The residual enthalpy over `R T`.
    pub h_departure_rt: f64,
    /// The residual entropy over `R`.
    pub s_departure_r: f64,
    /// The residual heat capacity over `R`, absent while the electrolyte term is not
    /// differentiated.
    pub cp_departure_r: Option<f64>,
    /// Caveats from the model.
    pub warnings: Vec<azoth_core::Warning>,
}

/// The full Fürst electrolyte state at a temperature, pressure and composition.
///
/// # Errors
/// As [`furst_electrolyte_phase`].
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn furst_electrolyte_full_state(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<FurstElectrolyteState> {
    let spec = &model_gen::FURST_ELECTROLYTE_PHASE_SPEC;
    let mut warnings = Vec::new();
    azoth_core::apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let n = components.len();
    if x.len() != n {
        return Err(azoth_core::AzothError::invalid_input(
            "x",
            format!("a mixture of {n} components has {} mole fractions", x.len()),
        ));
    }
    let sum: f64 = x.iter().sum();
    if (sum - 1.0).abs() > 1.0e-09 {
        return Err(azoth_core::AzothError::invalid_input(
            "x",
            format!(
                "the mole fractions sum to {sum}, not to one. Renormalising them here \
                 would make a composition error invisible in every number downstream, so \
                 it is refused instead"
            ),
        ));
    }

    let side = crate::cpa_phase::side_of(compressed_phase)?;
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _) = crate::furst_electrolyte::furst_mixture_of(
        &names,
        crate::furst_dielectric::MixingRule::default_for_the_model(),
        None,
    )?;
    let reduced = mixture.reduced_parameters(T, P)?;
    warnings.extend(reduced.warnings.iter().cloned());
    let state = mixture.phase_state(&reduced, x, side)?;

    Ok(FurstElectrolyteState {
        z_factor: state.z,
        ln_phi: state.ln_phi,
        molar_volume: state.z * crate::pr_molar_volume::MOLAR_GAS_CONSTANT * T.value / P.value,
        h_departure_rt: state.h_dep_rt,
        s_departure_r: state.s_dep_r,
        cp_departure_r: None,
        warnings,
    })
}

/// One Fürst electrolyte phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is not one entry per component or is
///   not a composition, a name is not in the databank, or `compressed_phase` is neither
///   root's spelling.
/// * [`azoth_core::AzothError::PropertyUnavailable`] if a component carries no heat-capacity
///   coefficients.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume root
///   exists above the mixture's covolume.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn furst_electrolyte_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<FurstElectrolytePhaseResult> {
    let state = furst_electrolyte_full_state(components, T, P, x, compressed_phase)?;
    Ok(FurstElectrolytePhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        warnings: state.warnings,
    })
}
