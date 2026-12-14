"""``eos.amine_buffered_ph`` - NeqSim's ``AmineBufferedPH.calculate``.

Spec: ``specs/models/eos/amine_buffered_ph.toml``. The Python twin of
``crates/azoth-eos/src/amine_buffered_ph.rs``: the BufferAmine pKa correlations, the
water neutral-pH correlation, the Henderson-Hasselbalch free-base fraction and the
buffered-pH temperature correction.
"""

from __future__ import annotations

import math
from typing import NamedTuple

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AlkalineMarginVerdict, AmineBufferedPhResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning, WarningCode

MODEL_ID = "eos.amine_buffered_ph"

LN10 = 2.302585092994046
CORRELATION_LIMIT_TEMPERATURE_K = 423.15
GLYCOL_WARNING_FRACTION = 0.05
ROBUST_MARGIN = 2.0
ADEQUATE_MARGIN = 1.5
MARGINAL_MARGIN = 1.0

_IDEAL_SOLUTION = (
    "Ideal-solution buffer shift: activity coefficients are not included, so this is a "
    "screening estimate; a rigorous electrolyte flash on the same reaction data gives a "
    "smaller shift at high temperature and the true value is bracketed between the two"
)


class _State(NamedTuple):
    pka_at_measurement: float
    pka_at_operating: float
    ph_shift: float
    operating_ph: float
    neutral_ph_at_measurement: float
    neutral_ph_at_operating: float
    margin_at_measurement: float
    margin_at_operating: float


def _parse_amine(amine: str | None) -> str:
    if amine is None or amine == "dea":
        return "dea"
    if amine == "mdea":
        return "mdea"
    raise InvalidInputError("amine", f"{amine} is not one of dea or mdea")


def _pka(amine: str, temperature_k: float) -> float:
    if amine == "dea":
        k1, k2, k3, k4, offset = -13.34, -4218.7, 0.0, 0.009872, 1.7444
    else:
        k1, k2, k3, k4, offset = -50.77, -4044.8, 7.848, 0.0, 0.0
    ln_k = k1 + k2 / temperature_k + k3 * math.log(temperature_k) + k4 * temperature_k
    return -ln_k / LN10 - offset


def _neutral_ph(temperature_k: float) -> float:
    return (4470.99 / temperature_k - 6.0875 + 0.01706 * temperature_k) / 2.0


def _free_base_fraction(ph: float, pka: float) -> float:
    return 1.0 / (1.0 + math.pow(10.0, pka - ph))


def _classify(margin: float) -> AlkalineMarginVerdict:
    if margin >= ROBUST_MARGIN:
        return AlkalineMarginVerdict.ROBUST
    if margin >= ADEQUATE_MARGIN:
        return AlkalineMarginVerdict.ADEQUATE
    if margin >= MARGINAL_MARGIN:
        return AlkalineMarginVerdict.MARGINAL
    return AlkalineMarginVerdict.INSUFFICIENT


def _buffered_state(
    amine: str,
    measured_ph: float,
    measurement_temperature_k: float,
    operating_temperature_k: float,
) -> _State:
    pka_at_measurement = _pka(amine, measurement_temperature_k)
    pka_at_operating = _pka(amine, operating_temperature_k)
    ph_shift = pka_at_operating - pka_at_measurement
    operating_ph = measured_ph + ph_shift
    neutral_at_measurement = _neutral_ph(measurement_temperature_k)
    neutral_at_operating = _neutral_ph(operating_temperature_k)
    return _State(
        pka_at_measurement=pka_at_measurement,
        pka_at_operating=pka_at_operating,
        ph_shift=ph_shift,
        operating_ph=operating_ph,
        neutral_ph_at_measurement=neutral_at_measurement,
        neutral_ph_at_operating=neutral_at_operating,
        margin_at_measurement=measured_ph - neutral_at_measurement,
        margin_at_operating=operating_ph - neutral_at_operating,
    )


def _ideal_solution_warning() -> Warning:
    return Warning(code=WarningCode.OUT_OF_VALID_RANGE, message=_IDEAL_SOLUTION, field=None)


def amine_buffered_ph(
    measured_ph: float,
    measurement_temperature: Q,
    operating_temperature: Q,
    amine: str | None = None,
    glycol_mass_fraction: float | None = None,
) -> AmineBufferedPhResult:
    """The buffered-pH temperature correction and screening verdict.

    Raises:
        InvalidInputError: on an unknown amine.
        OutOfRangeError: from the declared input ranges.
    """
    spec = _models_gen.model(MODEL_ID)
    kind = _parse_amine(amine)
    warnings: list[Warning] = []
    measurement_temperature_si = input_to_si(
        spec, "measurement_temperature", measurement_temperature
    )
    operating_temperature_si = input_to_si(spec, "operating_temperature", operating_temperature)
    values = {
        "measured_ph": measured_ph,
        "measurement_temperature": measurement_temperature_si,
        "operating_temperature": operating_temperature_si,
        "glycol_mass_fraction": glycol_mass_fraction,
    }
    apply_checks(checks_for(spec).on_input, values.get, warnings)

    state = _buffered_state(
        kind,
        float(measured_ph),
        measurement_temperature_si,
        operating_temperature_si,
    )
    warnings.append(_ideal_solution_warning())
    return AmineBufferedPhResult(
        pka_at_measurement=state.pka_at_measurement,
        pka_at_operating=state.pka_at_operating,
        ph_shift=state.ph_shift,
        operating_ph=state.operating_ph,
        neutral_ph_at_measurement=state.neutral_ph_at_measurement,
        neutral_ph_at_operating=state.neutral_ph_at_operating,
        margin_at_measurement=state.margin_at_measurement,
        margin_at_operating=state.margin_at_operating,
        margin_loss=state.margin_at_measurement - state.margin_at_operating,
        verdict=_classify(state.margin_at_operating),
        warnings=tuple(warnings),
    )
