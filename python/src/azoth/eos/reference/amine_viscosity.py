"""``eos.amine_viscosity`` - aqueous amine viscosity from the Weiland and Teng forms.

Spec: ``specs/models/eos/amine_viscosity.toml``. The class's Grunberg-Nissan super call
is discarded and is not run; the answer depends on ``T`` and the amine/ion fractions.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture

MODEL_ID = "eos.amine_viscosity"


def _water_viscosity(temperature: float) -> float:
    return math.exp(
        -52.843 + 3703.6 / temperature + 5.866 * math.log(temperature) - 5.879e-29 * temperature**10
    )


def _molar_mass(mixture: Mixture, index: int) -> float | None:
    mass = mixture.components[index].molar_mass
    return None if mass is None else mass.to_base_units().magnitude


def _weight(mixture: Mixture, x: list[float], mixture_mass: float, name: str) -> float:
    index = mixture.index_of(name)
    if index is None:
        return 0.0
    mass = _molar_mass(mixture, index)
    return 0.0 if mass is None else x[index] * mass / mixture_mass


def _pair_weight(
    mixture: Mixture, x: list[float], mixture_mass: float, neutral: str, ion: str
) -> float:
    return _weight(mixture, x, mixture_mass, neutral) + _weight(mixture, x, mixture_mass, ion)


def _loading(mixture: Mixture, x: list[float], neutral: str, ion: str) -> float:
    neutral_index = mixture.index_of(neutral)
    ion_index = mixture.index_of(ion)
    neutral_x = 0.0 if neutral_index is None else x[neutral_index]
    ion_x = 0.0 if ion_index is None else x[ion_index]
    total = neutral_x + ion_x
    return 0.0 if total < 1.0e-20 else ion_x / total


def _has(mixture: Mixture, x: list[float], name: str) -> bool:
    index = mixture.index_of(name)
    return index is not None and x[index] > 1.0e-20


def _weiland(
    temperature: float, weight: float, alpha: float, b: float, c: float, d: float, e: float
) -> float:
    mu_w = _water_viscosity(temperature)
    exponent = (b * weight / temperature + (alpha * c + d) * weight) * (alpha * e + 1.0)
    return mu_w * math.exp(exponent)


def _mea_viscosity(mixture: Mixture, x: list[float], mixture_mass: float, t: float) -> float:
    w = _pair_weight(mixture, x, mixture_mass, "MEA", "MEA+")
    if w < 1.0e-10:
        return _water_viscosity(t)
    return _weiland(t, w, _loading(mixture, x, "MEA", "MEA+"), 21.186, 2373.0, 0.01015, 0.0093)


def _dea_viscosity(mixture: Mixture, x: list[float], mixture_mass: float, t: float) -> float:
    w = _pair_weight(mixture, x, mixture_mass, "DEA", "DEA+")
    if w < 1.0e-10:
        return _water_viscosity(t)
    return _weiland(t, w, _loading(mixture, x, "DEA", "DEA+"), 24.702, 3271.2, 0.01236, 0.01045)


def _mdea_viscosity(mixture: Mixture, x: list[float], mixture_mass: float, t: float) -> float:
    w = _pair_weight(mixture, x, mixture_mass, "MDEA", "MDEA+")
    if w < 1.0e-10:
        return _water_viscosity(t)
    visc_teng = math.exp(-12.197 - 8.905 * w + (1438.717 + 4218.749 * w) / t)
    alpha = _loading(mixture, x, "MDEA", "MDEA+")
    if alpha > 0.001:
        weiland = _weiland(t, w, alpha, 21.186, 2373.0, 0.01015, 0.0093)
        return visc_teng * (1.0 - alpha) + weiland * alpha
    return visc_teng


def _amdea_viscosity(mixture: Mixture, x: list[float], mixture_mass: float, t: float) -> float:
    w_mdea = _pair_weight(mixture, x, mixture_mass, "MDEA", "MDEA+")
    w_piperazine = _pair_weight(mixture, x, mixture_mass, "Piperazine", "Piperazine+")
    visc_mdea = _mdea_viscosity(mixture, x, mixture_mass, t)
    if w_piperazine < 1.0e-10:
        return visc_mdea
    mu_w = _water_viscosity(t)
    visc_piperazine = mu_w * math.exp(21.186 * w_piperazine / t + 0.01015 * w_piperazine)
    total = w_mdea + w_piperazine
    if total < 1.0e-10:
        return mu_w
    frac_mdea = w_mdea / total
    frac_piperazine = w_piperazine / total
    return math.exp(frac_mdea * math.log(visc_mdea) + frac_piperazine * math.log(visc_piperazine))


def amine_viscosity(mixture: Mixture, T: Q, x: list[float]) -> AmineViscosityResult:
    """The aqueous amine viscosity.

    Args:
        mixture: the components and their interaction parameters.
        T: absolute temperature.
        x: the phase's mole fractions.

    Returns:
        The aqueous amine dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if ``x`` is not a composition or a component carries no molar
            mass.
        OutOfRangeError: if ``T`` is not positive.

    Example:
        >>> import azoth
        >>> from azoth.eos.mixture import from_names
        >>> q = azoth.ureg.Quantity
        >>> r = amine_viscosity(from_names(["MDEA", "CO2", "water"]), q(313.15, "K"),
        ...     [0.15, 0.05, 0.8])
        >>> round(r.mu.magnitude, 16)
        0.005323550803106683
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    apply_checks(checks.on_input, {"T": t_si}.get, warnings)

    components = mixture.components
    if len(x) != len(components):
        raise InvalidInputError(
            "x", f"a mixture of {len(components)} components needs {len(components)} mole fractions"
        )
    if any(value < 0.0 for value in x) or abs(sum(x) - 1.0) > 1.0e-9:
        raise InvalidInputError("x", "mole fractions must be non-negative and sum to one")
    mixture_mass = 0.0
    for index in range(len(components)):
        mass = _molar_mass(mixture, index)
        if mass is None:
            raise PropertyUnavailableError(
                "component", "molar mass", "a card-added component needs its own molar mass"
            )
        mixture_mass += x[index] * mass
    if not math.isfinite(mixture_mass) or mixture_mass <= 0.0:
        raise InvalidInputError("x", "the mixture molar mass is not positive")

    has_mea = _has(mixture, x, "MEA")
    has_dea = _has(mixture, x, "DEA")
    has_mdea = _has(mixture, x, "MDEA")
    has_piperazine = _has(mixture, x, "Piperazine")
    if has_mdea and has_piperazine:
        mu = _amdea_viscosity(mixture, x, mixture_mass, t_si)
    elif has_mea:
        mu = _mea_viscosity(mixture, x, mixture_mass, t_si)
    elif has_dea:
        mu = _dea_viscosity(mixture, x, mixture_mass, t_si)
    else:
        mu = _mdea_viscosity(mixture, x, mixture_mass, t_si)
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return AmineViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
