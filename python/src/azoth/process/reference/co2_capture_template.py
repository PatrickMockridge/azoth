"""``process.co2_capture_template`` - NeqSim's ``CO2CaptureTemplate`` screening surface.

Spec: ``specs/models/process/co2_capture_template.toml``. The Python twin of
``crates/azoth-process/src/models/co2_capture_template.rs``: the four-row amine table,
parsing, applicability, circulation estimate, specific reboiler duty and amine loss.
"""

from __future__ import annotations

from math import isfinite
from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Co2CaptureTemplateResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.process.reference._amine_treating import require_finite

MODEL_ID = "process.co2_capture_template"

DEFAULT_LEAN_LOADING = 0.20
DEFAULT_CO2_FRACTION = 0.15
RICH_LOADING_FRACTION = 0.9
MEA_MOLECULAR_WEIGHT = 61.0
DEA_MOLECULAR_WEIGHT = 105.0
MDEA_MOLECULAR_WEIGHT = 119.0
CO2_MOLECULAR_WEIGHT = 44.0
LOADING_FLOOR = 0.1
CUBIC_METERS_PER_MMSCF = 28316.846592
J_PER_GJ_PER_TONNE = 1_000_000.0
SECONDS_PER_HOUR = 3600.0
KELVIN_OFFSET = 273.15

_ROWS = {
    "MEA": ("MEA", 0.30, 118.0, 0.45, 3.8, MEA_MOLECULAR_WEIGHT, 1.8),
    "DEA": ("DEA", 0.35, 115.0, 0.50, 3.2, DEA_MOLECULAR_WEIGHT, 1.5),
    "MDEA": ("MDEA", 0.45, 120.0, 0.55, 2.8, MDEA_MOLECULAR_WEIGHT, 1.3),
    "MDEA+PZ": ("MDEA+PZ", 0.40, 118.0, 0.60, 2.5, MDEA_MOLECULAR_WEIGHT, 1.3),
}


def _spec() -> dict[str, Any]:
    from azoth._models_gen import model

    return model(MODEL_ID)


def _row(amine_type: str | None) -> tuple[str, float, float, float, float, float, float]:
    upper = ("MDEA" if amine_type is None else amine_type).strip().upper()
    return _ROWS.get(upper, _ROWS["MDEA"])


def _is_co2_name(name: str) -> bool:
    lower = name.lower()
    return lower == "co2" or "carbon dioxide" in lower


def _optional_float(name: str, value: float | None) -> float | None:
    if value is None:
        return None
    number = float(value)
    require_finite(name, number)
    return number


