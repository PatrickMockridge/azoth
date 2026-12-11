"""The FEED risk register: HAZOP rows, open items and the headline gate.

The register joins what the HAZOP wrote with what the study still owes. It does not price a
risk by itself: a row carries a cost range only with a stated basis and source kind, and a
row with no coverage that affects a headline blocks the headline. A risk covered by the
estimate band or a stated contingency is carried with its residual, not hidden.
"""

from __future__ import annotations

from typing import Any

SCHEMA = "azoth.feed-risk/1"
COVERAGES = ("estimate-band", "contingency", "none")
STATUSES = ("open", "carried", "closed")
HEADLINE_METRICS = ("capex", "opex", "levelised", "npv")


def _seed(row: dict[str, Any]) -> dict[str, Any]:
    identifier = str(row.get("id") or "?")
    consequence = str(row.get("consequence") or row.get("deviation") or "")
    return {
        "id": identifier,
        "source": identifier,
        "category": "hazop",
        "title": consequence[:500],
        "status": "open",
        "owner": str(row.get("owner") or "process / safety"),
        "consequence": consequence,
        "affected": [],
        "coverage": "none",
        "gate": "none",
        "disposition_needed": True,
        "closure": {"evidence": ""},
        "links": [identifier],
    }


def _normalise(item: dict[str, Any]) -> dict[str, Any]:
    identifier = str(item.get("id") or "?")
    coverage = str(item.get("coverage", "none"))
    if coverage not in COVERAGES:
        raise ValueError(f"risk {identifier}: coverage must be one of {COVERAGES}")
    status = str(item.get("status", "open"))
    if status not in STATUSES:
        raise ValueError(f"risk {identifier}: status must be one of {STATUSES}")
    affected = [str(metric) for metric in item.get("affected", [])]
    gate = str(item.get("gate", "auto"))
    if gate == "auto":
        gate = (
            "blocks-headline"
            if coverage == "none" and any(metric in affected for metric in HEADLINE_METRICS)
            else "none"
        )
    row: dict[str, Any] = {
        "id": identifier,
        "source": str(item.get("source", identifier)),
        "category": str(item.get("category", "open-item")),
        "title": str(item.get("title", "")),
        "status": status,
        "owner": str(item.get("owner", "")),
        "consequence": str(item.get("consequence", "")),
        "affected": affected,
        "coverage": coverage,
        "gate": gate,
        "disposition_needed": bool(item.get("disposition_needed", False)),
        "closure": dict(item.get("closure") or {}),
        "links": [str(link) for link in item.get("links", [])],
    }
    if "probability" in item:
        probability = float(item["probability"])
        if not 0.0 <= probability <= 1.0:
            raise ValueError(f"risk {identifier}: probability must be 0..1")
        row["probability"] = probability
    if "cost_range" in item:
        cost = item["cost_range"]
        if not isinstance(cost, dict):
            raise ValueError(f"risk {identifier}: cost_range must be an object")
        for field in ("low", "high", "basis", "source_kind"):
            if field not in cost:
                raise ValueError(f"risk {identifier}: cost_range.{field} is required")
        if float(cost["low"]) > float(cost["high"]):
            raise ValueError(f"risk {identifier}: cost_range.low exceeds high")
        row["cost_range"] = {
            "low": float(cost["low"]),
            "high": float(cost["high"]),
            "basis": str(cost["basis"]),
            "source_kind": str(cost["source_kind"]),
            "unit": str(cost.get("unit", "MUSD")),
        }
    if "schedule_range_weeks" in item:
        row["schedule_range_weeks"] = [float(value) for value in item["schedule_range_weeks"]]
    return row


def build(
    worksheet: dict[str, Any],
    open_items: list[dict[str, Any]] | None = None,
) -> dict[str, Any]:
    """Join the HAZOP worksheet and the authored open items into one register."""
    rows: dict[str, dict[str, Any]] = {}
    for item in open_items or []:
        row = _normalise(item)
        rows[row["id"]] = row
    for hazop in worksheet.get("worksheet", []):
        identifier = str(hazop.get("id") or "?")
        risky = str(hazop.get("risk", "")).lower() in {"high", "medium"}
        open_row = str(hazop.get("status", "")).lower().startswith("open")
        if risky and open_row and identifier not in rows:
            rows[identifier] = _seed(hazop)
    register_rows = sorted(rows.values(), key=lambda row: row["id"])
    summary = {
        "total": len(register_rows),
        "open": sum(row["status"] == "open" for row in register_rows),
        "carried": sum(row["status"] == "carried" for row in register_rows),
        "closed": sum(row["status"] == "closed" for row in register_rows),
        "blocking": sum(row["gate"] == "blocks-headline" for row in register_rows),
    }
    return {
        "schema": SCHEMA,
        "case": str(worksheet.get("meta", {}).get("case", "")),
        "summary": summary,
        "risk": register_rows,
    }


def validate(register: dict[str, Any]) -> list[str]:
    """The register's findings: duplicate ids, uncovered high rows, missing bases."""
    findings: list[str] = []
    seen: set[str] = set()
    for row in register.get("risk", []):
        identifier = str(row.get("id"))
        if identifier in seen:
            findings.append(f"{identifier}: duplicate id")
        seen.add(identifier)
        coverage = str(row.get("coverage"))
        if row.get("disposition_needed") and row.get("status") != "closed":
            findings.append(
                f"{identifier}: open with no disposition (coverage, contingency or closure)"
            )
        if coverage == "contingency" and "cost_range" not in row:
            findings.append(f"{identifier}: contingency without a cost_range")
        if coverage == "none" and row.get("status") == "closed":
            findings.append(f"{identifier}: closed with no coverage and no closure basis")
        if row.get("status") == "closed" and not (row.get("closure") or {}).get("evidence"):
            findings.append(f"{identifier}: closed without closure evidence")
        if row.get("gate") == "blocks-headline" and row.get("status") == "closed":
            findings.append(f"{identifier}: closed but still gates the headline")
    return findings
