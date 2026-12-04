"""``eos.asphaltene_solid_onset`` - the calibrated solid asphaltene model's onset-pressure
scan.

Spec: ``specs/models/eos/asphaltene_solid_onset.toml``. The fluid and the scan are
``azoth.eos.reference.asphaltene_solid``'s.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.result import AsphalteneSolidOnsetResult
from azoth.core.units import Q, from_si, input_records_to_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import asphaltene_solid as core

MODEL_ID = "eos.asphaltene_solid_onset"


def asphaltene_solid_onset(
    components: Sequence[Mapping[str, Any]],
    eos: str,
    solid_molar_volume: float,
    ln_reference_fugacity: float,
    reference_temperature: Q,
    reference_pressure: Q,
    temperature: Q,
    maximum_pressure: Q,
    minimum_pressure: Q,
    pressure_step: Q,
    asphaltene_component: str | None = None,
    kij_exponent: float | None = None,
    solid_enthalpy: Q | None = None,
) -> AsphalteneSolidOnsetResult:
    """The upper and lower onset pressures of a fluid.

    Raises:
        InvalidInputError: for a fluid without exactly one asphaltene, an unstated
            constant, a non-positive step or minimum pressure, or a maximum not above
            the minimum.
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
    enthalpy = (
        0.0 if solid_enthalpy is None else input_to_si(spec, "solid_enthalpy", solid_enthalpy)
    )
    volume = input_to_si(spec, "solid_molar_volume", solid_molar_volume)
    upper, lower, unstable = core.onset_pressures(
        rows,
        cubic,
        exponent,
        asphaltene,
        input_to_si(spec, "temperature", temperature),
        input_to_si(spec, "maximum_pressure", maximum_pressure),
        input_to_si(spec, "minimum_pressure", minimum_pressure),
        input_to_si(spec, "pressure_step", pressure_step),
        ln_reference_fugacity,
        volume,
        enthalpy,
        input_to_si(spec, "reference_temperature", reference_temperature),
        input_to_si(spec, "reference_pressure", reference_pressure),
    )
    return AsphalteneSolidOnsetResult(
        upper_onset_pressure=(None if upper is None else from_si(upper, "Pa")),
        lower_onset_pressure=(None if lower is None else from_si(lower, "Pa")),
        unstable_at_maximum_pressure=unstable,
        warnings=tuple(warnings),
    )
