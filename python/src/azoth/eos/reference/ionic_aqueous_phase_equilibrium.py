"""``eos.ionic_aqueous_phase_equilibrium`` - the general water-rich ionic dual-root search.

Spec: ``specs/models/eos/ionic_aqueous_phase_equilibrium.toml``. NeqSim's package-private
``IonicAqueousPhaseEquilibrium``, which calls ``CO2BrinePhaseEquilibrium.run(true)``: the
same aqueous reference, tangent-plane trials and ion-confined split as
``eos.co2_brine_phase_equilibrium``, with a general applicability predicate, every positive
molecular solute as a seed, and no CO2-rich-phase acceptance check.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.result import IonicAqueousPhaseEquilibriumResult
from azoth.core.units import Q
from azoth.eos.reference.co2_brine_phase_equilibrium import _solve

MODEL_ID = "eos.ionic_aqueous_phase_equilibrium"


def ionic_aqueous_phase_equilibrium(
    components: Sequence[str],
    T: Q,
    P: Q,
    moles: Sequence[Q],
) -> IonicAqueousPhaseEquilibriumResult:
    """The dual-cubic-root phase selection for a non-reactive water-rich ionic feed.

    Args:
        components: the feed's substances, by name: water, one or more ions and at least
            one molecular solute.
        T: absolute temperature.
        P: absolute pressure.
        moles: the feed's mole numbers.

    Returns:
        The phase count, each phase's root, fraction and composition, and the least trial
        distance over every root and seed.

    Raises:
        InvalidInputError: if ``moles`` is not one entry per component or is not a feed, or
            the feed is outside the general water-rich ionic scope.
        PropertyUnavailableError: if a name is not in the databank.
        SolverNotConvergedError: if a trial or a split does not converge, or the answer fails
            its acceptance checks.

    See :func:`azoth.eos.ionic_aqueous_phase_equilibrium`.
    """
    spec = _models_gen.model(MODEL_ID)
    solved = _solve(spec, components, T, P, moles, general_ionic_scope=True)
    return IonicAqueousPhaseEquilibriumResult(
        phase_count=solved.phase_count,
        accepted_root=solved.accepted_root,
        phase_fractions=solved.phase_fractions,
        x=solved.x,
        ln_phi=solved.ln_phi,
        minimum_trial_distance=solved.minimum_trial_distance,
        iterations=solved.iterations,
        max_material_balance_residual=solved.max_material_balance_residual,
        max_log_fugacity_residual=solved.max_log_fugacity_residual,
        warnings=solved.warnings,
    )


__all__ = ["ionic_aqueous_phase_equilibrium"]
