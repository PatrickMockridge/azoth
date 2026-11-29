"""``eos.seawater_phase`` - the fixed-salinity bulk seawater utility state.

```text
v = g_P, rho = M/v, h = (g - T g_T) M, cp = -T g_TT M
w = sqrt(-v^2/(g_PP + g_TP^2/g_TT))
```

Spec: ``specs/models/eos/seawater_phase.toml``. The surface is the same IF97 plus
IAPWS-08 saline Gibbs energy ``eos.seawater_properties`` exposes; there is no flash.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SeawaterPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.seawater_properties import _gibbs_derivative
from azoth.eos.reference.water_phase import _saturation_temperature

MODEL_ID = "eos.seawater_phase"

#: NeqSim's molar gas constant, the value its ``PhaseWaterIAPWS`` stores ``Z`` with.
NEQSIM_GAS_CONSTANT = 8.3144621

#: The class's phase molar mass, the databank's 18.015 g/mol.
PHASE_MOLAR_MASS = 0.018015

#: The class's default salinity, 35.16504 g/kg.
DEFAULT_SALINITY = 0.03516504


def seawater_phase(T: Q, P: Q, salinity: float | None = None) -> SeawaterPhaseResult:
    """The seawater utility state at a temperature, pressure and salinity.

    Args:
        T: absolute temperature, 273.15-353 K.
        P: absolute pressure, 1e5-1.2e7 Pa.
        salinity: Reference-Composition Salinity as a mass fraction; omitted is the
            class's 0.03516504 kg/kg.

    Raises:
        OutOfRangeError: outside the cooling envelope or for a non-finite input.

    See :func:`azoth.eos.reference.seawater_phase`.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    salinity = DEFAULT_SALINITY if salinity is None else salinity

    values = {
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
        "salinity": salinity,
    }
    apply_checks(checks.on_input, values.get, warnings)

    pressure_bara = values["P"] / 1.0e5
    salinity_g_per_kg = salinity * 1000.0
    g = _gibbs_derivative(values["T"], pressure_bara, salinity_g_per_kg, 0, 0)
    g_t = _gibbs_derivative(values["T"], pressure_bara, salinity_g_per_kg, 1, 0)
    g_tt = _gibbs_derivative(values["T"], pressure_bara, salinity_g_per_kg, 2, 0)
    g_p = _gibbs_derivative(values["T"], pressure_bara, salinity_g_per_kg, 0, 1)
    g_tp = _gibbs_derivative(values["T"], pressure_bara, salinity_g_per_kg, 1, 1)
    g_pp = _gibbs_derivative(values["T"], pressure_bara, salinity_g_per_kg, 0, 2)

    molar_volume = g_p * PHASE_MOLAR_MASS
    density = 1.0 / g_p
    enthalpy = (g - values["T"] * g_t) * PHASE_MOLAR_MASS
    heat_capacity = -values["T"] * g_tt * PHASE_MOLAR_MASS
    z_factor = values["P"] * molar_volume / (NEQSIM_GAS_CONSTANT * values["T"])
    sound_speed = math.sqrt(g_p * g_p / (g_tp * g_tp / g_tt - g_pp))
    phase = (
        "aqueous"
        if values["T"] <= _saturation_temperature(values["P"] / 1.0e6) or salinity > 0.0
        else "gas"
    )

    apply_checks(checks.derived, lambda _name: None, warnings)

    return SeawaterPhaseResult(
        density=from_si(density, "kg/m**3"),
        molar_volume=from_si(molar_volume, "m**3/mol"),
        z_factor=z_factor,
        enthalpy=from_si(enthalpy, "J/mol"),
        heat_capacity=from_si(heat_capacity, "J/(mol*K)"),
        sound_speed=from_si(sound_speed, "m/s"),
        phase=phase,
        salinity=salinity,
        warnings=tuple(warnings),
    )
