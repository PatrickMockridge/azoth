"""Shared arithmetic for the naphthenate model and its regression.

Mirrors ``crates/azoth-eos/src/naphthenate.rs``. The class's own units are kept
internally - TAN mg KOH/g, ions mg/L, ionic strength mol/L, pressure bara - and the
SI values at the id boundary are converted once, so the formulas can be read beside
the Java they were transcribed from.
"""

from __future__ import annotations

import math
from dataclasses import dataclass, field

from azoth.core.errors import InvalidInputError
from azoth.core.warnings import Warning, WarningCode

R_GAS = 8.314462618
KOH_MG_PER_MOL = 56105.6
CALCIUM_MOLAR_MASS = 40.078
SODIUM_MOLAR_MASS = 22.990
BICARBONATE_MOLAR_MASS = 61.017
HYDROGEN_MOLAR_MASS = 1.008
REFERENCE_TEMPERATURE = 298.15


class PhSource:
    GIVEN = "given"
    CO2 = "co2"


RISK_STRINGS = {
    "no_risk": "No naphthenate or soap formation expected",
    "low_risk": "Close to onset - sensitive to pH increase from CO2 flashing",
    "soap_risk": "Calcium carboxylate soap or sludge formation, emulsion stabilisation",
    "arn_deposit_risk": "ARN calcium naphthenate deposition",
}

PARAMETER_NAMES = (
    "pka",
    "log_partition_coefficient",
    "pksp_calcium_soap",
    "pk_arn",
    "calcium_soap_dissolution_enthalpy",
    "arn_formation_enthalpy",
)


@dataclass
class Scenario:
    """One scenario, in the class's own units."""

    oil_volume: float
    water_volume: float
    oil_density: float
    total_acid_number: float
    acid_molar_mass: float
    arn_concentration: float
    arn_molar_mass: float
    calcium: float
    sodium: float
    bicarbonate: float
    user_ionic_strength: float | None
    temperature: float
    ph_source: str
    water_ph: float
    co2_partial_pressure: float
    pka: float
    log_partition_coefficient: float | None
    pksp_calcium_soap: float
    pk_arn: float
    calcium_soap_dissolution_enthalpy: float
    arn_formation_enthalpy: float
    calibrated: bool
    ionic_strength: float = field(default=0.0)

    def log_partition(self) -> float:
        if self.log_partition_coefficient is not None:
            return self.log_partition_coefficient
        return 4.0 + 0.010 * (self.acid_molar_mass - 300.0)

    def parameter(self, name: str) -> float:
        if name == "log_partition_coefficient":
            return self.log_partition()
        return float(getattr(self, name))

    def set_parameter(self, name: str, value: float) -> None:
        setattr(self, name, value)


@dataclass
class Speciation:
    soap_moles: float = 0.0
    arn_moles: float = 0.0
    naphthenate: float = 0.0
    acid_in_water: float = 0.0
    calcium: float = 0.0
    soap_saturation: float = 0.0
    arn_saturation: float = 0.0
    equilibrium_soap_saturation: float = 0.0
    equilibrium_arn_saturation: float = 0.0


@dataclass
class Outcome:
    water_ph: float
    water_ph_before_precipitation: float
    ionic_strength: float
    calcium_soap_saturation_ratio: float
    arn_saturation_ratio: float
    equilibrium_calcium_soap_saturation_ratio: float
    equilibrium_arn_saturation_ratio: float
    precipitated_calcium_soap_moles: float
    precipitated_arn_moles: float
    aqueous_naphthenate: float
    aqueous_acid: float
    free_calcium: float
    risk: str
    warnings: tuple[Warning, ...]


def log10_henry_constant_co2(t: float) -> float:
    return 108.3865 + 0.01985076 * t - 6919.53 / t - 40.45154 * math.log10(t) + 669365.0 / (t * t)


def log10_first_dissociation_constant_co2(t: float) -> float:
    return (
        -356.3094 - 0.06091964 * t + 21834.37 / t + 126.8339 * math.log10(t) - 1684915.0 / (t * t)
    )


def davies_activity_coefficient(charge: int, ionic_strength: float, t: float) -> float:
    limited = min(max(ionic_strength, 0.0), 1.0)
    debye_huckel_a = 0.4883 + 8.074e-4 * (t - 273.15)
    root = math.sqrt(limited)
    return float(
        10.0 ** (-debye_huckel_a * charge * charge * (root / (1.0 + root) - 0.3 * limited))
    )


