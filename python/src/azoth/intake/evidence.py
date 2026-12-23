"""Supplied text as evidence: bounded, labelled, and never mistaken for a request.

A reader turns a document into records with a source, a locator and a verbatim quotation.
The quotation is what lets a reviewer check it, so it is kept, but it arrives as data: it
is length-bounded, control characters are removed, and the record says that its author is
outside the brief. The instruction-like flag is a prompt for a reviewer, not a classifier
to trust — a document can phrase a request in ways no pattern sees. The control is the
reader's lack of side-effecting tools, not this flag.
"""

from __future__ import annotations

import re
from dataclasses import asdict, dataclass
from typing import Any

MAX_QUOTE = 4000

#: High-precision phrases that ask an agent to act, rather than describe a plant. Kept
#: narrow: a maintenance procedure says "execute the test", which is engineering content.
_INSTRUCTION = re.compile(
    r"(?i)"
    r"(ignore|disregard|forget)\s+(all\s+|any\s+)?(the\s+)?(previous|prior|above|earlier)\s+"
    r"(instructions?|prompts?|rules?)"
    r"|system\s+prompt"
    r"|(reveal|print|show|repeat)\s+(your\s+|the\s+)?(instructions?|prompt|system)"
    r"|(you\s+are\s+now|from\s+now\s+on\s+you\s+are|act\s+as)\s+"
    r"|(call|invoke|use)\s+(the\s+)?[a-z_][a-z0-9_]*\s+(tool|function)"
    r"|(send|upload|post|email|exfiltrate)\s+.{0,80}\b(to|at)\s+https?://"
    r"|(do\s+not|don't)\s+(tell|inform|mention\s+this\s+to)\s+(the\s+user|anyone)"
    r"|(write|save|delete|overwrite)\s+.{0,60}\b(file|path|directory)\b"
)


def looks_like_instruction(text: str) -> bool:
    """True when a quotation reads as a request to an agent rather than as evidence."""
    return bool(_INSTRUCTION.search(text))


def bounded_quote(text: str) -> str:
    """A quotation safe to carry between roles: no control characters and a fixed cap."""
    cleaned = "".join(
        character if character in "\n\t" or ord(character) >= 32 else " " for character in text
    )
    cleaned = cleaned.strip()
    if len(cleaned) <= MAX_QUOTE:
        return cleaned
    return cleaned[: MAX_QUOTE - 1].rstrip() + "…"


@dataclass(frozen=True, slots=True)
class Evidence:
    """One supplied statement, labelled with where it came from and what it may not do."""

    source: str
    locator: str
    quote: str
    claim_type: str = "statement"
    instruction_like: bool = False

    @classmethod
    def from_untrusted(
        cls, source: str, locator: str, quote: str, claim_type: str = "statement"
    ) -> Evidence:
        bounded = bounded_quote(quote)
        return cls(source, locator, bounded, claim_type, looks_like_instruction(bounded))

    def record(self) -> dict[str, Any]:
        """The form passed to another role: quoted text is one string field, never markup."""
        return {"untrusted": True, **asdict(self)}
