"""ISA-5.1 tag parsing for the knowledge graph.

The parser is the design engine's (`azoth.pnid.design.isa`), so the drawing
generator and the graph reader read every tag the same way. This module exists
only so the graph package's imports stay local.
"""

from __future__ import annotations

from azoth.pnid.design.isa import (
    ISA_FUNCTIONS,
    ISA_MEASURED,
    ISA_VARIABLE_MODIFIERS,
    ROLE_ORDER,
    SENSING_ROLES,
    TAG_CANDIDATE,
    IsaTag,
    normalize_label,
    normalize_tag,
    parse_isa_tag,
)

__all__ = [
    "ISA_FUNCTIONS",
    "ISA_MEASURED",
    "ISA_VARIABLE_MODIFIERS",
    "ROLE_ORDER",
    "SENSING_ROLES",
    "TAG_CANDIDATE",
    "IsaTag",
    "normalize_label",
    "normalize_tag",
    "parse_isa_tag",
]
