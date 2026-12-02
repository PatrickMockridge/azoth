"""``eos.electrolyte_phase_boundary_pressure`` - NeqSim's electrolyte phase boundary.

Spec: ``specs/models/eos/electrolyte_phase_boundary_pressure.toml``

``ElectrolytePhaseBoundaryFlash`` bisects a caller's pressure bracket on NeqSim's
``TPflash`` and validates seven diagnostics at the retained endpoint. A ``SystemPitzer``
reaches ``TPHybridEosGeFlash``, which ``hybrid_eos_ge_flash`` carries, so an evaluation is
one call to that flash at the bracket's value. Every trial is cold: the class's
warm-endpoint retry and its eight-step continuation are its failure path, and the capture's
``iterations + 2`` flash count is the measurement that neither fired on the recorded state.
"""

from __future__ import annotations

import math
from dataclasses import dataclass
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ElectrolytePhaseBoundaryPressureResult
from azoth.core.units import from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.hybrid_eos_ge_flash import (
    _is_ion,
    _resolved,
    _si,
    _supported_roles,
    hybrid_eos_ge_flash,
)

MODEL_ID = "eos.electrolyte_phase_boundary_pressure"

#: A phase counts as present when its fraction exceeds this, ``MATERIAL_PHASE_FRACTION``.
MATERIAL_PHASE_FRACTION = 1.0e-10

#: The ``z`` or ``x`` below which the class's log-fugacity diagnostic ignores a component,
#: ``COMPONENT_TRACE``.
COMPONENT_TRACE = 1.0e-20

#: The retained-state material-balance gate, ``MATERIAL_BALANCE_TOLERANCE``.
MATERIAL_BALANCE_TOLERANCE = 1.0e-7

#: The retained-state normalization gate, ``NORMALIZATION_TOLERANCE``.
NORMALIZATION_TOLERANCE = 1.0e-10

#: The retained-state electroneutrality gate, ``CHARGE_TOLERANCE_MOLAL``, in mol/kg.
CHARGE_TOLERANCE_MOLAL = 1.0e-8

#: The retained-state ion-confinement gate, ``ION_LEAKAGE_TOLERANCE``.
ION_LEAKAGE_TOLERANCE = 1.0e-30

#: The retained-state log-fugacity gate, ``LOG_FUGACITY_TOLERANCE``.
LOG_FUGACITY_TOLERANCE = 1.0e-5

#: The hybrid TPflash's own normalization gate, ``HYBRID_NORMALIZATION_TOLERANCE``.
FLASH_NORMALIZATION_TOLERANCE = 1.0e-8

#: The boundary's three target phases, in the flash's role order.
_TARGETS = ("gas", "oil", "aqueous")


@dataclass
class _Snapshot:
    """One evaluated bracket point, with the flash's rows and their roles."""

    value: float
    present: bool
    topology: str
    kinds: list[str]
    fractions: tuple[float, ...]
    composition: tuple[tuple[float, ...], ...]
    ln_phi: tuple[tuple[float, ...], ...]
    warnings: tuple[Warning, ...]


def _normalization(
    fractions: tuple[float, ...], composition: tuple[tuple[float, ...], ...]
) -> float:
    """The class's phase normalization residual."""
    residual = 0.0
    beta_sum = 0.0
    for fraction, row in zip(fractions, composition, strict=True):
        residual = max(residual, abs(1.0 - sum(row)))
        beta_sum += fraction
    return max(residual, abs(1.0 - beta_sum))


def _topology(present_kinds: list[str]) -> str:
    """The class's ``topology()``: sorted labels in ``List.toString()`` form."""
    return "[" + ", ".join(sorted(kind.upper() for kind in present_kinds)) + "]"


