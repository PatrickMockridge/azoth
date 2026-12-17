"""``process.chemical_compatibility_assessor`` - compatibility of production chemicals.

As NeqSim's ``ChemicalCompatibilityAssessor`` over ``ChemicalInteractionRule`` and the bundled
``chemical_compatibility_rules.csv``. Spec:
``specs/models/process/chemical_compatibility_assessor.toml``

The Python twin of ``crates/azoth-process/src/models/chemical_compatibility_assessor.rs``.
"""

from __future__ import annotations

import csv
import io
import math
from dataclasses import dataclass
from functools import cache
from typing import Any, cast

from azoth._data import find
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.record_outputs_gen import (
    CompatibilityIssueRow,
    CompatibilityMatrixRow,
    CompatibilityStabilityRow,
    CompatibilityStandardRow,
)
from azoth.core.result import (
    ChemicalCompatibilityAssessorResult,
    CompatibilitySeverity,
    CompatibilityVerdict,
    MatrixLabel,
)
from azoth.core.units import Q, input_records_to_si, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "process.chemical_compatibility_assessor"
TABLE_PATH = "data/chemistry/chemical_compatibility_rules.csv"

_CHEMICAL_TYPES = {
    "scale_inhibitor": "SCALE_INHIBITOR",
    "corrosion_inhibitor": "CORROSION_INHIBITOR",
    "hydrate_inhibitor_thermodynamic": "HYDRATE_INHIBITOR_THERMODYNAMIC",
    "hydrate_inhibitor_ldhi": "HYDRATE_INHIBITOR_LDHI",
    "demulsifier": "DEMULSIFIER",
    "wax_inhibitor": "WAX_INHIBITOR",
    "asphaltene_inhibitor": "ASPHALTENE_INHIBITOR",
    "biocide": "BIOCIDE",
    "oxygen_scavenger": "OXYGEN_SCAVENGER",
    "h2s_scavenger": "H2S_SCAVENGER",
    "antifoam": "ANTIFOAM",
    "drag_reducer": "DRAG_REDUCER",
    "ph_adjuster": "PH_ADJUSTER",
    "acid": "ACID",
    "chelant": "CHELANT",
    "other": "OTHER",
}

_SEVERITY_RANK = {
    CompatibilitySeverity.HIGH: 0,
    CompatibilitySeverity.MEDIUM: 1,
    CompatibilitySeverity.LOW: 2,
    CompatibilitySeverity.INFO: 3,
}


@dataclass(frozen=True, slots=True)
class InteractionRule:
    """One interaction rule, in file order."""

    chemical1_type: str
    chemical1_ingredient: str
    chemical2_type: str
    chemical2_ingredient: str
    condition: str
    severity: str
    mechanism: str
    mitigation: str


@dataclass(frozen=True, slots=True)
class _PreparedChemical:
    name: str
    chemical_type: str
    active_ingredient: str
    min_temperature_c: float
    max_temperature_c: float


@cache
def table() -> tuple[InteractionRule, ...]:
    """The compiled rules, parsed once in file order."""
    text = find(TABLE_PATH).read_text(encoding="utf-8")
    rows: list[InteractionRule] = []
    for record in csv.DictReader(io.StringIO(text)):
        rows.append(
            InteractionRule(
                chemical1_type=record["chemical1type"].strip(),
                chemical1_ingredient=record["chemical1ingredient"].strip(),
                chemical2_type=record["chemical2type"].strip(),
                chemical2_ingredient=record["chemical2ingredient"].strip(),
                condition=record["condition"].strip(),
                severity=record["severity"].strip(),
                mechanism=record["mechanism"].strip(),
                mitigation=record["mitigation"].strip(),
            )
        )
    return tuple(rows)


def _spec() -> dict[str, Any]:
    from azoth._models_gen import model

    return model(MODEL_ID)


def is_environment_rule(rule: InteractionRule) -> bool:
    """The second operand type starts with ``water_`` or ``material_``, case-sensitively."""
    return rule.chemical2_type.startswith(("water_", "material_"))


def operand_matches(
    type_spec: str,
    ingredient_spec: str,
    chemical_type: str,
    active_ingredient: str,
) -> bool:
    """``matchOperand``: wildcards, the alias, and case-insensitive comparison."""
    if type_spec != "*":
        spec = "HYDRATE_INHIBITOR_THERMODYNAMIC" if type_spec == "THERMODYNAMIC_HHI" else type_spec
        if chemical_type.lower() != spec.lower():
            return False
    return ingredient_spec in ("*", "") or active_ingredient.lower() == ingredient_spec.lower()


def rule_matches(
    rule: InteractionRule,
    a_type: str,
    a_ingredient: str,
    b_type: str,
    b_ingredient: str,
) -> bool:
    """``matches(a, b)``: forward or reverse operand match."""
    forward = operand_matches(
        rule.chemical1_type, rule.chemical1_ingredient, a_type, a_ingredient
    ) and operand_matches(rule.chemical2_type, rule.chemical2_ingredient, b_type, b_ingredient)
    reverse = operand_matches(
        rule.chemical1_type, rule.chemical1_ingredient, b_type, b_ingredient
    ) and operand_matches(rule.chemical2_type, rule.chemical2_ingredient, a_type, a_ingredient)
    return forward or reverse


