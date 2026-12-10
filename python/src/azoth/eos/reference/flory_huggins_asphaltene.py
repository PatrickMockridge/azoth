"""``eos.flory_huggins_asphaltene`` - the model at one temperature and pressure.

Spec: ``specs/models/eos/flory_huggins_asphaltene.toml``. The oil is flashed, its
density gives a solubility parameter, and the Flory-Huggins regular solution sets how
much asphaltene the oil can hold.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import FloryHugginsAsphalteneResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.flory_huggins import (
    build_mixture,
    chi,
    make_config,
    oil_state,
    precipitated_mass_fraction,
    solubility_limit,
)

MODEL_ID = "eos.flory_huggins_asphaltene"


def flory_huggins_asphaltene(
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
) -> FloryHugginsAsphalteneResult:
    """The Flory-Huggins asphaltene state at a temperature and pressure.

    Raises:
        InvalidInputError: for a composition of the wrong length or sum, an unknown
            substance, an unported cubic, or a configuration value outside its domain.
        OutOfRangeError: for a non-positive temperature or pressure.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks_for(spec).on_input, {"T": t_si, "P": p_si}.get, warnings)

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
    state = oil_state(mixture, t_si, p_si, values, config)
    interaction = chi(
        config.asphalt_molar_volume_cm3,
        state.delta_l,
        t_si,
        config.delta_asphaltene_at(t_si),
    )
    limit = solubility_limit(interaction, config.asphalt_molar_volume_cm3 / state.molar_volume_cm3)
    precipitated = precipitated_mass_fraction(state, t_si, config)

    return FloryHugginsAsphalteneResult(
        oil_density=from_si(state.density, "kg/m**3"),
        oil_molar_volume=from_si(state.molar_volume_cm3 * 1.0e-6, "m**3/mol"),
        oil_mass_ratio=state.mass_ratio,
        liquid_solubility_parameter=state.delta_l,
        chi=interaction,
        max_dissolved_volume_fraction=limit,
        precipitated_mass_fraction=precipitated,
        warnings=tuple(warnings),
    )


__all__ = ["flory_huggins_asphaltene"]
