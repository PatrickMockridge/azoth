"""The wax phase's four solid-solution models, and the arithmetic they share.

Mirrors ``crates/azoth-eos/src/wax_model.rs`` line for line.

NeqSim's ``WaxModelCorrelations`` is one package-private class under all four: the
Morgan-Kobayashi vaporization enthalpy, the normalisation of the wax phase's composition over
its formers, the coefficient guard, and the solid coefficient that adds the fusion,
heat-capacity, Poynting and activity terms to the reference liquid's own.

``pedersen`` is :mod:`azoth.eos.reference.wax_solid_fugacity`'s answer; ``won``, ``wilson``
and ``coutinho`` add an activity coefficient that is a function of the wax phase's own former
composition, so their coefficients are rebuilt at every trial of the flash.

The class's correlations read g/mol, g/cm3 and calories; the phase state and this module's
arguments are SI, and the two gas constants are the class's own.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.units import Q, quantity
from azoth.eos.cubic import PR, SRK
from azoth.eos.mixture import Component, Mixture
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

#: NeqSim's ``ThermodynamicConstantsInterface.R``, which the class's compiled form states.
GAS_CONSTANT = 8.3144621

#: The same constant in cal/(mol K), which the Won model's thermal terms use.
CALORIE_GAS_CONSTANT = 1.9858775

#: One bar, the solid coefficient's pressure reference.
REFERENCE_PRESSURE = 1.0e5

#: The solid's molar volume over the liquid's, NeqSim's own shortcut.
SOLID_VOLUME_RATIO = 0.9

#: The four model names, as ``PhaseWax.validateWaxComponentModel`` spells them.
MODELS = ("pedersen", "won", "wilson", "coutinho")


def _si(value: Q, unit: str) -> float:
    """A quantity's magnitude in the stated unit."""
    return float(value.to(unit).magnitude)


def parse(name: str) -> str:
    """The model a dispatcher string names.

    Raises:
        InvalidInputError: for a name the class does not support.
    """
    lowered = name.lower()
    if lowered not in MODELS:
        raise InvalidInputError("wax_model", f"`{name}` is not Pedersen, Won, Wilson or Coutinho")
    return lowered


def non_former_marker(model: str) -> float:
    """NeqSim's marker for a component that cannot be in the wax phase.

    ``ComponentWax.fugcoef`` and ``ComponentCoutinhoWax.fugcoef`` return ``1e50``; the Won
    and Wilson classes return ``1e30``.
    """
    return 1.0e30 if model in ("won", "wilson") else 1.0e50


def _reference_liquid(
    molar_mass: float,
    tc: float,
    pc: float,
    omega: float,
    t: float,
    p: float,
    eos: str,
) -> tuple[float, float]:
    """The reference liquid's own coefficient and molar volume, for one component.

    NeqSim's ``ComponentSolid.setSolidRefFluidPhase`` clones the host phase's class and adds
    this component alone; the alpha is that cubic's Soave form at the component's acentric
    factor.
    """
    if eos not in ("pr", "srk"):
        raise InvalidInputError(
            "eos",
            f"`{eos}` is not a cubic this reaches: NeqSim builds the reference liquid from "
            "the *host phase's* class, and only `pr` and `srk` have a wax route",
        )
    reference = Mixture(
        components=(
            Component(
                Tc=quantity(tc, "K"),
                Pc=quantity(pc, "Pa"),
                omega=omega,
                molar_mass=quantity(molar_mass, "kg/mol"),
            ),
        ),
        cubic=PR if eos == "pr" else SRK,
        alpha=eos,
    )
    reduced = reduced_parameters(reference, t, p)
    state = phase_state(reduced, reference.kij, [1.0], liquid=True)
    return math.exp(state.ln_phi[0]), state.z * GAS_CONSTANT * t / p


