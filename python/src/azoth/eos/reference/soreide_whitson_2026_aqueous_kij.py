"""``eos.soreide_whitson_2026_aqueous_kij`` - the Burgoyne-Nielsen (2026) aqueous kij.

Spec: ``specs/calcs/eos/soreide_whitson_2026_aqueous_kij.toml``, which records the
eight-gas table and the source's analytic first and second temperature derivatives.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SoreideWhitson2026AqueousKijResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.soreide_whitson_2026_aqueous_kij"

#: The source's seven global constants, ``SoreideWhitson2026ParameterSet.java:18-24``.
CO2_LINEAR = 0.009322719516912797
CO2_QUADRATIC = -1.977702057788579e-5
CO2_CUBIC = 1.527732067553674e-8
H2S_INVERSE_TEMPERATURE = -82.78098013402487
H2S_EXPONENTIAL_SCALE = 1739490.5143550164
H2S_EXPONENTIAL_TEMPERATURE = 8585.063329478664
N2_SLOPE = 0.003295272503921554

#: The eight-gas table: ``(Tc, A0, A1, A2, B0, B1)``, ``:31-39``.
ROWS: dict[str, tuple[float, float, float, float, float, float]] = {
    "co2": (
        304.20,
        0.0408481264767325,
        -0.07898609940571702,
        0.050275716341630625,
        0.006766107309550113,
        -0.007355686498441823,
    ),
    "h2s": (373.20, 0.04743797774228006, -0.09161393978798885, 0.049823955842864476, 0.0, 0.0),
    "methane": (
        190.60,
        0.1343908999845734,
        -0.13425828898747677,
        0.040842761446578946,
        0.0,
        0.0,
    ),
    "nitrogen": (
        126.10,
        0.2194835079768253,
        -0.14859950898753865,
        0.030616725180758284,
        0.0,
        0.0,
    ),
    "hydrogen": (
        33.145,
        0.37671225100706046,
        -0.06473044235781623,
        0.0031554140401859033,
        0.0,
        0.0,
    ),
    "ethane": (
        305.40,
        0.07776955167556454,
        -0.12336029130715784,
        0.06258661601243726,
        0.0,
        0.0,
    ),
    "propane": (
        369.80,
        0.05805669163435654,
        -0.11105470117150809,
        0.0692266175055278,
        0.0,
        0.0,
    ),
    "n_butane": (
        425.20,
        0.04564160593297639,
        -0.10008931089682649,
        0.07292670218334689,
        0.0,
        0.0,
    ),
}


def _row(gas: str) -> tuple[float, float, float, float, float, float]:
    try:
        return ROWS[gas]
    except KeyError:
        raise InvalidInputError(
            "gas", f"unknown gas {gas!r}; expected one of {sorted(ROWS)}"
        ) from None


def _rational(tr: float, n: float, d0: float, d1: float) -> float:
    return (n + tr) / (d0 + d1 * tr)


def _rational_first(tr: float, n: float, d0: float, d1: float) -> float:
    denominator = d0 + d1 * tr
    return (d0 - d1 * n) / (denominator * denominator)


def _rational_second(tr: float, n: float, d0: float, d1: float) -> float:
    denominator = d0 + d1 * tr
    return -2.0 * d1 * (d0 - d1 * n) / (denominator * denominator * denominator)


def _n_butane_coefficients() -> tuple[float, float, float]:
    omega = 0.1931
    return (
        1.1120 - 1.7369 * omega**-0.1,
        1.1001 + 0.8360 * omega,
        -0.15742 - 1.0988 * omega,
    )


def _freshwater_kij(gas: str, temperature: float) -> float:
    critical_temperature = _row(gas)[0]
    tr = temperature / critical_temperature
    if gas == "co2":
        return (
            -1.5502105835458762
            + CO2_LINEAR * temperature
            + CO2_QUADRATIC * temperature * temperature
            + CO2_CUBIC * temperature * temperature * temperature
        )
    if gas == "h2s":
        return (
            H2S_INVERSE_TEMPERATURE / temperature
            + H2S_EXPONENTIAL_SCALE * math.exp(-H2S_EXPONENTIAL_TEMPERATURE / temperature)
            + 0.2518306228082515
        )
    if gas == "methane":
        return _rational(tr, -2.1976782374118784, 0.7150153669761119, 0.8945029639230546)
    if gas == "nitrogen":
        return -1.6210963967981318 + N2_SLOPE * temperature
    if gas == "hydrogen":
        return _rational(tr, -16.019825767516267, 0.7312362834651882, 0.6813619680172914)
    if gas == "ethane":
        return _rational(tr, -1.271347888293827, -0.02927136624699385, 1.6371834535180028)
    if gas == "propane":
        return _rational(tr, -1.1567778736282177, 0.2089459674695665, 1.81066287107836)
    a0, a1, a2 = _n_butane_coefficients()
    return a0 + a1 * tr + a2 * tr * tr


def _freshwater_dkij_dt(gas: str, temperature: float) -> float:
    critical_temperature = _row(gas)[0]
    tr = temperature / critical_temperature
    if gas == "co2":
        return (
            CO2_LINEAR
            + 2.0 * CO2_QUADRATIC * temperature
            + 3.0 * CO2_CUBIC * temperature * temperature
        )
    if gas == "h2s":
        return (
            -H2S_INVERSE_TEMPERATURE / temperature**2
            + H2S_EXPONENTIAL_SCALE
            * math.exp(-H2S_EXPONENTIAL_TEMPERATURE / temperature)
            * H2S_EXPONENTIAL_TEMPERATURE
            / temperature**2
        )
    if gas == "methane":
        return (
            _rational_first(tr, -2.1976782374118784, 0.7150153669761119, 0.8945029639230546)
            / critical_temperature
        )
    if gas == "nitrogen":
        return N2_SLOPE
    if gas == "hydrogen":
        return (
            _rational_first(tr, -16.019825767516267, 0.7312362834651882, 0.6813619680172914)
            / critical_temperature
        )
    if gas == "ethane":
        return (
            _rational_first(tr, -1.271347888293827, -0.02927136624699385, 1.6371834535180028)
            / critical_temperature
        )
    if gas == "propane":
        return (
            _rational_first(tr, -1.1567778736282177, 0.2089459674695665, 1.81066287107836)
            / critical_temperature
        )
    _, a1, a2 = _n_butane_coefficients()
    return (a1 + 2.0 * a2 * tr) / critical_temperature


def _freshwater_d2kij_dt2(gas: str, temperature: float) -> float:
    critical_temperature = _row(gas)[0]
    tr = temperature / critical_temperature
    if gas == "co2":
        return 2.0 * CO2_QUADRATIC + 6.0 * CO2_CUBIC * temperature
    if gas == "h2s":
        exponential = math.exp(-H2S_EXPONENTIAL_TEMPERATURE / temperature)
        return 2.0 * H2S_INVERSE_TEMPERATURE / temperature**3 + H2S_EXPONENTIAL_SCALE * (
            exponential
            * (
                H2S_EXPONENTIAL_TEMPERATURE**2 / temperature**4
                - 2.0 * H2S_EXPONENTIAL_TEMPERATURE / temperature**3
            )
        )
    if gas == "methane":
        return (
            _rational_second(tr, -2.1976782374118784, 0.7150153669761119, 0.8945029639230546)
            / critical_temperature**2
        )
    if gas == "nitrogen":
        return 0.0
    if gas == "hydrogen":
        return (
            _rational_second(tr, -16.019825767516267, 0.7312362834651882, 0.6813619680172914)
            / critical_temperature**2
        )
    if gas == "ethane":
        return (
            _rational_second(tr, -1.271347888293827, -0.02927136624699385, 1.6371834535180028)
            / critical_temperature**2
        )
    if gas == "propane":
        return (
            _rational_second(tr, -1.1567778736282177, 0.2089459674695665, 1.81066287107836)
            / critical_temperature**2
        )
    _, _, a2 = _n_butane_coefficients()
    return 2.0 * a2 / critical_temperature**2


def _salinity_correction(gas: str, temperature: float, salinity: float) -> float:
    critical_temperature, a0, a1, a2, b0, b1 = _row(gas)
    tr = temperature / critical_temperature
    return (a0 + a1 * tr + a2 * tr * tr) * salinity + (b0 + b1 * tr) * salinity**2


def _salinity_dkij_dt(gas: str, temperature: float, salinity: float) -> float:
    critical_temperature, _, a1, a2, _, b1 = _row(gas)
    tr = temperature / critical_temperature
    return (
        a1 + 2.0 * a2 * tr
    ) * salinity / critical_temperature + b1 * salinity**2 / critical_temperature


def _salinity_d2kij_dt2(gas: str, salinity: float) -> float:
    critical_temperature, _, _, a2, _, _ = _row(gas)
    return 2.0 * a2 * salinity / critical_temperature**2


def soreide_whitson_2026_aqueous_kij(
    gas: str, T: Q, salinity: float
) -> SoreideWhitson2026AqueousKijResult:
    """The aqueous gas-water interaction parameter and its two temperature derivatives.

    Args:
        gas: one of the eight supported water-gas pairs.
        T: absolute temperature.
        salinity: salt molality in mol per kg of water; zero is fresh water.

    Returns:
        The kij and its analytic first and second temperature derivatives.

    Raises:
        InvalidInputError: if ``gas`` is not one of the eight.
        OutOfRangeError: if ``T`` is not positive or the salinity is negative.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> soreide_whitson_2026_aqueous_kij("co2", q(353.15, "K"), q(0.0, "mol/kg")).kij
        -0.05152159630824915
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "salinity": input_to_si(spec, "salinity", salinity),
    }
    apply_checks(checks.on_input, values.get, warnings)

    temperature = values["T"]
    salt = values["salinity"]
    kij = _freshwater_kij(gas, temperature) + _salinity_correction(gas, temperature, salt)
    dkij_dt = _freshwater_dkij_dt(gas, temperature) + _salinity_dkij_dt(gas, temperature, salt)
    d2kij_dt2 = _freshwater_d2kij_dt2(gas, temperature) + _salinity_d2kij_dt2(gas, salt)

    apply_checks(
        checks.derived,
        lambda name: {
            "kij": kij,
            "dkij_dt": dkij_dt,
            "d2kij_dt2": d2kij_dt2,
        }.get(name),
        warnings,
    )

    return SoreideWhitson2026AqueousKijResult(
        kij=kij,
        dkij_dt=from_si(dkij_dt, "1/K"),
        d2kij_dt2=from_si(d2kij_dt2, "1/K**2"),
        warnings=tuple(warnings),
    )
