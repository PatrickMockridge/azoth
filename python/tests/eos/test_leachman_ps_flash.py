"""The Leachman single-phase PS flash, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import leachman_ps_flash

Q = ureg.Quantity

S = 88.53250777016825
TEMPERATURE = 363.5385495070653


def call(backend: Literal["python", "rust"], **kwargs: Any) -> Any:
    with use_backend(backend):
        return leachman_ps_flash(**kwargs)


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_first_case_closes(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        P=Q(2.0e6, "Pa"),
        S=Q(S, "J/(mol*K)"),
        hydrogen_type="normal",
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
            P=Q(0.0, "Pa"),
            S=Q(S, "J/(mol*K)"),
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
                P=Q(2.0e6, "Pa"),
                S=Q(S, "J/(mol*K)"),
                hydrogen_type=hydrogen_type,
                compressed_phase=compressed_phase,
            )
