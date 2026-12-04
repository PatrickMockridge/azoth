"""``eos.vh_flash_qfunc`` - NeqSim's coupled volume-enthalpy flash.

Spec: ``specs/models/eos/vh_flash_qfunc.toml``

The coupled 2x2 Newton of ``VHflashQfunc``, with the class's own finite-difference
fallback for two-phase states. Distinct from ``eos.vh_flash``, which is the decoupled
``OptimizedVUflash`` map.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import VhFlashQfuncResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._flash_property import distinct_warnings, solve_vh_qfunc
from azoth.eos.reference.molar_enthalpy_entropy import IdealGasModel

MODEL_ID = "eos.vh_flash_qfunc"


def vh_flash_qfunc(
    mixture: Mixture,
    ideal_gas: IdealGasModel,
    V: Q,
    H: Q,
    z: list[float],
) -> VhFlashQfuncResult:
    """The pressure and temperature that close the stated molar volume and enthalpy.

    Raises:
        OutOfRangeError: if ``V`` is not positive.
        SolverNotConvergedError: if the coupled Newton misses its ``1e-8`` gate.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    v_si = input_to_si(spec, "V", V)
    h_si = input_to_si(spec, "H", H)
    apply_checks(checks.on_input, {"V": v_si, "H": h_si}.get, warnings)

    algorithm = spec["algorithm"]
    solved = solve_vh_qfunc(
        mixture,
        ideal_gas,
        v_si,
        h_si,
        list(z),
        float(algorithm["tolerance"]),
        float(algorithm["max_iterations"]),
        float(algorithm.get("initial_temperature", 300.0)),
    )

    return VhFlashQfuncResult(
        P=from_si(solved["pressure"], "Pa"),
        T=from_si(solved["temperature"], "K"),
        residual_V=solved["residual_v"],
        residual_H=solved["residual_h"],
        warnings=distinct_warnings(warnings),
    )
