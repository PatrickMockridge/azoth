"""``eos.naphthenate_precipitation_model`` - NeqSim's naphthenate precipitation
scenario.

Spec: ``specs/models/eos/naphthenate_precipitation_model.toml``. The arithmetic is
``azoth.eos.reference.naphthenate``'s; this module marshals the SI inputs into the
class's units and the outcome back into SI outputs.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import NaphthenatePrecipitationModelResult, NaphthenateRisk
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import naphthenate as core

MODEL_ID = "eos.naphthenate_precipitation_model"


def naphthenate_precipitation_model(
    oil_volume: float,
    water_volume: float,
    oil_density: float,
    total_acid_number: float,
    acid_molar_mass: float,
    arn_concentration: float,
    arn_molar_mass: float,
    calcium_concentration: float,
    sodium_concentration: float,
    bicarbonate_concentration: float,
    temperature: Q,
    ionic_strength: float | None = None,
    ph_source: str | None = None,
    water_ph: float | None = None,
    co2_partial_pressure: float | None = None,
    pka: float | None = None,
    log_partition_coefficient: float | None = None,
    pksp_calcium_soap: float | None = None,
    pk_arn: float | None = None,
    calcium_soap_dissolution_enthalpy: float | None = None,
    arn_formation_enthalpy: float | None = None,
    calibrated: bool | None = None,
) -> NaphthenatePrecipitationModelResult:
    """The equilibrium state of an oil/water naphthenate scenario.

    The class's ``run``: the acid and salt speciation, the coupled soap/ARN
    precipitation solve, and the CO2-buffered pH route. The inputs are SI; the
    class's own units are applied once inside.

    Raises:
        InvalidInputError: for a non-finite or non-positive input, an unknown pH
            source, or the CO2 route's missing pressure or alkalinity.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    oil_volume_si = input_to_si(spec, "oil_volume", oil_volume)
    water_volume_si = input_to_si(spec, "water_volume", water_volume)
    oil_density_si = input_to_si(spec, "oil_density", oil_density)
    # A dimensionless input crosses as a bare number; only a dimensioned one is a quantity.
    tan = total_acid_number
    acid_molar_mass_si = input_to_si(spec, "acid_molar_mass", acid_molar_mass)
    arn = arn_concentration
    arn_molar_mass_si = input_to_si(spec, "arn_molar_mass", arn_molar_mass)
    calcium_si = input_to_si(spec, "calcium_concentration", calcium_concentration)
    sodium_si = input_to_si(spec, "sodium_concentration", sodium_concentration)
    bicarbonate_si = input_to_si(spec, "bicarbonate_concentration", bicarbonate_concentration)
    t = input_to_si(spec, "temperature", temperature)
    ionic_si = (
        None if ionic_strength is None else input_to_si(spec, "ionic_strength", ionic_strength)
    )
    co2_si = (
        None
        if co2_partial_pressure is None
        else input_to_si(spec, "co2_partial_pressure", co2_partial_pressure)
    )
    dh_soap = (
        None
        if calcium_soap_dissolution_enthalpy is None
        else input_to_si(
            spec,
            "calcium_soap_dissolution_enthalpy",
            calcium_soap_dissolution_enthalpy,
        )
    )
    dh_arn = (
        None
        if arn_formation_enthalpy is None
        else input_to_si(spec, "arn_formation_enthalpy", arn_formation_enthalpy)
    )

    values = {
        "oil_volume": oil_volume_si,
        "water_volume": water_volume_si,
        "oil_density": oil_density_si,
        "total_acid_number": tan,
        "acid_molar_mass": acid_molar_mass_si,
        "arn_concentration": arn,
        "arn_molar_mass": arn_molar_mass_si,
        "calcium_concentration": calcium_si,
        "sodium_concentration": sodium_si,
        "bicarbonate_concentration": bicarbonate_si,
        "temperature": t,
    }
    apply_checks(checks_for(spec).on_input, values.get, warnings)

    scenario = core.Scenario(
        oil_volume=oil_volume_si,
        water_volume=water_volume_si,
        oil_density=oil_density_si,
        total_acid_number=tan * 1000.0,
        acid_molar_mass=acid_molar_mass_si * 1000.0,
        arn_concentration=arn * 1.0e6,
        arn_molar_mass=arn_molar_mass_si * 1000.0,
        calcium=calcium_si * 1000.0,
        sodium=sodium_si * 1000.0,
        bicarbonate=bicarbonate_si * 1000.0,
        user_ionic_strength=None if ionic_si is None else ionic_si / 1000.0,
        temperature=t,
        ph_source=ph_source or core.PhSource.GIVEN,
        water_ph=6.0 if water_ph is None else water_ph,
        co2_partial_pressure=1.0 if co2_si is None else co2_si / 1.0e5,
        pka=4.9 if pka is None else pka,
        log_partition_coefficient=log_partition_coefficient,
        pksp_calcium_soap=10.0 if pksp_calcium_soap is None else pksp_calcium_soap,
        pk_arn=14.4 if pk_arn is None else pk_arn,
        calcium_soap_dissolution_enthalpy=0.0 if dh_soap is None else dh_soap,
        arn_formation_enthalpy=0.0 if dh_arn is None else dh_arn,
        calibrated=False if calibrated is None else calibrated,
    )
    if scenario.ph_source not in (core.PhSource.GIVEN, core.PhSource.CO2):
        raise InvalidInputError(
            "ph_source",
            f"{scenario.ph_source!r} is not a pH source; expected `given` or `co2`",
        )
    outcome = core.run(scenario)
    warnings.extend(outcome.warnings)

    return NaphthenatePrecipitationModelResult(
        water_ph=outcome.water_ph,
        water_ph_before_precipitation=outcome.water_ph_before_precipitation,
        ionic_strength=from_si(outcome.ionic_strength * 1000.0, "mol/m**3"),
        calcium_soap_saturation_ratio=outcome.calcium_soap_saturation_ratio,
        arn_saturation_ratio=outcome.arn_saturation_ratio,
        equilibrium_calcium_soap_saturation_ratio=(
            outcome.equilibrium_calcium_soap_saturation_ratio
        ),
        equilibrium_arn_saturation_ratio=outcome.equilibrium_arn_saturation_ratio,
        calcium_soap_onset_ph=core.calcium_soap_onset_ph(scenario),
        arn_onset_ph=core.arn_onset_ph(scenario),
        precipitated_calcium_soap_mass=from_si(
            core.precipitated_calcium_soap_mass(scenario, outcome), "kg/m**3"
        ),
        precipitated_arn_naphthenate_mass=from_si(
            core.precipitated_arn_mass(scenario, outcome), "kg/m**3"
        ),
        precipitated_arn_fraction=core.precipitated_arn_fraction(scenario, outcome),
        precipitated_acid_fraction=core.precipitated_acid_fraction(scenario, outcome),
        aqueous_organic_acid_concentration=from_si(
            core.aqueous_organic_acid(scenario, outcome) * 1.0e-3, "kg/m**3"
        ),
        free_calcium_concentration=from_si(
            core.free_calcium(scenario, outcome) * 1.0e-3, "kg/m**3"
        ),
        risk=NaphthenateRisk(outcome.risk),
        risk_description=core.RISK_STRINGS[outcome.risk],
        warnings=tuple(warnings),
    )
