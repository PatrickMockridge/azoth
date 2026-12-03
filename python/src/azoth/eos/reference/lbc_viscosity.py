"""``eos.lbc_viscosity`` - the Lohrenz-Bray-Clark liquid viscosity.

Spec: ``specs/models/eos/lbc_viscosity.toml``. The density is the physical-properties
density, and the critical volumes are the class's effective ``getCriticalVolume``.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import LbcViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture

MODEL_ID = "eos.lbc_viscosity"

_DENSE = (0.10230, 0.023364, 0.058533, -0.040758, 0.0093324)
_PHASES = ("gas", "oil", "aqueous", "liquid")


def _water_viscosity_micropoise(temperature: float, pressure_bar: float) -> float:
    celsius = temperature - 273.15
    base = 2.414e-5 * 10.0 ** (247.8 / (celsius + 133.15))
    return float(base * math.exp(0.002 * max(pressure_bar, 0.0)) * 1.0e7)


def lbc_viscosity(
    mixture: Mixture,
    T: Q,
    P: Q,
    density: Q,
    z: list[float],
    critical_volume: Sequence[Q],
    phase_type: str,
) -> LbcViscosityResult:
    """The LBC liquid viscosity of a phase.

    Args:
        mixture: the components and their interaction parameters.
        T: absolute temperature.
        P: absolute pressure.
        density: the phase's physical-properties mass density.
        z: the phase's mole fractions.
        critical_volume: each component's effective LBC critical volume.
        phase_type: the phase's NeqSim type.

    Returns:
        The liquid dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if the composition or the critical volumes are the wrong
            length, or a component carries no molar mass.
        OutOfRangeError: if ``T``, ``P`` or ``density`` is not positive.

    Example:
        >>> import azoth
        >>> from azoth.eos.mixture import from_names
        >>> q = azoth.ureg.Quantity
        >>> r = lbc_viscosity(
        ...     from_names(["methane", "n-butane"]), q(300.0, "K"), q(2.0e6, "Pa"),
        ...     q(549.3851668858096, "kg/m**3"), [0.09542082642782022, 0.9045791735721797],
        ...     [9.9e-5, 2.55e-4], "oil")
        >>> round(r.mu.magnitude, 16)
        0.00011767253706032406
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    rho = input_to_si(spec, "density", density)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si, "density": rho}.get, warnings)

    components = mixture.components
    if len(z) != len(components):
        raise InvalidInputError(
            "z", f"a mixture of {len(components)} components needs {len(components)} mole fractions"
        )
    if any(value < 0.0 for value in z) or abs(sum(z) - 1.0) > 1.0e-9:
        raise InvalidInputError("z", "mole fractions must be non-negative and sum to one")
    vc_si = [
        value.to("m**3/mol").magnitude if hasattr(value, "to") else float(value)
        for value in critical_volume
    ]
    if len(vc_si) != len(components):
        raise InvalidInputError(
            "critical_volume",
            f"a mixture of {len(components)} components needs {len(components)} critical volumes",
        )
    if phase_type not in _PHASES:
        raise InvalidInputError(
            "phase_type", f"`{phase_type}` is not one of gas, oil, aqueous or liquid"
        )

    volume_mix = 0.0
    pseudo_tc = 0.0
    pseudo_pc_atm = 0.0
    mixture_mass = 0.0
    weighted = 0.0
    mass_sqrt_sum = 0.0
    for index, component in enumerate(components):
        vc_cm3 = vc_si[index] * 1.0e6
        if not math.isfinite(vc_cm3) or vc_cm3 <= 0.0:
            raise InvalidInputError(
                "critical_volume",
                f"component {index} needs a finite positive critical volume, got {vc_si[index]}",
            )
        if component.molar_mass is None:
            raise PropertyUnavailableError(
                "component", "molar mass", "a card-added component needs its own molar mass"
            )
        mass_g = component.molar_mass.to_base_units().magnitude * 1000.0
        tc = component.Tc.to_base_units().magnitude
        pc_atm = component.Pc.to_base_units().magnitude / 1.0e5 / 1.01325
        tr = t_si / tc
        temp2 = tc ** (1.0 / 6.0) / (math.sqrt(mass_g) * pc_atm ** (2.0 / 3.0))
        low = (
            34.0e-5 / temp2 * tr**0.94
            if tr < 1.5
            else 17.78e-5 / temp2 * (4.58 * tr - 1.67) ** (5.0 / 8.0)
        ) * 1.0e4
        xi = z[index]
        weighted += xi * low * math.sqrt(mass_g)
        mass_sqrt_sum += xi * math.sqrt(mass_g)
        volume_mix += xi * vc_cm3
        pseudo_tc += xi * tc
        pseudo_pc_atm += xi * pc_atm
        mixture_mass += xi * mass_g

    low_viscosity = weighted / (mass_sqrt_sum if mass_sqrt_sum != 0.0 else 1.0)
    reference = (
        _water_viscosity_micropoise(t_si, p_si / 1.0e5)
        if phase_type == "aqueous"
        else low_viscosity
    )
    critical_density = 1.0 / volume_mix if volume_mix > 0.0 else 0.0
    molar_density = rho / (mixture_mass / 1000.0) / 1.0e6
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

    return LbcViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
