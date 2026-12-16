"""`process.simple_teg_absorber`: both backends on the classic-SRK capture and its branches."""

from __future__ import annotations

from typing import Any

import pytest

from azoth import ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError

MODEL_ID = "process.simple_teg_absorber"


def _q(value: float, unit: str) -> Any:
    return ureg.Quantity(value, unit)


def _base(**overrides: Any) -> dict[str, Any]:
    inputs: dict[str, Any] = {
        "fluid_package": "classic_srk",
        "gas_in_components": ["methane", "ethane", "propane", "CO2", "nitrogen", "water"],
        "gas_in_n": _q(489.4970603565764, "mol/s"),
        "gas_in_z": [0.899, 0.05, 0.02, 0.02, 0.01, 0.001],
        "gas_in_p": _q(7.0e6, "Pa"),
        "gas_in_t": _q(303.15, "K"),
        "solvent_in_components": ["TEG", "water"],
        "solvent_in_n": _q(0.18578688698316137, "mol/s"),
        "solvent_in_z": [0.995, 0.005],
        "solvent_in_p": _q(7.0e6, "Pa"),
        "solvent_in_t": _q(308.15, "K"),
        "number_of_stages": 6.0,
        "stage_efficiency": 0.25,
    }
    inputs.update(overrides)
    return inputs


def _run(backend: str, **overrides: Any) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**_base(**overrides))


@pytest.mark.parametrize("backend", sorted(available()))
def test_classic_capture(backend: str) -> None:
    result = _run(backend)
    assert result.gas_out_phase_count == 1.0
    assert result.solvent_out_phase_count == 1.0
    assert result.gas_out_n.to("mol/s").magnitude == pytest.approx(489.0569038083012, rel=5e-4)
    assert result.solvent_out_n.to("mol/s").magnitude == pytest.approx(0.6259434352583947, rel=5e-4)
    assert result.gas_out_h.to("J/mol").magnitude == pytest.approx(-227.6693960971347, rel=5e-4)
    assert result.solvent_out_h.to("J/mol").magnitude == pytest.approx(-68320.04295785479, rel=5e-4)
    assert result.kwater == pytest.approx(0.00041553303299846355, rel=5e-4)
    assert result.absorption_factor == pytest.approx(2.670609060005284, rel=5e-4)
    assert result.absorption_efficiency == pytest.approx(0.8432142483058848, rel=5e-4)
    assert result.number_of_theoretical_stages == 1.5
    assert result.ntu == pytest.approx(1.3076205319505896, rel=5e-4)
    assert result.equilibrium_liquid_teg_weight_fraction == pytest.approx(
        0.8113174234673721, rel=5e-4
    )
    assert result.equilibrium_liquid_glycol_rich is True
    assert result.has_hydrocarbon_liquid is False
    assert result.hydrocarbon_liquid_mole_fraction == 0.0
    assert result.hydrocarbon_liquid_n is None
    assert result.hydrocarbon_liquid_z is None


@pytest.mark.parametrize("backend", sorted(available()))
def test_dry_gas_target_overrides_theoretical_stages(backend: str) -> None:
    result = _run(backend, water_in_dry_gas=30.0e-6)
    assert result.number_of_theoretical_stages == 2.0
    assert result.absorption_efficiency == pytest.approx(0.8432142483058848, rel=5e-4)


@pytest.mark.parametrize("backend", sorted(available()))
def test_invalid_package_and_route_are_refused(backend: str) -> None:
    with pytest.raises(AzothError):
        _run(backend, fluid_package="pr")
    with pytest.raises(AzothError):
        _run(backend, hydrocarbon_liquid_routing="somewhere_else")


def test_material_state_transfer_and_extraction_match_the_phase_ops_capture() -> None:
    """The Python material-state operations mirror the Rust helpers and pin the capture."""
    from azoth.core.units import quantity
    from azoth.process.reference._material_state import (
        MaterialState,
        mixture_for,
    )

    names = ["methane", "ethane", "propane", "CO2", "nitrogen", "water", "TEG"]
    z = [0.80, 0.03, 0.02, 0.02, 0.01, 0.005, 0.115]
    mixture, _ = mixture_for("statoil_cpa", names)
    from azoth.eos.reference.tp_multiflash import tp_multiflash

    flash = tp_multiflash(mixture, quantity(303.15, "K"), quantity(70.0, "bar"), z)
    gas = 0 if flash.x[0][5] < flash.x[1][5] else 1
    aqueous = 1 - gas
    kinds = ["aqueous", "aqueous"]
    kinds[gas] = "gas"
    state = MaterialState.from_flash_result(
        "statoil_cpa",
        names,
        303.15,
        70.0e5,
        1.0,
        flash,
        kinds,
    )
    assert state.total_enthalpy() == pytest.approx(-9727.131300670955, rel=1.0e-7)
    phi = state.phase_fugacity_coefficients(gas)
    assert phi[0] == pytest.approx(0.9014045287915964, rel=1.0e-6)
    assert phi[6] == pytest.approx(0.14054536477436133, rel=1.0e-6)
    before_x = state.phase_composition(gas)[5]
    before_beta = state.phases[gas].beta
    before_total = state.component_total(5)
    delta = 1.0e-5
    state.transfer_component(gas, aqueous, 5, delta)
    assert state.phase_composition(gas)[5] == pytest.approx(before_x, abs=1.0e-15)
    assert state.phases[gas].beta == pytest.approx(before_beta, abs=1.0e-15)
    assert state.component_total(5) == pytest.approx(before_total, abs=1.0e-15)
    state.recompute_compositions()
    assert state.phase_composition(gas)[5] < before_x
    state.recompute_phase_fractions()
    assert state.phases[gas].beta == pytest.approx(before_beta - delta, abs=1.0e-12)
    parent_h = state.phase_enthalpy(gas)
    extracted = state.extract_phase(gas)
    assert len(extracted.phases) == 1
    assert extracted.phases[0].kind == "gas"
    assert extracted.phase_moles(0) == pytest.approx(state.phase_moles(gas), abs=1.0e-15)
    assert extracted.phase_enthalpy(0) == pytest.approx(parent_h, abs=1.0e-7)
