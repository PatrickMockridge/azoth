"""``process.equipment_cost_estimate`` against its capture."""

from __future__ import annotations

import pytest

from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.core.units import quantity
from azoth.process.reference.equipment_cost_estimate import equipment_cost_estimate


def close(actual: float, expected: float) -> bool:
    return abs(actual - expected) <= 1.0e-12 * max(abs(expected), 1.0)


def hours(value: object) -> float:
    return float(value.to("h").magnitude)  # type: ignore[attr-defined]


def test_a_trayed_column_matches_the_capture() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "column",
                "name": "Depropaniser",
                "column_type": "trayed",
                "tray_type": "sieve",
                "diameter": quantity(2.0, "m"),
                "height": quantity(25.0, "m"),
                "number_of_trays": 30.0,
                "design_pressure_barg": quantity(15.0, "bar"),
                "include_reboiler": True,
                "include_condenser": True,
                "reboiler_duty": quantity(2000.0, "kW"),
                "condenser_duty": quantity(1500.0, "kW"),
            }
        ]
    )
    row = result.equipment[0]
    assert row.name == "Depropaniser"
    assert row.equipment_type == "column"
    assert close(row.purchased_equipment_cost, 287336.5135071735)
    assert row.bare_module_cost == 0.0
    assert row.total_cost == 0.0
    assert hours(row.installation_man_hours) == 0.0
    assert result.material_take_off == ()
    assert result.quality_flags == ()


def test_the_stainless_column_carries_the_material_factor_twice() -> None:
    carbon = {
        "equipment": "column",
        "diameter": quantity(2.0, "m"),
        "height": quantity(25.0, "m"),
        "number_of_trays": 30.0,
        "design_pressure_barg": quantity(15.0, "bar"),
        "include_reboiler": True,
        "include_condenser": True,
        "reboiler_duty": quantity(2000.0, "kW"),
        "condenser_duty": quantity(1500.0, "kW"),
    }
    stainless = dict(carbon, material="ss316")
    result = equipment_cost_estimate([carbon, stainless])
    assert close(result.equipment[1].purchased_equipment_cost, 603406.6783650644)
    assert close(result.equipment[1].material_factor, 2.1)
    assert close(
        result.equipment[1].purchased_equipment_cost / result.equipment[0].purchased_equipment_cost,
        2.1,
    )


def test_the_packed_and_zero_columns_match_the_capture() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "column",
                "column_type": "packed",
                "packing_type": "structured",
                "diameter": quantity(1.5, "m"),
                "height": quantity(15.0, "m"),
                "packing_height": quantity(10.0, "m"),
                "design_pressure_barg": quantity(15.0, "bar"),
                "include_reboiler": True,
                "include_condenser": True,
                "reboiler_duty": quantity(1000.0, "kW"),
                "condenser_duty": quantity(800.0, "kW"),
            },
            {
                "equipment": "column",
                "diameter": quantity(0.0, "m"),
                "height": quantity(0.0, "m"),
                "include_reboiler": False,
                "include_condenser": False,
            },
        ]
    )
    assert close(result.equipment[0].purchased_equipment_cost, 193338.37828629988)
    assert result.equipment[1].purchased_equipment_cost == 0.0
    assert len(result.quality_flags) == 1
    assert result.quality_flags[0].equipment_index == 1.0


def test_the_absorber_states_match_the_capture() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "absorber",
                "absorber_type": "packed",
                "packing_type": "structured",
                "diameter": quantity(2.0, "m"),
                "height": quantity(15.0, "m"),
                "packing_height": quantity(10.0, "m"),
                "design_pressure_barg": quantity(60.0, "bar"),
            },
            {
                "equipment": "absorber",
                "absorber_type": "trayed",
                "tray_type": "valve",
                "diameter": quantity(2.0, "m"),
                "height": quantity(15.0, "m"),
                "number_of_stages": 12.0,
                "design_pressure_barg": quantity(60.0, "bar"),
                "include_liquid_distributor": False,
                "include_mist_eliminator": False,
            },
        ]
    )
    assert close(result.equipment[0].purchased_equipment_cost, 174775.10389652016)
    assert close(result.equipment[1].purchased_equipment_cost, 107355.01498490153)


