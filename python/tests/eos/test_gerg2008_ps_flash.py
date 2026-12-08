"""The GERG-2008 single-phase PS flash, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import gerg2008_ps_flash

Q = ureg.Quantity

COMPONENTS = ["nitrogen", "CO2", "methane"]
Z = [0.01, 0.01, 0.98]
S = -18.50892889368651
TEMPERATURE = 349.96893723363996


def call(backend: Literal["python", "rust"], **kwargs: Any) -> Any:
    with use_backend(backend):
        return gerg2008_ps_flash(**kwargs)


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_first_case_closes(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        components=COMPONENTS,
        P=Q(2.0e6, "Pa"),
        S=Q(S, "J/(mol*K)"),
        z=Z,
        gerg_model="standard",
        compressed_phase="vapour",
    )
    assert abs(result.temperature.to("K").magnitude / TEMPERATURE - 1.0) <= 1e-8
    assert abs(result.s.to("J/(mol*K)").magnitude - S) <= 1e-8
    assert abs(result.residual.to("J/(mol*K)").magnitude) <= 1e-8
    assert result.iterations >= 3


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_refusals(backend: Literal["python", "rust"]) -> None:
    with pytest.raises(OutOfRangeError):
        call(
            backend,
            components=COMPONENTS,
            P=Q(0.0, "Pa"),
            S=Q(S, "J/(mol*K)"),
            z=Z,
            gerg_model="standard",
            compressed_phase="vapour",
        )
    for gerg_model, compressed_phase in [
        ("unobtainium", "vapour"),
        ("standard", "supercritical"),
    ]:
        with pytest.raises(InvalidInputError):
            call(
                backend,
                components=COMPONENTS,
                P=Q(2.0e6, "Pa"),
                S=Q(S, "J/(mol*K)"),
                z=Z,
                gerg_model=gerg_model,
                compressed_phase=compressed_phase,
            )
