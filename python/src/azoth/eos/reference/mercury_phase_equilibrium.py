"""``eos.mercury_phase_equilibrium`` - mercury between the fluid phases and a free phase.

Spec: ``specs/models/eos/mercury_phase_equilibrium.toml``. NeqSim's
``MercuryPhaseEquilibrium`` treats mercury as a dilute solute: the other components' split
comes from a trace-mercury flash, and each phase's mercury is then solved to a common
fugacity, limited by the pure condensed mercury fugacity. The pure reference is a
one-component phase of the fluid's cubic and alpha; below 234.321 K it carries the fusion
and solid-volume corrections. The result carries no warnings: the reference flash's caveats
belong to the flash rather than to this model.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, OutOfRangeError, SolverNotConvergedError
from azoth.core.result_gen import MercuryPhaseEquilibriumResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.components import mixture_of, umr_pru_mc_mixture_of
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import (
    PhaseState,
    phase_state,
    reduced_parameters,
)
from azoth.eos.reference.hydrate_inhibitor_wt import GAS, phase_label
from azoth.eos.reference.molar_enthalpy_entropy import IdealGasModel
from azoth.eos.reference.tp_multiflash import tp_multiflash

MODEL_ID = "eos.mercury_phase_equilibrium"

MERCURY = "mercury"
MELTING_TEMPERATURE = 234.321
HEAT_OF_FUSION = 2.29e3
SOLID_MOLAR_VOLUME = 14.142
HEAT_OF_SUBLIMATION = 61.39e3
SUBLIMATION_REFERENCE_PRESSURE = 1.65e-9
SUBLIMATION_REFERENCE_TEMPERATURE = 234.22
GAS_CONSTANT = 8.314
GAS_CONSTANT_CM3_BAR = 83.14
TRACE_MOLE_FRACTION = 1.0e-10
MOLES_PER_SM3 = 42.29255785
MOLES_PER_NM3 = 44.61503


@dataclass(slots=True)
class _WorkPhase:
    """One fluid phase during the redistribution."""

    other: list[float]
    mercury: float
    kind: str
    liquid: bool

    def total(self) -> float:
        return sum(self.other) + self.mercury

    def composition(self, mercury_index: int) -> list[float]:
        total = self.total()
        return [
            self.mercury / total if index == mercury_index else value / total
            for index, value in enumerate(self.other)
        ]


def _fluid_mixture(eos: str, names: list[str]) -> tuple[Mixture, IdealGasModel]:
    """The fluid model's mixture, named by the EOS spelling."""
    if eos == "umr_pru_mc":
        return umr_pru_mc_mixture_of(names)
    if eos == "srk":
        return mixture_of(names, eos="srk")
    if eos == "pr":
        return mixture_of(names, eos="pr")
    if eos == "srk_twucoon_statoil":
        return mixture_of(names, eos="srk", alpha="twucoon_statoil")
    raise InvalidInputError(
        "eos",
        f"{eos!r} is not a fluid this model has; use 'umr_pru_mc', 'srk', 'pr' or "
        f"'srk_twucoon_statoil'",
    )


def _pure_mercury_mixture(eos: str) -> tuple[Mixture, IdealGasModel]:
    if eos == "umr_pru_mc":
        return mixture_of([MERCURY], eos="pr", alpha="matcop_pr")
    if eos == "srk":
        return mixture_of([MERCURY], eos="srk")
    if eos == "pr":
        return mixture_of([MERCURY], eos="pr")
    if eos == "srk_twucoon_statoil":
        return mixture_of([MERCURY], eos="srk", alpha="twucoon_statoil")
    raise InvalidInputError("eos", f"{eos!r} has no pure-mercury reference")


def _pure_state(eos: str, t: float, p: float) -> PhaseState:
    """The pure condensed mercury reference's liquid-root state at a temperature and pressure."""
    mixture, _ = _pure_mercury_mixture(eos)
    reduced = reduced_parameters(mixture, t, p)
    return phase_state(reduced, mixture.effective_kij(t), [1.0], liquid=True)