def test_the_separator_carries_its_stack_and_bill_of_materials() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "separator",
                "name": "InletSeparator",
                "inner_diameter": quantity(0.8361865022733448, "m"),
                "tangent_length": quantity(1.6723730045466896, "m"),
                "mechanical_design_present": True,
                "max_design_pressure": quantity(110.00000000000001, "bar"),
                "weight_total": quantity(3315.9396795551834, "kg"),
                "include_material_take_off": True,
                "shell_weight": quantity(2098.6959997184704, "kg"),
                "piping_weight": quantity(839.4783998873882, "kg"),
                "electro_instrument_weight": quantity(167.89567997747764, "kg"),
                "structural_weight": quantity(209.86959997184704, "kg"),
            }
        ]
    )
    row = result.equipment[0]
    assert close(row.purchased_equipment_cost, 7118.001699979527)
    assert close(row.bare_module_cost, 91148.18809099509)
    assert close(row.total_module_cost, 113935.23511374385)
    assert close(row.grass_roots_cost, 170902.85267061577)
    assert close(hours(row.installation_man_hours), 99.47819038665551)
    assert len(result.material_take_off) == 4
    assert close(result.material_take_off[0].cost_usd, 16789.567997747763)
    assert result.material_take_off[3].item == "Structural Steel"
    assert result.quality_flags == ()


def test_the_estimate_refuses_what_it_cannot_express() -> None:
    with pytest.raises(InvalidInputError):
        equipment_cost_estimate([{"equipment": "reactor"}])
    with pytest.raises(InvalidInputError):
        equipment_cost_estimate([{"equipment": "column", "height": quantity(10.0, "m")}])
    with pytest.raises(InvalidInputError):
        equipment_cost_estimate([{"equipment": "separator"}])
    with pytest.raises(InvalidInputError):
        equipment_cost_estimate(
            [
                {
                    "equipment": "column",
                    "diameter": quantity(1.0, "m"),
                    "height": quantity(10.0, "m"),
                    "material": "unobtainium",
                }
            ]
        )
    with pytest.raises(InvalidInputError):
        equipment_cost_estimate(
            [
                {
                    "equipment": "column",
                    "diameter": quantity(1.0, "m"),
                    "height": quantity(10.0, "m"),
                    "cepci": 0.0,
                }
            ]
        )
    with pytest.raises(InvalidInputError):
        equipment_cost_estimate(
            [
                {
                    "equipment": "column",
                    "diameter": quantity(1.0, "m"),
                    "height": quantity(10.0, "m"),
                    "number_of_trays": 20.5,
                }
            ]
        )
    with pytest.raises((InvalidInputError, OutOfRangeError)):
        equipment_cost_estimate(
            [{"equipment": "separator", "vessel_volume": quantity(float("inf"), "m**3")}]
        )


def test_the_machines_and_reactor_match_the_capture() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "reactor",
                "vessel_diameter": quantity(0.5, "m"),
                "vessel_length": quantity(2.0, "m"),
                "design_pressure_bara": quantity(110.00000000000001, "bar"),
                "catalyst_mass": quantity(157.0102926847301, "kg"),
                "number_of_beds": 1.0,
                "total_equipped_weight": quantity(839.1623792871716, "kg"),
                "mechanical_design_present": True,
                "max_design_pressure": quantity(110.00000000000001, "bar"),
                "weight_total": quantity(839.1623792871716, "kg"),
            },
            {
                "equipment": "compressor",
                "power": quantity(1314.898215238133, "kW"),
                "mechanical_design_present": True,
                "max_design_pressure": quantity(110.00000000000001, "bar"),
                "weight_total": quantity(74238.60548006778, "kg"),
            },
            {
                "equipment": "pump",
                "power": quantity(75.0, "kW"),
                "mechanical_design_present": True,
                "max_design_pressure": quantity(110.00000000000001, "bar"),
                "weight_total": quantity(753.7347107302816, "kg"),
            },
            {
                "equipment": "expander",
                "shaft_power": quantity(2000.0, "kW"),
                "expander_type": "radial-inflow",
                "load_type": "generator",
            },
        ]
    )
    assert close(result.equipment[0].purchased_equipment_cost, 35480.688428689864)
    assert close(result.equipment[0].bare_module_cost, 146091.7346051305)
    assert close(hours(result.equipment[0].installation_man_hours), 29.370683275051004)
    assert close(result.equipment[1].purchased_equipment_cost, 940242.6286291826)
    assert close(hours(result.equipment[1].installation_man_hours), 4454.316328804066)
    assert close(result.equipment[2].purchased_equipment_cost, 65559.63184309719)
    assert close(result.equipment[3].purchased_equipment_cost, 1411833.2623659396)
    assert result.equipment[3].bare_module_cost == 0.0
    assert result.equipment[3].total_cost == 0.0


