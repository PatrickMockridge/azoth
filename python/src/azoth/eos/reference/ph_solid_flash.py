"""``eos.ph_solid_flash`` - the PH flash through NeqSim's ``PHsolidFlash``.

The Python mirror of ``crates/azoth-eos/src/ph_solid_flash.rs``. The inner flash is the
solid-check ``TPflash`` already carried by ``eos.tp_solid_flash``; the outer loop is
NeqSim's two-step start and relaxed secant on the total molar enthalpy.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import PhSolidFlashResult, TpSolidFlashResult
from azoth.core.units import Q, from_si, input_to_si, quantity
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference.molar_enthalpy_entropy import (
    REFERENCE_TEMPERATURE,
    IdealGasModel,
    molar_enthalpy_entropy,
)
from azoth.eos.reference.tp_solid_flash import _solid_flash_with_phases_on

MODEL_ID = "eos.ph_solid_flash"

MAX_ITERATIONS = 200
STEP_TOLERANCE = 1.0e-8
INITIAL_STEP = 10.0
MAX_STEP = 2.0


def _ideal_gas_enthalpy(ideal_gas: IdealGasModel, temperature: float, z: list[float]) -> float:
    """``Component.getHID(T)`` for a composition, from the 273.15 K reference."""
    t_ref = REFERENCE_TEMPERATURE
    t2, t3, t4, t5 = temperature**2, temperature**3, temperature**4, temperature**5
    r2, r3, r4, r5 = t_ref**2, t_ref**3, t_ref**4, t_ref**5
    total = 0.0
    for i, value in enumerate(z):
        if value == 0.0:
            continue
        total += value * (
            ideal_gas.cp_a[i] * (temperature - t_ref)
            + ideal_gas.cp_b[i] * (t2 - r2) / 2.0
            + ideal_gas.cp_c[i] * (t3 - r3) / 3.0
            + ideal_gas.cp_d[i] * (t4 - r4) / 4.0
            + ideal_gas.cp_e[i] * (t5 - r5) / 5.0
        )
    return total


def _flash_with_enthalpy(
    mixture: Mixture,
    ideal_gas: IdealGasModel,
    index: int,
    solid: str,
    t_si: float,
    p_si: float,
    z: list[float],
    eos: str,
) -> tuple[TpSolidFlashResult, float]:
    """The solid-check flash and the total molar enthalpy of its state."""
    result, phases = _solid_flash_with_phases_on(
        mixture,
        index,
        solid,
        quantity(t_si, "K"),
        quantity(p_si, "Pa"),
        t_si,
        p_si,
        z,
        eos,
        [],
    )
    reduced = reduced_parameters(mixture, t_si, p_si)
    enthalpy = 0.0
    for phase in phases:
        state = phase_state(
            reduced,
            mixture.effective_kij(reduced.t_kelvin),
            list(phase.composition),
            liquid=phase.liquid,
        )
        state_h = molar_enthalpy_entropy(
            mixture,
            ideal_gas,
            quantity(t_si, "K"),
            quantity(p_si, "Pa"),
            list(phase.composition),
            state.z,
        )
        enthalpy += phase.fraction * float(state_h.h.to("J/mol").magnitude)
    if result.solid_fraction > 0.0:
        pure = [0.0] * len(z)
        pure[index] = 1.0
        h_ideal = _ideal_gas_enthalpy(ideal_gas, t_si, pure)
        h_solid = h_ideal - mixture.components[index].heat_of_fusion
        enthalpy += result.solid_fraction * h_solid
    return result, enthalpy


def ph_solid_flash(
    components: list[str],
    z: list[float],
    P: Q,
    H: Q,
    initial_temperature: Q,
    solid: str,
    eos: str,
) -> PhSolidFlashResult:
    """The temperature at which a solid-check flash matches a specified molar enthalpy."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    p_si = input_to_si(spec, "P", P)
    h_si = input_to_si(spec, "H", H)
    t_si = input_to_si(spec, "initial_temperature", initial_temperature)
    apply_checks(
        checks.on_input,
        {"P": p_si, "H": h_si, "initial_temperature": t_si}.get,
        warnings,
    )

    n = len(components)
    if len(z) != n:
        raise InvalidInputError("z", f"a feed for {n} components has {len(z)} entries")
    for i, value in enumerate(z):
        if value < 0.0:
            raise InvalidInputError(
                "z", f"z[{i}] is {value} but a mole fraction cannot be negative"
            )
    total = sum(z)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the mole fractions sum to {total}, not to one. Renormalising them here would "
            f"make a composition error invisible in every number downstream, so it is "
            f"refused instead",
        )
    if eos not in ("pr", "srk"):
        raise InvalidInputError("eos", f"{eos!r} is not one of the cubics this reaches")

    mixture, ideal_gas = databank.mixture_of(components, eos=eos)
    try:
        index = [name.strip().lower() for name in components].index(solid.strip().lower())
    except ValueError:
        raise InvalidInputError("solid", f"`{solid}` is not one of the feed's components") from None

    temperature = t_si
    f_func = 0.0
    f_func_old = 0.0
    t_old = 0.0
    t_oldold = 0.0
    dt = INITIAL_STEP
    iterations = 0
    while True:
        iterations += 1
        f_func_old = f_func
        t_oldold = t_old
        t_old = temperature
        _, enthalpy = _flash_with_enthalpy(
            mixture, ideal_gas, index, solid, temperature, p_si, z, eos
        )
        f_func = h_si - enthalpy
        df_func_dt = (f_func - f_func_old) / (t_old - t_oldold)
        if iterations < 2:
            if f_func > 0.0:
                temperature += 0.1
            elif f_func < 0.0:
                temperature -= 0.1
        else:
            if not math.isfinite(df_func_dt) or df_func_dt == 0.0:
                raise SolverNotConvergedError(iterations, f_func, STEP_TOLERANCE)
            dt = f_func / df_func_dt
            if abs(dt) > MAX_STEP:
                dt = math.copysign(MAX_STEP, dt)
            temperature -= 0.8 * dt
        if not (abs(dt) > STEP_TOLERANCE and iterations < MAX_ITERATIONS):
            break

    converged = abs(dt) <= STEP_TOLERANCE
    result, _ = _flash_with_enthalpy(mixture, ideal_gas, index, solid, temperature, p_si, z, eos)
    return PhSolidFlashResult(
        temperature=from_si(temperature, "K"),
        iterations=iterations,
        phase_count=result.phase_count,
        phase_fractions=tuple(result.phase_fractions),
        x=tuple(tuple(row) for row in result.x),
        solid_fraction=result.solid_fraction,
        solid_fugacity_coefficient=result.solid_fugacity_coefficient,
        converged=converged,
        warnings=tuple(warnings) + tuple(result.warnings),
    )


__all__ = ["ph_solid_flash"]
