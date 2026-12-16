"""The term-19 UMR-PRU-MC multiphase flash, the pure-Python reference."""

from __future__ import annotations

from collections.abc import Sequence

from azoth.core.result_gen import UmrPruMcNewFlashResult
from azoth.core.units import Q
from azoth.eos.components import umr_pru_mc_new_mixture_of
from azoth.eos.reference.tp_multiflash import tp_multiflash

MODEL_ID = "eos.umr_pru_mc_new_flash"


def umr_pru_mc_new_flash(
    components: list[str],
    T: Q,
    P: Q,
    z: Sequence[float],
) -> UmrPruMcNewFlashResult:
    """Flash the term-19 UMR-PRU-MC fluid at fixed temperature and pressure."""
    names = [str(name) for name in components]
    mixture, _ = umr_pru_mc_new_mixture_of(names)
    result = tp_multiflash(mixture, T, P, list(z))
    return UmrPruMcNewFlashResult(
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


__all__ = ["umr_pru_mc_new_flash"]
