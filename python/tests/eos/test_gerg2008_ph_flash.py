"""The GERG-2008 single-phase PH flash, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import gerg2008_ph_flash

Q = ureg.Quantity

COMPONENTS = ["nitrogen", "CO2", "methane"]
Z = [0.01, 0.01, 0.98]
H = -812.96969071507
TEMPERATURE = 280.1416575853647


def call(backend: Literal["python", "rust"], **kwargs: Any) -> Any:
    with use_backend(backend):
        return gerg2008_ph_flash(**kwargs)


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_first_case_closes(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        components=COMPONENTS,
        P=Q(1.0e6, "Pa"),
        H=Q(H, "J/mol"),
        z=Z,
        gerg_model="standard",
        compressed_phase="vapour",
    )
    assert abs(result.temperature.to("K").magnitude / TEMPERATURE - 1.0) <= 1e-8
    assert abs(result.h.to("J/mol").magnitude - H) / abs(H) <= 1e-8
    assert abs(result.residual) <= 1e-8
    assert result.iterations >= 3


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_refusals(backend: Literal["python", "rust"]) -> None:
    with pytest.raises(InvalidInputError):
        call(
            backend,
            components=COMPONENTS,
            P=Q(1.0e6, "Pa"),
            H=Q(0.0, "J/mol"),
            z=Z,
            gerg_model="standard",
            compressed_phase="vapour",
        )
    with pytest.raises(OutOfRangeError):
        call(
            backend,
            components=COMPONENTS,
            P=Q(0.0, "Pa"),
            H=Q(H, "J/mol"),
            z=Z,
            gerg_model="standard",
            compressed_phase="vapour",
        )
    for gerg_model, compressed_phase, components in [
        ("unobtainium", "vapour", COMPONENTS),
        ("standard", "supercritical", COMPONENTS),
        ("standard", "vapour", ["unobtainium"]),
    ]:
        with pytest.raises(InvalidInputError):
            call(
                backend,
                components=components,
                P=Q(1.0e6, "Pa"),
                H=Q(H, "J/mol"),
                z=Z if len(components) == len(Z) else [1.0],
                gerg_model=gerg_model,
                compressed_phase=compressed_phase,
            )