def _coefficient(logarithm: float, name: str) -> float:
    """``WaxModelCorrelations.coefficient``: an exponential a flash can carry."""
    value = math.exp(logarithm)
    if not (math.isfinite(value) and value > 0.0):
        raise InvalidInputError(
            "components",
            f"the wax coefficient for {name} is not finite and positive (ln = {logarithm})",
        )
    return value


def former_fractions(mixture: Mixture, x: Sequence[float]) -> list[float]:
    """``WaxModelCorrelations.composition``: the phase's fractions over its formers."""
    if len(x) != len(mixture.components):
        raise InvalidInputError(
            "x",
            f"a wax phase for {len(mixture.components)} components was given {len(x)} fractions",
        )
    out = [0.0] * len(x)
    total = 0.0
    for index, component in enumerate(mixture.components):
        if not component.wax_former:
            continue
        value = float(x[index])
        if not (math.isfinite(value) and value >= 0.0):
            raise InvalidInputError(
                "x", f"the wax fraction of component {index} is not a non-negative number"
            )
        out[index] = value
        total += value
    if not (math.isfinite(total) and total > 0.0):
        raise InvalidInputError("x", "the wax phase carries no wax-former composition")
    return [value / total for value in out]


def vaporization_enthalpy(t: float, tc: float, omega: float) -> float:
    """``WaxModelCorrelations.vaporizationEnthalpy``: Morgan-Kobayashi PERT2, J/mol."""
    if (
        not (math.isfinite(t) and t > 0.0)
        or not (math.isfinite(tc) and t < tc)
        or not math.isfinite(omega)
    ):
        raise InvalidInputError(
            "components",
            "the wax vaporization correlation requires 0 < T < Tc and a finite omega: "
            f"T = {t}, Tc = {tc}, omega = {omega}",
        )
    tau = 1.0 - t / tc
    # numerics-ok: NeqSim `WaxModelCorrelations` writes 0.3333 / 0.8333 / 1.2083, not the
    # rationals 1/3, 5/6 and 29/24.
    tau13 = tau**0.3333
    # numerics-ok: the class writes 0.8333, not 5/6.
    tau56 = tau**0.8333
    # numerics-ok: the class writes 1.2083, not 29/24.
    tau29 = tau**1.2083
    h0 = (
        5.2804 * tau13
        + 12.865 * tau56
        + 1.171 * tau29
        + tau * (-13.116 + tau * (0.4858 - 1.088 * tau))
    )
    h1 = (
        0.080022 * tau13
        + 273.23 * tau56
        + 465.08 * tau29
        + tau * (-638.51 + tau * (-145.12 + 74.049 * tau))
    )
    h2 = (
        7.2543 * tau13
        - 346.45 * tau56
        - 610.48 * tau29
        + tau * (839.89 + tau * (160.05 - 50.711 * tau))
    )
    enthalpy: float = GAS_CONSTANT * tc * (h0 + omega * (h1 + omega * h2))
    if not (math.isfinite(enthalpy) and enthalpy > 0.0):
        raise InvalidInputError(
            "components",
            f"the wax vaporization enthalpy is not positive at T = {t}, Tc = {tc}, omega = {omega}",
        )
    return enthalpy


def _grams_per_mole(component: Component, name: str) -> float:
    if component.molar_mass is None:
        raise InvalidInputError(
            "components", f"{name} is read by the wax model and carries no molar mass"
        )
    return _si(component.molar_mass, "kg/mol") * 1000.0


def _fit_acentric(molar_mass_grams: float) -> float:
    carbon_number = molar_mass_grams / 14.0
    return 0.0520750 + 0.0448946 * carbon_number - 0.000185397 * carbon_number * carbon_number


def _pedersen_triple_point(molar_mass_grams: float) -> float:
    return 374.5 + 0.02617 * molar_mass_grams - 20172.0 / molar_mass_grams


