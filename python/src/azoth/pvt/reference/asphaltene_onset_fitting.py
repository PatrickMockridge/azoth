"""``pvt.asphaltene_onset_fitting`` - the asphaltene onset parameters fitted by LM.

Spec: ``specs/models/pvt/asphaltene_onset_fitting.toml``. NeqSim's
``AsphalteneOnsetFitting``: a sample set of measured onset points, the
``AsphalteneOnsetFunction`` as the model, and the generic ``LevenbergMarquardt`` the
``pvt.regression`` mirror already carries. The optimizer runs in the class's units - bara
and, for a molar mass, g/mol - so its iteration path is the class's.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.result import AsphalteneFitPredictionRow, AsphalteneOnsetFittingResult
from azoth.core.units import Q, from_si, input_records_to_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.asphaltene_onset_function import asphaltene_onset_function
from azoth.pvt.reference.regression import levenberg_marquardt

MODEL_ID = "pvt.asphaltene_onset_fitting"

#: The class's ``pressureStdDev`` default, bara.
DEFAULT_STD_DEV_BAR = 5.0

#: The class's optimizer cap.
MAXIMUM_ITERATIONS = 50

#: NeqSim's pressure unit.
BARA = 1.0e5


def asphaltene_onset_fitting(
    components: Sequence[str],
    z: Sequence[float],
    eos: str = "srk",
    parameter_type: str = "binary_interaction",
    base_methane_kij: float | None = None,
    initial_methane_kij: float | None = None,
    initial_asphaltene_molar_mass: Q | None = None,
    onset_points: Sequence[Mapping[str, Any]] = (),
    start_pressure: Q | None = None,
    min_pressure: Q | None = None,
    pressure_step: Q | None = None,
    pressure_tolerance: Q | None = None,
    asphaltene_component: str | None = None,
) -> AsphalteneOnsetFittingResult:
    """Fit one parameter to measured onset pressures.

    Raises:
        InvalidInputError: for a composition that does not sum to one, a parameter type
            and initial guess that disagree, or a non-positive measured point.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    names = [str(name) for name in components]
    values = [float(value) for value in z]
    if len(values) != len(names):
        raise InvalidInputError("z", "the composition has the wrong length")
    if abs(sum(values) - 1.0) > 1.0e-9:
        raise InvalidInputError("z", "the mole fractions do not sum to one")

    if parameter_type == "binary_interaction":
        initial = 0.0 if initial_methane_kij is None else initial_methane_kij
    elif parameter_type == "molar_mass":
        initial = (
            0.0
            if initial_asphaltene_molar_mass is None
            else 1000.0
            * input_to_si(spec, "initial_asphaltene_molar_mass", initial_asphaltene_molar_mass)
        )
    else:
        raise InvalidInputError(
            "parameter_type", f"`{parameter_type}` is not `binary_interaction` or `molar_mass`"
        )

    points: list[dict[str, Any]] = input_records_to_si(spec, "onset_points", list(onset_points))
    for point in points:
        if not (float(point["temperature"]) > 0.0) or not (float(point["pressure"]) > 0.0):
            raise InvalidInputError(
                "onset_points", "a measured point needs a positive temperature and pressure"
            )
        if point.get("std_dev") is not None and not (float(point["std_dev"]) > 0.0):
            raise InvalidInputError("onset_points", "a standard deviation is positive")

    if not points:
        return AsphalteneOnsetFittingResult(
            solved=False,
            converged=False,
            convergence_reason="",
            fitted_methane_kij=None,
            fitted_asphaltene_molar_mass=None,
            iterations=None,
            chi_square=None,
            predictions=(),
            warnings=tuple(warnings),
        )

    start = None if start_pressure is None else input_to_si(spec, "start_pressure", start_pressure)
    minimum = None if min_pressure is None else input_to_si(spec, "min_pressure", min_pressure)
    step = None if pressure_step is None else input_to_si(spec, "pressure_step", pressure_step)
    tolerance = (
        None
        if pressure_tolerance is None
        else input_to_si(spec, "pressure_tolerance", pressure_tolerance)
    )

    def model(parameter: float, temperature: float) -> float:
        result = asphaltene_onset_function(
            components=names,
            temperature=from_si(temperature, "K"),
            z=values,
            eos=eos,
            parameter_type=parameter_type,
            base_methane_kij=base_methane_kij,
            methane_kij=parameter if parameter_type == "binary_interaction" else None,
            asphaltene_molar_mass=(
                from_si(parameter / 1000.0, "kg/mol") if parameter_type == "molar_mass" else None
            ),
            start_pressure=None if start is None else from_si(start, "Pa"),
            min_pressure=None if minimum is None else from_si(minimum, "Pa"),
            pressure_step=None if step is None else from_si(step, "Pa"),
            pressure_tolerance=None if tolerance is None else from_si(tolerance, "Pa"),
            asphaltene_component=asphaltene_component,
        )
        return result.onset_pressure.to_base_units().magnitude / BARA

    observed = [float(point["pressure"]) / BARA for point in points]
    sigma = [
        DEFAULT_STD_DEV_BAR if point.get("std_dev") is None else float(point["std_dev"]) / BARA
        for point in points
    ]
    temperatures = [float(point["temperature"]) for point in points]

    try:
        fitted = levenberg_marquardt(
            [(float("-inf"), float("inf"))],
            [initial],
            MAXIMUM_ITERATIONS,
            observed,
            sigma,
            lambda parameters: [model(parameters[0], t) for t in temperatures],
        )
    except Exception:
        return AsphalteneOnsetFittingResult(
            solved=False,
            converged=False,
            convergence_reason="",
            fitted_methane_kij=None,
            fitted_asphaltene_molar_mass=None,
            iterations=None,
            chi_square=None,
            predictions=(),
            warnings=tuple(warnings),
        )

    parameter = fitted.parameters[0]
    predictions = []
    for point in points:
        measured = float(point["pressure"])
        calculated = model(parameter, float(point["temperature"])) * BARA
        predictions.append(
            AsphalteneFitPredictionRow(
                temperature=from_si(float(point["temperature"]), "K"),
                measured=from_si(measured, "Pa"),
                calculated=from_si(calculated, "Pa"),
                relative_error=100.0 * (calculated - measured) / measured,
            )
        )

    return AsphalteneOnsetFittingResult(
        solved=True,
        converged=fitted.reason not in ("max_iterations_reached", "singular_matrix"),
        convergence_reason=fitted.reason,
        fitted_methane_kij=parameter if parameter_type == "binary_interaction" else None,
        fitted_asphaltene_molar_mass=(
            from_si(parameter / 1000.0, "kg/mol") if parameter_type == "molar_mass" else None
        ),
        iterations=float(fitted.iterations),
        chi_square=fitted.chi_square,
        predictions=tuple(predictions),
        warnings=tuple(warnings),
    )


__all__ = ["asphaltene_onset_fitting"]
