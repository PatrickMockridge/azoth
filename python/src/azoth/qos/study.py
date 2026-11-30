"""Read a study descriptor and hold every value the packet can attest.

The descriptor is TOML. It names the brief, the deliverables, the numbered obligations, the
claims, the work items, the room messages and the two signatures. Paths are relative to the
descriptor and may not leave it. A bearer capability is refused before anything is hashed:
the room cap is the operator's secret, not packet content.

The schema is deliberately narrow. A calculation claim must name its card, its EOS and
whether it is the base case or a sensitivity; the rich-gas first pass is why that is not
optional. A claim without evidence is refused, and a "signed" study without both signatures
and a PASS or DISPENSED obligation is refused.
"""

from __future__ import annotations

import re
import tomllib
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Final, cast

from . import canonical
from .errors import SecretInPacket, StudyInvalid

__all__ = [
    "CLAIM_KINDS",
    "CLAIM_STATES",
    "CLAIM_VERDICTS",
    "EVIDENCE_KINDS",
    "MESSAGE_KINDS",
    "OBLIGATION_VERDICTS",
    "RGEN_ROLES",
    "SCHEMA_INPUT",
    "STUDY_STATUSES",
    "WORK_STATES",
    "Claim",
    "Deliverable",
    "Evidence",
    "Limits",
    "Message",
    "NextAction",
    "Obligation",
    "RgenRef",
    "Role",
    "Signature",
    "Study",
    "WorkItem",
    "load_study",
]

SCHEMA_INPUT: Final[str] = "azoth.qos-study-input/v1"

STUDY_STATUSES: Final[tuple[str, ...]] = ("draft", "partial", "signed")
OBLIGATION_VERDICTS: Final[tuple[str, ...]] = ("PASS", "FAIL", "BLOCKED", "DISPENSED")
CLAIM_KINDS: Final[tuple[str, ...]] = ("calculation", "rgen", "document", "review")
CLAIM_VERDICTS: Final[tuple[str, ...]] = ("supported", "partial", "unsupported", "withdrawn")
CLAIM_STATES: Final[tuple[str, ...]] = ("base", "sensitivity")
EVIDENCE_KINDS: Final[tuple[str, ...]] = ("document", "rgen", "harness", "calculation")
RGEN_ROLES: Final[tuple[str, ...]] = ("claim", "cross-check", "demonstration")
WORK_STATES: Final[tuple[str, ...]] = ("open", "claimed", "done", "blocked")
MESSAGE_KINDS: Final[tuple[str, ...]] = (
    "announce",
    "work-item",
    "claim",
    "challenge",
    "sign-off",
    "verify-request",
    "verify-result",
    "decision",
)
_SIGNATURE_METHODS: Final[tuple[str, ...]] = ("engineer-pair", "qos-chat", "manual")
_SECRET_KEYS: Final[frozenset[str]] = frozenset(
    {
        "api_key",
        "apikey",
        "cap",
        "capability",
        "private_key",
        "privatekey",
        "room_cap",
        "room_url",
        "roomcap",
        "roomurl",
        "secret",
        "token",
    }
)
_ID = re.compile(r"^[a-z0-9][a-z0-9-]*$")
_REF = re.compile(r"^[RCW]\d{2,}$")


@dataclass(frozen=True)
class Role:
    id: str
    name: str
    role: str
    organisation: str | None


@dataclass(frozen=True)
class Deliverable:
    name: str
    path: str
    hash: str
    size: int


@dataclass(frozen=True)
class Evidence:
    kind: str
    path: str | None
    hash: str | None
    size: int | None
    rgen_ref: str | None
    calc_id: str | None


@dataclass(frozen=True)
class Claim:
    id: str
    kind: str
    statement: str
    obligations: tuple[str, ...]
    verdict: str
    card: str | None
    eos: str | None
    state: str | None
    evidence: tuple[Evidence, ...]


@dataclass(frozen=True)
class Obligation:
    id: str
    text: str
    check: str
    verdict: str
    evidence: tuple[str, ...]
    originator: str
    checker: str


@dataclass(frozen=True)
class RgenRef:
    id: str
    path: str
    role: str
    note: str
    calc_id: str | None


