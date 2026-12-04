"""``eos.naphthenate_model_fitting`` - NeqSim's weighted least-squares regression of
the naphthenate scenario parameters.

Spec: ``specs/models/eos/naphthenate_model_fitting.toml``. The scenario arithmetic is
``azoth.eos.reference.naphthenate``'s; this module is the class's own
Levenberg-Marquardt loop, its finite-difference Jacobian and its covariance standard
errors.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.record_outputs_gen import NaphthenateFitParameterRow
from azoth.core.result import NaphthenateModelFittingResult
from azoth.core.units import input_records_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import naphthenate as core

MODEL_ID = "eos.naphthenate_model_fitting"

_OBSERVATION_ORDER = (
    "precipitated_calcium_soap",
    "precipitated_arn_fraction",
    "aqueous_organic_acid",
    "water_ph",
    "arn_onset_ph",
    "calcium_soap_onset_ph",
)


def _scenario_from_row(row: Mapping[str, Any]) -> core.Scenario:
    ph_source = str(row["ph_source"])
    if ph_source not in (core.PhSource.GIVEN, core.PhSource.CO2):
        raise InvalidInputError(
            "ph_source", f"{ph_source!r} is not a pH source; expected `given` or `co2`"
        )
    co2 = row.get("co2_partial_pressure")
    ionic = row.get("ionic_strength")
    log_partition = row.get("log_partition_coefficient")
    return core.Scenario(
        oil_volume=float(row["oil_volume"]),
        water_volume=float(row["water_volume"]),
        oil_density=float(row["oil_density"]),
        total_acid_number=float(row["total_acid_number"]) * 1000.0,
        acid_molar_mass=float(row["acid_molar_mass"]) * 1000.0,
        arn_concentration=float(row["arn_concentration"]) * 1.0e6,
        arn_molar_mass=float(row["arn_molar_mass"]) * 1000.0,
        calcium=float(row["calcium_concentration"]) * 1000.0,
        sodium=float(row["sodium_concentration"]) * 1000.0,
        bicarbonate=float(row["bicarbonate_concentration"]) * 1000.0,
        user_ionic_strength=None if ionic is None else float(ionic) / 1000.0,
        temperature=float(row["temperature"]),
        ph_source=ph_source,
        water_ph=float(row["water_ph"]),
        co2_partial_pressure=1.0 if co2 is None else float(co2) / 1.0e5,
        pka=float(row["pka"]),
        log_partition_coefficient=(None if log_partition is None else float(log_partition)),
        pksp_calcium_soap=float(row["pksp_calcium_soap"]),
        pk_arn=float(row["pk_arn"]),
        calcium_soap_dissolution_enthalpy=float(row["calcium_soap_dissolution_enthalpy"]),
        arn_formation_enthalpy=float(row["arn_formation_enthalpy"]),
        calibrated=bool(row["calibrated"]),
    )


def _scenario_index(value: Any, count: int) -> int:
    numeric = float(value)
    if not math.isfinite(numeric) or numeric < 0.0 or numeric != int(numeric):
        raise InvalidInputError("scenario", f"{value} is not a whole row index")
    index = int(numeric)
    if index >= count:
        raise InvalidInputError("scenario", f"row {index} is not of the {count} scenarios")
    return index


def _sigma(value: Any) -> float:
    numeric = float(value)
    if not (numeric > 0.0) or not math.isfinite(numeric):
        raise InvalidInputError("standard_deviation", "standard deviation must be positive")
    return numeric


def _add_observations(
    observations: list[tuple[int, str, float, float]],
    rows: Sequence[Mapping[str, Any]] | None,
    kind: str,
    scenario_count: int,
) -> None:
    for row in rows or ():
        observations.append(
            (
                _scenario_index(row["scenario"], scenario_count),
                kind,
                float(row["measured"]),
                _sigma(row["standard_deviation"]),
            )
        )


def _residuals(
    scenarios: Sequence[core.Scenario],
    observations: Sequence[tuple[int, str, float, float]],
    parameters: Sequence[str],
    values: Sequence[float],
) -> list[float]:
    out: list[float] = []
    for index, kind, measured, sigma in observations:
        trial = _copy(scenarios[index])
        for name, value in zip(parameters, values, strict=True):
            trial.set_parameter(name, value)
        calculated = core.observation_value(trial, kind, True)
        if calculated is None or math.isnan(calculated):
            calculated = measured + 100.0 * sigma
        out.append((calculated - measured) / sigma)
    return out


def _copy(scenario: core.Scenario) -> core.Scenario:
    return core.Scenario(
        **{name: getattr(scenario, name) for name in scenario.__dataclass_fields__}
    )


def _jacobian(
    scenarios: Sequence[core.Scenario],
    observations: Sequence[tuple[int, str, float, float]],
    parameters: Sequence[str],
    values: Sequence[float],
    base: Sequence[float],
) -> list[list[float]]:
    matrix = [[0.0] * len(values) for _ in base]
    for column, value in enumerate(values):
        step = 1.0e-4 * max(abs(value), 1.0)
        shifted = list(values)
        shifted[column] += step
        moved = _residuals(scenarios, observations, parameters, shifted)
        for row, (moved_value, base_value) in enumerate(zip(moved, base, strict=True)):
            matrix[row][column] = (moved_value - base_value) / step
    return matrix


def _solve_linear(a: list[list[float]], b: list[float]) -> list[float] | None:
    n = len(b)
    a = [row[:] for row in a]
    b = b[:]
    for column in range(n):
        pivot = max(range(column, n), key=lambda row: abs(a[row][column]))
        if abs(a[pivot][column]) < 1.0e-300:
            return None
        a[column], a[pivot] = a[pivot], a[column]
        b[column], b[pivot] = b[pivot], b[column]
        for row in range(column + 1, n):
            factor = a[row][column] / a[column][column]
            for k in range(column, n):
                a[row][k] -= factor * a[column][k]
            b[row] -= factor * b[column]
    x = [0.0] * n
    for row in range(n - 1, -1, -1):
        total = b[row]
        for k in range(row + 1, n):
            total -= a[row][k] * x[k]
        x[row] = total / a[row][row]
    return x if all(math.isfinite(value) for value in x) else None


def _inverse(a: list[list[float]]) -> list[list[float]] | None:
    n = len(a)
    a = [row[:] for row in a]
    inverse = [[1.0 if i == j else 0.0 for j in range(n)] for i in range(n)]
    for column in range(n):
        pivot = max(range(column, n), key=lambda row: abs(a[row][column]))
        if abs(a[pivot][column]) < 1.0e-300:
            return None
        a[column], a[pivot] = a[pivot], a[column]
        inverse[column], inverse[pivot] = inverse[pivot], inverse[column]
        divisor = a[column][column]
        a[column] = [value / divisor for value in a[column]]
        inverse[column] = [value / divisor for value in inverse[column]]
        for row in range(n):
            if row == column:
                continue
            factor = a[row][column]
            a[row] = [
                value - factor * other for value, other in zip(a[row], a[column], strict=True)
            ]
            inverse[row] = [
                value - factor * other
                for value, other in zip(inverse[row], inverse[column], strict=True)
            ]
    return inverse


def naphthenate_model_fitting(
    scenarios: Sequence[Mapping[str, Any]],
    soap_observations: Sequence[Mapping[str, Any]] | None = None,
    arn_fraction_observations: Sequence[Mapping[str, Any]] | None = None,
    acid_observations: Sequence[Mapping[str, Any]] | None = None,
    ph_observations: Sequence[Mapping[str, Any]] | None = None,
    onset_observations: Sequence[Mapping[str, Any]] | None = None,
    parameters: Sequence[Mapping[str, Any]] = (),
    max_iterations: int | None = None,
) -> NaphthenateModelFittingResult:
    """The weighted Levenberg-Marquardt regression of the scenario parameters.

    Raises:
        InvalidInputError: for no fitted parameter, fewer observations than
            parameters, a scenario index that is not a row, an unknown parameter or
            onset, or a non-positive standard deviation.
    """
    spec = _models_gen.model(MODEL_ID)
    scenario_rows: list[dict[str, Any]] = input_records_to_si(spec, "scenarios", list(scenarios))
    built = [_scenario_from_row(row) for row in scenario_rows]

    fit_parameters: list[str] = []
    parameter_rows: list[dict[str, Any]] = input_records_to_si(spec, "parameters", list(parameters))
    for row in parameter_rows:
        name = str(row["parameter"])
        if name not in core.PARAMETER_NAMES:
            raise InvalidInputError(
                "parameters",
                f"{name!r} is not one of the six adjustable parameters: "
                + ", ".join(core.PARAMETER_NAMES),
            )
        if name not in fit_parameters:
            fit_parameters.append(name)
    if not fit_parameters:
        raise InvalidInputError("parameters", "select at least one parameter to fit")

    observations: list[tuple[int, str, float, float]] = []
    _add_observations(
        observations,
        input_records_to_si(spec, "soap_observations", list(soap_observations or ())),
        "precipitated_calcium_soap",
        len(built),
    )
    _add_observations(
        observations,
        input_records_to_si(
            spec, "arn_fraction_observations", list(arn_fraction_observations or ())
        ),
        "precipitated_arn_fraction",
        len(built),
    )
    _add_observations(
        observations,
        input_records_to_si(spec, "acid_observations", list(acid_observations or ())),
        "aqueous_organic_acid",
        len(built),
    )
    _add_observations(
        observations,
        input_records_to_si(spec, "ph_observations", list(ph_observations or ())),
        "water_ph",
        len(built),
    )
    for row in input_records_to_si(spec, "onset_observations", list(onset_observations or ())):
        onset = str(row["onset"])
        if onset == "arn":
            kind = "arn_onset_ph"
        elif onset == "calcium_soap":
            kind = "calcium_soap_onset_ph"
        else:
            raise InvalidInputError(
                "onset", f"{onset!r} is not an onset; expected `arn` or `calcium_soap`"
            )
        observations.append(
            (
                _scenario_index(row["scenario"], len(built)),
                kind,
                float(row["measured"]),
                _sigma(row["standard_deviation"]),
            )
        )
    if len(observations) < len(fit_parameters):
        raise InvalidInputError(
            "soap_observations",
            "need at least as many observations as fitted parameters",
        )

    warnings: list[Warning] = []
    values = [built[observations[0][0]].parameter(name) for name in fit_parameters]
    residual = _residuals(built, observations, fit_parameters, values)
    cost = sum(value * value for value in residual)
    damping = 1.0e-3
    iteration_cap = 100 if max_iterations is None else int(max_iterations)

    for _ in range(iteration_cap):
        jacobian = _jacobian(built, observations, fit_parameters, values, residual)
        count = len(values)
        normal = [[0.0] * count for _ in range(count)]
        gradient = [0.0] * count
        for observation in range(len(residual)):
            for i in range(count):
                gradient[i] += jacobian[observation][i] * residual[observation]
                for j in range(count):
                    normal[i][j] += jacobian[observation][i] * jacobian[observation][j]
        improved = False
        relative_change = 0.0
        while damping < 1.0e12:
            damped = [row[:] for row in normal]
            for j in range(count):
                damped[j][j] = normal[j][j] * (1.0 + damping) + 1.0e-12
            step = _solve_linear(damped, gradient)
            if step is not None:
                trial = [value - delta for value, delta in zip(values, step, strict=True)]
                if all(math.isfinite(value) for value in trial):
                    trial_residual = _residuals(built, observations, fit_parameters, trial)
                    trial_cost = sum(value * value for value in trial_residual)
                    if trial_cost < cost:
                        relative_change = (cost - trial_cost) / max(cost, 1.0e-300)
                        values = trial
                        residual = trial_residual
                        cost = trial_cost
                        damping = max(damping / 10.0, 1.0e-12)
                        improved = True
                        break
            damping *= 10.0
        if not improved or relative_change < 1.0e-12 or cost < 1.0e-20:
            break

    calculated: list[float] = []
    reproducible = True
    for index, kind, _measured, _ in observations:
        experiment = _copy(built[index])
        for name, value in zip(fit_parameters, values, strict=True):
            experiment.set_parameter(name, value)
        calculated_value = core.observation_value(experiment, kind, False)
        if calculated_value is None or math.isnan(calculated_value):
            reproducible = False
            calculated.append(math.nan)
        else:
            calculated.append(calculated_value)
    if not reproducible:
        return NaphthenateModelFittingResult(
            fitted_parameters=(),
            observation_count=len(observations),
            chi_square=None,
            root_mean_square_weighted_residual=None,
            calculated_values=(),
            converged=False,
            warnings=tuple(warnings),
        )

    jacobian = _jacobian(built, observations, fit_parameters, values, residual)
    count = len(values)
    normal = [[0.0] * count for _ in range(count)]
    for jacobian_row in jacobian:
        for i in range(count):
            for j in range(count):
                normal[i][j] += jacobian_row[i] * jacobian_row[j]
    covariance = _inverse(normal)
    errors: list[float | None] = [None] * count
    if covariance is not None:
        freedom = len(observations) - count
        scale = max(1.0, cost / freedom) if freedom > 0 else 1.0
        for j in range(count):
            variance = covariance[j][j] * scale
            errors[j] = math.sqrt(variance) if variance >= 0.0 and math.isfinite(variance) else None

    fitted = tuple(
        NaphthenateFitParameterRow(
            parameter=name,
            value=value,
            standard_error=error,
        )
        for name, value, error in zip(fit_parameters, values, errors, strict=True)
    )
    return NaphthenateModelFittingResult(
        fitted_parameters=fitted,
        observation_count=len(observations),
        chi_square=cost,
        root_mean_square_weighted_residual=math.sqrt(cost / len(observations)),
        calculated_values=tuple(calculated),
        converged=True,
        warnings=tuple(warnings),
    )