def _evaluate(
    components: list[str],
    entries: list[Any],
    ion: list[bool],
    z: list[float],
    moles: list[float],
    t_si: float,
    pressure: float,
    target: str,
) -> _Snapshot:
    """One flash, its acceptance gate, and its classification."""
    flash = hybrid_eos_ge_flash(
        components, "srk", from_si(t_si, "K"), from_si(pressure, "Pa"), moles
    )
    normalization = _normalization(flash.phase_fractions, flash.x)
    for residual, tolerance in (
        (normalization, FLASH_NORMALIZATION_TOLERANCE),
        (flash.max_material_balance_residual, MATERIAL_BALANCE_TOLERANCE),
        (flash.max_log_fugacity_residual, LOG_FUGACITY_TOLERANCE),
    ):
        if not math.isfinite(residual) or residual > tolerance:
            raise SolverNotConvergedError(1, residual, tolerance)
    kinds = _supported_roles(entries, z, ion, t_si, pressure)
    present_kinds = [
        kind
        for kind, fraction in zip(kinds, flash.phase_fractions, strict=True)
        if fraction > MATERIAL_PHASE_FRACTION
    ]
    return _Snapshot(
        value=pressure,
        present=target in present_kinds,
        topology=_topology(present_kinds),
        kinds=kinds,
        fractions=flash.phase_fractions,
        composition=flash.x,
        ln_phi=flash.ln_phi,
        warnings=flash.warnings,
    )


def _mean_molar_mass(composition: tuple[float, ...], molar_mass: list[float]) -> float:
    """The phase's mean molar mass, which is what ``Component.getMolality`` divides by."""
    mean = sum(x * mass for x, mass in zip(composition, molar_mass, strict=True))
    if not math.isfinite(mean) or mean <= 0.0:
        raise InvalidInputError(
            "components", f"the phase's mean molar mass is {mean}, which has no molality"
        )
    return mean


def _diagnostics(
    snapshot: _Snapshot,
    z: list[float],
    ion: list[bool],
    charge: list[float],
    molar_mass: list[float],
) -> tuple[float, float, float, float, float]:
    """The class's diagnostics at the retained endpoint."""
    rows = range(len(snapshot.kinds))
    material = 0.0
    for component in range(len(z)):
        recovered = sum(
            snapshot.fractions[row] * snapshot.composition[row][component] for row in rows
        )
        material = max(material, abs(z[component] - recovered))
    normalization = _normalization(snapshot.fractions, snapshot.composition)

    log_fugacity = 0.0
    for component in range(len(z)):
        if ion[component] or charge[component] != 0.0 or z[component] <= COMPONENT_TRACE:
            continue
        values = []
        for row in rows:
            x = snapshot.composition[row][component]
            ln_phi = snapshot.ln_phi[row][component]
            if (
                snapshot.fractions[row] > MATERIAL_PHASE_FRACTION
                and x > COMPONENT_TRACE
                and math.isfinite(ln_phi)
            ):
                value = math.log(x) + ln_phi
                if math.isfinite(value):
                    values.append(value)
        if len(values) > 1:
            log_fugacity = max(log_fugacity, max(values) - min(values))

    aqueous_charge = 0.0
    leakage = 0.0
    for row, kind in enumerate(snapshot.kinds):
        mean = _mean_molar_mass(snapshot.composition[row], molar_mass)
        for component in range(len(z)):
            if not ion[component] and charge[component] == 0.0:
                continue
            if kind == "aqueous":
                aqueous_charge += snapshot.composition[row][component] / mean * charge[component]
            else:
                leakage = max(leakage, snapshot.composition[row][component])
    return material, normalization, aqueous_charge, leakage, log_fugacity


def _validate(diagnostics: tuple[float, float, float, float, float]) -> None:
    """The retained-state gates, each the class's own."""
    material, normalization, charge, leakage, log_fugacity = diagnostics
    gates = (
        (material, MATERIAL_BALANCE_TOLERANCE),
        (normalization, NORMALIZATION_TOLERANCE),
        (abs(charge), CHARGE_TOLERANCE_MOLAL),
        (leakage, ION_LEAKAGE_TOLERANCE),
        (log_fugacity, LOG_FUGACITY_TOLERANCE),
    )
    for residual, tolerance in gates:
        if not math.isfinite(residual) or residual > tolerance:
            raise SolverNotConvergedError(0, residual, tolerance)