def solid_coefficient(
    component: Component,
    name: str,
    t: float,
    p: float,
    eos: str,
    ln_activity: float,
) -> float:
    """The solid coefficient with a stated logarithmic activity coefficient."""
    if component.molar_mass is None:
        raise InvalidInputError("components", f"{name} is a wax former and carries no molar mass")
    molar_mass = _si(component.molar_mass, "kg/mol")
    triple_point = component.triple_point_temperature
    if not (math.isfinite(component.heat_of_fusion) and component.heat_of_fusion > 0.0) or not (
        math.isfinite(triple_point) and triple_point > 0.0
    ):
        raise InvalidInputError("components", f"{name} is a wax former and carries no fusion data")
    phi_liquid, v_liquid = _reference_liquid(
        molar_mass,
        _si(component.Tc, "K"),
        _si(component.Pc, "Pa"),
        component.omega,
        t,
        p,
        eos,
    )
    v_solid = SOLID_VOLUME_RATIO * v_liquid
    pressure_term = -(v_liquid - v_solid) * (p - REFERENCE_PRESSURE) / GAS_CONSTANT / t
    molar_mass_grams = molar_mass * 1000.0
    delta_cp_sl = (0.3033 * molar_mass_grams - 4.635e-4 * molar_mass_grams * t) * 4.184
    triple_point_ratio = triple_point / t
    heat_capacity_term = (
        delta_cp_sl / GAS_CONSTANT * (triple_point_ratio - 1.0 - math.log(triple_point_ratio))
    )
    fusion_term = -component.heat_of_fusion / (GAS_CONSTANT * t) * (1.0 - t / triple_point)
    return _coefficient(
        math.log(phi_liquid) + fusion_term + heat_capacity_term + pressure_term + ln_activity,
        name,
    )


def _won_volume_and_param(molar_mass_grams: float, tc: float, t: float) -> tuple[float, float]:
    d25 = 0.8155 + 6.273e-5 * molar_mass_grams - 13.06 / molar_mass_grams
    volume = molar_mass_grams / d25
    if not (math.isfinite(volume) and volume > 0.0):
        raise InvalidInputError(
            "components",
            f"the Won molar volume of {molar_mass_grams} g/mol is not positive",
        )
    triple_point = _pedersen_triple_point(molar_mass_grams)
    heat_of_fusion = 0.1426 * molar_mass_grams * triple_point
    omega = _fit_acentric(molar_mass_grams)
    vaporization = vaporization_enthalpy(t, tc, omega) / 4.184
    cohesive = (vaporization + heat_of_fusion - CALORIE_GAS_CONSTANT * t) / volume
    if not (math.isfinite(cohesive) and cohesive > 0.0):
        raise InvalidInputError(
            "components",
            f"the Won solid cohesive energy of {molar_mass_grams} g/mol is not positive",
        )
    return volume, math.sqrt(cohesive)


def won_activity(
    mixture: Mixture, fractions: Sequence[float], names: Sequence[str], t: float
) -> list[float]:
    """The Won model's logarithmic activity coefficient for every component."""
    count = len(mixture.components)
    volume = [0.0] * count
    param = [0.0] * count
    volume_sum = 0.0
    weighted = 0.0
    for index, component in enumerate(mixture.components):
        if not component.wax_former:
            continue
        molar_mass_grams = _grams_per_mole(component, names[index])
        v, delta = _won_volume_and_param(molar_mass_grams, _si(component.Tc, "K"), t)
        volume[index] = v
        param[index] = delta
        volume_sum += fractions[index] * v
        weighted += fractions[index] * v * delta
    if not (math.isfinite(volume_sum) and volume_sum > 0.0):
        raise InvalidInputError("x", "the Won mixture volume is not positive")
    mixed = weighted / volume_sum
    out = [0.0] * count
    for index, component in enumerate(mixture.components):
        if not component.wax_former:
            continue
        difference = mixed - param[index]
        out[index] = volume[index] * difference * difference / (CALORIE_GAS_CONSTANT * t)
    return out


