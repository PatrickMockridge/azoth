"""``eos.calcium_sulfate_phase_boundary_qualification`` - the COMPSALT evidence view.

```text
ln Ksp = A/T + B + C ln T + D T + E/T^2 - Vdelta (P - 1.01325)/(83.1446 T)
transition: bisect ln Ksp_G - ln Ksp_A = 0 over 273.15-373.15 K
a_H2O = exp(0.5 (ln Ksp_G - ln Ksp_A)) at 1 bara
```

Spec: ``specs/models/eos/calcium_sulfate_phase_boundary_qualification.toml``. The
decision is the class's fail-closed one: ACCEPTED only if all four evidence envelopes
pass.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import CalciumSulfatePhaseBoundaryQualificationResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "eos.calcium_sulfate_phase_boundary_qualification"

#: The two COMPSALT rows: ``(A, B, C, D, E, Vdelta_cm3_per_mol)``.
ANHYDRITE = (-19966.8, 454.86, -69.84, 0.0, 0.0, -52.4)
GYPSUM = (-26309.9, 815.978, -138.361, 0.167863, 18.6143, -33.0)

GAS_CONSTANT_CM3_BAR_PER_MOL_K = 83.1446
REFERENCE_PRESSURE_BARA = 1.01325

PURE_WATER_MINIMUM_C = 41.0
PURE_WATER_MAXIMUM_C = 43.0
NACL_25_MINIMUM = 0.8551
NACL_25_MAXIMUM = 0.8634
NACL_40_MINIMUM = 0.9370
NACL_40_MAXIMUM = 0.9587
REFERENCE_PRESSURE_TOLERANCE_BARA = 0.02

ANHYDRITE_CELL_VOLUME_ANGSTROM3 = 305.487
GYPSUM_CELL_VOLUME_ANGSTROM3 = 494.536
AVOGADRO_ANGSTROM3_TO_CM3_PER_MOL = 0.602214076
FORMULA_UNITS_PER_CELL = 4.0
WATER_MOLAR_MASS_G_PER_MOL = 18.01528
WATER_DENSITY_KG_PER_M3 = 997.047013


def _log_pressure_correction(vdelta: float, temperature: float, pressure_bara: float) -> float:
    if abs(vdelta) <= 1.0e-10 or pressure_bara <= 1.013:
        return 0.0
    delta = pressure_bara - REFERENCE_PRESSURE_BARA
    correction = -vdelta * delta / (GAS_CONSTANT_CM3_BAR_PER_MOL_K * temperature)
    return min(50.0, max(-50.0, correction))


def _ln_ksp(row: tuple[float, ...], temperature: float, pressure_bara: float) -> float:
    a, b, c, d, e, vdelta = row
    return (
        a / temperature
        + b
        + c * math.log(temperature)
        + d * temperature
        + e / (temperature * temperature)
        + _log_pressure_correction(vdelta, temperature, pressure_bara)
    )


def _ln_difference(temperature: float, pressure_bara: float) -> float:
    return _ln_ksp(GYPSUM, temperature, pressure_bara) - _ln_ksp(
        ANHYDRITE, temperature, pressure_bara
    )


def _solve_transition(pressure_bara: float) -> float:
    lower = 273.15
    upper = 373.15
    lower_residual = _ln_difference(lower, pressure_bara)
    upper_residual = _ln_difference(upper, pressure_bara)
    if lower_residual == 0.0:
        return lower
    if upper_residual == 0.0:
        return upper
    if math.copysign(1.0, lower_residual) == math.copysign(1.0, upper_residual):
        raise ValueError("COMPSALT gypsum/anhydrite correlations do not bracket 0-100 C")
    for _ in range(100):
        trial = 0.5 * (lower + upper)
        residual = _ln_difference(trial, pressure_bara)
        if abs(residual) <= 1.0e-12:
            return trial
        if math.copysign(1.0, residual) == math.copysign(1.0, lower_residual):
            lower = trial
            lower_residual = residual
        else:
            upper = trial
    return 0.5 * (lower + upper)


def _required_water_activity(temperature: float) -> float:
    return math.exp(0.5 * _ln_difference(temperature, 1.0))


def _within(value: float, minimum: float, maximum: float) -> bool:
    return math.isfinite(value) and minimum <= value <= maximum


def calcium_sulfate_phase_boundary_qualification(
    T: Q, P: Q
) -> CalciumSulfatePhaseBoundaryQualificationResult:
    """The calcium-sulfate phase-boundary qualification.

    Args:
        T: the evaluated temperature, positive.
        P: the evaluated pressure, positive.

    Raises:
        OutOfRangeError: for a non-positive or non-finite input.
        SolverNotConvergedError: if the 0-100 C residuals share a sign.

    See :func:`azoth.eos.reference.calcium_sulfate_phase_boundary_qualification`.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
    }
    apply_checks(checks.on_input, values.get, warnings)

    pressure_bara = values["P"] / 1.0e5
    pure_water = _solve_transition(1.0)
    at_pressure = (
        pure_water
        if pressure_bara <= 1.013 or pressure_bara == REFERENCE_PRESSURE_BARA
        else _solve_transition(pressure_bara)
    )
    activity_25 = _required_water_activity(298.15)
    activity_40 = _required_water_activity(313.15)

    anhydrite_volume = (
        ANHYDRITE_CELL_VOLUME_ANGSTROM3 * AVOGADRO_ANGSTROM3_TO_CM3_PER_MOL / FORMULA_UNITS_PER_CELL
    )
    gypsum_volume = (
        GYPSUM_CELL_VOLUME_ANGSTROM3 * AVOGADRO_ANGSTROM3_TO_CM3_PER_MOL / FORMULA_UNITS_PER_CELL
    )
    water_volume = WATER_MOLAR_MASS_G_PER_MOL / (WATER_DENSITY_KG_PER_M3 / 1000.0)
    crystallographic = anhydrite_volume + 2.0 * water_volume - gypsum_volume
    compsalt = GYPSUM[5] - ANHYDRITE[5]
    difference = compsalt - crystallographic

    pure_water_pass = _within(pure_water - 273.15, PURE_WATER_MINIMUM_C, PURE_WATER_MAXIMUM_C)
    nacl_25_pass = _within(activity_25, NACL_25_MINIMUM, NACL_25_MAXIMUM)
    nacl_40_pass = _within(activity_40, NACL_40_MINIMUM, NACL_40_MAXIMUM)
    reference_pass = abs(pressure_bara - 1.0) <= REFERENCE_PRESSURE_TOLERANCE_BARA
    decision = (
        "ACCEPTED"
        if pure_water_pass and nacl_25_pass and nacl_40_pass and reference_pass
        else "REJECTED"
    )

    to_si = 1.0e-6
    return CalciumSulfatePhaseBoundaryQualificationResult(
        predicted_pure_water_transition=from_si(pure_water, "K"),
        predicted_transition_at_pressure=from_si(at_pressure, "K"),
        required_water_activity_25=activity_25,
        required_water_activity_40=activity_40,
        anhydrite_lumped_volume=from_si(ANHYDRITE[5] * to_si, "m**3/mol"),
        gypsum_lumped_volume=from_si(GYPSUM[5] * to_si, "m**3/mol"),
        anhydrite_log_ksp_pressure_correction=_log_pressure_correction(
            ANHYDRITE[5], values["T"], pressure_bara
        ),
        gypsum_log_ksp_pressure_correction=_log_pressure_correction(
            GYPSUM[5], values["T"], pressure_bara
        ),
        crystallographic_transition_volume=from_si(crystallographic * to_si, "m**3/mol"),
        compsalt_transition_volume=from_si(compsalt * to_si, "m**3/mol"),
        transition_volume_difference=from_si(difference * to_si, "m**3/mol"),
        transition_volume_ratio=compsalt / crystallographic,
        decision=decision,
        warnings=tuple(warnings),
    )
