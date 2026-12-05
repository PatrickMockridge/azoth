"""``eos.cricondenbar_refinement`` - refine a traced pressure maximum.

Spec: ``specs/models/eos/cricondenbar_refinement.toml``

``CricondenBarFlash.run`` calls ``EnvelopeExtremum.refine(..., true)``; the arithmetic is
the shared corrector in :mod:`azoth.eos.reference._envelope_extremum`.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import CricondenbarRefinementResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._envelope_extremum import refine

MODEL_ID = "eos.cricondenbar_refinement"


def cricondenbar_refinement(
    mixture: Mixture,
    T: Q,
    P: Q,
    z: list[float],
    x: list[float],
    y: list[float],
    beta: float,
) -> CricondenbarRefinementResult:
    """Refine the caller's traced cricondenbar.

    Raises:
        InvalidInputError: if the seed has a non-positive or non-finite ``T``/``P``, a
            ``beta`` outside ``[0, 1]``, a composition of the wrong length or sum, a
            non-positive or non-distinct phase composition, or fewer than two seed
            components.
        SolverNotConvergedError: if the corrector, the tangent solve or the extremum
            search fails.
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
        max_pressure=True,
    )
    return CricondenbarRefinementResult(
        temperature=from_si(refined.temperature, "K"),
        pressure=from_si(refined.pressure, "Pa"),
        liquid_composition=refined.liquid_composition,
        vapour_composition=refined.vapour_composition,
        k=refined.k,
        vapour_fraction=refined.vapour_fraction,
        warnings=tuple(warnings),
    )