def electrolyte_phase_boundary_pressure(
    components: list[str],
    moles: list[float],
    T: Any,
    target_phase: str,
    lower_pressure: Any,
    upper_pressure: Any,
    tolerance_pressure: Any,
    max_iterations: int,
) -> ElectrolytePhaseBoundaryPressureResult:
    """The electrolyte phase boundary, bisected on pressure."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    lower = input_to_si(spec, "lower_pressure", lower_pressure)
    upper = input_to_si(spec, "upper_pressure", upper_pressure)
    tolerance = input_to_si(spec, "tolerance_pressure", tolerance_pressure)
    apply_checks(
        checks.on_input,
        {
            "T": t_si,
            "lower_pressure": lower,
            "upper_pressure": upper,
            "tolerance_pressure": tolerance,
        }.get,
        warnings,
    )

    if not (math.isfinite(lower) and math.isfinite(upper) and lower > 0.0 and upper > lower):
        raise InvalidInputError(
            "upper_pressure", "phase-boundary bounds must be finite, positive and ordered"
        )
    if not math.isfinite(tolerance) or tolerance <= 0.0 or tolerance >= upper - lower:
        raise InvalidInputError(
            "tolerance_pressure",
            "the tolerance must be finite, positive and narrower than the bracket",
        )
    if max_iterations < 1:
        raise InvalidInputError("max_iterations", "the iteration cap must be at least one")
    target = str(target_phase)
    if target not in _TARGETS:
        raise InvalidInputError("target_phase", f"`{target}` is not one of gas, oil or aqueous")

    moles = [_si(spec, "moles", value) for value in moles]
    if len(moles) != len(components):
        raise InvalidInputError(
            "moles", f"a feed for {len(components)} components has {len(moles)} entries"
        )
    total = sum(moles)
    if not math.isfinite(total) or total <= 0.0:
        raise InvalidInputError("moles", f"the feed sums to {total}, which is not a mole count")
    z = [value / total for value in moles]

    entries = _resolved(components)
    ion = [_is_ion(entry) for entry in entries]
    charge = [float(entry.ionic_charge) for entry in entries]
    molar_mass = []
    for entry in entries:
        if entry.molar_mass is None:
            raise InvalidInputError(
                "components",
                f"{entry.name} has no molar mass, and the charge diagnostic divides by the "
                "phase's mean",
            )
        molar_mass.append(float(entry.molar_mass.to("kg/mol").magnitude))

    lower_evaluation = _evaluate(components, entries, ion, z, moles, t_si, lower, target)
    upper_evaluation = _evaluate(components, entries, ion, z, moles, t_si, upper, target)
    if lower_evaluation.present == upper_evaluation.present:
        raise InvalidInputError(
            "upper_pressure",
            f"bounds do not bracket a {target.upper()} phase transition: "
            f"lower={lower_evaluation.topology}, upper={upper_evaluation.topology}",
        )

    iterations = 0
    while (
        upper_evaluation.value - lower_evaluation.value > tolerance and iterations < max_iterations
    ):
        middle = _evaluate(
            components,
            entries,
            ion,
            z,
            moles,
            t_si,
            0.5 * (lower_evaluation.value + upper_evaluation.value),
            target,
        )
        if middle.present == lower_evaluation.present:
            lower_evaluation = middle
        else:
            upper_evaluation = middle
        iterations += 1
    width = upper_evaluation.value - lower_evaluation.value
    if width > tolerance:
        raise SolverNotConvergedError(iterations, width, tolerance)

    retained = lower_evaluation if lower_evaluation.present else upper_evaluation
    diagnostics = _diagnostics(retained, z, ion, charge, molar_mass)
    _validate(diagnostics)
    material, normalization, aqueous_charge, leakage, log_fugacity = diagnostics
    target_fraction = sum(
        fraction
        for kind, fraction in zip(retained.kinds, retained.fractions, strict=True)
        if kind == target
    )
    warnings.extend(retained.warnings)

    return ElectrolytePhaseBoundaryPressureResult(
        lower_bound=from_si(lower_evaluation.value, "Pa"),
        upper_bound=from_si(upper_evaluation.value, "Pa"),
        boundary_value=from_si(0.5 * (lower_evaluation.value + upper_evaluation.value), "Pa"),
        bracket_width=from_si(width, "Pa"),
        target_present_at_lower_bound=lower_evaluation.present,
        target_present_value=from_si(retained.value, "Pa"),
        target_phase_fraction=target_fraction,
        target_phase=target.upper(),
        iterations=iterations,
        flash_evaluations=iterations + 2,
        lower_topology=lower_evaluation.topology,
        upper_topology=upper_evaluation.topology,
        max_material_balance_residual=material,
        max_phase_normalization_residual=normalization,
        aqueous_charge_molality=from_si(aqueous_charge, "mol/kg"),
        max_ion_mole_fraction_outside_aqueous=leakage,
        max_log_fugacity_residual=log_fugacity,
        max_absolute_element_balance_residual=0.0,
        max_absolute_reaction_log_residual=0.0,
        warnings=tuple(warnings),
    )
