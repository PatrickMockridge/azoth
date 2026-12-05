"""``eos.chung_dense_conductivity`` - the Chung dense-fluid thermal conductivity.

Spec: ``specs/models/eos/chung_dense_conductivity.toml``. The conformal mixing replaces
the pure fluid's constants with pair-weighted ones; the molar density is the phase's own
density over the actual mixture molar mass.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ChungDenseConductivityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "eos.chung_dense_conductivity"

_R = 8.3144621
_COEFFICIENTS = (
    (2.41657, 0.74824, -0.91858, 121.721),
    (-0.50924, -1.50936, -49.9912, 69.9834),
    (6.61069, 5.62073, 64.7599, 27.0389),
    (14.5425, -8.91387, -5.63794, 74.3435),
    (0.79274, 0.82019, -0.69369, 6.31734),
    (-5.8634, 12.8005, 9.58926, -65.5292),
    (81.171, 114.158, -60.841, 466.775),
)


def _calculate(
    temperature: float,
    molar_density: float,
    molar_mass: float,
    critical_temperature: float,
    critical_volume: float,
    acentric: float,
    ideal_gas_cv: float,
    dipole: float,
    association: float,
) -> float:
    if not (
        temperature > 0.0
        and molar_mass > 0.0
        and critical_temperature > 0.0
        and critical_volume > 0.0
        and ideal_gas_cv > 0.0
    ):
        raise InvalidInputError(
            "components", "Chung requires finite positive temperature, molar mass, Tc, Vc and Cv0"
        )
    if not math.isfinite(molar_density) or molar_density < 0.0 or association < 0.0:
        raise InvalidInputError("density", "invalid Chung density or transport parameter")
    tr = temperature / critical_temperature
    t_star = 1.2593 * tr
    if t_star < 0.3 or t_star > 100.0:
        raise InvalidInputError(
            "T", f"Chung collision integral requires 0.3 <= T* <= 100, got T* = {t_star}"
        )
    y = molar_density * 1.0e-6 * critical_volume / 6.0
    if y >= 1.0:
        raise InvalidInputError("density", f"Chung packing fraction must be below one, got {y}")
    reduced_dipole = 131.3 * dipole / math.sqrt(critical_volume * critical_temperature)
    dipole4 = reduced_dipole**4
    fc = 1.0 - 0.2756 * acentric + 0.059035 * dipole4 + association
    collision_integral = (
        1.16145 * t_star**-0.14874
        + 0.52487 * math.exp(-0.77320 * t_star)
        + 2.16178 * math.exp(-2.43787 * t_star)
    )
    volume_power = critical_volume ** (2.0 / 3.0)
    dilute_viscosity = (
        40.785e-7
        * fc
        * math.sqrt(1000.0 * molar_mass * temperature)
        / (volume_power * collision_integral)
    )
    alpha = ideal_gas_cv / _R - 1.5
    beta = 0.7862 - 0.7109 * acentric + 1.3168 * acentric * acentric
    z = 2.0 + 10.5 * tr * tr
    psi = 1.0 + alpha * (0.215 + 0.28288 * alpha - 1.061 * beta + 0.26665 * z) / (
        0.6366 + beta * z + 1.061 * alpha * beta
    )
    b = [
        coefficient[0]
        + coefficient[1] * acentric
        + coefficient[2] * dipole4
        + coefficient[3] * association
        for coefficient in _COEFFICIENTS
    ]
    g1 = (1.0 - 0.5 * y) / (1.0 - y) ** 3
    exponential_ratio = b[3] if y == 0.0 else -math.expm1(-b[3] * y) / y
    h2 = (b[0] * exponential_ratio + b[1] * g1 * math.exp(b[4] * y) + b[2] * g1) / (
        b[0] * b[3] + b[1] + b[2]
    )
    if not math.isfinite(h2) or h2 <= 0.0:
        raise InvalidInputError("components", "Chung H2 is not positive")
    q = 3.586e-3 * math.sqrt(critical_temperature / molar_mass) / volume_power
    result = (
        31.2 * dilute_viscosity * psi / molar_mass * (1.0 / h2 + b[5] * y)
        + q * b[6] * y * y * math.sqrt(tr) * h2
    )
    if not math.isfinite(result) or result <= 0.0:
        raise InvalidInputError("components", "Chung conductivity is not positive")
    return float(result)


def chung_dense_conductivity(
    T: Q,
    density: Q,
    x: Sequence[float],
    tc: Sequence[Q],
    critical_volume: Sequence[Q],
    molar_mass: Sequence[Q],
    omega: Sequence[float],
    ideal_gas_cv: Sequence[Q],
    dipole: Sequence[float],
    association: Sequence[float],
) -> ChungDenseConductivityResult:
    """The dense-fluid thermal conductivity of a phase.

    Args:
        T: absolute temperature.
        density: the phase's own mass density.
        x: the phase's mole fractions.
        tc: each component's critical temperature.
        critical_volume: each component's critical volume.
        molar_mass: each component's molar mass.
        omega: each component's acentric factor.
        ideal_gas_cv: each component's ideal-gas molar heat capacity.
        dipole: each component's dipole moment in debye.
        association: each component's Chung association correction.

    Returns:
        The dense-fluid thermal conductivity, in ``W/(m*K)``.

    Raises:
        InvalidInputError: if the vectors differ in length, ``x`` is not a composition,
            or a Chung guard fails.
        OutOfRangeError: if ``T`` or ``density`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = chung_dense_conductivity(
        ...     q(300.0, "K"), q(510.8963497805031, "kg/m**3"),
        ...     [0.09542082642782022, 0.9045791735721797],
        ...     [q(v, "K") for v in (190.55999999999997, 425.12)],
        ...     [q(v, "m**3/mol") for v in (9.9e-5, 2.55e-4)],
        ...     [q(v, "kg/mol") for v in (0.016043, 0.058123)],
        ...     [0.0115, 0.2002], [q(v, "J/(mol*K)") for v in (27.541451394, 90.976383256)],
        ...     [0.0, 0.0], [0.0, 0.0])
        >>> round(r.k.magnitude, 16)
        0.07359389239018001
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    rho = input_to_si(spec, "density", density)
    apply_checks(checks.on_input, {"T": t_si, "density": rho}.get, warnings)

    count = len(x)
    if any(
        len(vector) != count
        for vector in (tc, critical_volume, molar_mass, omega, ideal_gas_cv, dipole, association)
    ):
        raise InvalidInputError("x", "every component vector must have one entry per component")
    if any(value < 0.0 for value in x) or abs(sum(x) - 1.0) > 1.0e-8:
        raise InvalidInputError("x", "Chung requires normalized nonempty composition")

    tc_si = [input_to_si(spec, "tc", value) for value in tc]
    vc_si = [input_to_si(spec, "critical_volume", value) for value in critical_volume]
    mass_si = [input_to_si(spec, "molar_mass", value) for value in molar_mass]
    cv_si = [input_to_si(spec, "ideal_gas_cv", value) for value in ideal_gas_cv]

    volume_roots = [0.0] * count
    critical_temperatures = [0.0] * count
    masses = [0.0] * count
    dipoles_squared = [0.0] * count
    association_roots = [0.0] * count
    cv = 0.0
    actual_molar_mass = 0.0
    for index in range(count):
        if x[index] == 0.0:
            continue
        if not (vc_si[index] > 0.0 and tc_si[index] > 0.0 and mass_si[index] > 0.0):
            raise InvalidInputError(
                "x",
                "Chung requires positive critical volume, critical temperature and molar mass",
            )
        if association[index] < 0.0:
            raise InvalidInputError("x", "Chung requires nonnegative association")
        volume_roots[index] = (vc_si[index] * 1.0e6) ** (1.0 / 3.0)
        critical_temperatures[index] = tc_si[index]
        masses[index] = mass_si[index] * 1000.0
        dipoles_squared[index] = dipole[index] * dipole[index]
        association_roots[index] = math.sqrt(association[index])
        cv += x[index] * cv_si[index]
        actual_molar_mass += x[index] * mass_si[index]

    volume = 0.0
    temperature_numerator = 0.0
    mass_numerator = 0.0
    omega_numerator = 0.0
    dipole_numerator = 0.0
    mixed_association = 0.0
    for i in range(count):
        if x[i] == 0.0:
            continue
        for j in range(i, count):
            if x[j] == 0.0:
                continue
            weight = x[i] * x[j] * (1.0 if i == j else 2.0)
            diameter_squared = volume_roots[i] * volume_roots[j]
            pair_volume = diameter_squared * math.sqrt(diameter_squared)
            pair_temperature = math.sqrt(critical_temperatures[i] * critical_temperatures[j])
            pair_mass = 2.0 * masses[i] * masses[j] / (masses[i] + masses[j])
            volume += weight * pair_volume
            temperature_numerator += weight * pair_volume * pair_temperature
            mass_numerator += weight * diameter_squared * pair_temperature * math.sqrt(pair_mass)
            omega_numerator += weight * pair_volume * 0.5 * (omega[i] + omega[j])
            dipole_numerator += weight * dipoles_squared[i] * dipoles_squared[j] / pair_volume
            mixed_association += weight * association_roots[i] * association_roots[j]
    if not math.isfinite(volume) or volume <= 0.0:
        raise InvalidInputError("x", "the conformal volume is not positive")
    effective_tc = temperature_numerator / volume
    effective_mass_root = mass_numerator / (effective_tc * volume ** (2.0 / 3.0))
    effective_molar_mass = effective_mass_root * effective_mass_root / 1000.0
    effective_dipole = (volume * dipole_numerator) ** 0.25
    molar_density = rho / actual_molar_mass
    k = _calculate(
        t_si,
        molar_density,
        effective_molar_mass,
        effective_tc,
        volume,
        omega_numerator / volume,
        cv,
        effective_dipole,
        mixed_association,
    )
    apply_checks(checks.derived, lambda name: k if name == "k" else None, warnings)

    return ChungDenseConductivityResult(k=from_si(k, "W/(m*K)"), warnings=tuple(warnings))
