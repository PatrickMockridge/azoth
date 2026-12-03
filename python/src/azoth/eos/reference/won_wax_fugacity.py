"""``eos.won_wax_fugacity`` - the Won wax solid-solution coefficients.

Spec: ``specs/models/eos/won_wax_fugacity.toml``. Oracle:
``validation/neqsim/captures/wax_row_probe.tsv``.

Mirrors ``crates/azoth-eos/src/won_wax_fugacity.rs`` line for line.

NeqSim's ``ComponentWonWax.fugcoef2``: the shared solid coefficient with the Won
solubility-parameter activity coefficient in its logarithmic term. The activity coefficient is
the whole of the difference between this model's coefficient and Pedersen's.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import WonWaxFugacityResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference.wax_model import model_coefficients

MODEL_ID = "eos.won_wax_fugacity"


def won_wax_fugacity(
    components: list[str],
    x: Sequence[float],
    T: Q,
    P: Q,
    eos: str = "srk",
) -> WonWaxFugacityResult:
    """The Won model's solid fugacity coefficients at a wax phase state.

    Args:
        components: the wax phase's substances, by name.
        x: the wax phase's mole fractions, normalised over the wax formers internally.
        T: absolute temperature.
        P: absolute pressure.
        eos: the host fluid's cubic, which is also the one the reference liquid is built from.

    Returns:
        Each component's solid fugacity coefficient and activity coefficient; a non-former
        takes ``1e30`` and one.

    Raises:
        InvalidInputError: if ``x`` is not a former composition, a former carries no molar
            mass or fusion data, a correlation is not finite, or the cubic is not PR or SRK.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    mixture, _ = databank.mixture_of(components, eos=eos)
    coefficients, activity = model_coefficients(mixture, t_si, p_si, x, "won")
    return WonWaxFugacityResult(
        fugacity_coefficient=tuple(coefficients),
        activity_coefficient=tuple(activity),
        warnings=tuple(warnings),
    )


__all__ = ["won_wax_fugacity"]