def test_the_exchanger_tank_and_filter_match_the_capture() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "heat_exchanger",
                "exchanger_type": "shell-tube",
                "mechanical_design_present": True,
                "max_design_pressure": quantity(110.00000000000001, "bar"),
                "weight_total": quantity(694.724064656654, "kg"),
                "area": quantity(1.7241379310344827, "m**2"),
            },
            {
                "equipment": "tank",
                "tank_type": "fixed-cone-roof",
                "volume": quantity(5000.0, "m**3"),
                "diameter": quantity(20.0, "m"),
                "height": quantity(16.0, "m"),
                "include_foundation": True,
            },
            {
                "equipment": "filter",
                "inner_diameter": quantity(0.5, "m"),
                "tangent_length": quantity(1.5, "m"),
                "required_elements": 1.0,
                "design_pressure_bara": quantity(55.00000000000001, "bar"),
                "material_grade": "SA-516-70",
                "empty_vessel_weight": quantity(323.91707924523325, "kg"),
                "mechanical_design_present": True,
                "max_design_pressure": quantity(55.00000000000001, "bar"),
                "weight_total": quantity(431.0922030188032, "kg"),
            },
        ]
    )
    assert close(result.equipment[0].purchased_equipment_cost, 35932.90692415647)
    assert close(result.equipment[0].total_module_cost, 184942.18032526784)
    assert close(result.equipment[1].purchased_equipment_cost, 173198.33840195803)
    assert result.equipment[1].total_cost == 0.0
    assert close(result.equipment[2].purchased_equipment_cost, 10857.640678499047)
    assert close(hours(result.equipment[2].installation_man_hours), 15.088227105658111)


def test_the_mercury_bed_lifetime_sets_the_annual_sorbent_cost() -> None:
    row = {
        "equipment": "mercury_removal",
        "shell_weight": quantity(11471.71136373612, "kg"),
        "internals_weight": quantity(383.2632545290422, "kg"),
        "nozzle_weight": quantity(573.585568186806, "kg"),
        "sorbent_charge_weight": quantity(4665.265090580843, "kg"),
        "mechanical_design_present": True,
        "max_design_pressure": quantity(66.0, "bar"),
        "weight_total": quantity(19082.152777418916, "kg"),
        "operating_hours": quantity(8760.0, "h"),
    }
    five = equipment_cost_estimate([row]).equipment[0]
    ten = equipment_cost_estimate([dict(row, bed_lifetime_years=10.0)]).equipment[0]
    assert close(five.sorbent_replacement_cost, 145789.53408065136)
    assert close(five.annual_sorbent_cost, 29157.90681613027)
    assert close(ten.annual_sorbent_cost, 14578.953408065136)
    assert close(five.annual_operating_cost, 60878.23153289061)