def _wilson_self_energy(molar_mass_grams: float, tc: float, t: float) -> float:
    carbon_number = molar_mass_grams / 14.0
    omega = _fit_acentric(molar_mass_grams)
    vaporization = vaporization_enthalpy(t, tc, omega)
    triple_point = _pedersen_triple_point(molar_mass_grams)
    heat_of_fusion = 0.1426 * molar_mass_grams * triple_point * 4.184
    transition = max(0.0, (3.7791 * carbon_number - 12.654) * 1000.0 - heat_of_fusion)
    sublimation = vaporization + heat_of_fusion + transition
    return -2.0 / 6.0 * (sublimation - GAS_CONSTANT * t)


def wilson_activity(
    mixture: Mixture, fractions: Sequence[float], names: Sequence[str], t: float
) -> list[float]:
    """The Wilson model's logarithmic activity coefficient for every component."""
    count = len(mixture.components)
    self_energy = [0.0] * count
    molar_mass = [0.0] * count
    for index, component in enumerate(mixture.components):
        if not component.wax_former:
            continue
        molar_mass[index] = _grams_per_mole(component, names[index])
        self_energy[index] = _wilson_self_energy(molar_mass[index], _si(component.Tc, "K"), t)

    def lam(a: int, b: int) -> float:
        shorter = a if molar_mass[a] <= molar_mass[b] else b
        return _coefficient(-(self_energy[shorter] - self_energy[a]) / (GAS_CONSTANT * t), names[a])

    out = [0.0] * count
    for this, component in enumerate(mixture.components):
        if not component.wax_former:
            continue
        sum1 = 0.0
        for i in range(count):
            if fractions[i] != 0.0:
                sum1 += fractions[i] * lam(this, i)
        sum2 = 0.0
        for i in range(count):
            if fractions[i] == 0.0:
                continue
            temp_sum = 0.0
            for j in range(count):
                if fractions[j] != 0.0:
                    temp_sum += fractions[j] * lam(i, j)
            sum2 += fractions[i] * lam(i, this) / temp_sum
        out[this] = math.log(_coefficient(1.0 - math.log(sum1) - sum2, names[this]))
    return out


def _uniqac_rq(molar_mass_grams: float) -> tuple[float, float]:
    carbon_number = max(1.0, (molar_mass_grams - 2.016) / 14.027)
    return 0.6744 * carbon_number + 0.4534, 0.5400 * carbon_number + 0.6160


def _coutinho_sublimation(component: Component, name: str, t: float) -> float:
    molar_mass_grams = _grams_per_mole(component, name)
    carbon_number = max(1.0, (molar_mass_grams - 2.016) / 14.027)
    triple_point = (
        component.triple_point_temperature
        if component.triple_point_temperature > 0.0
        else _pedersen_triple_point(molar_mass_grams)
    )
    heat_of_fusion = (
        component.heat_of_fusion
        if component.heat_of_fusion > 0.0
        else 0.1426 * molar_mass_grams * triple_point / 0.238845
    )
    transition = max(0.0, (3.7791 * carbon_number - 12.654) * 1000.0 - heat_of_fusion)
    # The Coutinho carbon number, not ``M/14``: the class fits its acentric factor from
    # ``getCarbonNumber``, ``(M - 2.016)/14.027``, where Won and Wilson use ``M/14``.
    omega = 0.0520750 + 0.0448946 * carbon_number - 0.000185397 * carbon_number * carbon_number
    return vaporization_enthalpy(t, _si(component.Tc, "K"), omega) + heat_of_fusion + transition


