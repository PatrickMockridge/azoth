"""``process.mercury_removal_bed`` against its capture."""

from __future__ import annotations

import inspect

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.process import mercury_removal_bed

MODEL_ID = "process.mercury_removal_bed"
SPEC = _models_gen.model(MODEL_ID)

Q = ureg.Quantity

NAMES = ["methane", "ethane", "propane", "nitrogen", "mercury"]
Z = [
    0.8585858577186002,
    0.07070707063564943,
    0.030303030272421184,
    0.04040404036322825,
    1.0101010090807062e-09,
]
N = 756.1218297714505


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(mercury_removal_bed).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_reference_bed_matches_the_capture(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_removal_bed(NAMES, "srk", Q(N, "mol/s"), Z, Q(6.0e6, "Pa"), Q(303.15, "K"))
    assert result.outlet_n.to("mol/s").magnitude == pytest.approx(756.121829009741, rel=1e-10)
    assert result.outlet_p.to("Pa").magnitude == pytest.approx(5978987.93413403, rel=1e-10)
    assert result.efficiency == pytest.approx(0.9973160368969963, rel=1e-10)
    assert result.removal_efficiency == pytest.approx(0.9973160368969963, rel=1e-10)
    assert result.ntu == pytest.approx(5.920460806985192, rel=1e-10)
    assert result.removed_moles.to("mol/s").magnitude == pytest.approx(
        7.617095211285443e-07, rel=1e-10
    )
    assert result.pressure_drop.to("Pa").magnitude == pytest.approx(21012.06586597024, rel=1e-10)
    assert result.gas_density.to("kg/m**3").magnitude == pytest.approx(
        49.251364692212086, rel=1e-10
    )
    assert result.gas_density_mol.to("mol/m**3").magnitude == pytest.approx(
        2681.2823032667816, rel=1e-10
    )
    assert result.viscosity.to("Pa*s").magnitude == pytest.approx(1.2925932631643724e-05, rel=1e-10)
    assert result.superficial_velocity.to("m/s").magnitude == pytest.approx(
        0.15957940275725038, rel=1e-10
    )
    assert result.residence_time is not None
    assert result.residence_time.to("s").magnitude == pytest.approx(10.026356612161873, rel=1e-10)
    assert result.rate_constant.to("1/s").magnitude == pytest.approx(0.5904897497665035, rel=1e-10)
    assert result.bed_volume.to("m**3").magnitude == pytest.approx(7.0685834705770345, rel=1e-10)
    assert result.sorbent_mass.to("kg").magnitude == pytest.approx(4665.265090580843, rel=1e-10)
    assert result.inlet_mercury_moles.to("mol/s").magnitude == pytest.approx(
        7.637594232400921e-07, rel=1e-10
    )
    assert result.bed_lifetime is not None
    assert result.bed_lifetime.to("h").magnitude == pytest.approx(422939.229680222, rel=1e-10)
    assert result.average_loading == 0.0
    assert result.bed_utilisation == 0.0
    assert not result.breakthrough_occurred
    assert result.bill_of_materials == ()
    assert result.design_pressure is None


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_degraded_bed_removes_less(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_removal_bed(
            NAMES, "srk", Q(N, "mol/s"), Z, Q(6.0e6, "Pa"), Q(303.15, "K"), degradation_factor=0.001
        )
    assert result.efficiency == pytest.approx(0.005902969414959269, rel=1e-10)
    assert result.removed_moles.to("mol/s").magnitude == pytest.approx(
        4.508448515773196e-09, rel=1e-10
    )
    assert result.bed_lifetime is not None
    assert result.bed_lifetime.to("h").magnitude == pytest.approx(422.939229680222, rel=1e-10)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_setter_clamps_are_the_classes(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_removal_bed(
            NAMES,
            "srk",
            Q(N, "mol/s"),
            Z,
            Q(6.0e6, "Pa"),
            Q(303.15, "K"),
            degradation_factor=-0.2,
            bypass_fraction=2.0,
            replacement_utilisation=0.0,
        )
    assert result.efficiency == 0.0
    assert result.removal_efficiency == 0.0
    assert result.removed_moles.to("mol/s").magnitude == 0.0
    assert result.bed_lifetime is not None
    assert result.bed_lifetime.to("h").magnitude == 0.0


@pytest.mark.parametrize("backend", sorted(available()))
def test_a_fluid_without_mercury_has_absent_outputs(backend: str) -> None:
    names = ["methane", "ethane", "propane", "nitrogen"]
    z = [0.8585858585858586, 0.0707070707070707, 0.030303030303030304, 0.04040404040404041]
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_removal_bed(
            names, "srk", Q(756.1218373485694, "mol/s"), z, Q(6.0e6, "Pa"), Q(303.15, "K")
        )
    assert result.removal_efficiency is None
    assert result.bed_lifetime is None
    assert result.removed_moles.to("mol/s").magnitude == 0.0
    assert result.pressure_drop.to("Pa").magnitude == pytest.approx(21012.066084519854, rel=1e-10)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_drop_can_be_switched_off(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_removal_bed(
            NAMES,
            "srk",
            Q(N, "mol/s"),
            Z,
            Q(6.0e6, "Pa"),
            Q(303.15, "K"),
            calculate_pressure_drop=False,
        )
    assert result.pressure_drop.to("Pa").magnitude == 0.0
    assert result.outlet_p.to("Pa").magnitude == pytest.approx(6.0e6, rel=1e-15)


@pytest.mark.parametrize("backend", sorted(available()))
def test_a_two_phase_inlet_reads_the_least_dense_phase(backend: str) -> None:
    names = ["methane", "ethane", "propane", "nitrogen", "n-hexane", "mercury"]
    z = [
        0.5999999994,
        0.06999999993,
        0.049999999950000006,
        0.019999999980000002,
        0.25999999974000004,
        9.999999990000001e-10,
    ]
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_removal_bed(
            names, "srk", Q(376.37388345072145, "mol/s"), z, Q(3.0e6, "Pa"), Q(250.0, "K")
        )
    assert result.gas_density.to("kg/m**3").magnitude == pytest.approx(
        28.633256284344696, rel=1e-10
    )
    assert result.gas_density_mol.to("mol/m**3").magnitude == pytest.approx(
        1626.6317753546737, rel=1e-10
    )
    assert result.efficiency == pytest.approx(0.5834955072268374, rel=1e-10)
    assert result.removal_efficiency == pytest.approx(0.5834955072268373, rel=1e-10)
    assert result.removed_moles.to("mol/s").magnitude == pytest.approx(
        2.1961246981140084e-07, rel=1e-10
    )
    assert result.bed_lifetime is not None
    assert result.bed_lifetime.to("h").magnitude == pytest.approx(11322208.365962181, rel=1e-8)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_design_at_60_bara_matches_the_capture(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_removal_bed(
            NAMES,
            "srk",
            Q(N, "mol/s"),
            Z,
            Q(6.0e6, "Pa"),
            Q(303.15, "K"),
            mechanical_design=True,
            max_operation_pressure=Q(6.0e6, "Pa"),
        )
    assert result.design_pressure is not None
    assert result.design_pressure.to("Pa").magnitude == pytest.approx(6.6e6, rel=1e-10)
    assert result.wall_thickness is not None
    assert result.wall_thickness.to("m").magnitude == pytest.approx(0.04345345213536409, rel=1e-10)
    assert result.total_skid_weight is not None
    assert result.total_skid_weight.to("kg").magnitude == pytest.approx(
        19082.152777418916, rel=1e-10
    )
    assert result.module_height is not None
    assert result.module_height.to("m").magnitude == pytest.approx(6.5, rel=1e-10)
    bom = result.bill_of_materials
    assert len(bom) == 4
    assert bom[0].item == "Pressure Vessel Shell"
    assert bom[0].material == "SA-516-70"
    assert bom[1].item == "Sorbent Charge (PuraSpec)"
    assert bom[1].material == "PuraSpec"
    assert bom[2].item == "Support Grids and Distribution Plates"
    assert bom[2].material == "SS316L"
    assert bom[3].item == "Inlet/Outlet Nozzles"
    assert bom[3].material == "SA-516-70"


@pytest.mark.parametrize("backend", sorted(available()))
def test_design_outputs_are_absent_without_the_flag(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = mercury_removal_bed(NAMES, "srk", Q(N, "mol/s"), Z, Q(6.0e6, "Pa"), Q(303.15, "K"))
    assert result.design_pressure is None
    assert result.wall_thickness is None
    assert result.total_skid_weight is None
    assert result.bill_of_materials == ()


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_refusals_are_the_classes(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        with pytest.raises(InvalidInputError):
            mercury_removal_bed(
                NAMES,
                "srk",
                Q(N, "mol/s"),
                Z,
                Q(6.0e6, "Pa"),
                Q(303.15, "K"),
                sorbent_type="PuraSpec",
            )
        with pytest.raises((InvalidInputError, OutOfRangeError)):
            mercury_removal_bed(
                NAMES,
                "srk",
                Q(N, "mol/s"),
                Z,
                Q(6.0e6, "Pa"),
                Q(303.15, "K"),
                bed_diameter=Q(0.0, "m"),
            )
        with pytest.raises((InvalidInputError, OutOfRangeError)):
            mercury_removal_bed(
                NAMES,
                "srk",
                Q(N, "mol/s"),
                Z,
                Q(6.0e6, "Pa"),
                Q(303.15, "K"),
                void_fraction=1.0,
            )
        with pytest.raises(InvalidInputError):
            mercury_removal_bed(NAMES, "nonsense", Q(N, "mol/s"), Z, Q(6.0e6, "Pa"), Q(303.15, "K"))
        with pytest.raises(InvalidInputError):
            mercury_removal_bed(
                NAMES,
                "srk",
                Q(N, "mol/s"),
                Z,
                Q(6.0e6, "Pa"),
                Q(303.15, "K"),
                contaminant="methanol",
            )
        with pytest.raises(InvalidInputError):
            mercury_removal_bed(
                NAMES,
                "srk",
                Q(N, "mol/s"),
                Z,
                Q(6.0e6, "Pa"),
                Q(303.15, "K"),
                pore_radius=Q(6.0e-9, "m"),
            )
