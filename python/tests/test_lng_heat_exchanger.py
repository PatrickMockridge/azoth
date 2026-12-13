"""``process.lng_heat_exchanger`` against its capture."""

from __future__ import annotations

import inspect
import json
import math
from pathlib import Path

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, use_backend
from azoth.process import lng_heat_exchanger

MODEL_ID = "process.lng_heat_exchanger"
SPEC = _models_gen.model(MODEL_ID)
Q = ureg.Quantity
CAPTURE = Path(__file__).parents[2] / "validation/neqsim/captures/lng_heat_exchanger_probe.tsv"

SCENARIOS = [
    "basic",
    "dp_exergy",
    "adaptive",
    "fin_dp",
    "cooldown",
    "core_sizing",
    "freeze_out",
    "maldistribution",
    "thermal_stress",
    "mercury_5ppb",
    "mercury_15ppb",
    "all_features",
    "pinned_outlets",
    "one_unknown",
]

FLOOR = 1e-15


def load() -> dict[str, dict[str, str]]:
    blocks: dict[str, dict[str, str]] = {}
    current = ""
    for line in CAPTURE.read_text().splitlines():
        if not line.strip():
            continue
        if "=" not in line:
            current = line.strip()
            blocks[current] = {}
            continue
        if not current:
            continue
        key, value = line.split("=", 1)
        blocks[current][key] = value
    return blocks


BLOCKS = load()


def text(scenario: str, key: str) -> str:
    return BLOCKS[scenario][f"{scenario}.{key}"]


def number(scenario: str, key: str) -> float:
    return float(text(scenario, key))


def tolerance(scenario: str) -> float:
    # The solved outlets carry the parent's own 1e-3; the pinned case runs the zone pass
    # alone and tracks the capture at the flash's agreement.
    return 1e-5 if scenario == "pinned_outlets" else 1e-3


def kwargs(scenario: str) -> dict[str, object]:
    inputs = json.loads(text(scenario, "inputs"))
    streams = []
    for stream in inputs["streams"]:
        row = {
            "inlet_t": Q(stream["inlet_t"], "K"),
            "inlet_p": Q(stream["inlet_p"], "Pa"),
            "mass_flow": Q(stream["mass_flow"], "kg/s"),
            "pressure_drop": Q(stream["pressure_drop"], "Pa"),
            "fin_enabled": stream["fin_enabled"],
        }
        if "outlet_t" in stream:
            row["outlet_t"] = Q(stream["outlet_t"], "K")
        if stream["fin_enabled"]:
            for key in (
                "fin_height",
                "fin_thickness",
                "fin_pitch",
                "strip_length",
                "plate_thickness",
            ):
                row[key] = Q(stream[key], "m")
            row["fin_conductivity"] = Q(stream["fin_conductivity"], "W/(m*K)")
            row["fin_type"] = stream["fin_type"]
        streams.append(row)
    result: dict[str, object] = {
        "components": inputs["components"],
        "eos": inputs["eos"],
        "stream_z": inputs["stream_z"],
        "streams": streams,
        "number_of_zones": Q(inputs["number_of_zones"], "dimensionless"),
        "temperature_approach": Q(inputs["temperature_approach"], "K"),
        "reference_temperature": Q(inputs["reference_temperature"], "K"),
        "adaptive_refinement": inputs["adaptive_refinement"],
        "max_adaptive_zones": Q(inputs["max_adaptive_zones"], "dimensionless"),
        "adaptive_threshold_factor": Q(inputs["adaptive_threshold_factor"], "dimensionless"),
        "reuse_zone_flash_state": inputs["reuse_zone_flash_state"],
        "flow_maldistribution_factor": Q(inputs["flow_maldistribution_factor"], "dimensionless"),
        "max_allowable_thermal_gradient": Q(inputs["max_allowable_thermal_gradient"], "K/m"),
        "core_length": Q(inputs["core_length"], "m"),
        "core_width": Q(inputs["core_width"], "m"),
        "core_height": Q(inputs["core_height"], "m"),
        "core_thermal_mass": Q(inputs["core_thermal_mass"], "J/K"),
        "exchanger_type": inputs["exchanger_type"],
        "size_core": inputs["size_core"],
    }
    for key in ("cooldown_target_t", "cooldown_ambient_t"):
        if key in inputs:
            result[key] = Q(inputs[key], "K")
    if "cooldown_steps" in inputs:
        result["cooldown_steps"] = Q(inputs["cooldown_steps"], "dimensionless")
    if "cooldown_hours" in inputs:
        result["cooldown_hours"] = Q(inputs["cooldown_hours"], "h")
    if "mercury_ppb" in inputs:
        result["mercury_ppb"] = Q(inputs["mercury_ppb"], "dimensionless")
    return result


def approx(actual: float, expected: float, rel: float) -> None:
    assert actual == pytest.approx(expected, rel=rel, abs=FLOOR)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(lng_heat_exchanger).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