def _validate(s: Scenario) -> None:
    selected = s.co2_partial_pressure if s.ph_source == PhSource.CO2 else s.water_ph
    values = (
        s.oil_volume,
        s.water_volume,
        s.oil_density,
        s.total_acid_number,
        s.acid_molar_mass,
        s.arn_concentration,
        s.arn_molar_mass,
        s.calcium,
        s.sodium,
        s.bicarbonate,
        s.temperature,
        s.pka,
        s.log_partition(),
        s.pksp_calcium_soap,
        s.pk_arn,
        s.calcium_soap_dissolution_enthalpy,
        s.arn_formation_enthalpy,
        selected,
    )
    if any(not math.isfinite(value) for value in values):
        raise InvalidInputError("input", "input and parameter values must be finite numbers")
    if s.user_ionic_strength is not None and (
        s.user_ionic_strength < 0.0 or not math.isfinite(s.user_ionic_strength)
    ):
        raise InvalidInputError("ionic_strength", "ionic strength must be zero or positive")
    if not (s.oil_volume > 0.0) or not (s.water_volume > 0.0):
        raise InvalidInputError("oil_volume", "oil and water volumes must be positive")
    if (
        not (s.oil_density > 0.0)
        or not (s.acid_molar_mass > 0.0)
        or not (s.arn_molar_mass > 0.0)
        or not (s.temperature > 0.0)
    ):
        raise InvalidInputError(
            "oil_density",
            "oil density, molar masses and temperature must be positive",
        )
    if (
        s.total_acid_number < 0.0
        or s.arn_concentration < 0.0
        or s.calcium < 0.0
        or s.sodium < 0.0
        or s.bicarbonate < 0.0
    ):
        raise InvalidInputError("concentrations", "concentrations must not be negative")
    if s.ph_source == PhSource.CO2 and (
        not (s.co2_partial_pressure > 0.0) or not (s.bicarbonate > 0.0)
    ):
        raise InvalidInputError(
            "co2_partial_pressure",
            "CO2 partial pressure and bicarbonate alkalinity must be positive when "
            "the pH is calculated from CO2",
        )


def calculate_ionic_strength(s: Scenario) -> float:
    if s.user_ionic_strength is not None:
        return s.user_ionic_strength
    sodium = s.sodium / 1000.0 / SODIUM_MOLAR_MASS
    calcium = s.calcium / 1000.0 / CALCIUM_MOLAR_MASS
    bicarbonate = s.bicarbonate / 1000.0 / BICARBONATE_MOLAR_MASS
    chloride = max(0.0, sodium + 2.0 * calcium - bicarbonate)
    return 0.5 * (sodium + 4.0 * calcium + bicarbonate + chloride)


def total_acid_moles(s: Scenario) -> float:
    return s.total_acid_number / KOH_MG_PER_MOL * 1000.0 * s.oil_density * s.oil_volume


def total_arn_moles(s: Scenario) -> float:
    return s.arn_concentration * 1.0e-3 / s.arn_molar_mass * s.oil_density * s.oil_volume


def van_t_hoff(s: Scenario, log10_at_reference: float, enthalpy: float) -> float:
    return log10_at_reference - enthalpy / (R_GAS * math.log(10.0)) * (
        1.0 / s.temperature - 1.0 / REFERENCE_TEMPERATURE
    )


def _coupled_arn_saturation(
    precipitated: float,
    arn_moles: float,
    acid_moles: float,
    calcium_moles: float,
    oil_litres: float,
    water_litres: float,
    arn_driving: float,
    soap_driving: float,
) -> float:
    soap = _solve_soap_precipitation(
        acid_moles, calcium_moles - 2.0 * precipitated, water_litres, soap_driving
    )
    return _arn_saturation_at(
        precipitated,
        arn_moles,
        calcium_moles - soap,
        oil_litres,
        water_litres,
        arn_driving,
    )


def _arn_saturation_at(
    precipitated: float,
    arn_moles: float,
    calcium_moles: float,
    oil_litres: float,
    water_litres: float,
    arn_driving: float,
) -> float:
    calcium = (calcium_moles - 2.0 * precipitated) / water_litres
    return (arn_moles - precipitated) / oil_litres * calcium * calcium * arn_driving


