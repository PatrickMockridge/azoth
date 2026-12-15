"""``reactions.amine_electrolyte_tp_flash`` - coupled MDEA/CO2/water TP flash.

Spec: ``specs/models/reactions/amine_electrolyte_tp_flash.toml``. Python twin of
``crates/azoth-reactions/src/amine_electrolyte_tp_flash.rs``.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import (
    InvalidInputError,
    PropertyUnavailableError,
    SolverNotConvergedError,
)
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineElectrolyteTpFlashResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.reactions.reference import _unported
from azoth.reactions.reference._amine_electrolyte_coupled import (
    CHARGE_TOLERANCE_MOLES,
    ELEMENT_BALANCE_TOLERANCE_MOLES,
    EXTRAPOLATION_PERIOD,
    GAS_ION_TOLERANCE,
    MAX_COUPLED_ITERATIONS,
    PHASE_LOG_FUGACITY_TOLERANCE,
    REACTION_LOG_RESIDUAL_TOLERANCE,
    PhaseSplit,
    charge_moles,
    component_index,
    element_residual,
    extrapolation_factor,
    ion_mask,
    mixture_molar_enthalpy,
    normalise_amounts,
    phase_log_fugacity_residual,
    project_phase_split,
    screen_second_liquid,
    screen_vapor,
)
from azoth.reactions.reference.amine_electrolyte_speciation import _Context

MODEL_ID = "reactions.amine_electrolyte_tp_flash"
CHEMISTRY_SUPPORTED = "mdea_co2_water"


def _spec() -> dict[str, object]:
    return _models_gen.model(MODEL_ID)


def _si(spec: dict[str, object], name: str, value: float | Q) -> float:
    if isinstance(value, int | float):
        return float(value)
    return input_to_si(spec, name, value)


def validate_chemistry(chemistry: str) -> None:
    if chemistry == CHEMISTRY_SUPPORTED:
        return
    if chemistry == "mea_co2_water":
        raise _unported.refuse("chemistry=mea_co2_water")
    if chemistry == "dea_co2_water":
        raise _unported.refuse("chemistry=dea_co2_water")
    if chemistry == "mdea_co2_h2s_water":
        raise _unported.refuse("chemistry=mdea_co2_h2s_water")
    if chemistry == "mdea_piperazine_co2_water":
        raise _unported.refuse("chemistry=mdea_piperazine_co2_water")
    raise InvalidInputError("chemistry", f"`{chemistry}` is not a declared electrolyte chemistry")


def validate_moles(components: Sequence[str], moles: Sequence[float]) -> None:
    if len(moles) != len(components):
        raise InvalidInputError(
            "moles",
            f"{len(components)} component(s) and {len(moles)} mole amount(s)",
        )
    for index, amount in enumerate(moles):
        if not math.isfinite(amount) or amount <= 0.0:
            raise InvalidInputError(
                "moles",
                f"amount {index} ({components[index]}) is {amount}; every species "
                "starts positive and finite",
            )


def _build_single(
    context: _Context,
    feed: Sequence[float],
    amounts: Sequence[float],
    iterations: int,
    extra_warnings: Sequence[Warning],
) -> AmineElectrolyteTpFlashResult:
    x = normalise_amounts(amounts)
    state = context.phase_state(x, liquid=True)
    ln_gamma = context.ln_gamma(state.ln_phi)
    diagnostics = context.evaluate_with_ln_gamma(amounts, feed, x, ln_gamma)
    charge = charge_moles(context, amounts)
    element = element_residual(context, amounts, feed)
    if (
        diagnostics.max_reaction_log_residual > REACTION_LOG_RESIDUAL_TOLERANCE
        or abs(charge) > CHARGE_TOLERANCE_MOLES
        or element > ELEMENT_BALANCE_TOLERANCE_MOLES
    ):
        raise PropertyUnavailableError(
            "amine electrolyte",
            "a coupled chemical equilibrium",
            f"reaction residual {diagnostics.max_reaction_log_residual}, "
            f"charge {charge} mol, element residual {element} mol",
        )
    ph = context.activity_ph(x, ln_gamma)
    co2 = component_index(context, "CO2")
    enthalpy = mixture_molar_enthalpy(context, [(sum(amounts), x, state)])
    warnings: list[Warning] = list(context.preflight_warnings)
    warnings.extend(extra_warnings)
    return AmineElectrolyteTpFlashResult(
        phase_count=1,
        phase_type=("aqueous",),
        phase_fractions=(1.0,),
        phase_moles=(tuple(from_si(value, "mol") for value in amounts),),
        phase_composition=(tuple(x),),
        vapour_fraction=0.0,
        molar_enthalpy=from_si(enthalpy, "J/mol"),
        aqueous_ph=ph,
        co2_partial_pressure=from_si(x[co2] * context.pressure, "Pa"),
        max_log_fugacity_residual=0.0,
        max_reaction_log_residual=diagnostics.max_reaction_log_residual,
        max_element_residual=from_si(element, "mol"),
        max_charge_moles=from_si(abs(charge), "mol"),
        iterations=iterations,
        warnings=tuple(warnings),
    )


def _attempt_single(
    context: _Context,
    feed: Sequence[float],
    work: Sequence[float],
) -> AmineElectrolyteTpFlashResult | PhaseSplit:
    amounts, _diagnostics, iterations, solved_warnings = context.solve_certified_from(feed, work)
    x = normalise_amounts(amounts)
    state = context.phase_state(x, liquid=True)
    vapor = screen_vapor(context, x, state.ln_phi)
    if vapor.unstable:
        if vapor.trial_composition is not None:
            overall = normalise_amounts(work)
            split = project_phase_split(context, overall, vapor.trial_composition, x)
            if split is not None:
                return split
        raise PropertyUnavailableError(
            "amine electrolyte",
            "a stable single aqueous phase",
            f"the vapour tangent-plane trial is unstable at distance "
            f"{vapor.minimum_distance} but no gas/aqueous split was found",
        )
    screen_second_liquid(context, x, state.ln_phi, None)
    return _build_single(context, feed, amounts, iterations, solved_warnings)


def _solve_two_phase(
    context: _Context,
    feed: Sequence[float],
    initial_split: PhaseSplit,
) -> AmineElectrolyteTpFlashResult:
    n = len(feed)
    ions = ion_mask(context)
    work = list(feed)
    split = initial_split
    previous_delta = [0.0] * n
    iterations = 0
    while True:
        total = sum(work)
        overall = normalise_amounts(work)
        projected = project_phase_split(context, overall, split.x_gas, split.x_aqueous)
        if projected is None:
            outcome = _attempt_single(context, feed, work)
            if isinstance(outcome, AmineElectrolyteTpFlashResult):
                return outcome
            split = outcome
        else:
            split = projected
        beta = split.beta_gas
        gas_moles = [total * beta * x for x in split.x_gas]
        aqueous_moles = [total * (1.0 - beta) * x for x in split.x_aqueous]
        ln_gamma = context.ln_gamma(split.ln_phi_aqueous)
        diagnostics = context.evaluate_with_ln_gamma(
            aqueous_moles,
            aqueous_moles,
            split.x_aqueous,
            ln_gamma,
        )
        phase_res = phase_log_fugacity_residual(
            split.x_gas,
            split.ln_phi_gas,
            split.x_aqueous,
            split.ln_phi_aqueous,
            ions,
        )
        charge = charge_moles(context, aqueous_moles)
        element = element_residual(context, work, feed)
        gas_ion_max = max(
            (x for ion, x in zip(ions, split.x_gas, strict=True) if ion),
            default=0.0,
        )
        if (
            diagnostics.max_reaction_log_residual <= REACTION_LOG_RESIDUAL_TOLERANCE
            and abs(charge) <= CHARGE_TOLERANCE_MOLES
            and element <= ELEMENT_BALANCE_TOLERANCE_MOLES
            and phase_res <= PHASE_LOG_FUGACITY_TOLERANCE
            and gas_ion_max <= GAS_ION_TOLERANCE
        ):
            gas_state = context.phase_state(split.x_gas, liquid=False)
            aqueous_state = context.phase_state(split.x_aqueous, liquid=True)
            final_phase_res = phase_log_fugacity_residual(
                split.x_gas,
                gas_state.ln_phi,
                split.x_aqueous,
                aqueous_state.ln_phi,
                ions,
            )
            final_ln_gamma = context.ln_gamma(aqueous_state.ln_phi)
            final_diagnostics = context.evaluate_with_ln_gamma(
                aqueous_moles,
                aqueous_moles,
                split.x_aqueous,
                final_ln_gamma,
            )
            total_phase_moles = [
                gas + aqueous for gas, aqueous in zip(gas_moles, aqueous_moles, strict=True)
            ]
            final_element = element_residual(context, total_phase_moles, feed)
            final_charge = charge_moles(context, total_phase_moles)
            screen_second_liquid(
                context,
                split.x_aqueous,
                aqueous_state.ln_phi,
                split.x_gas,
            )
            ph = context.activity_ph(split.x_aqueous, final_ln_gamma)
            co2 = component_index(context, "CO2")
            co2_pressure = split.x_gas[co2] * context.pressure
            enthalpy = mixture_molar_enthalpy(
                context,
                [
                    (total * beta, split.x_gas, gas_state),
                    (total * (1.0 - beta), split.x_aqueous, aqueous_state),
                ],
            )
            return AmineElectrolyteTpFlashResult(
                phase_count=2,
                phase_type=("gas", "aqueous"),
                phase_fractions=(beta, 1.0 - beta),
                phase_moles=(
                    tuple(from_si(value, "mol") for value in gas_moles),
                    tuple(from_si(value, "mol") for value in aqueous_moles),
                ),
                phase_composition=(
                    tuple(split.x_gas),
                    tuple(split.x_aqueous),
                ),
                vapour_fraction=beta,
                molar_enthalpy=from_si(enthalpy, "J/mol"),
                aqueous_ph=ph,
                co2_partial_pressure=from_si(co2_pressure, "Pa"),
                max_log_fugacity_residual=final_phase_res,
                max_reaction_log_residual=final_diagnostics.max_reaction_log_residual,
                max_element_residual=from_si(final_element, "mol"),
                max_charge_moles=from_si(abs(final_charge), "mol"),
                iterations=iterations,
                warnings=tuple(context.preflight_warnings),
            )
        new_aqueous = context.reaction_step(aqueous_moles, ln_gamma)
        delta = [new - old for new, old in zip(new_aqueous, aqueous_moles, strict=True)]
        factor = 1.0
        if iterations % EXTRAPOLATION_PERIOD == EXTRAPOLATION_PERIOD - 1:
            factor = extrapolation_factor(previous_delta, delta)
        for index in range(n):
            if work[index] + factor * delta[index] <= 0.0:
                factor = 1.0
                break
        for index in range(n):
            work[index] += factor * delta[index]
        previous_delta = delta
        iterations += 1
        if iterations >= MAX_COUPLED_ITERATIONS:
            raise SolverNotConvergedError(
                MAX_COUPLED_ITERATIONS,
                diagnostics.max_reaction_log_residual,
                REACTION_LOG_RESIDUAL_TOLERANCE,
            )


def amine_electrolyte_tp_flash(
    chemistry: str,
    components: Sequence[str],
    moles: Sequence[Q],
    T: Q,
    P: Q,
) -> AmineElectrolyteTpFlashResult:
    """The coupled vapour-aqueous flash of the closed MDEA/CO2/water electrolyte slate.

    Args:
        chemistry: the closed electrolyte chemistry; only ``mdea_co2_water`` is carried.
        components: the eight species in any order.
        moles: the overall component amounts, every entry positive and finite.
        T: absolute temperature.
        P: absolute pressure.

    Returns:
        The coupled phase split, phase amounts and compositions, molar enthalpy,
        aqueous activity pH, CO2 partial pressure and convergence residuals.

    Raises:
        InvalidInputError: for another chemistry or slate, a shape disagreement or a
            non-positive amount.
        PropertyUnavailableError: for an unstable phase the screen cannot resolve, a
            second liquid, or an out-of-band pH.
        SolverNotConvergedError: when the coupled loop or a screen does not settle.
        OutOfRangeError: for a non-positive temperature or pressure.
    """
    spec = _spec()
    checks = checks_for(spec)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)
    validate_chemistry(chemistry)
    components = list(components)
    if len(moles) != len(components):
        raise InvalidInputError(
            "moles",
            f"{len(components)} component(s) and {len(moles)} mole amount(s)",
        )
    initial = [_si(spec, "moles", value) for value in moles]
    validate_moles(components, initial)
    context = _Context(components, t_si, p_si)
    total = sum(initial)
    overall = [value / total for value in initial]
    ions = ion_mask(context)
    molecular_sum = sum(value for value, ion in zip(overall, ions, strict=True) if not ion)
    if molecular_sum <= 0.0:
        raise InvalidInputError("moles", "the overall composition has no molecular component")
    gas_seed = [
        0.0 if ion else value / molecular_sum for value, ion in zip(overall, ions, strict=True)
    ]
    split = project_phase_split(context, overall, gas_seed, overall)
    if split is not None:
        return _solve_two_phase(context, initial, split)
    outcome = _attempt_single(context, initial, initial)
    if isinstance(outcome, AmineElectrolyteTpFlashResult):
        return outcome
    return _solve_two_phase(context, initial, outcome)


__all__ = ["amine_electrolyte_tp_flash"]
