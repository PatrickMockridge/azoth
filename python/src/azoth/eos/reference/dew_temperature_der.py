"""``eos.dew_temperature_der`` - NeqSim's derivative dew-point temperature.

Spec: ``specs/models/eos/dew_temperature_der.toml``

``DewPointTemperatureFlashDer`` relaxes the temperature for its first five passes and
then Newtons it with ``dfdT = +sum (z/K)(dln phi_vap/dT - dln phi_liq/dT)``. The
class's accumulator is ``dfdT -= (z/K)(getdfugdt(liq) - getdfugdt(vap))``, with phase
1 the liquid, so the sign is the positive one.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import OutOfRangeError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import DewTemperatureDerResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference._phase_boundary import LIQUID, _check_composition
from azoth.eos.reference._pure_saturation_temperature import pure_saturation_temperature
from azoth.eos.reference._saturation_variant import (
    evaluate,
    normalise_checked,
    pair_derivatives,
    wilson_k,
)

MODEL_ID = "eos.dew_temperature_der"

INNER_TOLERANCE = 1.0e-6
INNER_MAX_ITERATIONS = 100
TEMPERATURE_TOLERANCE = 1.0e-4
DEW_RESIDUAL = 1.0e-6
SUPERCRITICAL_RESIDUAL = 1.0e-5
COLLAPSED_K = 1.0e-3
DEFAULT_START_TEMPERATURE = 300.0


def dew_temperature_der(mixture: Mixture, P: Q, y: list[float]) -> DewTemperatureDerResult:
    """The dew-point temperature of a mixture."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    pressure = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"P": pressure}.get, warnings)
    algorithm = spec["algorithm"]
    n = len(mixture)

    if n == 1:
        pc = mixture.components[0].Pc.to_base_units().magnitude
        if pressure >= pc:
            raise OutOfRangeError(
                "P",
                pressure,
                "the dew-point temperature of a pure component is its saturation "
                "temperature, and at or above the critical pressure there is none - "
                "NeqSim throws the same `System is supercritical`",
            )
        temperature = pure_saturation_temperature(mixture, pressure, algorithm)
        reduced = reduced_parameters(mixture, temperature, pressure)
        kij = mixture.effective_kij(reduced.t_kelvin)
        liquid = phase_state(reduced, kij, [1.0], liquid=True)
        vapour = phase_state(reduced, kij, [1.0], liquid=False)
        min_t_over_tc = temperature / mixture.components[0].Tc.to_base_units().magnitude
        apply_checks(
            checks.derived,
            lambda name: min_t_over_tc if name == "min_t_over_tc" else None,
            warnings,
        )
        return DewTemperatureDerResult(
            temperature=from_si(temperature, "K"),
            incipient=(1.0,),
            k=(1.0,),
            z_liquid=liquid.z,
            z_vapour=vapour.z,
            min_t_over_tc=min_t_over_tc,
            supercritical=False,
            iterations=0,
            residual=0.0,
            warnings=tuple(warnings),
        )

    _check_composition(list(y), n, "y")
    tolerance = algorithm["tolerance"]
    temperature = algorithm.get("initial_temperature", DEFAULT_START_TEMPERATURE)
    incipient = normalise_checked(
        [yi / ki for yi, ki in zip(y, wilson_k(mixture, temperature, pressure), strict=True)],
        tolerance,
    )

    iterations = 0
    xtotal = 1.0
    ktot = 0.0
    last_k = [0.0] * n
    while True:
        iterations += 1
        if iterations > algorithm["max_iterations"]:
            break
        old_temperature = temperature
        trial = normalise_checked(incipient, tolerance)
        last_k, _, _ = evaluate(mixture, temperature, pressure, y, trial, LIQUID)
        xtotal = sum(yi / ki for yi, ki in zip(y, last_k, strict=True))
        f = xtotal - 1.0
        liquid_der, vapour_der = pair_derivatives(mixture, temperature, pressure, y, trial, LIQUID)
        dfdt = sum(
            (yi / ki) * (vap - liq)
            for yi, ki, liq, vap in zip(
                y,
                last_k,
                liquid_der.d_ln_phi_dt,
                vapour_der.d_ln_phi_dt,
                strict=True,
            )
        )
        if iterations < 5:
            temperature += iterations / (iterations + 100.0) * (xtotal * temperature - temperature)
        else:
            if not math.isfinite(dfdt) or dfdt == 0.0:
                raise SolverNotConvergedError(iterations, abs(f), tolerance)
            temperature -= iterations / (10.0 + iterations) * f / dfdt
        if not math.isfinite(temperature) or temperature <= 0.0:
            raise SolverNotConvergedError(iterations, abs(f), tolerance)

        following = trial
        for _ in range(INNER_MAX_ITERATIONS):
            last_k, _, _ = evaluate(mixture, temperature, pressure, y, following, LIQUID)
            raw = [yi / ki for yi, ki in zip(y, last_k, strict=True)]
            change = max(abs(a - b) for a, b in zip(raw, following, strict=True))
            following = normalise_checked(raw, tolerance)
            if change <= INNER_TOLERANCE:
                break
        incipient = following
        xtotal = sum(yi / ki for yi, ki in zip(y, last_k, strict=True))
        ktot = sum(abs(k - 1.0) for k in last_k)

        residual_test = abs(xtotal - 1.0) > DEW_RESIDUAL
        step_test = abs(temperature - old_temperature) / old_temperature > TEMPERATURE_TOLERANCE
        if not (
            ((residual_test or step_test) or iterations < 3)
            and iterations < algorithm["max_iterations"]
        ):
            break

    result_incipient = normalise_checked(incipient, tolerance)
    k, liquid, vapour = evaluate(mixture, temperature, pressure, y, result_incipient, LIQUID)
    min_t_over_tc = min(temperature / c.Tc.to_base_units().magnitude for c in mixture.components)
    apply_checks(
        checks.derived,
        lambda name: min_t_over_tc if name == "min_t_over_tc" else None,
        warnings,
    )
    supercritical = abs(xtotal - 1.0) > SUPERCRITICAL_RESIDUAL or (ktot < COLLAPSED_K and n > 1)
    return DewTemperatureDerResult(
        temperature=from_si(temperature, "K"),
        incipient=tuple(result_incipient),
        k=tuple(k),
        z_liquid=liquid.z,
        z_vapour=vapour.z,
        min_t_over_tc=min_t_over_tc,
        supercritical=supercritical,
        iterations=iterations,
        residual=abs(xtotal - 1.0),
        warnings=tuple(warnings),
    )


__all__ = ["dew_temperature_der"]
