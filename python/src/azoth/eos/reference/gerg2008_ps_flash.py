"""``eos.gerg2008_ps_flash`` - the single-phase PS flash over the GERG-2008 surface.

Spec: ``specs/models/eos/gerg2008_ps_flash.toml``. The density root is the caller's
single-phase classification, the properties are the equation's, and the temperature is
the class's damped Newton in ``T`` with an absolute entropy residual.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Gerg2008PsFlashResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _gerg2008_h2_data as h2_data
from azoth.eos.reference import _gerg2008_kernel as kernel
from azoth.eos.reference import _gerg2008_nh3_data as nh3_data
from azoth.eos.reference import _single_phase_flash as solver

MODEL_ID = "eos.gerg2008_ps_flash"


def gerg2008_ps_flash(
    components: list[str],
    P: Q,
    S: Q,
    z: list[float],
    gerg_model: str,
    compressed_phase: str,
) -> Gerg2008PsFlashResult:
    """The temperature that carries a target molar entropy at fixed pressure.

    Args:
        components: the GERG-2008 component names, one per entry.
        P: absolute pressure, held fixed.
        S: the target molar entropy, the equation's own slot 8.
        z: the mole fractions, one per component, summing to one.
        gerg_model: ``standard``, ``hydrogen_enhanced`` or ``ammonia_extended``.
        compressed_phase: ``liquid`` or ``vapour``; the single-phase root.

    Raises:
        OutOfRangeError: if ``P`` is not positive.
        InvalidInputError: if a name, a set or a root is not usable.
        SolverNotConvergedError: if the surface has no density root at a trial
            temperature or the inversion reaches its cap.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    p_si = input_to_si(spec, "P", P)
    s_si = input_to_si(spec, "S", S)
    apply_checks(checks.on_input, {"P": p_si, "S": s_si}.get, warnings)

    tables = {
        "standard": kernel.BASE,
        "hydrogen_enhanced": h2_data.h2(),
        "ammonia_extended": nh3_data.nh3(),
    }.get(gerg_model)
    if tables is None:
        raise InvalidInputError("gerg_model", f"unknown GERG-2008 parameter set {gerg_model!r}")
    liquid = {"liquid": True, "vapour": False}.get(compressed_phase)
    if liquid is None:
        raise InvalidInputError(
            "compressed_phase",
            f"{compressed_phase!r} is not a density root; use 'liquid' or 'vapour'",
        )
    try:
        x = kernel.composition(components, z, tables.NCOMP)
    except KeyError as error:
        name = error.args[0]
        detail = (
            f"{name!r} is not a component of this GERG-2008 set"
            if kernel.is_component(name)
            else f"unknown GERG-2008 component {name!r}"
        )
        raise InvalidInputError("components", detail) from error

    p_kpa = p_si / 1000.0

    def surface(t: float) -> solver.Surface:
        density = kernel.phase_density(liquid, t, p_kpa, x, tables)
        if density is None:
            raise SolverNotConvergedError(0, math.nan, 1.0e-7)
        props = kernel.properties(t, density, x, tables)
        return solver.Surface(h=props["h"], s=props["s"], cp=props["cp"], z=props["z"])

    solution = solver.solve_entropy(surface, s_si, spec["algorithm"])

    return Gerg2008PsFlashResult(
        temperature=from_si(solution.temperature, "K"),
        z_factor=solution.surface.z,
        cp=from_si(solution.surface.cp, "J/(mol*K)"),
        s=from_si(solution.surface.s, "J/(mol*K)"),
        iterations=solution.iterations,
        residual=from_si(solution.residual, "J/(mol*K)"),
        warnings=tuple(warnings),
    )