@dataclass(frozen=True)
class WorkItem:
    id: str
    title: str
    owner: str
    checker: str
    state: str
    acceptance: str
    obligations: tuple[str, ...]


@dataclass(frozen=True)
class Message:
    id: str
    kind: str
    about: str
    text: str
    refs: tuple[str, ...]
    requires_response: bool


@dataclass(frozen=True)
class NextAction:
    owner: str
    action: str
    input: str
    output: str


@dataclass(frozen=True)
class Limits:
    status: str
    statement: str
    non_goals: tuple[str, ...]
    unresolved: tuple[str, ...]


@dataclass(frozen=True)
class Signature:
    name: str
    role: str
    statement: str
    at: str
    method: str | None = None


@dataclass(frozen=True)
class Study:
    id: str
    title: str
    project: str
    room_label: str
    status: str
    source: Path
    directory: Path
    brief_path: Path
    brief_title: str
    brief_text: str
    roles: tuple[Role, ...]
    deliverables: tuple[Deliverable, ...]
    obligations: tuple[Obligation, ...]
    claims: tuple[Claim, ...]
    rgen_refs: tuple[RgenRef, ...]
    work_items: tuple[WorkItem, ...]
    messages: tuple[Message, ...]
    next_actions: tuple[NextAction, ...]
    limits: Limits
    prepared_by: Signature | None
    checked_by: Signature | None
    extra_signatures: tuple[Signature, ...]

    def role_names(self) -> frozenset[str]:
        return frozenset(role.name for role in self.roles)

    def claim_ids(self) -> frozenset[str]:
        return frozenset(claim.id for claim in self.claims)

    def obligation_ids(self) -> frozenset[str]:
        return frozenset(obligation.id for obligation in self.obligations)

    def work_item_ids(self) -> frozenset[str]:
        return frozenset(item.id for item in self.work_items)


def _table(value: Any, path: str) -> Mapping[str, Any]:
    if not isinstance(value, dict):
        raise StudyInvalid(f"{path}: expected a table, got {type(value).__name__}")
    return cast("Mapping[str, Any]", value)


def _list(value: Any, path: str) -> list[Any]:
    if not isinstance(value, list):
        raise StudyInvalid(f"{path}: expected an array, got {type(value).__name__}")
    return value


def _string(
    table: Mapping[str, Any],
    key: str,
    path: str,
    *,
    default: str | None = None,
) -> str:
    value = table.get(key, default)
    if not isinstance(value, str) or value == "":
        raise StudyInvalid(f"{path}.{key}: expected a non-empty string")
    return value


def _optional_string(table: Mapping[str, Any], key: str, path: str) -> str | None:
    value = table.get(key)
    if value is None:
        return None
    if not isinstance(value, str):
        raise StudyInvalid(f"{path}.{key}: expected a string")
    return value


def _boolean(table: Mapping[str, Any], key: str, path: str, *, default: bool) -> bool:
    value = table.get(key, default)
    if not isinstance(value, bool):
        raise StudyInvalid(f"{path}.{key}: expected a boolean")
    return value


def _strings(table: Mapping[str, Any], key: str, path: str) -> tuple[str, ...]:
    values = table.get(key, [])
    if not isinstance(values, list):
        raise StudyInvalid(f"{path}.{key}: expected an array of strings")
    out: list[str] = []
    for index, value in enumerate(values):
        if not isinstance(value, str) or value == "":
            raise StudyInvalid(f"{path}.{key}[{index}]: expected a non-empty string")
        out.append(value)
    return tuple(out)


def _scan_secrets(value: Any, path: str) -> None:
    """Refuse a bearer capability or a secret-like key anywhere in the descriptor."""
    if isinstance(value, Mapping):
        for key, item in value.items():
            if isinstance(key, str) and key.lower() in _SECRET_KEYS:
                raise SecretInPacket(f"{path}.{key}: a secret must not enter a packet")
            _scan_secrets(item, f"{path}.{key}")
        return
    if isinstance(value, list):
        for index, item in enumerate(value):
            _scan_secrets(item, f"{path}[{index}]")
        return
    if isinstance(value, str) and "cap:" in value.lower():
        raise SecretInPacket(f"{path}: a capability token must not enter a packet")