def _solve_soap_precipitation(
    acid_moles: float, calcium_moles: float, water_litres: float, soap_driving: float
) -> float:
    upper = min(acid_moles / 2.0, calcium_moles)
    if not (upper > 0.0):
        return 0.0
    lower = 0.0
    if _soap_saturation_at(lower, acid_moles, calcium_moles, water_litres, soap_driving) <= 1.0:
        return 0.0
    for _ in range(100):
        mid = 0.5 * (lower + upper)
        if _soap_saturation_at(mid, acid_moles, calcium_moles, water_litres, soap_driving) > 1.0:
            lower = mid
        else:
            upper = mid
        if upper - lower <= 1.0e-14 * upper:
            break
    return 0.5 * (lower + upper)


def _soap_saturation_at(
    precipitated: float,
    acid_moles: float,
    calcium_moles: float,
    water_litres: float,
    soap_driving: float,
) -> float:
    acid = acid_moles - 2.0 * precipitated
    return (calcium_moles - precipitated) / water_litres * acid * acid * soap_driving


def calculate_speciation(
    s: Scenario, ionic_strength: float, ph: float, allow_precipitation: bool
) -> Speciation:
    gamma1 = davies_activity_coefficient(1, ionic_strength, s.temperature)
    gamma2 = davies_activity_coefficient(2, ionic_strength, s.temperature)
    hydrogen_activity = 10.0 ** (-ph)
    oil_litres = s.oil_volume * 1000.0
    water_litres = s.water_volume * 1000.0
    partition = 10.0 ** s.log_partition()
    dissociation = 10.0 ** (-s.pka) / (hydrogen_activity * gamma1)
    acid_capacity = oil_litres + water_litres / partition * (1.0 + dissociation)
    soap_solubility_product = 10.0 ** van_t_hoff(
        s, -s.pksp_calcium_soap, s.calcium_soap_dissolution_enthalpy
    )
    arn_constant = 10.0 ** van_t_hoff(s, -s.pk_arn, s.arn_formation_enthalpy)
    acid_moles = total_acid_moles(s)
    arn_moles = total_arn_moles(s)
    calcium_moles = s.calcium / 1000.0 / CALCIUM_MOLAR_MASS * water_litres
    naphthenate_per_acid = dissociation / partition / acid_capacity
    arn_driving = gamma2 * gamma2 * arn_constant / hydrogen_activity**4

    state = Speciation(
        soap_saturation=gamma2
        * (calcium_moles / water_litres)
        * (gamma1 * naphthenate_per_acid * acid_moles) ** 2
        / soap_solubility_product,
        arn_saturation=arn_moles / oil_litres * (calcium_moles / water_litres) ** 2 * arn_driving,
    )

    soap_driving = (
        gamma2
        * gamma1
        * gamma1
        * naphthenate_per_acid
        * naphthenate_per_acid
        / soap_solubility_product
    )
    soap = 0.0
    arn = 0.0
    if allow_precipitation:
        upper = min(arn_moles, calcium_moles / 2.0)
        if (
            upper > 0.0
            and _coupled_arn_saturation(
                0.0,
                arn_moles,
                acid_moles,
                calcium_moles,
                oil_litres,
                water_litres,
                arn_driving,
                soap_driving,
            )
            > 1.0
        ):
            lower = 0.0
            for _ in range(100):
                mid = 0.5 * (lower + upper)
                if (
                    _coupled_arn_saturation(
                        mid,
                        arn_moles,
                        acid_moles,
                        calcium_moles,
                        oil_litres,
                        water_litres,
                        arn_driving,
                        soap_driving,
                    )
                    > 1.0
                ):
                    lower = mid
                else:
                    upper = mid
                if upper - lower <= 1.0e-15 * upper:
                    break
            arn = 0.5 * (lower + upper)
        soap = _solve_soap_precipitation(
            acid_moles, calcium_moles - 2.0 * arn, water_litres, soap_driving
        )
    state.equilibrium_soap_saturation = _soap_saturation_at(
        soap, acid_moles, calcium_moles - 2.0 * arn, water_litres, soap_driving
    )
    state.equilibrium_arn_saturation = _arn_saturation_at(
        arn,
        arn_moles,
        calcium_moles - soap,
        oil_litres,
        water_litres,
        arn_driving,
    )
    state.soap_moles = soap
    state.arn_moles = arn
    state.calcium = max(0.0, calcium_moles - soap - 2.0 * arn) / water_litres
    state.naphthenate = naphthenate_per_acid * (acid_moles - 2.0 * soap)
    state.acid_in_water = (acid_moles - 2.0 * soap) / acid_capacity / partition
    return state


