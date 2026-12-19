//! Fluid packages that own the mixture construction a process model uses.
//!
//! NeqSim carries the thermodynamic system on the stream: a `SystemSrkEos` with classic
//! mixing and a `SystemSrkCPAstatoil` with mixing rule 10 are different fluids even when
//! the component names are the same. The process stream record has no EOS field, so the
//! package is stated explicitly here and passed by the model or template that owns it.

use azoth_core::{AzothError, Result};

use crate::Cubic;
use crate::alpha_term::CpaAlpha;
use crate::association::RdfForm;
use crate::databank::{self, Overlay};
use crate::mixture::Mixture;
use crate::molar_enthalpy_entropy::IdealGasModel;

/// A named equation-of-state package for a component slate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluidPackage {
    /// Classical SRK: ordinary `SystemSrkEos` with classic mixing.
    ClassicSrk,
    /// Statoil-CPA: `SystemSrkCPAstatoil`, mixing rule 10 with the Chapman RDF.
    ///
    /// The package carries the mixture, not NeqSim's physical-properties density surface:
    /// CPA volume correction is not applied to the molar volume or phase density this
    /// library reports from the captured states (`phase.getDensity()` is uncorrected).
    StatoilCpa,
}

impl FluidPackage {
    /// Parse the package spelling used by process models and templates.
    ///
    /// # Errors
    /// [`AzothError::InvalidInput`] for a name outside the supported packages.
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "classic_srk" => Ok(Self::ClassicSrk),
            "statoil_cpa" => Ok(Self::StatoilCpa),
            other => Err(AzothError::invalid_input(
                "fluid_package",
                format!("{other:?} is not a fluid package; use 'classic_srk' or 'statoil_cpa'"),
            )),
        }
    }

    /// The package's canonical name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::ClassicSrk => "classic_srk",
            Self::StatoilCpa => "statoil_cpa",
        }
    }

    /// Construct the mixture and ideal-gas model for `components`.
    ///
    /// # Errors
    /// Propagates [`databank::mixture_of`] and [`databank::associating_mixture_of`].
    pub fn mixture_of(
        self,
        components: &[&str],
        overlay: Option<&Overlay>,
    ) -> Result<(Mixture, IdealGasModel)> {
        match self {
            Self::ClassicSrk => databank::mixture_of(components, Cubic::Srk, overlay),
            Self::StatoilCpa => {
                let (fluid, ideal_gas) =
                    databank::associating_mixture_of(components, Cubic::Srk, overlay)?;
                Ok((
                    fluid
                        .with_rdf_form(RdfForm::Chapman)
                        .with_cpa_alpha(CpaAlpha::Statoil),
                    ideal_gas,
                ))
            }
        }
    }
}