def _pure_mercury_fugacity(eos: str, t: float, p: float) -> float:
    """The pure condensed mercury fugacity; the solid correction applies below 234.321 K."""
    state = _pure_state(eos, t, p)
    log_phi = state.ln_phi[0]
    if t < MELTING_TEMPERATURE:
        liquid_molar_volume_cm3 = state.z * GAS_CONSTANT_CM3_BAR * t / (p / 1.0e5)
        pressure_bar = p / 1.0e5
        sublimation_pressure = SUBLIMATION_REFERENCE_PRESSURE * math.exp(
            HEAT_OF_SUBLIMATION
            / GAS_CONSTANT
            / SUBLIMATION_REFERENCE_TEMPERATURE
            * (1.0 - SUBLIMATION_REFERENCE_TEMPERATURE / t)
        )
        log_phi += (
            -HEAT_OF_FUSION / GAS_CONSTANT / MELTING_TEMPERATURE * (MELTING_TEMPERATURE / t - 1.0)
            + (SOLID_MOLAR_VOLUME - liquid_molar_volume_cm3)
            * (pressure_bar - sublimation_pressure)
            / GAS_CONSTANT_CM3_BAR
            / t
        )
    return math.exp(log_phi) * p


def _mean_mercury_fugacity(
    result: Any, reference_total: float, mercury_index: int, pressure: float
) -> float:
    total = 0.0
    reciprocal = 0.0
    for phase in range(result.phase_count):
        x = result.x[phase][mercury_index]
        fugacity = x * math.exp(result.ln_phi[phase][mercury_index]) * pressure
        if not (fugacity > 0.0) or not math.isfinite(fugacity):
            raise InvalidInputError(
                "components",
                f"the reference flash gives phase {phase} a mercury fugacity of "
                f"{fugacity}; a trace reference needs a positive finite one",
            )
        moles = result.phase_fractions[phase] * reference_total * x
        reciprocal += moles / fugacity
        total += moles
    if not (total > 0.0):
        raise InvalidInputError(
            "components", "the reference flash holds no mercury to weight the mean fugacity"
        )
    return total / reciprocal