def unary_matches(rule: InteractionRule, chemical_type: str, active_ingredient: str) -> bool:
    """``matches(a, null)``: only operand 1 is tested."""
    return operand_matches(
        rule.chemical1_type, rule.chemical1_ingredient, chemical_type, active_ingredient
    )


def check_threshold(spec: str, key: str, value: float) -> bool | None:
    """``checkThreshold``; ``None`` is the class's empty-body throw."""
    if not spec.startswith(key):
        return False
    body = spec[len(key) :]
    op = body[0] if body else ">"
    if op in (">", "<"):
        if not body:
            return None
        rest = body[1:]
    else:
        rest = body
    digits: list[str] = []
    for char in rest:
        if (char.isascii() and char.isdigit()) or char in (".", "-"):
            digits.append(char)
        else:
            break
    try:
        threshold = float("".join(digits))
    except ValueError:
        return False
    return value < threshold if op == "<" else value > threshold


def _material_threshold_matches(spec: str, temperature_c: float) -> bool:
    if spec == "" or spec == "*":
        return True
    if spec.startswith("T"):
        return bool(check_threshold(spec, "T", temperature_c))
    return False


def environment_matches(
    rule: InteractionRule,
    temperature_c: float,
    calcium_mgl: float,
    iron_mgl: float,
    bicarbonate_mgl: float,
    material: str,
) -> bool:
    """``environmentMatches``: the five supported tags; every other tag is false."""
    if not is_environment_rule(rule):
        return False
    spec = rule.chemical2_ingredient.strip()
    tag = rule.chemical2_type
    if tag == "water_high_temperature":
        return bool(check_threshold(spec, "T", temperature_c))
    if tag == "water_high_calcium":
        return bool(check_threshold(spec, "Ca", calcium_mgl))
    if tag == "water_high_iron":
        return bool(check_threshold(spec, "Fe", iron_mgl))
    if tag == "water_high_carbonate":
        return bool(check_threshold(spec, "HCO3", bicarbonate_mgl))
    if tag == "material_carbon_steel":
        if not material or "carbon" not in material.lower():
            return False
        return _material_threshold_matches(spec, temperature_c)
    return False


def _severity_from_name(name: str) -> CompatibilitySeverity:
    if name == "HIGH":
        return CompatibilitySeverity.HIGH
    if name == "MEDIUM":
        return CompatibilitySeverity.MEDIUM
    if name == "LOW":
        return CompatibilitySeverity.LOW
    return CompatibilitySeverity.INFO


def _matrix_label(severity: CompatibilitySeverity) -> MatrixLabel:
    return {
        CompatibilitySeverity.HIGH: MatrixLabel.HIGH,
        CompatibilitySeverity.MEDIUM: MatrixLabel.MEDIUM,
        CompatibilitySeverity.LOW: MatrixLabel.LOW,
        CompatibilitySeverity.INFO: MatrixLabel.INFO,
    }[severity]


def _label_rank(label: MatrixLabel) -> int:
    return {
        MatrixLabel.HIGH: 0,
        MatrixLabel.MEDIUM: 1,
        MatrixLabel.LOW: 2,
        MatrixLabel.INFO: 3,
        MatrixLabel.SELF: 4,
        MatrixLabel.OK: 4,
    }[label]


def _set_matrix_cell(
    matrix: dict[str, dict[str, MatrixLabel]],
    row_key: str,
    column_key: str,
    label: MatrixLabel,
) -> None:
    row = matrix.get(row_key)
    if row is None:
        return
    existing = row.get(column_key)
    if existing is None or existing == MatrixLabel.OK or _label_rank(label) < _label_rank(existing):
        row[column_key] = label


def _update_matrix(
    matrix: dict[str, dict[str, MatrixLabel]],
    a: str,
    b: str,
    label: MatrixLabel,
) -> None:
    _set_matrix_cell(matrix, a, b, label)
    _set_matrix_cell(matrix, b, a, label)


def _java_double(value: float) -> str:
    if math.isnan(value):
        return "NaN"
    if math.isinf(value):
        return "Infinity" if value > 0 else "-Infinity"
    text = repr(value)
    if "e" in text:
        mantissa, exponent = text.split("e", 1)
        if "." not in mantissa:
            mantissa += ".0"
        return f"{mantissa}E{exponent.lstrip('+')}"
    return text