def _resolve(directory: Path, raw: str, path: str, *, directory_expected: bool) -> Path:
    candidate = Path(raw)
    if candidate.is_absolute():
        raise StudyInvalid(f"{path}: must be relative to the study directory")
    root = directory.resolve()
    resolved = (root / candidate).resolve()
    if resolved != root and root not in resolved.parents:
        raise StudyInvalid(f"{path}: must stay inside the study directory")
    if directory_expected and not resolved.is_dir():
        raise StudyInvalid(f"{path}: {raw!r} is not a directory")
    if not directory_expected and not resolved.is_file():
        raise StudyInvalid(f"{path}: {raw!r} is not a file")
    return resolved


def _role(table: Mapping[str, Any], path: str) -> Role:
    return Role(
        id=_string(table, "id", path),
        name=_string(table, "name", path),
        role=_string(table, "role", path),
        organisation=_optional_string(table, "organisation", path),
    )


def _deliverable(directory: Path, table: Mapping[str, Any], path: str) -> Deliverable:
    name = _string(table, "name", path)
    raw = _string(table, "path", path)
    resolved = _resolve(directory, raw, f"{path}.path", directory_expected=False)
    data = resolved.read_bytes()
    return Deliverable(name=name, path=raw, hash=canonical.hash_bytes(data), size=len(data))


def _evidence(directory: Path, table: Mapping[str, Any], path: str) -> Evidence:
    kind = _string(table, "kind", path)
    if kind not in EVIDENCE_KINDS:
        raise StudyInvalid(f"{path}.kind: {kind!r} is not one of {EVIDENCE_KINDS}")
    raw = _optional_string(table, "path", path)
    rgen_ref = _optional_string(table, "rgen_ref", path)
    calc_id = _optional_string(table, "calc_id", path)
    if raw is not None:
        resolved = _resolve(directory, raw, f"{path}.path", directory_expected=False)
        data = resolved.read_bytes()
        digest = canonical.hash_bytes(data)
        size = len(data)
    else:
        digest = None
        size = None
    if raw is None and rgen_ref is None and calc_id is None:
        raise StudyInvalid(f"{path}: evidence must name a path, an rgen_ref or a calc_id")
    if kind == "rgen" and rgen_ref is None:
        raise StudyInvalid(f"{path}: an rgen evidence row must name rgen_ref")
    if kind == "calculation" and calc_id is None:
        raise StudyInvalid(f"{path}: a calculation evidence row must name calc_id")
    return Evidence(
        kind=kind,
        path=raw,
        hash=digest,
        size=size,
        rgen_ref=rgen_ref,
        calc_id=calc_id,
    )


def _claim(directory: Path, table: Mapping[str, Any], path: str) -> Claim:
    claim_id = _string(table, "id", path)
    kind = _string(table, "kind", path)
    if kind not in CLAIM_KINDS:
        raise StudyInvalid(f"{path}.kind: {kind!r} is not one of {CLAIM_KINDS}")
    verdict = _string(table, "verdict", path)
    if verdict not in CLAIM_VERDICTS:
        raise StudyInvalid(f"{path}.verdict: {verdict!r} is not one of {CLAIM_VERDICTS}")
    evidence_rows = _list(table.get("evidence", []), f"{path}.evidence")
    evidence = tuple(
        _evidence(directory, _table(row, f"{path}.evidence[{index}]"), f"{path}.evidence[{index}]")
        for index, row in enumerate(evidence_rows)
    )
    if not evidence:
        raise StudyInvalid(f"{path}: a claim without evidence is not a claim")
    card = _optional_string(table, "card", path)
    eos = _optional_string(table, "eos", path)
    state = _optional_string(table, "state", path)
    if kind == "calculation":
        for field, value in (("card", card), ("eos", eos), ("state", state)):
            if value is None or value == "":
                raise StudyInvalid(
                    f"{path}: a calculation claim must name {field}; the card and EOS are "
                    "part of the claim, not the report's prose"
                )
        if state not in CLAIM_STATES:
            raise StudyInvalid(f"{path}.state: {state!r} is not one of {CLAIM_STATES}")
    return Claim(
        id=claim_id,
        kind=kind,
        statement=_string(table, "statement", path),
        obligations=_strings(table, "obligations", path),
        verdict=verdict,
        card=card if kind == "calculation" else None,
        eos=eos if kind == "calculation" else None,
        state=state if kind == "calculation" else None,
        evidence=evidence,
    )


