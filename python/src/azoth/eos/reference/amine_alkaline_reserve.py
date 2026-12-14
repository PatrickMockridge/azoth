"""``eos.amine_alkaline_reserve`` - NeqSim's ``AmineBufferedPH.calculateAlkalineReserve``.

Spec: ``specs/models/eos/amine_alkaline_reserve.toml``. The Python twin of
``crates/azoth-eos/src/amine_alkaline_reserve.rs``: the fixed 60-step zero-margin
bisection and the spent fraction, remaining capacity and derived inventory.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineAlkalineReserveResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning, WarningCode
from azoth.eos.reference.amine_buffered_ph import (
    _buffered_state,
    _free_base_fraction,
    _ideal_solution_warning,
    _parse_amine,
)

MODEL_ID = "eos.amine_alkaline_reserve"

BISECTION_LOWER_PH = 0.0
BISECTION_UPPER_PH = 14.0
BISECTION_STEPS = 60

_NEGATIVE_MARGIN_NOTE = (
    "The fluid is already below neutrality at the operating temperature, so the usable "
    "reserve is exhausted and the remaining capacity is reported as negative or zero"
)
_ACID_LOAD_CAVEAT = (
    "The measured acid load is taken as the dominant titrant and the amine as the only "
    "buffer; dissolved CO2 and the corrosion reaction also protonate the amine, which "
    "would make the true amine inventory larger and the remaining capacity in mg/L "
    "larger, so the spent fraction is the more robust of the two numbers"
)
_RESERVE_IDEAL_NOTE = (
    "Ideal solution: activity coefficients are not included, and the acids are treated "
    "as fully dissociated monoprotic acids"
)


def amine_alkaline_reserve(
    measured_ph: float,
    measurement_temperature: Q,
    operating_temperature: Q,
    amine: str | None = None,
    glycol_mass_fraction: float | None = None,
    acid_load: Q | None = None,
    acid_molar_mass: Q | None = None,
) -> AmineAlkalineReserveResult:
    """The alkaline reserve of an amine-buffered aqueous fluid.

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
    acid_load_si = None if acid_load is None else input_to_si(spec, "acid_load", acid_load)
    acid_molar_mass_si = (
        None if acid_molar_mass is None else input_to_si(spec, "acid_molar_mass", acid_molar_mass)
    )
    values = {
        "measured_ph": measured_ph,
        "measurement_temperature": measurement_temperature_si,
        "operating_temperature": operating_temperature_si,
        "glycol_mass_fraction": glycol_mass_fraction,
        "acid_load": acid_load_si,
        "acid_molar_mass": acid_molar_mass_si,
    }
    apply_checks(checks_for(spec).on_input, values.get, warnings)

    state = _buffered_state(
        kind,
        float(measured_ph),
        measurement_temperature_si,
        operating_temperature_si,
    )

    def margin_at(ph: float) -> float:
        operating_ph = ph + state.ph_shift
        return operating_ph - state.neutral_ph_at_operating

    low = BISECTION_LOWER_PH
    high = BISECTION_UPPER_PH
    for _ in range(BISECTION_STEPS):
        mid = 0.5 * (low + high)
        if margin_at(mid) < 0.0:
            low = mid
        else:
            high = mid
    measured_ph_at_zero_margin = 0.5 * (low + high)

    pka_at_measurement = state.pka_at_measurement
    f_as_found = _free_base_fraction(float(measured_ph), pka_at_measurement)
    f_at_zero = _free_base_fraction(measured_ph_at_zero_margin, pka_at_measurement)

    spent = (1.0 - f_as_found) / (1.0 - f_at_zero) if 1.0 - f_at_zero > 0.0 else None
    remaining_fraction = None if spent is None else 1.0 - spent

    remaining_acid_capacity = None
    remaining_acid_capacity_molar = None
    derived_amine_inventory = None
    if acid_load_si is not None and 1.0 - f_as_found > 0.0:
        ratio = (f_as_found - f_at_zero) / (1.0 - f_as_found)
        remaining_acid_capacity = from_si(ratio * acid_load_si, "kg/m**3")
        if acid_molar_mass_si is not None:
            acid_mol_per_m3 = acid_load_si / acid_molar_mass_si
            inventory = acid_mol_per_m3 / (1.0 - f_as_found)
            derived_amine_inventory = from_si(inventory, "mol/m**3")
            remaining_acid_capacity_molar = from_si(
                (f_as_found - f_at_zero) * inventory, "mol/m**3"
            )

    if state.margin_at_operating < 0.0:
        warnings.append(
            Warning(
                code=WarningCode.OUT_OF_VALID_RANGE,
                message=_NEGATIVE_MARGIN_NOTE,
                field=None,
            )
        )
    warnings.append(
        Warning(code=WarningCode.OUT_OF_VALID_RANGE, message=_ACID_LOAD_CAVEAT, field=None)
    )
    warnings.append(
        Warning(code=WarningCode.OUT_OF_VALID_RANGE, message=_RESERVE_IDEAL_NOTE, field=None)
    )
    warnings.append(_ideal_solution_warning())

    return AmineAlkalineReserveResult(
        pka_at_measurement=pka_at_measurement,
        measured_ph_at_zero_margin=measured_ph_at_zero_margin,
        free_base_fraction_as_found=f_as_found,
        free_base_fraction_at_zero_margin=f_at_zero,
        reserve_spent_fraction=spent,
        reserve_remaining_fraction=remaining_fraction,
        remaining_acid_capacity=remaining_acid_capacity,
        remaining_acid_capacity_molar=remaining_acid_capacity_molar,
        derived_amine_inventory=derived_amine_inventory,
        warnings=tuple(warnings),
    )
