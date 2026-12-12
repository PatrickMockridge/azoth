"""``eos.reservoir_h2s_estimator`` - the buffered H2S of a reservoir fluid.

Spec: ``specs/models/eos/reservoir_h2s_estimator.toml``. NeqSim's
``ReservoirH2SEstimator`` buffers H2S with pyrite and an Fe-carbonate by repeated flashes,
reports the siderite-magnetite and pyrite-pyrrhotite margins, and seeds H2S at trace when
the fluid carries none. The solve itself is ``_mineral_gas_solve``.
"""

from __future__ import annotations

from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result_gen import ReservoirH2sEstimatorResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning, WarningCode
from azoth.eos.reference._mineral_gas_solve import (
    H2S_SEED,
    BufferedH2s,
    ReservoirFluid,
    buffered_h2s,
    fluid_mixture,
)

MODEL_ID = "eos.reservoir_h2s_estimator"

NCS_CALIBRATED_FE_CARBONATE_ACTIVITY = 0.38
KINETIC_LIMIT_TEMPERATURE = 343.15
TSR_ONSET_TEMPERATURE = 393.15


def with_h2s(components: Sequence[str], z: Sequence[float]) -> tuple[list[str], list[float]]:
    """The composition with H2S seeded at the class's trace amount if absent or zero.

    A UMR-PRU-MC mixture is undefined with a zero fraction, so the seed is positive; the
    solve starts there.
    """
    if len(z) != len(components):
        raise InvalidInputError(
            "z", f"a feed for {len(components)} components has {len(z)} entries"
        )
    names = [str(name) for name in components]
    composition = [float(value) for value in z]
    if "H2S" in names:
        index = names.index("H2S")
        if composition[index] == 0.0:
            scale = 1.0 / (1.0 + H2S_SEED)
            composition = [value * scale for value in composition]
            composition[index] = H2S_SEED * scale
    else:
        scale = 1.0 / (1.0 + H2S_SEED)
        composition = [value * scale for value in composition]
        names.append("H2S")
        composition.append(H2S_SEED * scale)
    return names, composition


def estimate(
    fluid: ReservoirFluid,
    fe_carbonate_activity: float,
    water_activity: float,
    sulfate_minerals_present: bool,
) -> tuple[BufferedH2s, list[Warning]]:
    """The buffered H2S and the class's warning list."""
    if not fluid.has("methane") or not fluid.has("CO2"):
        raise InvalidInputError("components", "Fluid must contain methane and CO2")
    buffered = buffered_h2s(fluid, fe_carbonate_activity, water_activity)
    warnings = list(buffered.solve.warnings)
    if buffered.siderite_margin < 0.0:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                "CO2 fugacity below the siderite-magnetite boundary: siderite is not "
                "stable and the pyrite-siderite buffer does not apply",
            )
        )
    if buffered.pyrite_margin < 0.0:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                "Buffered H2S below the pyrite-pyrrhotite boundary: pyrite is not stable",
            )
        )
    temperature = fluid.temperature
    if temperature < KINETIC_LIMIT_TEMPERATURE:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                "Below about 70 C mineral equilibrium is slow; measured H2S is usually "
                "lower (or controlled by bacterial sulfate reduction)",
            )
        )
    if sulfate_minerals_present and temperature > TSR_ONSET_TEMPERATURE:
        warnings.append(
            Warning(
                WarningCode.OUT_OF_VALID_RANGE,
                "Sulfate minerals present above about 120 C: thermochemical sulfate "
                "reduction can raise H2S above the buffer until iron is exhausted",
            )
        )
    return buffered, warnings


def reservoir_h2s_estimator(
    components: Sequence[str],
    eos: str,
    T: Q,
    P: Q,
    z: Sequence[float],
    fe_carbonate_activity: float | None = None,
    water_activity: float | None = None,
    sulfate_minerals_present: bool | None = None,
) -> ReservoirH2sEstimatorResult:
    """The buffered H2S of a reservoir fluid.

    Args:
        components: the substances by name; the fluid must contain methane and CO2.
        eos: the fluid model the repeated flashes use.
        T: absolute temperature.
        P: absolute pressure.
        z: overall mole fractions, checked rather than renormalised; H2S may be absent.
        fe_carbonate_activity: the FeCO3 activity; ``None`` takes 0.38.
        water_activity: the water activity; ``None`` takes 1.
        sulfate_minerals_present: whether a sulfate mineral is present; ``None`` is false.

    Returns:
        The buffered H2S, both stability margins and the warnings.

    Raises:
        InvalidInputError: the fluid lacks methane or CO2, a reaction gas, or a name the
            databank does not carry.
        OutOfRangeError: a non-positive temperature or pressure, or an activity outside
            ``(0, 1]``.
    """
    spec = _models_gen.model(MODEL_ID)
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    fe = (
        NCS_CALIBRATED_FE_CARBONATE_ACTIVITY
        if fe_carbonate_activity is None
        else float(fe_carbonate_activity)
    )
    water = 1.0 if water_activity is None else float(water_activity)
    sulfate = bool(sulfate_minerals_present)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    apply_checks(
        checks.on_input,
        {
            "T": t_si,
            "P": p_si,
            "fe_carbonate_activity": fe,
            "water_activity": water,
        }.get,
        warnings,
    )
    names, composition = with_h2s(components, z)
    mixture = fluid_mixture(eos, names)
    fluid = ReservoirFluid(names, composition, mixture, t_si, p_si)
    buffered, estimate_warnings = estimate(fluid, fe, water, sulfate)
    result_warnings = estimate_warnings + warnings
    return ReservoirH2sEstimatorResult(
        h2s_ppm=buffered.solve.ppm,
        h2s_fugacity=from_si(buffered.solve.fugacity_bar * 1.0e5, "Pa"),
        siderite_stability_margin=buffered.siderite_margin,
        pyrite_stability_margin=buffered.pyrite_margin,
        buffer_consistent=buffered.siderite_margin > 0.0 and buffered.pyrite_margin > 0.0,
        converged=buffered.solve.converged,
        fe_carbonate_activity=fe,
        water_activity=water,
        warnings=tuple(result_warnings),
    )
