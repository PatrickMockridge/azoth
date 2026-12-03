"""``eos.wax_appearance_temperature`` - the WAT from a bracket of independent flashes.

Spec: ``specs/models/eos/wax_appearance_temperature.toml``. Oracle:
``validation/neqsim/captures/wax_row_probe.tsv``.

Mirrors ``crates/azoth-eos/src/wax_appearance_temperature.rs`` line for line.

NeqSim's ``WATcalc``: the onset is the transition through a wax mass fraction of ``1e-8``,
found by a ten-kelvin walk from the feed's temperature and bisected to ``1e-4`` K. The
returned temperature is the warm endpoint of the final bracket, where the wax is absent.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import WaxAppearanceTemperatureResult
from azoth.core.units import Q, input_to_si, quantity
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference.tp_multiflash_wax import tp_multiflash_wax
from azoth.eos.reference.wax_model import parse as parse_wax_model
from azoth.eos.reference.wax_model import wax_mass_fraction

MODEL_ID = "eos.wax_appearance_temperature"

#: The numerical wax appearance threshold, mass fraction of the whole fluid.
WAX_MASS_TOLERANCE = 1.0e-8
#: The final bracket's maximum width, in K.
TEMPERATURE_TOLERANCE = 1.0e-4
#: The search bounds and step, the class's own numerical guards.
MIN_TEMPERATURE = 100.0
MAX_TEMPERATURE = 1000.0
SEARCH_STEP = 10.0
#: The cap on all trial flashes, endpoint verification included.
MAX_FLASHES = 120


def wax_appearance_temperature(
    components: list[str],
    z: Sequence[float],
    T_start: Q,
    P: Q,
    eos: str = "srk",
    wax_model: str = "pedersen",
) -> WaxAppearanceTemperatureResult:
    """The wax appearance temperature of a feed at a pressure.

    Args:
        components: the substances, by name; at least one must be a wax former.
        z: the feed's overall mole fractions.
        T_start: the feed's temperature, the bracket walk's start.
        P: absolute pressure.
        eos: the cubic the fluid runs, which is also the reference liquid's.
        wax_model: one of the four model names; absent is ``pedersen``.

    Returns:
        The warm endpoint of the final bracket, both endpoints and the flash count.

    Raises:
        InvalidInputError: if ``z`` is not a composition, no nonzero former is present,
            ``wax_model`` is unknown, or no reproducible bracket exists in 100-1000 K.
        OutOfRangeError: if ``T_start`` is outside 100-1000 K or ``P`` is not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T_start", T_start)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T_start": t_si, "P": p_si}.get, warnings)

    mixture, _ = databank.mixture_of(components, eos=eos)
    if len(z) != len(mixture.components):
        raise InvalidInputError(
            "z",
            f"a feed for {len(mixture.components)} components has {len(z)} entries",
        )
    if not any(
        component.wax_former and float(fraction) > 0.0
        for component, fraction in zip(mixture.components, z, strict=True)
    ):
        raise InvalidInputError(
            "components", "calcWAT requires at least one nonzero wax-forming component"
        )
    model = parse_wax_model(wax_model)

    evaluations = 0

    def has_wax(temperature: float) -> bool:
        nonlocal evaluations
        evaluations += 1
        if evaluations > MAX_FLASHES:
            raise InvalidInputError(
                "T_start", f"the wax appearance search exceeded {MAX_FLASHES} flashes"
            )
        result = tp_multiflash_wax(components, quantity(temperature, "K"), P, list(z), eos, model)
        return wax_mass_fraction(mixture, result) > WAX_MASS_TOLERANCE

    temperature = t_si
    lower = math.nan
    upper = math.nan
    present = has_wax(temperature)
    if present:
        lower = temperature
        wax = True
        while wax and temperature < MAX_TEMPERATURE:
            temperature = min(temperature + SEARCH_STEP, MAX_TEMPERATURE)
            wax = has_wax(temperature)
            if wax:
                lower = temperature
            else:
                upper = temperature
    else:
        upper = temperature
        wax = False
        while not wax and temperature > MIN_TEMPERATURE:
            temperature = max(temperature - SEARCH_STEP, MIN_TEMPERATURE)
            wax = has_wax(temperature)
            if wax:
                lower = temperature
            else:
                upper = temperature
    if not (math.isfinite(lower) and math.isfinite(upper)):
        raise InvalidInputError(
            "T_start", "no wax appearance bracket in the 100-1000 K search range"
        )
    while upper - lower > TEMPERATURE_TOLERANCE:
        middle = 0.5 * (lower + upper)
        if has_wax(middle):
            lower = middle
        else:
            upper = middle
    if not has_wax(lower) or has_wax(upper):
        raise InvalidInputError("T_start", "the wax appearance endpoints were not reproducible")

    return WaxAppearanceTemperatureResult(
        wax_temperature=quantity(upper, "K"),
        bracket_lower=quantity(lower, "K"),
        bracket_upper=quantity(upper, "K"),
        flash_evaluations=int(evaluations),
        warnings=tuple(warnings),
    )


__all__ = ["wax_appearance_temperature"]
