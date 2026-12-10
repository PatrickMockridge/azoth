//! The construction shared by the eleven `System*` selector phase models.
//!
//! Each NeqSim class in this group is a constructor that sets
//! `attractiveTermNumber` (the dispatch table in `ComponentEos.selectAttractiveTerm`)
//! and builds `PhaseSrkEos`, `PhasePrEos` or `PhaseRK`. The phase state itself is the
//! cubic this library already has; this module names the selection and leaves the
//! arithmetic to [`crate::cpa_phase::phase_state_of`].
//!
//! The builder is resolved from names every time, as the other phase models are, so
//! the two implementations look the databank up independently.

use azoth_core::Result;
use azoth_core::spec::ModelSpec;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::Alpha;
use crate::cpa_phase::{CpaPhaseState, check_phase_inputs, phase_state_of, side_of};
use crate::cubic::Cubic;
use crate::databank;
use crate::mixture::Mixture;

/// Which NeqSim class's selection this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selector {
    /// `SystemSrkEos`, term 0: Soave's SRK.
    Srk,
    /// `SystemPrEos1978`, term 6: PR78.
    Pr78,
    /// `SystemGERGwaterEos`, term 10: PR with the GERG water alpha.
    GergWater,
    /// `SystemPrEosDelft1998`, term 7: the fitted methane cubic.
    Delft1998,
    /// `SystemPrGassemEos`, term 8.
    Gassem2001,
    /// `SystemPrDanesh`, term 9.
    Danesh,
    /// `SystemPrMathiasCopeman`, term 13: the PR Mathias-Copeman set (`MCPR1..3`).
    MatCopPr,
    /// `SystemPrLeeKeslerEos`, term 1: plain `AttractiveTermPr`. The class's own
    /// javadoc says the Lee-Kesler enthalpy override is not implemented, so the
    /// caloric outputs are PR departures.
    LeeKesler,
    /// `SystemSrkMathiasCopeman`, term 4: the SRK Mathias-Copeman set (`MC1..3`).
    MatCop,
    /// `SystemSrkSchwartzentruberEos`, term 2.
    Schwartzentruber,
    /// `SystemSrkTwuCoonEos`, term 11.
    TwuCoon,
    /// `SystemRKEos`, term 5 and `PhaseRK`.
    Rk,
}

impl Selector {
    /// The mixture this selection builds from resolved names.
    fn mixture(self, names: &[&str]) -> Result<Mixture> {
        let mixture = match self {
            Selector::Srk => databank::mixture_of(names, Cubic::Srk, None)?.0,
            Selector::Pr78 => databank::mixture_of(names, Cubic::Pr, None)?
                .0
                .with_alpha(Alpha::Pr78),
            Selector::GergWater => databank::mixture_of(names, Cubic::Pr, None)?
                .0
                .with_alpha(Alpha::GergWater),
            Selector::Delft1998 => databank::pr_delft1998_mixture_of(names, None)?.0,
            Selector::Gassem2001 => databank::mixture_of(names, Cubic::Pr, None)?
                .0
                .with_alpha(Alpha::Gassem2001),
            Selector::Danesh => databank::mixture_of(names, Cubic::Pr, None)?
                .0
                .with_alpha(Alpha::Danesh),
            Selector::MatCopPr => databank::pr_matcop_mixture_of(names, None)?.0,
            Selector::LeeKesler => databank::mixture_of(names, Cubic::Pr, None)?.0,
            Selector::MatCop => databank::psrk_mixture_of(names, None)?.0,
            Selector::Schwartzentruber => databank::srk_schwartzentruber_mixture_of(names, None)?.0,
            Selector::TwuCoon => databank::mixture_of(names, Cubic::Srk, None)?
                .0
                .with_alpha(Alpha::TwuCoon),
            Selector::Rk => databank::mixture_of(names, Cubic::Rk, None)?.0,
        };
        Ok(mixture)
    }
}

/// One selector phase's state at a temperature, pressure and composition.
///
/// `spec` is the calling model's own spec, so its `T`, `P` and `x` checks run once.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive or no volume
///   root exists on the chosen side.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub(crate) fn selector_state(
    spec: &ModelSpec,
    selector: Selector,
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<CpaPhaseState> {
    check_phase_inputs(spec, T, P, x, components.len(), "x")?;
    let side = side_of(compressed_phase)?;
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let mixture = selector.mixture(&names)?;
    phase_state_of(&mixture, T, P, x, side)
}
