"""``eos.leachman_eos_phase`` - the Leachman hydrogen phase surface.

Spec: ``specs/models/eos/leachman_eos_phase.toml``. The density root is
``NeqSimLeachman.getMolarDensity``'s (``T < Tc`` and a liquid request select the shared
liquid scan; every other request takes ``DensityLeachman(0)``), the properties are the
15-slot set in NeqSim's units, and the fugacity coefficient is the component's analytic
single-component result.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import LeachmanEosPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _leachman_kernel as kernel

MODEL_ID = "eos.leachman_eos_phase"


def leachman_eos_phase(
    T: Q,
    P: Q,
    hydrogen_type: str = "normal",
    compressed_phase: str = "vapour",
) -> LeachmanEosPhaseResult:
    """The Leachman hydrogen phase state at the requested density root.

    Args:
        T: absolute temperature.
        P: absolute pressure.
        hydrogen_type: ``normal``, ``para`` or ``ortho``.
        compressed_phase: ``liquid`` or ``vapour``. A liquid request at or above the
            critical temperature answers the single root, as NeqSim does.

    Raises:
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        InvalidInputError: if ``hydrogen_type`` or ``compressed_phase`` is not usable.
        SolverNotConvergedError: if a liquid root has no stable pressure-closed density.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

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

    density = kernel._phase_density(t_si, p_si / 1000.0, ht, liquid)
    if density is None or not density > 0.0 or not math.isfinite(density):
        raise SolverNotConvergedError(0, math.nan, 1.0e-10)
    props = kernel._phase_properties(t_si, density, ht)
    z_phase = (
        props["z"]
        * (kernel.R / kernel.NEQSIM_R)
        * (kernel.COMPONENT_MOLAR_MASS / kernel.MOLAR_MASS)
    )
    if not z_phase > 0.0 or not math.isfinite(z_phase):
        raise SolverNotConvergedError(0, math.nan, 1.0e-10)

    return LeachmanEosPhaseResult(
        z_factor=props["z"],
        molar_volume=from_si(1.0e-3 / density, "m**3/mol"),
        ln_phi=props["ar00"] + props["ar01"] - math.log(z_phase),
        u=from_si(props["u"], "J/mol"),
        h=from_si(props["h"], "J/mol"),
        s=from_si(props["s"], "J/(mol*K)"),
        cv=from_si(props["cv"], "J/(mol*K)"),
        cp=from_si(props["cp"], "J/(mol*K)"),
        g=from_si(props["g"], "J/mol"),
        w=from_si(props["w"], "m/s"),
        kappa=props["kappa"],
        warnings=tuple(warnings),
    )
