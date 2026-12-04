"""``eos.asphaltene_solid_calibration`` - the calibration stages of NeqSim's solid
asphaltene model.

Spec: ``specs/models/eos/asphaltene_solid_calibration.toml``. The anchor, the lower
onset's solid-volume fit, the second temperature's enthalpy fit and the golden-section
fit of the interaction exponent, in the class's own order.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.result import AsphalteneSolidCalibrationResult
from azoth.core.units import Q, from_si, input_records_to_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference import asphaltene_solid as core
from azoth.eos.reference.asphaltene_solid import Row

MODEL_ID = "eos.asphaltene_solid_calibration"


def _rows(spec: Any, name: str, rows: Sequence[Mapping[str, Any]] | None) -> list[Row]:
    if rows is None:
        return []
    converted: list[dict[str, Any]] = input_records_to_si(spec, name, list(rows))
    return [core.row_from_mapping(row) for row in converted]


def _calibrate_at(
    rows: Sequence[Row],
    cubic: Any,
    exponent: float,
    asphaltene: int,
    reference_t: float,
    reference_p: float,
    initial_volume: float,
    lower: float | None,
    second: tuple[float, float] | None,
) -> tuple[float, float, float]:
    built = core.build(rows, cubic, exponent, asphaltene)
    ln_reference, _ = core.ln_asphaltene_fugacity(built, reference_t, reference_p)
    solid_volume = initial_volume
    solid_enthalpy = 0.0
    if lower is not None:
        if not (lower > 0.0) or lower >= reference_p:
            raise InvalidInputError(
                "lower_onset_pressure",
                "the lower onset must be positive and below the upper onset",
            )
        ln_lower, _ = core.ln_asphaltene_fugacity(built, reference_t, lower)
        solid_volume = (ln_lower - ln_reference) * core.R * reference_t / (lower - reference_p)
        if not (solid_volume > 0.0) or not math.isfinite(solid_volume):
            raise InvalidInputError(
                "lower_onset_pressure",
                "the lower onset gives a non-positive solid molar volume; the fluid model "
                "cannot reproduce both onsets",
            )
    if second is not None:
        t2, p2 = second
        if abs(t2 - reference_t) < 0.5:
            raise InvalidInputError(
                "second_temperature",
                "the second temperature must differ from the calibration temperature",
            )
        ln_second, _ = core.ln_asphaltene_fugacity(built, t2, p2)
        residual = ln_second - ln_reference - solid_volume * (p2 - reference_p) / (core.R * t2)
        solid_enthalpy = -core.R * residual / (1.0 / t2 - 1.0 / reference_t)
    return solid_volume, solid_enthalpy, ln_reference


def _onset_error(
    fit_rows: Sequence[Row],
    cubic: Any,
    exponent: float,
    fit_asphaltene: int,
    fit_t: float,
    measured: float,
    maximum_p: float,
    minimum_p: float,
    calibration_rows: Sequence[Row],
    calibration_asphaltene: int,
    reference_t: float,
    reference_p: float,
    initial_volume: float,
    lower: float | None,
    second: tuple[float, float] | None,
) -> float:
    volume, enthalpy, ln_reference = _calibrate_at(
        calibration_rows,
        cubic,
        exponent,
        calibration_asphaltene,
        reference_t,
        reference_p,
        initial_volume,
        lower,
        second,
    )
    step = max((maximum_p - minimum_p) / 60.0, 1.0e5)
    upper, _, unstable = core.onset_pressures(
        fit_rows,
        cubic,
        exponent,
        fit_asphaltene,
        fit_t,
        maximum_p,
        minimum_p,
        step,
        ln_reference,
        volume,
        enthalpy,
        reference_t,
        reference_p,
    )
    penalty = 1.0e3 * 1.0e5
    if unstable:
        return penalty + (maximum_p - measured)
    if upper is not None:
        return abs(upper - measured)
    return penalty + (measured - minimum_p)


def asphaltene_solid_calibration(
    components: Sequence[Mapping[str, Any]],
    eos: str,
    reference_temperature: Q,
    reference_pressure: Q,
    asphaltene_component: str | None = None,
    kij_exponent: float | None = None,
    lower_onset_pressure: Q | None = None,
    second_temperature: Q | None = None,
    second_onset_pressure: Q | None = None,
    fit_components: Sequence[Mapping[str, Any]] | None = None,
    fit_temperature: Q | None = None,
    fit_measured_onset_pressure: Q | None = None,
    fit_maximum_pressure: Q | None = None,
    fit_minimum_pressure: Q | None = None,
) -> AsphalteneSolidCalibrationResult:
    """The class's calibration over a stateless fluid.

    Raises:
        InvalidInputError: for a fluid without exactly one asphaltene, an unstated
            constant, a lower onset that gives a non-positive solid volume, a second
            temperature within 0.5 K of the first, or an exponent fit on the
            calibration fluid itself.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    cubic = core.cubic_from(eos)
    exponent = 1.0 if kij_exponent is None else kij_exponent
    if not (exponent > 0.0) or not math.isfinite(exponent):
        raise InvalidInputError(
            "kij_exponent", "the interaction exponent must be finite and positive"
        )
    rows = _rows(spec, "components", components)
    asphaltene = core.asphaltene_index(rows, asphaltene_component)
    reference_t = input_to_si(spec, "reference_temperature", reference_temperature)
    reference_p = input_to_si(spec, "reference_pressure", reference_pressure)
    lower = (
        None
        if lower_onset_pressure is None
        else input_to_si(spec, "lower_onset_pressure", lower_onset_pressure)
    )
    second: tuple[float, float] | None
    if second_temperature is not None and second_onset_pressure is not None:
        second = (
            input_to_si(spec, "second_temperature", second_temperature),
            input_to_si(spec, "second_onset_pressure", second_onset_pressure),
        )
    elif second_temperature is None and second_onset_pressure is None:
        second = None
    else:
        raise InvalidInputError(
            "second_temperature",
            "the second temperature and its onset pressure go together",
        )

    molar_mass = rows[asphaltene].molar_mass
    if molar_mass is None:
        raise InvalidInputError("components", "the asphaltene row states no molar mass")
    density = rows[asphaltene].normal_liquid_density
    if density is None:
        entry = databank.entry(rows[asphaltene].name)
        density = (
            None if entry.liquid_density is None else entry.liquid_density.to("kg/m**3").magnitude
        )
    initial_volume = core.default_solid_molar_volume(molar_mass, density)

    if fit_components is not None:
        if (
            fit_temperature is None
            or fit_measured_onset_pressure is None
            or fit_maximum_pressure is None
            or fit_minimum_pressure is None
        ):
            raise InvalidInputError(
                "fit_components",
                "the exponent fit needs its temperature, measured onset and pressure range",
            )
        fit_rows = _rows(spec, "fit_components", fit_components)
        fit_t = input_to_si(spec, "fit_temperature", fit_temperature)
        measured = input_to_si(spec, "fit_measured_onset_pressure", fit_measured_onset_pressure)
        max_p = input_to_si(spec, "fit_maximum_pressure", fit_maximum_pressure)
        min_p = input_to_si(spec, "fit_minimum_pressure", fit_minimum_pressure)
        if abs(fit_t - reference_t) < 0.5 and core.same_composition(fit_rows, rows):
            raise InvalidInputError(
                "fit_components",
                "the exponent fit needs a different fluid (a blend or gas-injected oil) or a "
                "different temperature: on the calibration fluid the model is re-anchored to "
                "the measured onset for every exponent",
            )
        fit_asphaltene = core.asphaltene_index(fit_rows, asphaltene_component)

        def error(trial: float) -> float:
            return _onset_error(
                fit_rows,
                cubic,
                trial,
                fit_asphaltene,
                fit_t,
                measured,
                max_p,
                min_p,
                rows,
                asphaltene,
                reference_t,
                reference_p,
                initial_volume,
                lower,
                second,
            )

        ratio = 0.5 * (math.sqrt(5.0) - 1.0)
        a = 0.3
        b = 3.5
        c = b - ratio * (b - a)
        d = a + ratio * (b - a)
        fc = error(c)
        fd = error(d)
        for _ in range(25):
            if b - a <= 0.01:
                break
            if fc < fd:
                b = d
                d = c
                fd = fc
                c = b - ratio * (b - a)
                fc = error(c)
            else:
                a = c
                c = d
                fc = fd
                d = a + ratio * (b - a)
                fd = error(d)
        exponent = 0.5 * (a + b)
    elif (
        fit_temperature is not None
        or fit_measured_onset_pressure is not None
        or fit_maximum_pressure is not None
        or fit_minimum_pressure is not None
    ):
        raise InvalidInputError(
            "fit_components",
            "the exponent fit needs its fluid beside its temperature, measured onset and range",
        )

    solid_volume, solid_enthalpy, ln_reference = _calibrate_at(
        rows,
        cubic,
        exponent,
        asphaltene,
        reference_t,
        reference_p,
        initial_volume,
        lower,
        second,
    )

    asph = rows[asphaltene]
    asph_tc = asph.critical_temperature
    asph_pc = asph.critical_pressure
    if asph_tc is None or asph_pc is None:
        raise InvalidInputError("components", "the asphaltene row states no critical constants")
    interaction: list[float] = []
    for row in rows:
        tc = row.critical_temperature
        pc = row.critical_pressure
        if tc is None or pc is None:
            entry = databank.entry(row.name)
            tc = entry.Tc.to("K").magnitude if tc is None else tc
            pc = entry.Pc.to("Pa").magnitude if pc is None else pc
        interaction.append(core.size_asymmetry_kij(asph_tc / asph_pc, tc / pc, exponent))

    return AsphalteneSolidCalibrationResult(
        solid_molar_volume=from_si(solid_volume, "m**3/mol"),
        solid_enthalpy=from_si(solid_enthalpy, "J/mol"),
        ln_reference_fugacity=ln_reference,
        reference_temperature=from_si(reference_t, "K"),
        reference_pressure=from_si(reference_p, "Pa"),
        kij_exponent=exponent,
        interaction_parameters=tuple(interaction),
        asphaltene_component=asph.name,
        warnings=tuple(warnings),
    )