def _obligation(table: Mapping[str, Any], path: str) -> Obligation:
    verdict = _string(table, "verdict", path)
    if verdict not in OBLIGATION_VERDICTS:
        raise StudyInvalid(f"{path}.verdict: {verdict!r} is not one of {OBLIGATION_VERDICTS}")
    evidence = _strings(table, "evidence", path)
    if verdict == "PASS" and not evidence:
        raise StudyInvalid(f"{path}: a PASS obligation must name the claim that discharges it")
    return Obligation(
        id=_string(table, "id", path),
        text=_string(table, "text", path),
        check=_string(table, "check", path),
        verdict=verdict,
        evidence=evidence,
        originator=_optional_string(table, "originator", path) or "",
        checker=_optional_string(table, "checker", path) or "",
    )


def _rgen_ref(table: Mapping[str, Any], path: str) -> RgenRef:
    role = _string(table, "role", path)
    if role not in RGEN_ROLES:
        raise StudyInvalid(f"{path}.role: {role!r} is not one of {RGEN_ROLES}")
    return RgenRef(
        id=_string(table, "id", path),
        path=_string(table, "path", path),
        role=role,
        note=_optional_string(table, "note", path) or "",
        calc_id=_optional_string(table, "calc_id", path),
    )


def _work_item(table: Mapping[str, Any], path: str) -> WorkItem:
    state = _string(table, "state", path)
    if state not in WORK_STATES:
        raise StudyInvalid(f"{path}.state: {state!r} is not one of {WORK_STATES}")
    return WorkItem(
        id=_string(table, "id", path),
        title=_string(table, "title", path),
        owner=_string(table, "owner", path),
        checker=_string(table, "checker", path),
        state=state,
        acceptance=_string(table, "acceptance", path),
        obligations=_strings(table, "obligations", path),
    )


def _message(table: Mapping[str, Any], path: str) -> Message:
    kind = _string(table, "kind", path)
    if kind not in MESSAGE_KINDS:
        raise StudyInvalid(f"{path}.kind: {kind!r} is not one of {MESSAGE_KINDS}")
    return Message(
        id=_string(table, "id", path),
        kind=kind,
        about=_string(table, "about", path),
        text=_string(table, "text", path),
        refs=_strings(table, "refs", path),
        requires_response=_boolean(table, "requires_response", path, default=False),
    )


def _next_action(table: Mapping[str, Any], path: str) -> NextAction:
    return NextAction(
        owner=_string(table, "owner", path),
        action=_string(table, "action", path),
        input=_string(table, "input", path),
        output=_string(table, "output", path),
    )


def _signature(table: Mapping[str, Any], path: str, expected_role: str) -> Signature:
    role = _string(table, "role", path)
    if role != expected_role:
        raise StudyInvalid(f"{path}.role: expected {expected_role!r}, got {role!r}")
    return Signature(
        name=_string(table, "name", path),
        role=role,
        statement=_string(table, "statement", path),
        at=_string(table, "at", path),
    )


def _limits(table: Mapping[str, Any], path: str) -> Limits:
    status = _string(table, "status", path)
    if status not in STUDY_STATUSES:
        raise StudyInvalid(f"{path}.status: {status!r} is not one of {STUDY_STATUSES}")
    return Limits(
        status=status,
        statement=_string(table, "statement", path),
        non_goals=_strings(table, "non_goals", path),
        unresolved=_strings(table, "unresolved", path),
    )


def _check_ids(rows: Sequence[Any], path: str) -> None:
    seen: set[str] = set()
    for index, row in enumerate(rows):
        table = _table(row, f"{path}[{index}]")
        identifier = _string(table, "id", f"{path}[{index}]")
        if identifier in seen:
            raise StudyInvalid(f"{path}[{index}].id: duplicate {identifier!r}")
        seen.add(identifier)