def chemical_compatibility_assessor(
    chemicals: list[dict[str, Any]],
    temperature: Q,
    calcium: Q,
    iron: Q,
    bicarbonate: Q,
    material: str,
) -> ChemicalCompatibilityAssessorResult:
    """The compatibility assessment of a set of production chemicals.

    Raises:
        InvalidInputError: for a chemical type outside the spec's enum.
    """
    spec = _spec()
    warnings: list[Warning] = []
    values = {
        name: input_to_si(spec, name, value)
        for name, value in {
            "temperature": temperature,
            "calcium": calcium,
            "iron": iron,
            "bicarbonate": bicarbonate,
        }.items()
    }
    apply_checks(checks_for(spec).on_input, values.get, warnings)
    rows = cast("list[dict[str, Any]]", input_records_to_si(spec, "chemicals", chemicals))

    prepared: list[_PreparedChemical] = []
    for row in rows:
        raw_type = str(row["chemical_type"])
        try:
            chemical_type = _CHEMICAL_TYPES[raw_type]
        except KeyError as error:
            raise InvalidInputError("chemicals", f"Unknown chemical type: {raw_type}") from error
        prepared.append(
            _PreparedChemical(
                name=str(row["name"]),
                chemical_type=chemical_type,
                active_ingredient=str(row["active_ingredient"]),
                min_temperature_c=float(row["min_temperature"]) - 273.15,
                max_temperature_c=float(row["max_temperature"]) - 273.15,
            )
        )

    temperature_c = float(values["temperature"]) - 273.15
    calcium_mgl = float(values["calcium"]) * 1000.0
    iron_mgl = float(values["iron"]) * 1000.0
    bicarbonate_mgl = float(values["bicarbonate"]) * 1000.0

    issues: list[CompatibilityIssueRow] = []
    highest = CompatibilitySeverity.INFO

    def add_issue(
        chemical1: str,
        chemical2: str,
        category: str,
        mechanism: str,
        mitigation: str,
        severity: CompatibilitySeverity,
    ) -> None:
        nonlocal highest
        issues.append(
            CompatibilityIssueRow(
                category=category,
                severity=severity,
                chemical1=chemical1,
                chemical2=chemical2,
                mechanism=mechanism,
                mitigation=mitigation,
            )
        )
        if _SEVERITY_RANK[severity] < _SEVERITY_RANK[highest]:
            highest = severity

    matrix: dict[str, dict[str, MatrixLabel]] = {}
    stability: dict[str, bool] = {}
    for i, a in enumerate(prepared):
        row = {
            b.name: MatrixLabel.SELF if i == j else MatrixLabel.OK for j, b in enumerate(prepared)
        }
        matrix[a.name] = row
        stable = a.min_temperature_c <= temperature_c <= a.max_temperature_c
        stability[a.name] = stable
        if not stable:
            add_issue(
                a.name,
                "",
                "Thermal stability exceeded",
                f"Chemical {a.name} has stability range "
                f"[{_java_double(a.min_temperature_c)}, {_java_double(a.max_temperature_c)}] C; "
                f"operating temperature is {_java_double(temperature_c)} C",
                "Switch to a chemistry rated for the operating temperature",
                CompatibilitySeverity.HIGH,
            )

    for i, a in enumerate(prepared):
        for b in prepared[i + 1 :]:
            for rule in table():
                if is_environment_rule(rule):
                    continue
                if rule_matches(
                    rule,
                    a.chemical_type,
                    a.active_ingredient,
                    b.chemical_type,
                    b.active_ingredient,
                ):
                    severity = _severity_from_name(rule.severity)
                    add_issue(
                        a.name,
                        b.name,
                        f"Chemical-chemical interaction ({rule.condition})",
                        rule.mechanism,
                        rule.mitigation,
                        severity,
                    )
                    _update_matrix(matrix, a.name, b.name, _matrix_label(severity))

    for a in prepared:
        for rule in table():
            if not is_environment_rule(rule):
                continue
            if not unary_matches(rule, a.chemical_type, a.active_ingredient):
                continue
            if environment_matches(
                rule,
                temperature_c,
                calcium_mgl,
                iron_mgl,
                bicarbonate_mgl,
                material,
            ):
                severity = _severity_from_name(rule.severity)
                add_issue(
                    a.name,
                    "",
                    f"Chemical-environment interaction ({rule.condition})",
                    rule.mechanism,
                    rule.mitigation,
                    severity,
                )

    if highest == CompatibilitySeverity.HIGH:
        verdict = CompatibilityVerdict.INCOMPATIBLE
    elif highest in (CompatibilitySeverity.MEDIUM, CompatibilitySeverity.LOW):
        verdict = CompatibilityVerdict.CAUTION
    else:
        verdict = CompatibilityVerdict.COMPATIBLE

    return ChemicalCompatibilityAssessorResult(
        verdict=verdict,
        highest_severity=highest,
        issues=tuple(issues),
        interaction_matrix=tuple(
            CompatibilityMatrixRow(chemical=outer, other=inner, label=label)
            for outer, cells in matrix.items()
            for inner, label in cells.items()
        ),
        thermal_stability=tuple(
            CompatibilityStabilityRow(chemical=chemical, stable=stable)
            for chemical, stable in stability.items()
        ),
        standards_applied=(
            CompatibilityStandardRow(
                code="NACE MR0175 / ISO 15156",
                organisation="AMPP/NACE / ISO",
                topic="Materials for use in H2S-containing environments in oil and gas production",
            ),
            CompatibilityStandardRow(
                code="NORSOK M-001",
                organisation="Standards Norway",
                topic="Materials selection",
            ),
        ),
        warnings=tuple(warnings),
    )
