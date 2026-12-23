"""Provenance records for the reactive-electrolyte contract extension.

The reactive-electrolyte contract is an explicit azoth extension, not a NeqSim
port and not a registered azoth calculation. Its record is
``specs/extensions/electrolyte_contract.toml``; this module is the executable
carrier of that record.
"""

from __future__ import annotations

from copy import deepcopy
from typing import Any, Final

SCHEMA_VERSION: Final = "1"

ELECTROLYTE_CONTRACT: Final[dict[str, Any]] = {
    "schema_version": SCHEMA_VERSION,
    "kind": "application-extension",
    "extension_status": (
        "explicit azoth extension accepted for the reactive-electrolyte contract; "
        "not a NeqSim port and not a registered azoth calculation"
    ),
    "port_status": "not a NeqSim port; not a registered azoth calculation",
    "extension_record": "specs/extensions/electrolyte_contract.toml",
    "method_references": [
        "Gibbs energy minimisation at fixed T and P with element and charge balances; "
        "chemical potentials equal element potentials at equilibrium.",
        "Tangent-plane-distance trial-phase stationarity at fixed element and charge inventory.",
        "Furst, W.; Renon, H. (1993). AIChE Journal 39(2), 335-343; Schwartzentruber and "
        "Renon (1989); Huron and Vidal (1979) for the electrolyte phase model already "
        "ported as eos.furst_electrolyte_phase.",
    ],
    "registered_calculations": ["eos.furst_electrolyte_phase"],
    "limits": [
        "Only fixed-phase TP equilibrium and trial-phase stability are implemented; the "
        "other directions in docs/src/architecture/reactive-electrolyte-contract.md are "
        "stated and refused, not approximated.",
        "The caloric departure from azoth_eos::furst_electrolyte_full_state is an "
        "extension surface from the same Helmholtz evaluation; it is not a registered "
        "calculation output and has no NeqSim capture of its own.",
        "The Python mirror uses the declared extension reference route for the "
        "electrolyte phase state; it is not a registered EOS result boundary.",
        "The full trace-brine capture is refused at its near-singular spectator-ion "
        "charge mode until the charge formulation is reformulated.",
    ],
}


def electrolyte_contract_provenance() -> dict[str, Any]:
    """Return a fresh provenance record for the reactive-electrolyte extension."""
    return deepcopy(ELECTROLYTE_CONTRACT)
