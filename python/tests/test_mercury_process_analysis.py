"""``process.mercury_process_analysis`` against its capture."""

from __future__ import annotations

import inspect
import json
from pathlib import Path

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, use_backend
from azoth.process import mercury_process_analysis

MODEL_ID = "process.mercury_process_analysis"
SPEC = _models_gen.model(MODEL_ID)
Q = ureg.Quantity
CAPTURE = (
    Path(__file__).parents[2] / "validation/neqsim/captures/mercury_process_analysis_probe.tsv"
)

SCENARIOS = [
    "solid_off",
    "solid_on",
    "liquid_on",
    "bed_on",
    "two_areas",
    "no_mercury",
    "json_small",
]

REL = 1e-5
FLOOR = 1e-15
# Per-stream values the shared equilibrium derives on a separator outlet (dissolved flow,
# saturation, phase split) track NeqSim at 1e-2: the outlet sits on its phase boundary at the
# separator's own conditions, where the trace phase set differs between the two flashes.
BOUNDARY_REL = 1e-2


def load() -> dict[str, dict[str, str]]:
    blocks: dict[str, dict[str, str]] = {}
    current = None
    for line in CAPTURE.read_text().splitlines():
        if not line.strip():
            continue
        if "=" not in line:
            current = line.strip()
            blocks[current] = {}
            continue
        if current is None:
            continue
        key, value = line.split("=", 1)
        blocks[current][key] = value
    return blocks


BLOCKS = load()


def text(scenario: str, key: str) -> str:
    return BLOCKS[scenario][f"{scenario}.{key}"]


def number(scenario: str, key: str) -> float:
    return float(text(scenario, key))