@pytest.mark.parametrize("scenario", SCENARIOS)
def test_the_captured_scenario_matches(backend: str, scenario: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = lng_heat_exchanger(**kwargs(scenario))  # type: ignore[arg-type]
    rel = tolerance(scenario)

    assert result.solver_status == json.loads(text(scenario, "solver_status"))
    approx(result.duty.to("W").magnitude, number(scenario, "duty_w"), rel)
    approx(result.pinch.to("K").magnitude, number(scenario, "pinch_c"), rel)
    approx(
        result.specified_approach.to("K").magnitude,
        number(scenario, "specified_approach_c"),
        rel,
    )
    approx(result.ua.to("W/K").magnitude, number(scenario, "ua_w_per_k"), rel)
    approx(result.mita.to("K").magnitude, number(scenario, "mita_c"), rel)
    approx(
        result.total_exergy_destruction.to("W").magnitude,
        number(scenario, "total_exergy_kw") * 1000.0,
        rel,
    )
    approx(
        result.second_law_efficiency,
        number(scenario, "eta_ii"),
        max(rel, 1e-9),
    )
    assert result.has_freeze_out_risk is (text(scenario, "has_freeze_risk") == "true")
    assert result.thermal_stress_warning is (text(scenario, "stress_warning") == "true")
    assert result.mercury_risk_present is (text(scenario, "mercury_risk") == "true")
    assert result.mercury_risk_message == json.loads(text(scenario, "mercury_message"))

    outlet = json.loads(text(scenario, "outlet_t_c"))
    assert len(result.outlet_temperatures) == len(outlet)
    for index, expected in enumerate(outlet):
        approx(
            result.outlet_temperatures[index].to("K").magnitude,
            expected + 273.15,
            rel,
        )

    mitigation = json.loads(text(scenario, "mita_per_zone_c"))
    assert len(result.mita_per_zone) == len(mitigation)
    for index, expected in enumerate(mitigation):
        approx(result.mita_per_zone[index].to("K").magnitude, expected, rel)

    ua = json.loads(text(scenario, "ua_per_zone"))
    assert len(result.ua_per_zone) == len(ua)
    for index, expected in enumerate(ua):
        approx(result.ua_per_zone[index].to("W/K").magnitude, expected, rel)

    exergy = json.loads(text(scenario, "exergy_per_zone_kw"))
    for index, expected in enumerate(exergy):
        approx(
            result.exergy_destruction_per_zone[index].to("W").magnitude,
            expected * 1000.0,
            rel,
        )

    gradient = json.loads(text(scenario, "gradient_per_zone_c_per_m"))
    for index, expected in enumerate(gradient):
        approx(
            result.thermal_gradient_per_zone[index].to("K/m").magnitude,
            expected,
            max(rel, 1e-6),
        )

    risks = json.loads(text(scenario, "freeze_risk"))
    assert [zone.freeze_out_risk for zone in result.zones] == risks

    for key, field in (
        ("zone_hot_c", result.zone_temperature_hot),
        ("zone_cold_c", result.zone_temperature_cold),
    ):
        expected = [value + 273.15 for value in json.loads(text(scenario, key))]
        assert len(field) == len(expected)
        for index, value in enumerate(expected):
            approx(field[index].to("K").magnitude, value, max(rel, 1e-6))

    for duty_key, duty, temperature in (
        ("hot_curve", result.hot_curve_duty, result.hot_curve_temperature),
        ("cold_curve", result.cold_curve_duty, result.cold_curve_temperature),
    ):
        expected = json.loads(text(scenario, duty_key))
        assert len(expected) == len(duty)
        for index, (expected_duty, expected_temperature) in enumerate(expected):
            approx(duty[index].to("W").magnitude, expected_duty * 1000.0, rel)
            approx(
                temperature[index].to("K").magnitude,
                expected_temperature + 273.15,
                max(rel, 1e-6),
            )

    j = json.loads(text(scenario, "j_factor"))
    f = json.loads(text(scenario, "f_factor"))
    dp = json.loads(text(scenario, "computed_dp_bar"))
    assert len(result.stream_results) == len(j)
    # The fin correlations read the shared viscosity and density models, and the
    # two-phase multiplier is very sensitive to the flash's vapour fraction in the
    # boiling zone; these are the property models' agreement, not the solver's.
    for index, row in enumerate(result.stream_results):
        approx(row.j_factor, j[index], max(rel, 5e-2))
        approx(row.f_factor, f[index], max(rel, 5e-2))
        approx(
            row.computed_dp.to("Pa").magnitude,
            dp[index] * 1.0e5,
            max(rel, 4e-1),
        )

    transient = json.loads(text(scenario, "transient"))
    assert len(result.transient_points) == len(transient)
    for index, point in enumerate(transient):
        point_row = result.transient_points[index]
        approx(point_row.time.to("h").magnitude, point["time_h"], max(rel, 1e-9))
        approx(
            point_row.metal_temperature.to("K").magnitude,
            point["metal_c"] + 273.15,
            max(rel, 1e-6),
        )
        approx(point_row.duty.to("W").magnitude, point["duty_kw"] * 1000.0, max(rel, 1e-6))

    approx(result.core_length.to("m").magnitude, number(scenario, "core_length_m"), rel)
    approx(result.core_width.to("m").magnitude, number(scenario, "core_width_m"), rel)
    approx(result.core_height.to("m").magnitude, number(scenario, "core_height_m"), rel)
    approx(result.core_weight.to("kg").magnitude, number(scenario, "core_weight_kg"), rel)
    approx(
        result.core_volume.to("m**3").magnitude,
        number(scenario, "core_volume_m3"),
        rel,
    )
    approx(result.core_layers, number(scenario, "core_layers"), max(rel, 1e-9))
    approx(
        result.core_thermal_mass.to("J/K").magnitude,
        number(scenario, "core_thermal_mass_kj_per_k") * 1000.0,
        rel,
    )

    maximum = number(scenario, "maximum_feasible_approach_c")
    if math.isnan(maximum):
        assert result.maximum_feasible_approach is None
    else:
        assert result.maximum_feasible_approach is not None
        approx(result.maximum_feasible_approach.to("K").magnitude, maximum, max(rel, 1e-6))
