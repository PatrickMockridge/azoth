"""``eos.ph_flash_vega`` - the single-phase PH flash over the Vega helium surface."""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import PhFlashVegaResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _single_phase_flash as solver
from azoth.eos.reference import vega_eos_phase as vega

MODEL_ID = "eos.ph_flash_vega"


def ph_flash_vega(
    P: Q,
    H: Q,
    compressed_phase: str = "vapour",
    initial_temperature: Q | None = None,
) -> PhFlashVegaResult:
    """The temperature that carries a target molar enthalpy for pure helium."""
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    p = input_to_si(spec, "P", P)
    h = input_to_si(spec, "H", H)
    t0 = input_to_si(spec, "initial_temperature", initial_temperature)
    apply_checks(
        checks.on_input,
        {"P": p, "H": h, "initial_temperature": t0}.get,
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
    solution = solver.solve_enthalpy(surface, h, algorithm)
    return PhFlashVegaResult(
        temperature=from_si(solution.temperature, "K"),
        z_factor=solution.surface.z,
        cp=from_si(solution.surface.cp, "J/(mol*K)"),
        h=from_si(solution.surface.h, "J/mol"),
        iterations=solution.iterations,
        residual=solution.residual,
        warnings=tuple(warnings),
    )
