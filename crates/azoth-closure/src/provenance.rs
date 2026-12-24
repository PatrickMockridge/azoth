//! Provenance carried by every closure certificate.
//!
//! The closure layer is an explicit azoth extension, not a NeqSim port. Its record is
//! `specs/extensions/closure.toml`; this module is the executable carrier of that
//! record. It does not claim a NeqSim class or a registered calculation id.

/// The provenance block carried by a closure result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionProvenance {
    /// The provenance kind, always `application-extension`.
    pub kind: &'static str,
    /// The recorded extension decision and its limits.
    pub extension_status: &'static str,
    /// The port status, which never claims a registered azoth calculation.
    pub port_status: &'static str,
    /// The extension register record behind this surface.
    pub extension_record: &'static str,
    /// The published methods the extension cites.
    pub method_references: &'static [&'static str],
    /// Registered azoth calculations this extension uses, if any.
    pub registered_calculations: &'static [&'static str],
    /// The explicit limits of the extension.
    pub limits: &'static [&'static str],
}

/// The closure contract's recorded provenance.
pub const CLOSURE_PROVENANCE: ExtensionProvenance = ExtensionProvenance {
    kind: "application-extension",
    extension_status: "explicit azoth extension accepted for the closure contract; not a NeqSim port and not a registered azoth calculation",
    port_status: "not a NeqSim port; not a registered azoth calculation",
    extension_record: "specs/extensions/closure.toml",
    method_references: &[
        "Golub, G. H.; Van Loan, C. F. (2013). Matrix Computations, 4th ed., Johns Hopkins University Press.",
        "Nocedal, J.; Wright, S. J. (2006). Numerical Optimization, 2nd ed., Springer.",
        "Griewank, A.; Walther, A. (2008). Evaluating Derivatives, 2nd ed., SIAM.",
    ],
    registered_calculations: &[],
    limits: &[
        "The certificate is local: it does not prove that the declared equations are the right physics or that a stationary state is a global optimum.",
        "Rank is numerical rank after declared scaling; a nearly singular mode is a free direction or a fold, not a closed state.",
        "A bound, clamp, floor or regulariser is not an equation unless it is a declared inequality with a multiplier and complementarity.",
    ],
};

/// Return the closure contract's recorded provenance.
#[must_use]
pub fn closure_provenance() -> ExtensionProvenance {
    CLOSURE_PROVENANCE
}
