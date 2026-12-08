"""``eos.leachman_ph_flash`` - the single-phase PH flash over the Leachman surface.

Spec: ``specs/models/eos/leachman_ph_flash.toml``. Pure hydrogen; the density root is the
caller's single-phase classification, the properties are the 15-slot kernel set, and the
temperature is the class's damped quasi-Newton in ``1/T`` with a relative enthalpy
residual.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import LeachmanPhFlashResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _leachman_kernel as kernel
from azoth.eos.reference import _single_phase_flash as solver

MODEL_ID = "eos.leachman_ph_flash"


def leachman_ph_flash(
    P: Q,
    H: Q,
    hydrogen_type: str = "normal",
    compressed_phase: str = "vapour",
) -> LeachmanPhFlashResult:
    """The temperature that carries a target molar enthalpy for pure hydrogen.

    Args:
        P: absolute pressure, held fixed.
        H: the target molar enthalpy, the equation's own slot 7.
        hydrogen_type: ``normal``, ``para`` or ``ortho``.
        compressed_phase: ``liquid`` or ``vapour``; the single-phase root.

    Raises:
        OutOfRangeError: if ``P`` is not positive.
        InvalidInputError: if an isomer or a root is not usable, or ``H`` is zero.
        SolverNotConvergedError: if the surface has no density root at a trial
            temperature or the inversion reaches its cap.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    p_si = input_to_si(spec, "P", P)
    h_si = input_to_si(spec, "H", H)
    apply_checks(checks.on_input, {"P": p_si, "H": h_si}.get, warnings)

    ht = hydrogen_type.strip().lower()
    if ht not in kernel._TYPES:
        raise InvalidInputError(
            "hydrogen_type",
            f"unknown hydrogen type {hydrogen_type!r}; expected normal, para or ortho",
        )
    liquid = {"liquid": True, "vapour": False}.get(compressed_phase)
    if liquid is None:
        raise InvalidInputError(
            "compressed_phase",
            f"{compressed_phase!r} is not a density root; use 'liquid' or 'vapour'",
        )

    p_kpa = p_si / 1000.0

    def surface(t: float) -> solver.Surface:
        density = kernel._phase_density(t, p_kpa, ht, liquid)
        if density is None:
            raise SolverNotConvergedError(0, math.nan, 1.0e-10)
        props = kernel._phase_properties(t, density, ht)
        return solver.Surface(h=props["h"], s=props["s"], cp=props["cp"], z=props["z"])

    solution = solver.solve_enthalpy(surface, h_si, spec["algorithm"])

    return LeachmanPhFlashResult(
        temperature=from_si(solution.temperature, "K"),
        z_factor=solution.surface.z,
        cp=from_si(solution.surface.cp, "J/(mol*K)"),
        h=from_si(solution.surface.h, "J/mol"),
        iterations=solution.iterations,
        residual=solution.residual,
        warnings=tuple(warnings),
    )