def co2_capture_template(
    amine_type: str | None = None,
    feed_components: list[str] | None = None,
    feed_z: list[float] | None = None,
    gas_flow_rate: Q | None = None,
    amine_mass_fraction: float | None = None,
    co2_removal_target: float | None = None,
    rich_loading: float | None = None,
    lean_loading: float | None = None,
) -> Co2CaptureTemplateResult:
    """Run the CO2 capture template's solvent screening estimates.

    Raises:
        InvalidInputError: for a partial group, mismatched component and composition
            lengths, or a non-finite input.
        OutOfRangeError: from the declared input ranges.
    """
    spec = _spec()
    checks = checks_for(spec)
    warnings: list[Warning] = []

    flow_in = None if gas_flow_rate is None else input_to_si(spec, "gas_flow_rate", gas_flow_rate)
    concentration_in = _optional_float("amine_mass_fraction", amine_mass_fraction)
    target_in = _optional_float("co2_removal_target", co2_removal_target)
    rich_in = _optional_float("rich_loading", rich_loading)
    lean_in = _optional_float("lean_loading", lean_loading)

    apply_checks(
        checks.on_input,
        {"amine_mass_fraction": concentration_in}.get,
        warnings,
    )

    for name, value in [
        ("gas_flow_rate", flow_in),
        ("amine_mass_fraction", concentration_in),
        ("co2_removal_target", target_in),
        ("rich_loading", rich_in),
        ("lean_loading", lean_in),
    ]:
        if value is not None:
            require_finite(name, value)

    name, typical, reboiler_c, max_rich, base_duty, amine_mw, loss_kg_per_mmscf = _row(amine_type)

    feed_present = bool(feed_components) or feed_z is not None
    co2_fraction: float | None
    is_applicable: bool
    if feed_present:
        if not feed_components:
            raise InvalidInputError("feed_components", "a feed needs its component list")
        if feed_z is None:
            raise InvalidInputError("feed_z", "a feed needs its composition vector")
        if len(feed_z) != len(feed_components):
            raise InvalidInputError(
                "feed_z",
                f"the composition has {len(feed_z)} entries against "
                f"{len(feed_components)} components",
            )
        total = 0.0
        for index, value in enumerate(feed_z):
            require_finite(f"feed_z[{index}]", value)
            if value < 0.0:
                raise InvalidInputError(f"feed_z[{index}]", "a mole fraction is not negative")
            total += value
        if total <= 0.0 or not isfinite(total):
            raise InvalidInputError("feed_z", "the composition sums to no positive finite amount")
        co2_index = next(
            (i for i, component in enumerate(feed_components) if _is_co2_name(component)),
            None,
        )
        if co2_index is None:
            co2_fraction, is_applicable = DEFAULT_CO2_FRACTION, False
        else:
            co2_fraction, is_applicable = float(feed_z[co2_index]), True
    else:
        co2_fraction, is_applicable = None, False

    circulation_any = flow_in is not None or concentration_in is not None or target_in is not None
    circulation: Q | None = None
    if circulation_any:
        if flow_in is None:
            raise InvalidInputError("gas_flow_rate", "the circulation group needs its gas flow")
        if concentration_in is None:
            raise InvalidInputError(
                "amine_mass_fraction", "the circulation group needs the amine mass fraction"
            )
        if target_in is None:
            raise InvalidInputError(
                "co2_removal_target", "the circulation group needs the CO2 removal target"
            )
        if co2_fraction is None:
            raise InvalidInputError(
                "feed_components", "the circulation group needs the feed components and z"
            )
        if concentration_in <= 0.0:
            raise InvalidInputError(
                "amine_mass_fraction", "the class divides by the amine mass fraction unguarded"
            )
        gas_flow_kg_per_hr = flow_in * SECONDS_PER_HOUR
        rich_target = RICH_LOADING_FRACTION * max_rich
        delta_loading = rich_target - DEFAULT_LEAN_LOADING
        mol_amine_per_mol_co2 = 1.0 / delta_loading
        co2_removed = gas_flow_kg_per_hr * co2_fraction * target_in
        mol_co2 = co2_removed / CO2_MOLECULAR_WEIGHT
        mol_amine = mol_co2 * mol_amine_per_mol_co2
        pure_amine_rate = mol_amine * amine_mw
        circulation = from_si(pure_amine_rate / concentration_in / SECONDS_PER_HOUR, "kg/s")

    duty_any = rich_in is not None or lean_in is not None
    specific_duty: Q | None = None
    if duty_any:
        if rich_in is None:
            raise InvalidInputError("rich_loading", "the duty pair needs its rich loading")
        if lean_in is None:
            raise InvalidInputError("lean_loading", "the duty pair needs its lean loading")
        delta_loading = rich_in - lean_in
        normal_delta = max_rich - DEFAULT_LEAN_LOADING
        loading_factor = normal_delta / max(delta_loading, LOADING_FLOOR)
        class_duty = base_duty * loading_factor
        specific_duty = from_si(class_duty * J_PER_GJ_PER_TONNE, "J/kg")

    return Co2CaptureTemplateResult(
        amine_name=name,
        typical_concentration=typical,
        reboiler_temperature=from_si(reboiler_c + KELVIN_OFFSET, "K"),
        max_rich_loading=max_rich,
        amine_loss=from_si(loss_kg_per_mmscf / CUBIC_METERS_PER_MMSCF, "kg/m**3"),
        is_applicable=is_applicable,
        co2_fraction=co2_fraction,
        amine_circulation_rate=circulation,
        specific_reboiler_duty=specific_duty,
        warnings=tuple(warnings),
    )