def _validate(study: Study) -> None:
    obligations = study.obligation_ids()
    claims = study.claim_ids()
    work_items = study.work_item_ids()
    roles = study.role_names()
    rgen_ids = {ref.id for ref in study.rgen_refs}
    for obligation in study.obligations:
        for claim_id in obligation.evidence:
            if claim_id not in claims:
                raise StudyInvalid(f"{obligation.id}: evidence names unknown claim {claim_id!r}")
    for claim in study.claims:
        for obligation_id in claim.obligations:
            if obligation_id not in obligations:
                raise StudyInvalid(f"{claim.id}: names unknown obligation {obligation_id!r}")
        for evidence in claim.evidence:
            if evidence.rgen_ref is not None and evidence.rgen_ref not in rgen_ids:
                raise StudyInvalid(
                    f"{claim.id}: evidence names unknown rgen reference {evidence.rgen_ref!r}"
                )
    for item in study.work_items:
        for obligation_id in item.obligations:
            if obligation_id not in obligations:
                raise StudyInvalid(f"{item.id}: names unknown obligation {obligation_id!r}")
        if item.owner not in roles:
            raise StudyInvalid(f"{item.id}: owner {item.owner!r} is not a declared role name")
        if item.checker not in roles:
            raise StudyInvalid(f"{item.id}: checker {item.checker!r} is not a declared role name")
    for message in study.messages:
        for ref in message.refs:
            if _REF.match(ref):
                if ref.startswith("R") and ref not in obligations:
                    raise StudyInvalid(f"{message.id}: names unknown obligation {ref!r}")
                if ref.startswith("C") and ref not in claims:
                    raise StudyInvalid(f"{message.id}: names unknown claim {ref!r}")
                if ref.startswith("W") and ref not in work_items:
                    raise StudyInvalid(f"{message.id}: names unknown work item {ref!r}")
    if study.status == "signed":
        if study.prepared_by is None or study.checked_by is None:
            raise StudyInvalid("a signed study needs prepared_by and checked_by")
        for signature in (study.prepared_by, study.checked_by):
            if signature.name not in roles:
                raise StudyInvalid(
                    f"{signature.role}: {signature.name!r} is not a declared role name"
                )
        for obligation in study.obligations:
            if obligation.verdict not in ("PASS", "DISPENSED"):
                raise StudyInvalid(
                    f"a signed study needs every obligation PASS or DISPENSED; "
                    f"{obligation.id} is {obligation.verdict}"
                )