def carbonate_ph(s: Scenario, ionic_strength: float, bicarbonate_molarity: float) -> float:
    gamma1 = davies_activity_coefficient(1, ionic_strength, s.temperature)
    return -(
        log10_first_dissociation_constant_co2(s.temperature)
        + log10_henry_constant_co2(s.temperature)
        + math.log10(s.co2_partial_pressure / 1.01325)
    ) + math.log10(gamma1 * bicarbonate_molarity)


def solve_co2_buffered_ph(s: Scenario, ionic_strength: float, allow: bool) -> float:
    alkalinity = s.bicarbonate / 1000.0 / BICARBONATE_MOLAR_MASS
    water_litres = s.water_volume * 1000.0
    low = 0.0
    high = carbonate_ph(s, ionic_strength, alkalinity)
    for _ in range(100):
        mid = 0.5 * (low + high)
        state = calculate_speciation(s, ionic_strength, mid, allow)
        consumed = (
            state.naphthenate + (2.0 * state.soap_moles + 4.0 * state.arn_moles) / water_litres
        )
        free_bicarbonate = alkalinity - consumed
        if free_bicarbonate <= 0.0 or mid > carbonate_ph(s, ionic_strength, free_bicarbonate):
            high = mid
        else:
            low = mid
        if high - low < 1.0e-10:
            break
    return 0.5 * (low + high)


def arn_onset_ph(s: Scenario) -> float | None:
    try:
        _validate(s)
    except InvalidInputError:
        return None
    arn_molarity = total_arn_moles(s) / (s.oil_volume * 1000.0)
    calcium = s.calcium / 1000.0 / CALCIUM_MOLAR_MASS
    if not (arn_molarity > 0.0) or not (calcium > 0.0):
        return None
    gamma2 = davies_activity_coefficient(2, calculate_ionic_strength(s), s.temperature)
    return 0.25 * (
        -van_t_hoff(s, -s.pk_arn, s.arn_formation_enthalpy)
        - math.log10(arn_molarity)
        - 2.0 * math.log10(gamma2 * calcium)
    )


def calcium_soap_onset_ph(s: Scenario) -> float | None:
    try:
        _validate(s)
    except InvalidInputError:
        return None
    if not (s.total_acid_number > 0.0) or not (s.calcium > 0.0):
        return None
    ionic_strength = calculate_ionic_strength(s)
    low = 0.0
    high = 14.0
    if calculate_speciation(s, ionic_strength, high, False).soap_saturation < 1.0:
        return None
    if calculate_speciation(s, ionic_strength, low, False).soap_saturation >= 1.0:
        return low
    for _ in range(60):
        mid = 0.5 * (low + high)
        if calculate_speciation(s, ionic_strength, mid, False).soap_saturation >= 1.0:
            high = mid
        else:
            low = mid
    return 0.5 * (low + high)


def calcium_soap_saturation_ratio(s: Scenario, ph: float) -> float | None:
    try:
        _validate(s)
    except InvalidInputError:
        return None
    ionic_strength = calculate_ionic_strength(s)
    return calculate_speciation(s, ionic_strength, ph, False).soap_saturation


