"""``eos.bns_lbc_viscosity`` - the BNS-fitted LBC viscosity.

Spec: ``specs/models/eos/bns_lbc_viscosity.toml``. The molar density is the BNS volume
minus its translation, and the critical volumes are the class's six-slot table in SI.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BnsLbcViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "eos.bns_lbc_viscosity"

_DENSE = (0.1023, 0.023364, 0.058533, -0.0392852, 0.00926279)
_PHASES = ("gas", "oil", "aqueous", "liquid")


def _water_viscosity_micropoise(temperature: float, pressure_bar: float) -> float:
    celsius = temperature - 273.15
    base = 2.414e-5 * 10.0 ** (247.8 / (celsius + 133.15))
    return float(base * math.exp(0.002 * max(pressure_bar, 0.0)) * 1.0e7)


def bns_lbc_viscosity(
    T: Q,
    P: Q,
    x: Sequence[float],
    tc: Sequence[Q],
    pc: Sequence[Q],
    molar_mass: Sequence[Q],
    critical_volume: Sequence[Q],
    molar_volume: Q,
    molar_volume_translation: Q,
    phase_type: str,
) -> BnsLbcViscosityResult:
    """The BNS phase viscosity.

    Args:
        T: absolute temperature.
        P: absolute pressure.
        x: the phase's mole fractions.
        tc: each component's critical temperature.
        pc: each component's critical pressure.
        molar_mass: each component's molar mass.
        critical_volume: each component's effective BNS critical volume.
        molar_volume: the BNS phase's molar volume.
        molar_volume_translation: the BNS phase's volume translation.
        phase_type: the phase's NeqSim type.

    Returns:
        The BNS phase dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if the vectors differ in length, ``x`` is not a composition,
            or the translated molar volume is not positive.
        OutOfRangeError: if ``T`` or ``P`` is not positive.

    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    count = len(x)
    if any(len(vector) != count for vector in (tc, pc, molar_mass, critical_volume)):
        raise InvalidInputError(
            "x",
            "the composition, critical and molar-mass vectors must have one entry per component",
        )
    if any(value < 0.0 for value in x) or abs(sum(x) - 1.0) > 1.0e-9:
        raise InvalidInputError("x", "mole fractions must be non-negative and sum to one")
    if phase_type not in _PHASES:
        raise InvalidInputError(
            "phase_type", f"`{phase_type}` is not one of gas, oil, aqueous or liquid"
        )

    tc_si = [input_to_si(spec, "tc", value) for value in tc]
    pc_si = [input_to_si(spec, "pc", value) for value in pc]
    mass_si = [input_to_si(spec, "molar_mass", value) for value in molar_mass]
    vc_si = [input_to_si(spec, "critical_volume", value) for value in critical_volume]
    volume_si = input_to_si(spec, "molar_volume", molar_volume)
    translation_si = input_to_si(spec, "molar_volume_translation", molar_volume_translation)
    translated_volume = volume_si - translation_si
    if not math.isfinite(translated_volume) or translated_volume <= 0.0:
        raise InvalidInputError(
            "molar_volume", "the BNS molar volume minus its translation must be positive"
        )

    volume_mix = 0.0
    pseudo_tc = 0.0
    pseudo_pc_atm = 0.0
    mixture_mass = 0.0
    weighted = 0.0
    mass_sqrt_sum = 0.0
    for index in range(count):
        vc_cm3 = vc_si[index] * 1.0e6
        if not math.isfinite(vc_cm3) or vc_cm3 <= 0.0:
            raise InvalidInputError(
                "critical_volume", f"component {index} needs a finite positive critical volume"
            )
        mass_g = mass_si[index] * 1000.0
        pc_atm = pc_si[index] / 1.0e5 / 1.01325
        tr = t_si / tc_si[index]
        temp2 = tc_si[index] ** (1.0 / 6.0) / (math.sqrt(mass_g) * pc_atm ** (2.0 / 3.0))
        low = (
            34.0e-5 / temp2 * tr**0.94
            if tr <= 1.5
            else 17.78e-5 / temp2 * (4.58 * tr - 1.67) ** (5.0 / 8.0)
        ) * 1.0e4
        weighted += x[index] * low * math.sqrt(mass_g)
        mass_sqrt_sum += x[index] * math.sqrt(mass_g)
        volume_mix += x[index] * vc_cm3
        pseudo_tc += x[index] * tc_si[index]
        pseudo_pc_atm += x[index] * pc_atm
        mixture_mass += x[index] * mass_g

    low_viscosity = weighted / (mass_sqrt_sum if mass_sqrt_sum != 0.0 else 1.0)
    reference = (
        _water_viscosity_micropoise(t_si, p_si / 1.0e5)
        if phase_type == "aqueous"
        else low_viscosity
    )
    critical_density = 1.0 / volume_mix if volume_mix > 0.0 else 0.0
    molar_density = 1.0e-6 / translated_volume
    reduced_density = molar_density / critical_density if critical_density > 0.0 else 0.0
    epsilon_mix = (
        pseudo_tc ** (1.0 / 6.0) / (math.sqrt(mixture_mass) * pseudo_pc_atm ** (2.0 / 3.0))
        if mixture_mass > 0.0 and pseudo_pc_atm > 0.0
        else 0.0
    )
    dense = 0.0
    if phase_type != "aqueous" and epsilon_mix > 0.0 and reduced_density > 0.0:
        poly = sum(coefficient * reduced_density**i for i, coefficient in enumerate(_DENSE))
        dense = max(0.0, (poly**4 - 1.0e-4) / epsilon_mix) * 1.0e4
    mu = (dense + reference) / 1.0e7
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return BnsLbcViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
