"""``eos.silica_dissolution_constant`` - the PHREEQC dissolution constant of a silica
polymorph at 1 atm.

Spec: ``specs/models/eos/silica_dissolution_constant.toml``. A *direct* model: one
expression or one Van't Hoff conversion, so no algorithm block.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SilicaDissolutionConstantResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "eos.silica_dissolution_constant"

#: The tabulated 25 C log K and dissolution enthalpy, in kcal/mol, of the two minerals
#: the class converts with Van't Hoff. Amorphous silica is not here: its analytical
#: expression takes precedence over the tabulated pair.
_MINERALS: dict[str, tuple[float, float]] = {
    "chalcedony": (-3.55, 4.720),
    "quartz": (-3.98, 5.990),
}

#: The reference temperature of the Pitzer database's tabulated equilibria, K.
_REFERENCE_TEMPERATURE_K = 298.15

#: The PHREEQC gas constant used for the Van't Hoff conversion, J/(mol K).
_PHREEQC_GAS_CONSTANT = 8.3147


def _van_t_hoff(pair: tuple[float, float], temperature_k: float) -> float:
    """``logK0 + 4184 dH/(ln 10 * 8.3147) (1/298.15 - 1/T)``, ``dH`` in kcal/mol."""
    log_k0, enthalpy_kcal = pair
    enthalpy_j_per_mol = 4184.0 * enthalpy_kcal
    return log_k0 + enthalpy_j_per_mol / (math.log(10.0) * _PHREEQC_GAS_CONSTANT) * (
        1.0 / _REFERENCE_TEMPERATURE_K - 1.0 / temperature_k
    )


def silica_dissolution_constant(
    mineral: str,
    temperature: Q,
) -> SilicaDissolutionConstantResult:
    """The decimal logarithm of a silica polymorph's dissolution constant at 1 atm.

    ``"amorphous"`` is PHREEQC 3.7.3's analytical ``20.42 + 0.003107 T - 1492/T -
    7.68 log10 T``; ``"chalcedony"`` and ``"quartz"`` convert their 25 C pair with
    ``logK0 + 4184 dH/(ln 10 * 8.3147) (1/298.15 - 1/T)``. The band is the class's:
    298.15 to 373.15 K inclusive.

    Raises:
        OutOfRangeError: outside the temperature band.
        InvalidInputError: for a mineral that is not one of the three.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t = input_to_si(spec, "temperature", temperature)
    apply_checks(checks_for(spec).on_input, {"temperature": t}.get, warnings)

    if mineral == "amorphous":
        log10_dissolution_constant = 20.42 + 0.003107 * t - 1492.0 / t - 7.68 * math.log10(t)
    elif mineral in _MINERALS:
        log10_dissolution_constant = _van_t_hoff(_MINERALS[mineral], t)
    else:
        raise InvalidInputError(
            "mineral",
            f"{mineral!r} is not a silica polymorph; expected `amorphous`, "
            "`chalcedony` or `quartz`",
        )

    return SilicaDissolutionConstantResult(
        log10_dissolution_constant=log10_dissolution_constant,
        warnings=tuple(warnings),
    )
