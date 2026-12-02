"""``eos.seawater_ph_flash`` - the pressure-enthalpy state of fixed-salinity seawater.

Spec: ``specs/models/eos/seawater_ph_flash.toml``. NeqSim's ``SeawaterPHflash``: a
fixed-salinity bulk seawater solution with no phase split, so the class inverts
``h(T, P, S)`` for ``T`` inside its 273.15-353 K cooling envelope by a bracketed Newton
whose step is the residual over the solution's heat capacity.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SeawaterPhaseResult, SeawaterPhFlashResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.seawater_phase import seawater_phase

MODEL_ID = "eos.seawater_ph_flash"

_DEFAULT_SALINITY = 0.03516504
_LOW_TEMPERATURE = 273.15
_HIGH_TEMPERATURE = 353.0
_MAX_ITERATIONS = 60


def seawater_ph_flash(P: Q, H: Q, salinity: float | None = None) -> SeawaterPhFlashResult:
    """The temperature fixed-salinity seawater reaches at a pressure and enthalpy.

    Args:
        P: absolute pressure, 1e5-1.2e7 Pa.
        H: the one-mole-basis molar enthalpy, J/mol.
        salinity: Reference-Composition Salinity as a mass fraction; omitted is the
            class's 0.03516504 kg/kg.

    Raises:
        InvalidInputError: if ``H`` is not finite, or the target needs a temperature
            outside the 273.15-353 K envelope.
        OutOfRangeError: if ``P`` or the salinity is outside ``eos.seawater_phase``'s
            envelope.
        SolverNotConvergedError: if the iteration reaches its 60-step cap.

    See :func:`azoth.eos.seawater_ph_flash`.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    salinity_value = _DEFAULT_SALINITY if salinity is None else salinity

    values = {
        "P": input_to_si(spec, "P", P),
        "H": input_to_si(spec, "H", H),
        "salinity": salinity_value,
    }
    apply_checks(checks.on_input, values.get, warnings)
    if not math.isfinite(values["H"]):
        raise InvalidInputError(
            "H",
            "the specified seawater enthalpy must be finite; the class refuses a non-finite target",
        )

    def state_at(t: float) -> SeawaterPhaseResult:
        return seawater_phase(from_si(t, "K"), from_si(values["P"], "Pa"), salinity_value)

    low_state = state_at(_LOW_TEMPERATURE)
    high_state = state_at(_HIGH_TEMPERATURE)
    low_enthalpy = float(low_state.enthalpy.to("J/mol").magnitude)
    high_enthalpy = float(high_state.enthalpy.to("J/mol").magnitude)
    tolerance = max(1e-7, max(abs(low_enthalpy), abs(high_enthalpy)) * 1e-11)
    if values["H"] < low_enthalpy - tolerance or values["H"] > high_enthalpy + tolerance:
        raise InvalidInputError(
            "H",
            f"the specified enthalpy {values['H']:.9e} J/mol requires seawater outside "
            f"{_LOW_TEMPERATURE}-{_HIGH_TEMPERATURE} K, whose enthalpies are "
            f"{low_enthalpy:.9e} and {high_enthalpy:.9e} J/mol - the class's own message "
            f"and refusal",
        )

    low, high = _LOW_TEMPERATURE, _HIGH_TEMPERATURE
    temperature = min(max(float(spec["algorithm"].get("initial_temperature", 298.15)), low), high)
    last_residual = float("nan")
    for iteration in range(1, _MAX_ITERATIONS + 1):
        state = state_at(temperature)
        residual = float(state.enthalpy.to("J/mol").magnitude) - values["H"]
        last_residual = residual
        if abs(residual) <= tolerance:
            return SeawaterPhFlashResult(
                temperature=from_si(temperature, "K"),
                enthalpy=state.enthalpy,
                phase=state.phase,
                salinity=state.salinity,
                iterations=iteration,
                residual=abs(residual) / max(abs(values["H"]), 1.0),
                warnings=tuple(warnings) + tuple(state.warnings),
            )
        if residual > 0.0:
            high = temperature
        else:
            low = temperature
        candidate = temperature - residual / float(state.heat_capacity.to("J/(mol*K)").magnitude)
        temperature = candidate if low < candidate < high else 0.5 * (low + high)
    raise SolverNotConvergedError(_MAX_ITERATIONS, last_residual, tolerance)


__all__ = ["seawater_ph_flash"]
