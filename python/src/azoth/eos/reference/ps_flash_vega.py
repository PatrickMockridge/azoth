"""``eos.ps_flash_vega`` - the single-phase PS flash over the Vega helium surface."""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import PsFlashVegaResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _single_phase_flash as solver
from azoth.eos.reference import vega_eos_phase as vega

MODEL_ID = "eos.ps_flash_vega"


def ps_flash_vega(
    P: Q,
    S: Q,
    compressed_phase: str = "vapour",
    initial_temperature: Q | None = None,
) -> PsFlashVegaResult:
    """The temperature that carries a target molar entropy for pure helium."""
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    p = input_to_si(spec, "P", P)
    s = input_to_si(spec, "S", S)
    t0 = input_to_si(spec, "initial_temperature", initial_temperature)
    apply_checks(
        checks.on_input,
        {"P": p, "S": s, "initial_temperature": t0}.get,
        warnings,
    )
    if compressed_phase not in ("liquid", "vapour"):
        raise InvalidInputError(
            "compressed_phase",
            f"{compressed_phase!r} is not a density root; use 'liquid' or 'vapour'",
        )
    liquid = compressed_phase == "liquid"

    def surface(t: float) -> solver.Surface:
        try:
            rho = vega._solve_density(t, p, liquid)
        except SolverNotConvergedError as error:
            raise SolverNotConvergedError(50, math.nan, 1.0e-12) from error
        state = vega._state(t, rho)
        return solver.Surface(h=state["h"], s=state["s"], cp=state["cp"], z=state["z"])

    algorithm = dict(spec["algorithm"])
    algorithm["initial_temperature"] = t0
    solution = solver.solve_entropy(surface, s, algorithm)
    return PsFlashVegaResult(
        temperature=from_si(solution.temperature, "K"),
        z_factor=solution.surface.z,
        cp=from_si(solution.surface.cp, "J/(mol*K)"),
        s=from_si(solution.surface.s, "J/(mol*K)"),
        iterations=solution.iterations,
        residual=from_si(solution.residual, "J/(mol*K)"),
        warnings=tuple(warnings),
    )
