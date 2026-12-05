"""``eos.cricondentherm_refinement`` - refine a traced temperature maximum.

Spec: ``specs/models/eos/cricondentherm_refinement.toml``

``CricondenThermFlash.run`` calls ``EnvelopeExtremum.refine(..., false)``; the arithmetic
is the shared corrector in :mod:`azoth.eos.reference._envelope_extremum`.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import CricondenthermRefinementResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._envelope_extremum import refine

MODEL_ID = "eos.cricondentherm_refinement"


def cricondentherm_refinement(
    mixture: Mixture,
    T: Q,
    P: Q,
    z: list[float],
    x: list[float],
    y: list[float],
    beta: float,
) -> CricondenthermRefinementResult:
    """Refine the caller's traced cricondentherm.

    The errors are those of :func:`azoth.eos.cricondenbar_refinement`.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(
        checks.on_input,
        {"T": t_si, "P": p_si, "beta": float(beta)}.get,
        warnings,
    )

    refined = refine(
        mixture,
        t_si,
        p_si,
        list(z),
        list(x),
        list(y),
        float(beta),
        max_pressure=False,
    )
    return CricondenthermRefinementResult(
        temperature=from_si(refined.temperature, "K"),
        pressure=from_si(refined.pressure, "Pa"),
        liquid_composition=refined.liquid_composition,
        vapour_composition=refined.vapour_composition,
        k=refined.k,
        vapour_fraction=refined.vapour_fraction,
        warnings=tuple(warnings),
    )
