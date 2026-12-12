"""``eos.umr_pru_mc_flash`` - the UMR-PRU-MC multiphase flash.

Spec: ``specs/models/eos/umr_pru_mc_flash.toml``. The fluid is
:func:`azoth.eos.components.umr_pru_mc_mixture_of` - PR with the three-parameter
Mathias-Copeman alpha (term 13) and the UMR rule on the ``_umrmc`` tables - or the
record slate the mercury converter publishes, which is the same fluid with its
pseudo-components stated. The flash is
:func:`azoth.eos.reference.tp_multiflash.tp_multiflash`'s, because the mercury test
fluids split gas/oil/aqueous.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.result_gen import UmrPruMcFlashResult
from azoth.core.units import Q, input_records_to_si
from azoth.eos.components import umr_pru_mc_mixture_of, umr_pru_mc_mixture_of_records
from azoth.eos.reference.tp_multiflash import tp_multiflash

MODEL_ID = "eos.umr_pru_mc_flash"


def umr_pru_mc_flash(
    T: Q,
    P: Q,
    z: Sequence[float],
    components: Sequence[str] | None = None,
    component_records: Sequence[Mapping[str, Any]] | None = None,
) -> UmrPruMcFlashResult:
    """The UMR-PRU-MC flash at a temperature and pressure.

    Args:
        components: the substances by name; each needs an ``UNIFACcompUMRPRU`` group
            decomposition and the ``_umrmc`` interaction tables.
        component_records: the fluid as a characterized slate, the converter's output
            shape. Exactly one of ``components`` and ``component_records`` is stated.
        T: absolute temperature.
        P: absolute pressure.
        z: overall mole fractions, checked rather than renormalised.

    Returns:
        The phase split with each phase's composition and fugacity coefficients. The
        phase order is the solver's and is not promised.

    Raises:
        InvalidInputError: both or neither fluid input, an unresolved name or group
            decomposition, a glycol record, or a malformed ``z``.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        SolverNotConvergedError: if the fraction solve's Hessian is singular.
    """
    names = [str(name) for name in components or ()]
    if bool(names) == bool(component_records):
        raise InvalidInputError(
            "components", "state exactly one of `components` and `component_records`"
        )
    if names:
        mixture, _ = umr_pru_mc_mixture_of(names)
    else:
        spec = _models_gen.model(MODEL_ID)
        records: list[dict[str, Any]] = input_records_to_si(
            spec, "component_records", list(component_records or ())
        )
        mixture = umr_pru_mc_mixture_of_records(records)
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