def coutinho_activity(
    mixture: Mixture, fractions: Sequence[float], names: Sequence[str], t: float
) -> list[float]:
    """The Coutinho predictive-UNIQUAC logarithmic activity coefficient."""
    count = len(mixture.components)
    r = [0.0] * count
    q = [0.0] * count
    sum_r = 0.0
    sum_q = 0.0
    for index, component in enumerate(mixture.components):
        if not component.wax_former:
            continue
        molar_mass_grams = _grams_per_mole(component, names[index])
        r[index], q[index] = _uniqac_rq(molar_mass_grams)
        sum_r += fractions[index] * r[index]
        sum_q += fractions[index] * q[index]
    if not (sum_r > 0.0 and sum_q > 0.0):
        raise InvalidInputError("x", "the Coutinho volume and area fractions are not positive")

    l = [0.0] * count
    for index in range(count):
        if mixture.components[index].wax_former:
            l[index] = 10.0 / 2.0 * (r[index] - q[index]) - (r[index] - 1.0)

    def lam(a: int, b: int) -> float:
        shorter = a if r[a] <= r[b] else b
        cohesive = _coutinho_sublimation(mixture.components[shorter], names[shorter], t) - (
            GAS_CONSTANT * t
        )
        if not (math.isfinite(cohesive) and cohesive > 0.0):
            raise InvalidInputError(
                "components", "the UNIQUAC solid cohesive energy is not positive"
            )
        return -2.0 / 10.0 * cohesive

    theta = [0.0] * count
    for index in range(count):
        if mixture.components[index].wax_former:
            theta[index] = fractions[index] * q[index] / sum_q
    sum_x_l = sum(fractions[index] * l[index] for index in range(count))

    out = [0.0] * count
    for this, component in enumerate(mixture.components):
        if not component.wax_former:
            continue
        phi = r[this] / sum_r
        theta_this = q[this] / sum_q
        ln_gamma = 0.0
        if phi > 0.0 and theta_this > 0.0:
            ln_gamma += (
                math.log(phi)
                + 10.0 / 2.0 * q[this] * math.log(theta_this / phi)
                + l[this]
                - phi * sum_x_l
            )
        sum1 = 0.0
        sum2 = 0.0
        for j in range(count):
            if fractions[j] == 0.0:
                continue
            # The subtrahend is the column's self energy: `calcLambdaIJ(j, this)` and
            # `calcLambdaIJ(this, this)` in the class's `tau[j][this]`.
            tau_j_this = _coefficient(
                -(lam(j, this) - lam(this, this)) / (GAS_CONSTANT * t), names[j]
            )
            sum1 += theta[j] * tau_j_this
            denominator = 0.0
            for k in range(count):
                if fractions[k] == 0.0:
                    continue
                denominator += theta[k] * _coefficient(
                    -(lam(k, j) - lam(j, j)) / (GAS_CONSTANT * t), names[k]
                )
            if denominator > 0.0:
                tau_this_j = _coefficient(
                    -(lam(this, j) - lam(j, j)) / (GAS_CONSTANT * t), names[this]
                )
                sum2 += theta[j] * tau_this_j / denominator
        if sum1 > 0.0:
            ln_gamma += q[this] * (1.0 - math.log(sum1) - sum2)
        out[this] = ln_gamma
    return out


def model_coefficients(
    mixture: Mixture, t: float, p: float, x: Sequence[float], model: str
) -> tuple[list[float], list[float]]:
    """The coefficient vector and the activity vector a model answers with."""
    if model == "pedersen":
        raise InvalidInputError(
            "wax_model",
            "Pedersen's coefficient is `eos.wax_solid_fugacity`'s and is not built here",
        )
    eos = "pr" if mixture.cubic is PR else "srk"
    names = [
        name if name is not None else f"component {index}"
        for index, name in enumerate(mixture.names or ())
    ] or [f"component {index}" for index in range(len(mixture.components))]
    fractions = former_fractions(mixture, x)
    if model == "won":
        ln_gamma = won_activity(mixture, fractions, names, t)
    elif model == "wilson":
        ln_gamma = wilson_activity(mixture, fractions, names, t)
    elif model == "coutinho":
        ln_gamma = coutinho_activity(mixture, fractions, names, t)
    else:  # pragma: no cover - `parse` refuses it before this
        raise InvalidInputError("wax_model", f"`{model}` is not a wax model")
    marker = non_former_marker(model)
    coefficients = [0.0] * len(mixture.components)
    activity = [1.0] * len(mixture.components)
    for index, component in enumerate(mixture.components):
        if not component.wax_former:
            coefficients[index] = marker
            continue
        coefficients[index] = solid_coefficient(component, names[index], t, p, eos, ln_gamma[index])
        activity[index] = _coefficient(ln_gamma[index], names[index])
    return coefficients, activity


