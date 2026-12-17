"""The production-chemical compatibility assessor against its captured rules and states."""

from __future__ import annotations

import csv
import importlib
import inspect
from pathlib import Path
from typing import Any

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, use_backend
from azoth.core.errors import InvalidInputError
from azoth.core.result import CompatibilitySeverity, CompatibilityVerdict, MatrixLabel
from azoth.process import chemical_compatibility_assessor

Q = ureg.Quantity
REF = importlib.import_module("azoth.process.reference.chemical_compatibility_assessor")
CAPTURE = (
    Path(__file__).resolve().parents[3]
    / "validation/neqsim/captures/chemical_compatibility_probe.tsv"
)


def _chem(
    name: str, chemical_type: str, ingredient: str, min_c: float, max_c: float
) -> dict[str, object]:
    return {
        "name": name,
        "chemical_type": chemical_type,
        "active_ingredient": ingredient,
        "min_temperature": Q(min_c + 273.15, "K"),
        "max_temperature": Q(max_c + 273.15, "K"),
    }


def _capture_rows() -> list[dict[str, str]]:
    with CAPTURE.open(newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def _run(
    chemicals: list[dict[str, object]],
    temperature_c: float = 60.0,
    calcium_mg_l: float = 0.0,
    iron_mg_l: float = 0.0,
    bicarbonate_mg_l: float = 0.0,
    material: str = "carbon_steel",
) -> Any:
    return chemical_compatibility_assessor(
        chemicals,
        Q(temperature_c + 273.15, "K"),
        Q(calcium_mg_l / 1000.0, "kg/m**3"),
        Q(iron_mg_l / 1000.0, "kg/m**3"),
        Q(bicarbonate_mg_l / 1000.0, "kg/m**3"),
        material,
    )


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(_models_gen.model("process.chemical_compatibility_assessor")["inputs"])
    accepted = set(inspect.signature(chemical_compatibility_assessor).parameters)
    assert accepted == declared


def test_the_reference_table_matches_the_compiled_capture() -> None:
    rows = _capture_rows()
    captured = [row for row in rows if row["kind"] == "rule"]
    table = REF.table()
    assert len(table) == 50
    assert len(captured) == 50
    for rule, row in zip(table, captured, strict=True):
        assert rule.chemical1_type == row["chemical1type"]
        assert rule.chemical1_ingredient == row["chemical1ingredient"]
        assert rule.chemical2_type == row["chemical2type"]
        assert rule.chemical2_ingredient == row["chemical2ingredient"]
        assert rule.condition == row["condition"]
        assert rule.severity == row["severity"]
        assert rule.mechanism == row["mechanism"]
        assert rule.mitigation == row["mitigation"]
        assert REF.is_environment_rule(rule) == (row["value"] == "true")


def test_every_captured_environment_match_is_reproduced() -> None:
    rows = _capture_rows()
    for row in rows:
        if row["kind"] != "envmatch":
            continue
        rule = REF.InteractionRule(
            chemical1_type="*",
            chemical1_ingredient="*",
            chemical2_type=row["chemical2type"],
            chemical2_ingredient=row["chemical2ingredient"],
            condition="x",
            severity="LOW",
            mechanism="m",
            mitigation="mit",
        )
        fields = dict(part.split("=", 1) for part in row["extra"].split(";"))
        material = fields["material"]
        if material == "<null>":
            material = ""
        if row["status"] == "refused":
            assert REF.check_threshold(row["chemical2ingredient"], "Ca", 99999.0) is None
            continue
        matched = REF.environment_matches(
            rule,
            float(fields["T"]),
            float(fields["Ca"]),
            float(fields["Fe"]),
            float(fields["HCO3"]),
            material,
        )
        assert matched == (row["value"] == "true"), row["label"]


def test_threshold_and_operand_helpers_match_the_class() -> None:
    assert REF.check_threshold("Ca2000", "Ca", 2000.0) is False
    assert REF.check_threshold("Ca2000", "Ca", 2000.001) is True
    assert REF.check_threshold("Ca>2000.5mgL", "Ca", 2000.5) is False
    assert REF.check_threshold("Ca>abc", "Ca", 99999.0) is False
    assert REF.check_threshold("Ca", "Ca", 99999.0) is None
    assert REF.check_threshold("Ca<-5", "Ca", -6.0) is True
    assert REF.check_threshold("Ca<-5", "Ca", -5.0) is False

    assert REF.is_environment_rule(
        REF.InteractionRule("*", "*", "water_high_temperature", "T>80C", "x", "LOW", "m", "mit")
    )
    assert not REF.is_environment_rule(
        REF.InteractionRule(
            "*", "*", "produced_water_high_calcium", "Ca>1mgL", "x", "LOW", "m", "mit"
        )
    )
    assert REF.operand_matches(
        "corrosion_inhibitor", "IMIDAZOLINE", "CORROSION_INHIBITOR", "imidazoline"
    )
    assert REF.operand_matches("THERMODYNAMIC_HHI", "MEG", "HYDRATE_INHIBITOR_THERMODYNAMIC", "MEG")
    assert REF.operand_matches("*", "*", "OTHER", "anything")
    assert not REF.operand_matches("CORROSION_INHIBITOR", "imidazoline", "CORROSION_INHIBITOR", "")

    rule = REF.InteractionRule(
        "CORROSION_INHIBITOR",
        "imidazoline",
        "SCALE_INHIBITOR",
        "phosphonate",
        "x",
        "HIGH",
        "m",
        "mit",
    )
    assert REF.unary_matches(rule, "CORROSION_INHIBITOR", "imidazoline")
    assert not REF.unary_matches(rule, "SCALE_INHIBITOR", "phosphonate")


@pytest.mark.parametrize("backend", sorted(available()))
def test_captured_states_match(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        empty = _run([])
        assert empty.verdict == CompatibilityVerdict.COMPATIBLE
        assert empty.highest_severity == CompatibilitySeverity.INFO
        assert empty.issues == ()
        assert empty.interaction_matrix == ()
        assert len(empty.standards_applied) == 2

        thermal = _run([_chem("CI", "corrosion_inhibitor", "imidazoline", -20.5, 59.5)])
        assert thermal.verdict == CompatibilityVerdict.INCOMPATIBLE
        assert len(thermal.issues) == 1
        assert thermal.issues[0].mechanism == (
            "Chemical CI has stability range [-20.5, 59.5] C; operating temperature is 60.0 C"
        )
        assert thermal.interaction_matrix[0].label == MatrixLabel.SELF

        pair = _run(
            [
                _chem("CI", "corrosion_inhibitor", "imidazoline", 0.0, 150.0),
                _chem("SI", "scale_inhibitor", "phosphonate", 0.0, 175.0),
            ]
        )
        assert pair.verdict == CompatibilityVerdict.INCOMPATIBLE
        assert len(pair.issues) == 1
        assert pair.issues[0].chemical1 == "CI"
        assert pair.issues[0].chemical2 == "SI"
        assert [row.label for row in pair.interaction_matrix] == [
            MatrixLabel.SELF,
            MatrixLabel.HIGH,
            MatrixLabel.HIGH,
            MatrixLabel.SELF,
        ]

        order = _run(
            [
                _chem("A", "corrosion_inhibitor", "imidazoline", 0.0, 50.0),
                _chem("B", "scale_inhibitor", "phosphonate", 0.0, 200.0),
                _chem("C", "demulsifier", "nonionic", 0.0, 40.0),
            ],
            calcium_mg_l=2500.0,
        )
        assert [issue.category for issue in order.issues] == [
            "Thermal stability exceeded",
            "Thermal stability exceeded",
            "Chemical-chemical interaction (co_injection)",
            "Chemical-chemical interaction (co_injection)",
            "Chemical-chemical interaction (produced_water)",
            "Chemical-environment interaction (produced_water)",
        ]
        assert [issue.severity for issue in order.issues] == [
            CompatibilitySeverity.HIGH,
            CompatibilitySeverity.HIGH,
            CompatibilitySeverity.HIGH,
            CompatibilitySeverity.MEDIUM,
            CompatibilitySeverity.LOW,
            CompatibilitySeverity.MEDIUM,
        ]
        assert [row.label for row in order.interaction_matrix] == [
            MatrixLabel.SELF,
            MatrixLabel.HIGH,
            MatrixLabel.MEDIUM,
            MatrixLabel.HIGH,
            MatrixLabel.SELF,
            MatrixLabel.LOW,
            MatrixLabel.MEDIUM,
            MatrixLabel.LOW,
            MatrixLabel.SELF,
        ]

        info = _run([_chem("HCL", "acid", "HCl", 0.0, 200.0)], bicarbonate_mg_l=201.0)
        assert info.verdict == CompatibilityVerdict.COMPATIBLE
        assert info.highest_severity == CompatibilitySeverity.INFO
        assert len(info.issues) == 1

        steel = _run([_chem("HCL", "acid", "HCl", 0.0, 200.0)], 70.0, material="Carbon Steel")
        assert steel.verdict == CompatibilityVerdict.INCOMPATIBLE
        alloy = _run([_chem("HCL", "acid", "HCl", 0.0, 200.0)], 70.0, material="316L")
        assert alloy.verdict == CompatibilityVerdict.COMPATIBLE

        duplicate = _run(
            [
                _chem("DUP", "corrosion_inhibitor", "imidazoline", 0.0, 50.0),
                _chem("DUP", "scale_inhibitor", "phosphonate", 0.0, 175.0),
            ]
        )
        assert len(duplicate.issues) == 2
        assert len(duplicate.interaction_matrix) == 1
        assert duplicate.interaction_matrix[0].label == MatrixLabel.HIGH
        assert duplicate.thermal_stability[0].stable is True


@pytest.mark.parametrize("backend", sorted(available()))
def test_boundaries_and_unsupported_tags(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        si = _chem("SI", "scale_inhibitor", "phosphonate", 0.0, 175.0)
        assert _run([si], calcium_mg_l=2000.0).issues == ()
        assert len(_run([si], calcium_mg_l=2000.001).issues) == 1

        h2s = _chem("H2S", "h2s_scavenger", "MEA-triazine", 0.0, 200.0)
        assert _run([h2s], temperature_c=80.0).issues == ()
        assert len(_run([h2s], temperature_c=80.001).issues) == 1

        wax = _chem("EVA", "wax_inhibitor", "EVA", -20.0, 200.0)
        assert _run([wax], temperature_c=5.0).issues == ()


@pytest.mark.parametrize("backend", sorted(available()))
def test_alias_matching_and_unknown_type(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = _run(
            [
                _chem("KHI", "hydrate_inhibitor_ldhi", "KHI", 0.0, 200.0),
                _chem("METH", "hydrate_inhibitor_thermodynamic", "METHANOL", 0.0, 200.0),
            ]
        )
        assert len(result.issues) == 1
        assert result.issues[0].severity == CompatibilitySeverity.LOW
        with pytest.raises(InvalidInputError):
            _run([_chem("X", "not_a_type", "x", 0.0, 100.0)])
