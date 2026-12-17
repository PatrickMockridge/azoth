"""``eos.aqueous_viscosity``: the ``GIJVISCT`` temperature decay of the interaction."""

from __future__ import annotations

import math

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.eos import aqueous_viscosity
from azoth.eos import components as databank

MODEL_ID = "eos.aqueous_viscosity"
SPEC = _models_gen.model(MODEL_ID)
Q = ureg.Quantity


def test_the_decay_table_is_symmetric_and_matches_the_capture() -> None:
    assert databank.viscosity_gij_decay("water", "methanol") == pytest.approx(0.01174859, rel=1e-12)
    assert databank.viscosity_gij_decay("methanol", "water") == pytest.approx(0.01174859, rel=1e-12)
    assert databank.viscosity_gij_decay("water", "MEG") == pytest.approx(0.00871077, rel=1e-12)
    assert databank.viscosity_gij_decay("MEG", "water") == pytest.approx(0.00871077, rel=1e-12)
    assert databank.viscosity_gij_decay("water", "TEG") == 0.0
    assert databank.viscosity_gij_decay("water", "ethane") == 0.0


@pytest.mark.parametrize("backend", sorted(available()))
def test_water_methanol_matches_the_decayed_grunberg_nissan(backend: str) -> None:
    inputs = {
        "components": ["water", "methanol"],
        "T": 300.0,
        "P": 500000.0,
        "z": [0.5, 0.5],
    }
    with use_backend(backend):  # type: ignore[arg-type]
        result = resolve(MODEL_ID)(**h.model_kwargs(SPEC, inputs))
    # Pure values and mass weights from the pinned aqueous-viscosity capture; G(300 K)
    # from the viscosity-mixing probe.
    w_w = 0.3598897257126875
    w_m = 1.0 - w_w
    pure_w = 0.8551044828231577
    pure_m = 0.5305720894530389
    g = 1.5676036648760903
    expected = (
        math.exp(w_w * math.log(pure_w) + w_m * math.log(pure_m) + 2.0 * w_w * w_m * g) * 1.0e-3
    )
    assert result.viscosity.to("Pa*s").magnitude == pytest.approx(expected, rel=1e-12)


def test_the_public_wrapper_is_exported() -> None:
    assert callable(aqueous_viscosity)