def stability_seed(
    mixture: Mixture,
    t: float,
    p: float,
    feed: Sequence[float],
    liquid_x: Sequence[float],
    liquid_ln_phi: Sequence[float],
    model: str,
) -> tuple[list[float], float] | None:
    """NeqSim's wax tangent-plane trial: the wax composition an unstable candidate gives.

    ``TPmultiflashWAX.stabilityAnalysis`` tests each candidate from the heaviest down,
    iterating ``ln W_i = ln x_i^feed + ln phi_i^feed - ln phi_i^wax(x)`` to a stationary point;
    the first candidate whose tangent-plane distance is below ``-1e-8`` seeds the wax phase
    with that composition and its own feed fraction. A model whose coefficients read the
    phase's own composition needs the seed; Pedersen's does not, and its flash keeps the floor.
    """
    count = len(mixture.components)

    def active(index: int) -> bool:
        return feed[index] > 1.0e-100

    d = [
        math.log(liquid_x[index]) + liquid_ln_phi[index] if active(index) else 0.0
        for index in range(count)
    ]
    for candidate in range(count - 1, -1, -1):
        if not mixture.components[candidate].wax_former or not active(candidate):
            continue
        trial = [
            (1.0 if index == candidate else 1.0e-12) if active(index) else 0.0
            for index in range(count)
        ]
        total = sum(trial)
        trial = [value / total for value in trial]
        ln_w = [1.0 if active(index) else -10000.0 for index in range(count)]
        weight_sum = 0.0
        for _ in range(100):
            phi, _ = model_coefficients(mixture, t, p, trial, model)
            err = 0.0
            for index in range(count):
                old = ln_w[index]
                ln_w[index] = d[index] - math.log(phi[index]) if active(index) else -10000.0
                err += abs(ln_w[index] - old)
            weight_sum = sum(math.exp(value) for value in ln_w)
            if not weight_sum > 0.0:
                break
            trial = [math.exp(value) / weight_sum for value in ln_w]
            if err < 1.0e-9:
                break
        if 1.0 - weight_sum < -1.0e-8:
            return trial, feed[candidate]
    return None


def wax_mass_fraction(mixture: Mixture, result: Any) -> float:
    """The wax phase's mass fraction of the whole fluid at a flashed state.

    Zero where the wax did not survive; the class reads ``getWtFraction`` of the phase the
    flash labels ``wax``, which is the last row of a three-phase answer.
    """
    masses = [
        0.0 if component.molar_mass is None else _si(component.molar_mass, "kg/mol")
        for component in mixture.components
    ]

    def phase_mass(phase: Sequence[float]) -> float:
        return sum(fraction * mass for fraction, mass in zip(phase, masses, strict=True))

    total = sum(
        fraction * phase_mass(phase)
        for phase, fraction in zip(result.x, result.phase_fractions, strict=True)
    )
    if not (math.isfinite(total) and total > 0.0):
        raise InvalidInputError("z", "the flashed state carries no positive mass")
    if result.phase_count < 3:
        return 0.0
    wax = phase_mass(result.x[-1])
    fraction: float = result.phase_fractions[-1] * wax / total
    if not (math.isfinite(fraction) and 0.0 <= fraction <= 1.0):
        raise InvalidInputError(
            "z", f"the wax mass fraction is {fraction}, which is not a fraction"
        )
    return fraction
