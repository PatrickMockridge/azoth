"""``eos.flory_huggins_asphaltene_onset`` - the model's onset pressures.

Spec: ``specs/models/eos/flory_huggins_asphaltene_onset.toml``. A downward pressure
scan on the precipitated mass fraction, a bisection on each crossing.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import FloryHugginsAsphalteneOnsetResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.flory_huggins import (
    build_mixture,
    make_config,
    onset_pressures,
)

MODEL_ID = "eos.flory_huggins_asphaltene_onset"


def flory_huggins_asphaltene_onset(
    components: Sequence[str],
    T: Q,
    P: Q,
    z: Sequence[float],
    eos: str,
    asphalt_molar_volume: Q,
    asphaltene_solubility_parameter: float,
    asphaltene_molar_mass: Q,
    asphaltene_density: Q,
    asphaltene_mass_fraction: float,
    delta_rho_coefficient_a: float,
    delta_rho_coefficient_b: float,
    reference_temperature: Q,
    temperature_coefficient: float,
    solubility_parameter_method: str,
    live_oil_basis: bool,
    number_of_asphaltene_fractions: float,
    distribution_shape: float,
    start_pressure: Q,
    min_pressure: Q,
    pressure_step: Q,
    onset_detection_threshold: float,
    pressure_tolerance: Q,
) -> FloryHugginsAsphalteneOnsetResult:
    """The Flory-Huggins asphaltene onset pressures.

    Raises:
        InvalidInputError: for a composition of the wrong length or sum; for a
            configuration value outside its domain; or for scan bounds or steps that
            are not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    start = input_to_si(spec, "start_pressure", start_pressure)
    low = input_to_si(spec, "min_pressure", min_pressure)
    step = input_to_si(spec, "pressure_step", pressure_step)
    tolerance = input_to_si(spec, "pressure_tolerance", pressure_tolerance)
    apply_checks(
        checks_for(spec).on_input,
        {
            "T": t_si,
            "P": p_si,
            "start_pressure": start,
            "min_pressure": low,
            "pressure_step": step,
            "pressure_tolerance": tolerance,
        }.get,
        warnings,
    )
    if not (start > 0.0) or not (low > 0.0):
        raise InvalidInputError("start_pressure", "the scan's pressures must be positive")
    if start < low:
        raise InvalidInputError("start_pressure", "the start pressure must be at least the minimum")
    if not (step > 0.0):
        raise InvalidInputError("pressure_step", "the step must be finite and positive")
    if not (tolerance > 0.0):
        raise InvalidInputError("pressure_tolerance", "the tolerance must be finite and positive")
    if not (onset_detection_threshold >= 0.0):
        raise InvalidInputError(
            "onset_detection_threshold", "the threshold must be finite and non-negative"
        )

    names = [str(name) for name in components]
    values = [float(value) for value in z]
    config = make_config(
        input_to_si(spec, "asphalt_molar_volume", asphalt_molar_volume),
        asphaltene_solubility_parameter,
        input_to_si(spec, "asphaltene_molar_mass", asphaltene_molar_mass),
        input_to_si(spec, "asphaltene_density", asphaltene_density),
        asphaltene_mass_fraction,
        delta_rho_coefficient_a,
        delta_rho_coefficient_b,
        input_to_si(spec, "reference_temperature", reference_temperature),
        temperature_coefficient,
        solubility_parameter_method,
        live_oil_basis,
        number_of_asphaltene_fractions,
        distribution_shape,
    )
    mixture = build_mixture(names, eos, values)
    upper, lower = onset_pressures(
        mixture,
        t_si,
        start,
        low,
        values,
        config,
        step / 1.0e5,
        onset_detection_threshold,
        tolerance / 1.0e5,
    )
    return FloryHugginsAsphalteneOnsetResult(
        onset_pressure=None if upper is None else from_si(upper, "Pa"),
        lower_onset_pressure=None if lower is None else from_si(lower, "Pa"),
        onset_found=upper is not None,
        warnings=tuple(warnings),
    )


__all__ = ["flory_huggins_asphaltene_onset"]
