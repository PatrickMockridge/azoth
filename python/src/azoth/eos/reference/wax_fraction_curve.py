"""``eos.wax_fraction_curve`` - the wax mass fraction swept over a temperature grid.

Spec: ``specs/models/eos/wax_fraction_curve.toml``. Oracle:
``validation/neqsim/captures/wax_row_probe.tsv``.

Mirrors ``crates/azoth-eos/src/wax_fraction_curve.rs`` line for line.

NeqSim's ``WaxCurveCalculator``: one independent ``TPmultiflashWAX`` per grid point, walked
from the warmest to the coldest. A point the flash refuses is **missing, not zero**; the grid
appearance temperature is the linear ``1e-8`` crossing between two successful adjacent
points, and the monotonicity pass is a running maximum that resets at a missing point.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import WaxCurvePoint, WaxFractionCurveResult
from azoth.core.units import Q, input_to_si, quantity
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference.tp_multiflash_wax import tp_multiflash_wax
from azoth.eos.reference.wax_model import parse as parse_wax_model
from azoth.eos.reference.wax_model import wax_mass_fraction

MODEL_ID = "eos.wax_fraction_curve"

#: The numerical wax threshold, mass fraction of the whole fluid.
WAX_MASS_TOLERANCE = 1.0e-8
#: The class's steps: the smallest grid step, in K, and the largest point count.
MIN_STEP = 0.1
MAX_INTERVALS = 10_000.0


def wax_fraction_curve(
    components: list[str],
    z: Sequence[float],
    P: Q,
    temperature_start: Q,
    temperature_end: Q,
    temperature_step: Q,
    monotonicity: bool = True,
    eos: str = "srk",
    wax_model: str = "pedersen",
) -> WaxFractionCurveResult:
    """The wax fraction against temperature at a pressure.

    Args:
        components: the substances, by name.
        z: the feed's overall mole fractions.
        P: absolute pressure, held fixed.
        temperature_start: the grid's cold end.
        temperature_end: the grid's warm end, where the sweep starts.
        temperature_step: the grid step, clamped to at least ``0.1`` K.
        monotonicity: whether the running-maximum pass is applied; default true.
        eos: the cubic the fluid runs, which is also the reference liquid's.
        wax_model: one of the four model names; absent is ``pedersen``.

    Returns:
        The grid's points, the interpolated appearance temperature and the counts.

    Raises:
        InvalidInputError: if the grid's bounds or step are not usable, it exceeds 10,001
            points, ``z`` is not a composition, or ``wax_model`` is unknown.
        OutOfRangeError: if ``P`` is not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    p_si = input_to_si(spec, "P", P)
    start_si = input_to_si(spec, "temperature_start", temperature_start)
    end_si = input_to_si(spec, "temperature_end", temperature_end)
    step_si = input_to_si(spec, "temperature_step", temperature_step)
    apply_checks(
        checks.on_input,
        {
            "P": p_si,
            "temperature_start": start_si,
            "temperature_end": end_si,
        }.get,
        warnings,
    )

    mixture, _ = databank.mixture_of(components, eos=eos)
    if len(z) != len(mixture.components):
        raise InvalidInputError(
            "z",
            f"a feed for {len(mixture.components)} components has {len(z)} entries",
        )
    if (
        any(not math.isfinite(value) for value in z)
        or any(value < 0.0 for value in z)
        or abs(sum(z) - 1.0) > 1.0e-09
    ):
        raise InvalidInputError("z", "the feed is not a composition")
    step = max(step_si, MIN_STEP)
    if (
        not (math.isfinite(start_si) and start_si > 0.0)
        or not (math.isfinite(end_si) and end_si > start_si)
        or not (math.isfinite(step_si) and step_si > 0.0)
        or (end_si - start_si) / step > MAX_INTERVALS
    ):
        raise InvalidInputError(
            "temperature_step",
            "the grid needs a positive start, an end above it, a positive step and at "
            "most 10,001 points",
        )
    model = parse_wax_model(wax_model)
    intervals = math.ceil((end_si - start_si) / step)
    count = max(intervals + 1, 2)

    temperatures: list[float] = []
    raws: list[float | None] = []
    failures: list[str | None] = []
    successful = 0
    failed = 0
    for index in range(count):
        temperature = end_si - index * step
        if temperature < start_si:
            temperature = start_si
        temperatures.append(temperature)
        try:
            result = tp_multiflash_wax(
                components, quantity(temperature, "K"), P, list(z), eos, model
            )
            raws.append(wax_mass_fraction(mixture, result))
            failures.append(None)
            successful += 1
        except Exception as error:
            raws.append(None)
            failures.append(str(error))
            failed += 1

    # The grid appearance temperature: the first 1e-8 crossing between two successful
    # adjacent points, scanning from the warmest. A missing point stops the scan.
    wax_appearance_temperature = None
    for index, raw in enumerate(raws):
        if raw is None:
            break
        if raw > WAX_MASS_TOLERANCE:
            if index > 0:
                previous = raws[index - 1]
                if previous is not None and previous <= WAX_MASS_TOLERANCE:
                    below = temperatures[index - 1]
                    above = temperatures[index]
                    crossing = below + (above - below) * (WAX_MASS_TOLERANCE - previous) / (
                        raw - previous
                    )
                    wax_appearance_temperature = quantity(crossing, "K")
            break

    enforced = list(raws)
    corrections = 0
    if monotonicity:
        maximum = 0.0
        for index, raw in enumerate(raws):
            if raw is None:
                maximum = 0.0
                continue
            if raw < maximum:
                enforced[index] = maximum
                corrections += 1
            else:
                maximum = raw

    points = tuple(
        WaxCurvePoint(
            temperature=quantity(temperature, "K"),
            raw_wax_fraction=raw,
            wax_fraction=enforced[index],
            failure=failures[index],
        )
        for index, (temperature, raw) in enumerate(zip(temperatures, raws, strict=True))
    )

    return WaxFractionCurveResult(
        points=points,
        wax_appearance_temperature=wax_appearance_temperature,
        successful_points=successful,
        failed_points=failed,
        monotonicity_corrections=corrections,
        warnings=tuple(warnings),
    )


__all__ = ["wax_fraction_curve"]