def load_study(path: Path) -> Study:
    """Read and validate a study descriptor."""
    try:
        raw = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise StudyInvalid(f"{path}: {error}") from error
    if raw.get("schema") != SCHEMA_INPUT:
        raise StudyInvalid(f"{path}: schema must be {SCHEMA_INPUT!r}")
    _scan_secrets(raw, str(path))

    directory = path.resolve().parent
    identifier = _string(raw, "id", str(path))
    if not _ID.match(identifier):
        raise StudyInvalid(f"{path}.id: {identifier!r} is not a lowercase slug")
    status = _string(raw, "status", str(path))
    if status not in STUDY_STATUSES:
        raise StudyInvalid(f"{path}.status: {status!r} is not one of {STUDY_STATUSES}")
    brief_raw = _string(raw, "brief", str(path), default="brief.md")
    brief_path = _resolve(directory, brief_raw, f"{path}.brief", directory_expected=False)
    brief_text = brief_path.read_text(encoding="utf-8")
    brief_title = _optional_string(raw, "brief_title", str(path)) or _string(
        raw, "title", str(path)
    )

    roles_raw = _list(raw.get("roles", []), f"{path}.roles")
    _check_ids(roles_raw, f"{path}.roles")
    roles = tuple(
        _role(_table(row, f"{path}.roles[{index}]"), f"{path}.roles[{index}]")
        for index, row in enumerate(roles_raw)
    )
    if not roles:
        raise StudyInvalid(f"{path}.roles: at least one role is required")

    deliverables_raw = _list(raw.get("deliverables", []), f"{path}.deliverables")
    deliverables = tuple(
        _deliverable(
            directory, _table(row, f"{path}.deliverables[{index}]"), f"{path}.deliverables[{index}]"
        )
        for index, row in enumerate(deliverables_raw)
    )

    obligations_raw = _list(raw.get("obligations", []), f"{path}.obligations")
    _check_ids(obligations_raw, f"{path}.obligations")
    obligations = tuple(
        _obligation(_table(row, f"{path}.obligations[{index}]"), f"{path}.obligations[{index}]")
        for index, row in enumerate(obligations_raw)
    )
    if not obligations:
        raise StudyInvalid(f"{path}.obligations: at least one obligation is required")

    claims_raw = _list(raw.get("claims", []), f"{path}.claims")
    _check_ids(claims_raw, f"{path}.claims")
    claims = tuple(
        _claim(directory, _table(row, f"{path}.claims[{index}]"), f"{path}.claims[{index}]")
        for index, row in enumerate(claims_raw)
    )

    rgen_raw = _list(raw.get("rgen", []), f"{path}.rgen")
    _check_ids(rgen_raw, f"{path}.rgen")
    rgen_refs = tuple(
        _rgen_ref(_table(row, f"{path}.rgen[{index}]"), f"{path}.rgen[{index}]")
        for index, row in enumerate(rgen_raw)
    )

    work_raw = _list(raw.get("work_items", []), f"{path}.work_items")
    _check_ids(work_raw, f"{path}.work_items")
    work_items = tuple(
        _work_item(_table(row, f"{path}.work_items[{index}]"), f"{path}.work_items[{index}]")
        for index, row in enumerate(work_raw)
    )

    messages_raw = _list(raw.get("messages", []), f"{path}.messages")
    _check_ids(messages_raw, f"{path}.messages")
    messages = tuple(
        _message(_table(row, f"{path}.messages[{index}]"), f"{path}.messages[{index}]")
        for index, row in enumerate(messages_raw)
    )

    next_raw = _list(raw.get("next_actions", []), f"{path}.next_actions")
    next_actions = tuple(
        _next_action(_table(row, f"{path}.next_actions[{index}]"), f"{path}.next_actions[{index}]")
        for index, row in enumerate(next_raw)
    )

    limits_table = raw.get("limits")
    if limits_table is None:
        raise StudyInvalid(f"{path}.limits: a limits table is required")
    limits = _limits(_table(limits_table, f"{path}.limits"), f"{path}.limits")

    prepared_by = None
    if raw.get("prepared_by") is not None:
        prepared_by = _signature(
            _table(raw["prepared_by"], f"{path}.prepared_by"),
            f"{path}.prepared_by",
            "originator",
        )
    checked_by = None
    if raw.get("checked_by") is not None:
        checked_by = _signature(
            _table(raw["checked_by"], f"{path}.checked_by"),
            f"{path}.checked_by",
            "checker",
        )

    extra_raw = _list(raw.get("signatures", []), f"{path}.signatures")
    extra: list[Signature] = []
    for index, row in enumerate(extra_raw):
        table = _table(row, f"{path}.signatures[{index}]")
        method = _string(table, "method", f"{path}.signatures[{index}]")
        if method not in _SIGNATURE_METHODS:
            raise StudyInvalid(
                f"{path}.signatures[{index}].method: {method!r} is not one of {_SIGNATURE_METHODS}"
            )
        extra.append(
            Signature(
                name=_string(table, "name", f"{path}.signatures[{index}]"),
                role=_string(table, "role", f"{path}.signatures[{index}]"),
                statement=_string(table, "statement", f"{path}.signatures[{index}]"),
                at=_string(table, "at", f"{path}.signatures[{index}]"),
                method=method,
            )
        )

    study = Study(
        id=identifier,
        title=_string(raw, "title", str(path)),
        project=_string(raw, "project", str(path)),
        room_label=_string(raw, "room_label", str(path)),
        status=status,
        source=path.resolve(),
        directory=directory,
        brief_path=brief_path,
        brief_title=brief_title,
        brief_text=brief_text,
        roles=roles,
        deliverables=deliverables,
        obligations=obligations,
        claims=claims,
        rgen_refs=rgen_refs,
        work_items=work_items,
        messages=messages,
        next_actions=next_actions,
        limits=limits,
        prepared_by=prepared_by,
        checked_by=checked_by,
        extra_signatures=tuple(extra),
    )
    _validate(study)
    return study
