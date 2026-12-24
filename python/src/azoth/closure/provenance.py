"""Provenance records for the closure contract extension.

The closure layer is an explicit azoth extension, not a NeqSim port and not a
registered azoth calculation. Its record is ``specs/extensions/closure.toml``;
this module is the executable carrier of that record.
"""

from __future__ import annotations

from copy import deepcopy
from typing import Any, Final

SCHEMA_VERSION: Final = "1"

CLOSURE: Final[dict[str, Any]] = {
    "schema_version": SCHEMA_VERSION,
    "kind": "application-extension",
    "extension_status": (
        "explicit azoth extension accepted for the closure contract; "
        "not a NeqSim port and not a registered azoth calculation"
    ),
    "port_status": "not a NeqSim port; not a registered azoth calculation",
    "extension_record": "specs/extensions/closure.toml",
    "method_references": [
        "Golub, G. H.; Van Loan, C. F. (2013). Matrix Computations, 4th ed., "
        "Johns Hopkins University Press.",
        "Nocedal, J.; Wright, S. J. (2006). Numerical Optimization, 2nd ed., Springer.",
        "Griewank, A.; Walther, A. (2008). Evaluating Derivatives, 2nd ed., SIAM.",
    ],
    "registered_calculations": [],
    "limits": [
        "The certificate is local: it does not prove that the declared equations are the "
        "right physics or that a stationary state is a global optimum.",
        "Rank is numerical rank after declared scaling; a nearly singular mode is a free "
        "direction or a fold, not a closed state.",
        "A bound, clamp, floor or regulariser is not an equation unless it is a declared "
        "inequality with a multiplier and complementarity.",
    ],
}


def closure_provenance() -> dict[str, Any]:
    """Return a fresh provenance record for the closure extension."""
    return deepcopy(CLOSURE)
