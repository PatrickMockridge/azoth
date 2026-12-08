"""The Leachman single-phase PH flash, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import leachman_ph_flash

Q = ureg.Quantity

H = 7965.955428192853
TEMPERATURE = 299.2591330387107


def call(backend: Literal["python", "rust"], **kwargs: Any) -> Any:
    with use_backend(backend):
        return leachman_ph_flash(**kwargs)


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_first_case_closes(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        P=Q(1.0e6, "Pa"),
        H=Q(H, "J/mol"),
        hydrogen_type="normal",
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
            P=Q(1.0e6, "Pa"),
            H=Q(0.0, "J/mol"),
            hydrogen_type="normal",
            compressed_phase="vapour",
        )
    with pytest.raises(OutOfRangeError):
        call(
            backend,
            P=Q(0.0, "Pa"),
            H=Q(H, "J/mol"),
            hydrogen_type="normal",
            compressed_phase="vapour",
        )
    for hydrogen_type, compressed_phase in [
        ("unobtainium", "vapour"),
        ("normal", "supercritical"),
    ]:
        with pytest.raises(InvalidInputError):
            call(
                backend,
                P=Q(1.0e6, "Pa"),
                H=Q(H, "J/mol"),
                hydrogen_type=hydrogen_type,
                compressed_phase=compressed_phase,
            )