def kwargs(scenario: str) -> dict[str, object]:
    inputs = json.loads(text(scenario, "inputs"))
    return {
        "components": inputs["components"],
        "eos": inputs["eos"],
        "stream_labels": inputs["stream_labels"],
        "stream_n": [Q(value, "mol/s") for value in inputs["stream_n"]],
        "stream_z": inputs["stream_z"],
        "stream_p": [Q(value, "Pa") for value in inputs["stream_p"]],
        "stream_t": [Q(value, "K") for value in inputs["stream_t"]],
        "stream_mass_flow": [Q(value, "kg/s") for value in inputs["stream_mass_flow"]],
        "units": [
            {
                **unit,
                "free_mercury_accumulation": Q(unit["free_mercury_accumulation"], "mol/s"),
            }
            for unit in inputs["units"]
        ],
        "edges": inputs["edges"],
    }


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(mercury_process_analysis).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
@pytest.mark.parametrize("scenario", SCENARIOS)
def test_the_captured_scenario_matches(backend: str, scenario: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_process_analysis(**kwargs(scenario))  # type: ignore[arg-type]

    expected_streams = 0
    while f"{scenario}.streams.{expected_streams}.label" in BLOCKS[scenario]:
        expected_streams += 1
    assert len(result.streams) == expected_streams
    for index, row in enumerate(result.streams):
        prefix = f"streams.{index}"
        assert row.label == text(scenario, f"{prefix}.label")
        assert row.stream_name == text(scenario, f"{prefix}.stream_name")
        assert row.source_unit == text(scenario, f"{prefix}.source_unit")
        assert row.feed is (text(scenario, f"{prefix}.feed") == "true")
        assert row.product is (text(scenario, f"{prefix}.product") == "true")
        assert row.status == text(scenario, f"{prefix}.status")
        assert row.free_mercury_state == text(scenario, f"{prefix}.free_mercury_state")
        assert row.temperature.to("K").magnitude == pytest.approx(
            number(scenario, f"{prefix}.temperature_k"), rel=REL
        )
        assert row.pressure.to("Pa").magnitude == pytest.approx(
            number(scenario, f"{prefix}.pressure_pa"), rel=REL
        )
        assert row.mercury_flow.to("mol/s").magnitude == pytest.approx(
            number(scenario, f"{prefix}.mercury_flow_mol_s"), rel=REL, abs=FLOOR
        )
        # Free mercury is zero or not in both; its magnitude on a saturated mixed stream is a
        # trace of the phase split, so only the reported state and the zero pattern are exact.
        captured_free = number(scenario, f"{prefix}.free_mercury_flow_mol_s")
        free = row.free_mercury_flow.to("mol/s").magnitude
        assert (free == 0.0) is (captured_free == 0.0)
        assert row.dissolved_mercury_flow.to("mol/s").magnitude == pytest.approx(
            number(scenario, f"{prefix}.dissolved_mercury_flow_mol_s"),
            rel=BOUNDARY_REL,
            abs=FLOOR,
        )
        assert row.saturation_ratio == pytest.approx(
            number(scenario, f"{prefix}.saturation_ratio"), rel=BOUNDARY_REL, abs=FLOOR
        )
        assert free + row.dissolved_mercury_flow.to("mol/s").magnitude == pytest.approx(
            row.mercury_flow.to("mol/s").magnitude, rel=1e-12, abs=FLOOR
        )
        phases = [phase for phase in result.phases if phase.stream_label == row.label]
        # The phase rows are the equilibrium's; `eos.mercury_phase_equilibrium` carries their
        # oracle. Here they must be complete and add up to the stream's dissolved flow.
        assert len(phases) == row.phase_count
        dissolved = row.dissolved_mercury_flow.to("mol/s").magnitude
        if phases:
            assert sum(
                phase.mercury_flow.to("mol/s").magnitude for phase in phases
            ) == pytest.approx(dissolved, rel=1e-4, abs=FLOOR)
        for phase in phases:
            assert phase.phase_type in {"gas", "oil", "aqueous"}
            assert phase.phase_molar_mass.to("kg/mol").magnitude > 0.0
            assert phase.mercury_ug_sm3 >= 0.0
            assert phase.mercury_ug_per_kg >= 0.0

    expected_units = 0
    while f"{scenario}.units.{expected_units}.name" in BLOCKS[scenario]:
        expected_units += 1
    assert len(result.units) == expected_units
    for index, unit in enumerate(result.units):
        prefix = f"units.{index}"
        assert unit.name == text(scenario, f"{prefix}.name")
        assert unit.unit_class == text(scenario, f"{prefix}.type")
        assert unit.free_mercury_state == text(scenario, f"{prefix}.free_mercury_state")
        assert unit.mercury_in.to("mol/s").magnitude == pytest.approx(
            number(scenario, f"{prefix}.mercury_in_mol_s"), rel=REL, abs=FLOOR
        )
        assert unit.mercury_out.to("mol/s").magnitude == pytest.approx(
            number(scenario, f"{prefix}.mercury_out_mol_s"), rel=REL, abs=FLOOR
        )
        assert unit.mercury_retained.to("mol/s").magnitude == pytest.approx(
            number(scenario, f"{prefix}.mercury_retained_mol_s"), rel=REL, abs=FLOOR
        )
        assert unit.free_mercury_accumulation.to("mol/s").magnitude == pytest.approx(
            number(scenario, f"{prefix}.free_mercury_accumulation_mol_s"), rel=REL, abs=FLOOR
        )

    assert result.feed_mercury_flow.to("mol/s").magnitude == pytest.approx(
        number(scenario, "balance.feed_mol_s"), rel=REL, abs=FLOOR
    )
    assert result.product_mercury_flow.to("mol/s").magnitude == pytest.approx(
        number(scenario, "balance.product_mol_s"), rel=REL, abs=FLOOR
    )
    assert result.retained_mercury_flow.to("mol/s").magnitude == pytest.approx(
        number(scenario, "balance.retained_mol_s"), rel=REL, abs=FLOOR
    )
    assert result.free_mercury_accumulation.to("mol/s").magnitude == pytest.approx(
        number(scenario, "balance.free_mol_s"), rel=REL, abs=FLOOR
    )
    assert result.balance_error.to("mol/s").magnitude == pytest.approx(
        number(scenario, "balance.error_mol_s"), rel=REL, abs=FLOOR
    )
    assert result.maximum_saturation_ratio == pytest.approx(
        number(scenario, "balance.max_saturation_ratio"), rel=REL, abs=FLOOR
    )
    assert result.has_free_mercury is (text(scenario, "balance.has_free_mercury") == "true")
    assert result.mercury_molar_mass.to("kg/mol").magnitude == pytest.approx(
        number(scenario, "balance.molar_mass_kg_mol"), rel=REL
    )


def test_the_capture_json_has_the_report_keys() -> None:
    for scenario in SCENARIOS:
        document = json.loads(text(scenario, "report_json"))
        assert set(document) >= {"mercuryBalance", "streams", "units"}
        balance = document["mercuryBalance"]
        assert {
            "feed_g_day",
            "product_g_day",
            "retainedInUnits_g_day",
            "freeMercuryAccumulation_g_day",
            "balanceError_g_day",
            "maximumSaturationRatio",
            "freeMercury",
        } <= set(balance)
        for stream in document["streams"]:
            assert "mercuryFlow_g_day" in stream
            assert "phases" in stream
        for unit in document["units"]:
            assert {"unit", "type", "mercuryRetained_g_day"} <= set(unit)
