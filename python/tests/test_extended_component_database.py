"""The extended component database switch against ``ExtendedComponentDatabaseProbe``'s capture."""

from __future__ import annotations

import pytest

from azoth import ureg
from azoth._dispatch import available, use_backend
from azoth.core.errors import PropertyUnavailableError
from azoth.eos import component, components, use_extended_component_database

Q = ureg.Quantity


def test_the_extended_database_switch_round_trips() -> None:
    try:
        use_extended_component_database(False)
        with pytest.raises(PropertyUnavailableError):
            component("glucose")

        use_extended_component_database(True)
        glucose = component("glucose")
        assert glucose.Tc.to("K").magnitude == pytest.approx(755.0)
        assert glucose.Pc.to("Pa").magnitude == pytest.approx(4_820_000.0)
        assert glucose.omega == pytest.approx(2.387)
        assert components.entry("glucose").heat_of_vaporization_coefs[0] > 0.0

        # The synchronisation: nC16 is the standard row, hso4- is inserted, Cl- is extended.
        assert components.entry("nC16").Tc.to("K").magnitude == pytest.approx(723.0)
        bisulfate = components.entry("hso4-")
        assert bisulfate.molar_mass is not None
        assert bisulfate.molar_mass.to("kg/mol").magnitude == pytest.approx(0.097078)
        assert components.entry("Cl-").ionic_charge == pytest.approx(-1.0)
    finally:
        use_extended_component_database(False)

    with pytest.raises(PropertyUnavailableError):
        component("glucose")


@pytest.mark.parametrize("backend", sorted(available()))
def test_both_backends_see_the_extended_component(backend: str) -> None:
    try:
        use_extended_component_database(True)
        with use_backend(backend):  # type: ignore[arg-type]
            glucose = component("glucose")
        assert glucose.Tc.to("K").magnitude == pytest.approx(755.0)
        assert glucose.Pc.to("Pa").magnitude == pytest.approx(4_820_000.0)
    finally:
        use_extended_component_database(False)