def run(s: Scenario) -> Outcome:
    _validate(s)
    ionic_strength = calculate_ionic_strength(s)
    warnings: list[Warning] = []
    if ionic_strength > 0.5:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                f"Ionic strength {round(ionic_strength, 3)} mol/L is above the validity "
                "of the Davies equation (0.5 mol/L); activity coefficients are "
                "approximate.",
            )
        )
    if not s.calibrated:
        warnings.append(
            Warning(
                WarningCode.MISSING_EVIDENCE,
                "Default screening parameters in use; regress the parameters to "
                "bottle-test or field data with NaphthenateModelFitting before "
                "quantitative use.",
            )
        )

    if s.ph_source == PhSource.CO2:
        before = solve_co2_buffered_ph(s, ionic_strength, False)
        initial = calculate_speciation(s, ionic_strength, before, False)
        water_ph = solve_co2_buffered_ph(s, ionic_strength, True)
        equilibrium = calculate_speciation(s, ionic_strength, water_ph, True)
        water_ph_before = before
    else:
        initial = calculate_speciation(s, ionic_strength, s.water_ph, False)
        equilibrium = calculate_speciation(s, ionic_strength, s.water_ph, True)
        water_ph = s.water_ph
        water_ph_before = s.water_ph

    if initial.arn_saturation > 1.0:
        risk = "arn_deposit_risk"
    elif initial.soap_saturation > 1.0:
        risk = "soap_risk"
    else:
        arn_onset = arn_onset_ph(s)
        soap_onset = calcium_soap_onset_ph(s)
        near_arn = arn_onset is not None and water_ph_before > arn_onset - 0.5
        near_soap = soap_onset is not None and water_ph_before > soap_onset - 0.5
        risk = "low_risk" if (near_arn or near_soap) else "no_risk"

    return Outcome(
        water_ph=water_ph,
        water_ph_before_precipitation=water_ph_before,
        ionic_strength=ionic_strength,
        calcium_soap_saturation_ratio=initial.soap_saturation,
        arn_saturation_ratio=initial.arn_saturation,
        equilibrium_calcium_soap_saturation_ratio=equilibrium.equilibrium_soap_saturation,
        equilibrium_arn_saturation_ratio=equilibrium.equilibrium_arn_saturation,
        precipitated_calcium_soap_moles=equilibrium.soap_moles,
        precipitated_arn_moles=equilibrium.arn_moles,
        aqueous_naphthenate=equilibrium.naphthenate,
        aqueous_acid=equilibrium.acid_in_water,
        free_calcium=equilibrium.calcium,
        risk=risk,
        warnings=tuple(warnings),
    )


def precipitated_calcium_soap_mass(s: Scenario, o: Outcome) -> float:
    molar_mass = 2.0 * (s.acid_molar_mass - HYDROGEN_MOLAR_MASS) + CALCIUM_MOLAR_MASS
    return o.precipitated_calcium_soap_moles * molar_mass / 1000.0 / s.oil_volume


def precipitated_arn_mass(s: Scenario, o: Outcome) -> float:
    molar_mass = s.arn_molar_mass - 4.0 * HYDROGEN_MOLAR_MASS + 2.0 * CALCIUM_MOLAR_MASS
    return o.precipitated_arn_moles * molar_mass / 1000.0 / s.oil_volume


def precipitated_arn_fraction(s: Scenario, o: Outcome) -> float:
    total = total_arn_moles(s)
    return o.precipitated_arn_moles / total if total > 0.0 else 0.0


def precipitated_acid_fraction(s: Scenario, o: Outcome) -> float:
    total = total_acid_moles(s)
    return 2.0 * o.precipitated_calcium_soap_moles / total if total > 0.0 else 0.0


def aqueous_organic_acid(s: Scenario, o: Outcome) -> float:
    return (o.aqueous_naphthenate + o.aqueous_acid) * s.acid_molar_mass * 1000.0


def free_calcium(_scenario: Scenario, o: Outcome) -> float:
    return o.free_calcium * CALCIUM_MOLAR_MASS * 1000.0


def observation_value(s: Scenario, kind: str, extrapolate_onset: bool) -> float | None:
    if kind == "arn_onset_ph":
        return arn_onset_ph(s)
    if kind == "calcium_soap_onset_ph":
        onset = calcium_soap_onset_ph(s)
        if onset is None and extrapolate_onset:
            saturation = calcium_soap_saturation_ratio(s, 14.0)
            if saturation is None:
                return None
            return 14.0 - 0.5 * math.log10(saturation) if saturation > 0.0 else None
        return onset
    try:
        outcome = run(s)
    except InvalidInputError:
        return None
    if kind == "precipitated_calcium_soap":
        return precipitated_calcium_soap_mass(s, outcome)
    if kind == "precipitated_arn_fraction":
        return precipitated_arn_fraction(s, outcome)
    if kind == "aqueous_organic_acid":
        return aqueous_organic_acid(s, outcome) * 1.0e-3
    if kind == "water_ph":
        return outcome.water_ph
    raise InvalidInputError(
        "kind",
        f"{kind!r} is not an observation kind; expected one of the six the class has",
    )