def test_the_manifold_mercury_electrolyzer_psa_and_ejector_match_the_capture() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "manifold",
                "inlets": 2.0,
                "outlets": 3.0,
                "weight_total": quantity(2653.866258910617, "kg"),
                "location": "topside",
                "material_grade": "A106-B",
                "manifold_type": "production",
                "header_diameter": quantity(0.3048, "m"),
                "branch_diameter": quantity(0.0, "m"),
                "water_depth": quantity(0.0, "m"),
                "mechanical_design_present": True,
                "max_design_pressure": quantity(110.00000000000001, "bar"),
            },
            {
                "equipment": "mercury_removal",
                "shell_weight": quantity(19496.039027883457, "kg"),
                "internals_weight": quantity(383.2632545290422, "kg"),
                "nozzle_weight": quantity(974.8019513941729, "kg"),
                "sorbent_charge_weight": quantity(4665.265090580843, "kg"),
                "mechanical_design_present": True,
                "max_design_pressure": quantity(110.00000000000001, "bar"),
                "weight_total": quantity(32161.80686997908, "kg"),
            },
            {
                "equipment": "electrolyzer",
                "power": quantity(3271.185, "kW"),
                "technology": "PEM",
                "include_balance_of_plant": True,
                "mechanical_design_present": True,
                "max_design_pressure": quantity(33.0, "bar"),
                "weight_total": quantity(27805.0725, "kg"),
            },
            {
                "equipment": "psa",
                "number_of_beds": 4.0,
                "sorbent": "activated_carbon",
                "sorbent_mass_per_bed": quantity(20000.0, "kg"),
                "include_balance_of_plant": True,
            },
            {
                "equipment": "ejector",
                "ejector_type": "steam",
                "number_of_stages": 2.0,
                "suction_pressure": 50.0,
                "design_pressure_bara": quantity(1.013, "bar"),
                "suction_capacity": quantity(500.0, "kg/h"),
            },
        ]
    )
    assert close(result.equipment[0].purchased_equipment_cost, 298501.3068291901)
    assert close(result.equipment[0].total_module_cost, 1536348.9135864878)
    assert close(result.equipment[1].purchased_equipment_cost, 283464.4611349745)
    assert close(result.equipment[1].sorbent_replacement_cost, 145789.53408065136)
    assert close(result.equipment[2].purchased_equipment_cost, 3465807.084052657)
    assert close(result.equipment[2].specific_capex_per_kw, 1250.0)
    assert close(result.equipment[3].purchased_equipment_cost, 1579500.0)
    assert close(result.equipment[4].purchased_equipment_cost, 160066.84067313818)
    assert result.equipment[4].total_cost == 0.0


def test_the_pipework_states_match_the_capture() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "pipe",
                "nominal_diameter_in": 8.0,
                "length": quantity(500.0, "m"),
                "schedule": "40",
                "installation_type": "above-ground",
                "include_fittings": True,
                "fittings_per_hundred_m": 15.0,
                "number_of_flanges": 4.0,
                "include_insulation": False,
            },
            {
                "equipment": "valve",
                "valve_type": "control",
                "nominal_size_in": 4.0,
                "valve_cv": 150.0,
                "pressure_class": 600.0,
                "include_actuator": True,
                "actuator_type": "pneumatic",
            },
            {
                "equipment": "mixer",
                "mixer_type": "static",
                "pipe_diameter_in": 8.0,
                "number_of_elements": 12.0,
                "pressure_class": 300.0,
                "flanged_connections": True,
            },
            {
                "equipment": "splitter",
                "splitter_type": "manifold",
                "number_of_outlets": 4.0,
                "inlet_diameter_in": 10.0,
                "outlet_diameter_in": 6.0,
                "pressure_class": 600.0,
                "include_control_valves": False,
                "include_flow_meters": False,
            },
            {
                "equipment": "well",
                "well_capex": 80000000.0,
            },
        ]
    )
    assert close(result.equipment[0].purchased_equipment_cost, 767371.064602088)
    assert close(result.equipment[1].purchased_equipment_cost, 79395.35393096766)
    assert close(result.equipment[2].purchased_equipment_cost, 12710.002988952368)
    assert close(result.equipment[3].purchased_equipment_cost, 3861.7434195257206)
    assert result.equipment[4].purchased_equipment_cost == 80000000.0
    assert result.equipment[4].bare_module_cost == 80000000.0
    assert result.equipment[4].total_cost == 80000000.0
    assert hours(result.equipment[4].installation_man_hours) == 0.0


def test_the_bahx_matches_the_capture() -> None:
    result = equipment_cost_estimate(
        [
            {
                "equipment": "bahx",
                "core_weight": quantity(7076.159999999999, "kg"),
                "total_weight": quantity(7277.613908961697, "kg"),
                "area": quantity(2100.673511375631, "m**2"),
                "mechanical_design_present": True,
                "max_design_pressure": quantity(55.0, "bar"),
                "weight_total": quantity(7277.613908961697, "kg"),
            }
        ]
    )
    row = result.equipment[0]
    assert close(row.purchased_equipment_cost, 596625.9198089183)
    assert close(row.bare_module_cost, 2335790.476051915)
    assert close(row.total_module_cost, 2919738.095064894)
    assert close(hours(row.installation_man_hours), 254.7164868136594)
    assert close(row.equipment_cost, 596625.9198089183)
    assert close(row.installed_cost, 2297009.7912643356)
    assert close(row.specific_cost_per_m2, 284.01649117678284)
    assert close(row.annual_maintenance_cost, 11932.518396178366)
