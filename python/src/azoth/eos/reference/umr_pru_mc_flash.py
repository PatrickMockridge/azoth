"""``eos.umr_pru_mc_flash`` - the UMR-PRU-MC multiphase flash.

Spec: ``specs/models/eos/umr_pru_mc_flash.toml``. The fluid is
:func:`azoth.eos.components.umr_pru_mc_mixture_of` - PR with the three-parameter
Mathias-Copeman alpha (term 13) and the UMR rule on the ``_umrmc`` tables. The flash is
:func:`azoth.eos.reference.tp_multiflash.tp_multiflash`'s, because the mercury test
fluids split gas/oil/aqueous.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result_gen import UmrPruMcFlashResult
from azoth.core.units import Q
from azoth.eos.components import umr_pru_mc_mixture_of
from azoth.eos.reference.tp_multiflash import tp_multiflash


def umr_pru_mc_flash(
    components: Sequence[str],
    T: Q,
    P: Q,
    z: Sequence[float],
) -> UmrPruMcFlashResult:
    """The UMR-PRU-MC flash at a temperature and pressure.

    Args:
        components: the substances by name; each needs an ``UNIFACcompUMRPRU`` group
            decomposition and the ``_umrmc`` interaction tables.
        T: absolute temperature.
        P: absolute pressure.
        z: overall mole fractions, checked rather than renormalised.

    Returns:
        The phase split with each phase's composition and fugacity coefficients. The
        phase order is the solver's and is not promised.

    Raises:
        InvalidInputError: a name is unresolved or has no UMR-PRU groups, or ``z`` is
            malformed.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        SolverNotConvergedError: if the fraction solve's Hessian is singular.
    """
    mixture, _ = umr_pru_mc_mixture_of([str(name) for name in components])
    result = tp_multiflash(mixture, T, P, list(z))
    return UmrPruMcFlashResult(
        phase_count=result.phase_count,
        phase_fractions=tuple(result.phase_fractions),
        x=tuple(tuple(row) for row in result.x),
        z_factor=tuple(result.z_factor),
        ln_phi=tuple(tuple(row) for row in result.ln_phi),
        seeded=result.seeded,
        tm=tuple(result.tm),
        iterations=result.iterations,
        residual=result.residual,
        min_t_over_tc=result.min_t_over_tc,
        warnings=tuple(result.warnings),
    )
