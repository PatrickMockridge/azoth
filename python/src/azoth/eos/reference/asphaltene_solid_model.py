"""``eos.asphaltene_solid_model`` - the calibrated solid asphaltene model's fugacities,
supersaturation and precipitated fraction at a state.

Spec: ``specs/models/eos/asphaltene_solid_model.toml``. The fluid and the interaction
law are ``azoth.eos.reference.asphaltene_solid``'s.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.result import AsphalteneSolidModelResult
from azoth.core.units import Q, input_records_to_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import asphaltene_solid as core

MODEL_ID = "eos.asphaltene_solid_model"


def asphaltene_solid_model(
    components: Sequence[Mapping[str, Any]],
    eos: str,
    solid_molar_volume: float,
    ln_reference_fugacity: float,
    reference_temperature: Q,
    reference_pressure: Q,
    temperature: Q,
    pressure: Q,
    asphaltene_component: str | None = None,
    kij_exponent: float | None = None,
    solid_enthalpy: Q | None = None,
) -> AsphalteneSolidModelResult:
    """The model's observables at a temperature and pressure.

    Raises:
        InvalidInputError: for a fluid without exactly one asphaltene, an unstated
            constant, or a non-positive exponent.
        PropertyUnavailableError: for a state where no finite asphaltene fugacity
            exists.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    cubic = core.cubic_from(eos)
    exponent = 1.0 if kij_exponent is None else kij_exponent
    if not (exponent > 0.0) or exponent != exponent:
        raise InvalidInputError(
            "kij_exponent", "the interaction exponent must be finite and positive"
        )
    converted: list[dict[str, Any]] = input_records_to_si(spec, "components", list(components))
    rows: list[core.Row] = [core.row_from_mapping(row) for row in converted]
    asphaltene = core.asphaltene_index(rows, asphaltene_component)
    t = input_to_si(spec, "temperature", temperature)
    volume = input_to_si(spec, "solid_molar_volume", solid_molar_volume)
    p = input_to_si(spec, "pressure", pressure)
    reference_t = input_to_si(spec, "reference_temperature", reference_temperature)
    reference_p = input_to_si(spec, "reference_pressure", reference_pressure)
    enthalpy = (
        0.0 if solid_enthalpy is None else input_to_si(spec, "solid_enthalpy", solid_enthalpy)
    )
    current = core.state(
        rows,
        cubic,
        exponent,
        asphaltene,
        t,
        p,
        ln_reference_fugacity,
        volume,
        enthalpy,
        reference_t,
        reference_p,
    )
    fraction = core.precipitated_fraction(
        rows,
        cubic,
        exponent,
        asphaltene,
        t,
        p,
        ln_reference_fugacity,
        volume,
        enthalpy,
        reference_t,
        reference_p,
    )
    return AsphalteneSolidModelResult(
        ln_asphaltene_fugacity=current.ln_fluid,
        ln_solid_fugacity=current.ln_solid,
        supersaturation=current.supersaturation,
        precipitated_fraction=fraction,
        asphaltene_liquid_split=current.split,
        warnings=tuple(warnings),
    )