def mercury_phase_equilibrium(
    components: Sequence[str],
    eos: str,
    T: Q,
    P: Q,
    z: Sequence[float],
    total_moles: Q | None = None,
) -> MercuryPhaseEquilibriumResult:
    """Mercury distributed between the fluid phases and a separate condensed phase.

    Args:
        components: the substances by name, mercury included.
        eos: ``umr_pru_mc``, ``srk``, ``pr`` or ``srk_twucoon_statoil``.
        T: absolute temperature.
        P: absolute pressure.
        z: overall mole fractions, checked rather than renormalised.
        total_moles: the feed's total moles; ``None`` takes 1 mol.

    Returns:
        The fluid phases' fractions and mercury contents, the free mercury, and the
        saturation ratio. The free phase is not one of the ``phase_*`` entries.

    Raises:
        InvalidInputError: ``z`` is not a composition, the fluid has no mercury or only
            mercury, or the EOS name is unknown.
        SolverNotConvergedError: the trace reference or the redistribution did not
            converge.
    """
    spec = _models_gen.model(MODEL_ID)
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    if not (t_si > 0.0) or not math.isfinite(t_si):
        raise OutOfRangeError("T", t_si, "an absolute temperature; zero and below are not states")
    if not (p_si > 0.0) or not math.isfinite(p_si):
        raise OutOfRangeError("P", p_si, "an absolute pressure; zero and below are not states")
    feed_moles = 1.0 if total_moles is None else input_to_si(spec, "total_moles", total_moles)
    names = [str(name) for name in components]
    if len(z) != len(names):
        raise InvalidInputError("z", f"a feed for {len(names)} components has {len(z)} entries")
    if any(value < 0.0 for value in z):
        raise InvalidInputError("z", "a mole fraction cannot be negative")
    total = sum(z)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the mole fractions sum to {total}, not to one. Renormalising them here would "
            f"make a composition error invisible in every number downstream, so it is "
            f"refused instead",
        )
    if not (feed_moles > 0.0):
        raise InvalidInputError("total_moles", "the feed moles must be positive")
    try:
        mercury_index = next(
            index for index, name in enumerate(names) if name.strip().lower() == MERCURY
        )
    except StopIteration:
        raise InvalidInputError(
            "components", f"the fluid has no component named {MERCURY}"
        ) from None
    if len(names) < 2:
        raise InvalidInputError(
            "components", "the fluid needs at least one component in addition to mercury"
        )
    mixture, _ = _fluid_mixture(eos, names)
    reduced = reduced_parameters(mixture, t_si, p_si)
    kij = mixture.effective_kij(t_si)
    hg_fraction = z[mercury_index]
    feed_mercury_moles = hg_fraction * feed_moles
    if not (feed_mercury_moles > 0.0):
        raise InvalidInputError("z", "the fluid holds no mercury to distribute")
    other_moles = (1.0 - hg_fraction) * feed_moles
    pure_fugacity = _pure_mercury_fugacity(eos, t_si, p_si)
    if not (pure_fugacity > 0.0) or not math.isfinite(pure_fugacity):
        raise InvalidInputError(
            "P", f"the pure mercury fugacity is {pure_fugacity}; a state needs a positive one"
        )

    reference_moles = min(feed_mercury_moles, TRACE_MOLE_FRACTION * other_moles)
    reference_attempts = 0
    reference = None
    for attempt in range(12):
        reference_attempts = attempt + 1
        reference_total = other_moles + reference_moles
        z_reference = [
            reference_moles / reference_total
            if index == mercury_index
            else value * feed_moles / reference_total
            for index, value in enumerate(z)
        ]
        result = tp_multiflash(mixture, T, P, z_reference)
        reference_fugacity = _mean_mercury_fugacity(result, reference_total, mercury_index, p_si)
        rich = any(phase[mercury_index] > 0.01 for phase in result.x)
        reference_saturation = reference_fugacity / pure_fugacity
        if not rich and reference_saturation <= 0.1:
            reference = (result, reference_fugacity)
            break
        if attempt == 11:
            raise SolverNotConvergedError(12, reference_saturation, 0.1)
        reference_moles *= 1.0e-3 if rich else 0.01 / reference_saturation
    if reference is None:
        raise SolverNotConvergedError(12, math.nan, 0.1)
    reference_result, reference_fugacity = reference

    saturation_ratio = reference_fugacity * feed_mercury_moles / reference_moles / pure_fugacity
    saturated = saturation_ratio > 1.0
    mode_changed = False
    target_moles = (
        reference_moles * pure_fugacity / reference_fugacity if saturated else feed_mercury_moles
    )
    reference_total = other_moles + reference_moles
    scale = target_moles / reference_moles
    phases: list[_WorkPhase] = []
    for index in range(reference_result.phase_count):
        phase_total = reference_result.phase_fractions[index] * reference_total
        composition = reference_result.x[index]
        other = [value * phase_total for value in composition]
        other[mercury_index] = 0.0
        kind = phase_label(mixture, reduced, list(composition), reference_result.z_factor[index])
        phases.append(
            _WorkPhase(
                other=other,
                mercury=phase_total * composition[mercury_index] * scale,
                kind=kind,
                liquid=kind != GAS,
            )
        )

    # **The result carries no warnings.** The class's public result has no warning getter;
    # the reference flash's own caveats belong to the flash.
    warnings: tuple[Warning, ...] = ()
    for _ in range(50):
        fugacities: list[float] = []
        total_mercury = 0.0
        reciprocal = 0.0
        for work in phases:
            phase_composition = work.composition(mercury_index)
            state = phase_state(reduced, kij, phase_composition, liquid=work.liquid)
            fugacity = (
                phase_composition[mercury_index] * math.exp(state.ln_phi[mercury_index]) * p_si
            )
            if not (fugacity > 0.0) or not math.isfinite(fugacity):
                raise InvalidInputError(
                    "components",
                    f"a phase's mercury fugacity is {fugacity}; the redistribution needs a "
                    f"positive finite one",
                )
            fugacities.append(fugacity)
            reciprocal += work.mercury / fugacity
            total_mercury += work.mercury
        target = pure_fugacity if saturated else total_mercury / reciprocal
        error = max(abs(value / target - 1.0) for value in fugacities)
        if error < 1.0e-10:
            if not mode_changed and saturated and total_mercury > feed_mercury_moles:
                factor = feed_mercury_moles / total_mercury
                for work in phases:
                    work.mercury *= factor
                saturated = False
                mode_changed = True
                continue
            if not mode_changed and not saturated and target > pure_fugacity:
                saturated = True
                mode_changed = True
                continue
            if saturated:
                free_mercury_moles = max(feed_mercury_moles - total_mercury, 0.0)
            else:
                saturation_ratio = target / pure_fugacity
                free_mercury_moles = 0.0
            dissolved_mercury_moles = feed_mercury_moles - free_mercury_moles
            free_mercury_state = (
                "solid"
                if free_mercury_moles > 0.0 and t_si < MELTING_TEMPERATURE
                else "liquid"
                if free_mercury_moles > 0.0
                else "none"
            )
            mercury_mass = mixture.components[mercury_index].molar_mass
            mercury_molar_mass = (
                0.20059 if mercury_mass is None else mercury_mass.to("kg/mol").magnitude
            )
            phase_fractions: list[float] = []
            phase_kinds: list[str] = []
            phase_molar_masses: list[Q] = []
            phase_mercury_moles: list[Q] = []
            phase_mercury_mole_fractions: list[float] = []
            phase_mercury_ug_sm3: list[float] = []
            phase_mercury_ug_nm3: list[float] = []
            phase_mercury_ug_per_kg: list[float] = []
            phase_mercury_ppb: list[float] = []
            for work in phases:
                phase_composition = work.composition(mercury_index)
                phase_total = work.total()
                molar_mass = sum(
                    fraction
                    * (
                        component.molar_mass.to("kg/mol").magnitude
                        if component.molar_mass is not None
                        else 0.0
                    )
                    for component, fraction in zip(
                        mixture.components, phase_composition, strict=True
                    )
                )
                x_mercury = phase_composition[mercury_index]
                phase_fractions.append(phase_total / feed_moles)
                phase_kinds.append(work.kind)
                phase_molar_masses.append(from_si(molar_mass, "kg/mol"))
                phase_mercury_moles.append(from_si(work.mercury, "mol"))
                phase_mercury_mole_fractions.append(x_mercury)
                phase_mercury_ug_sm3.append(x_mercury * mercury_molar_mass * 1.0e9 * MOLES_PER_SM3)
                phase_mercury_ug_nm3.append(x_mercury * mercury_molar_mass * 1.0e9 * MOLES_PER_NM3)
                phase_mercury_ug_per_kg.append(x_mercury * mercury_molar_mass / molar_mass * 1.0e9)
                phase_mercury_ppb.append(x_mercury * 1.0e9)
            return MercuryPhaseEquilibriumResult(
                phase_count=len(phases),
                reference_attempts=reference_attempts,
                mode_changed=mode_changed,
                feed_moles=from_si(feed_moles, "mol"),
                feed_mercury_moles=from_si(feed_mercury_moles, "mol"),
                free_mercury_moles=from_si(free_mercury_moles, "mol"),
                dissolved_mercury_moles=from_si(dissolved_mercury_moles, "mol"),
                free_mercury_fraction=free_mercury_moles / feed_moles,
                free_mercury_state=free_mercury_state,
                saturation_ratio=saturation_ratio,
                pure_mercury_fugacity=from_si(pure_fugacity, "Pa"),
                phase_fractions=tuple(phase_fractions),
                phase_kinds=tuple(phase_kinds),
                phase_molar_masses=tuple(phase_molar_masses),
                phase_mercury_moles=tuple(phase_mercury_moles),
                phase_mercury_mole_fractions=tuple(phase_mercury_mole_fractions),
                phase_mercury_ug_sm3=tuple(phase_mercury_ug_sm3),
                phase_mercury_ug_nm3=tuple(phase_mercury_ug_nm3),
                phase_mercury_ug_per_kg=tuple(phase_mercury_ug_per_kg),
                phase_mercury_ppb=tuple(phase_mercury_ppb),
                warnings=warnings,
            )
        for work, fugacity in zip(phases, fugacities, strict=True):
            work.mercury *= target / fugacity
    raise SolverNotConvergedError(50, math.nan, 1.0e-10)
