"""``eos.solid_density`` - the solid physical-properties ``Density.calcDensity``.

The Python mirror of ``crates/azoth-eos/src/solid_density.rs``. ``asphaltene`` and
``hydrate`` return the phase's own density, carried as the ``phase_density`` input; the
other solid kinds divide the phase molar mass by the molar volume less the weighted
volume-correction summand.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, OutOfRangeError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SolidDensityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank

MODEL_ID = "eos.solid_density"

_PHASE_KINDS = ("solid", "wax", "solid_complex", "asphaltene", "hydrate")
_EARLY_RETURN = ("asphaltene", "hydrate")


def solid_density(
    components: list[str],
    z: Sequence[float],
    molar_volume: Q,
    volume_correction: Sequence[Q],
    use_volume_correction: bool,
    phase_kind: str,
    phase_density: Q | None = None,
) -> SolidDensityResult:
    """One solid phase's physical-properties density."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    molar_volume_si = input_to_si(spec, "molar_volume", molar_volume)
    apply_checks(checks.on_input, {"molar_volume": molar_volume_si}.get, warnings)

    n = len(components)
    if len(z) != n or len(volume_correction) != n:
        raise InvalidInputError(
            "z",
            f"a solid phase of {n} component(s) needs {n} mole fraction(s) and {n} volume "
            f"correction(s), got {len(z)} and {len(volume_correction)}",
        )
    if any(value < 0.0 for value in z) or abs(sum(z) - 1.0) > 1.0e-09:
        raise InvalidInputError("z", "mole fractions must be non-negative and sum to one")
    if phase_kind not in _PHASE_KINDS:
        raise InvalidInputError(
            "phase_kind",
            f"{phase_kind!r} is not one of the solid phase kinds this dispatches",
        )

    if phase_kind in _EARLY_RETURN:
        if phase_density is None:
            raise InvalidInputError(
                "phase_density",
                f"{phase_kind!r} returns the phase's own density in NeqSim; "
                "supply it as phase_density",
            )
        return SolidDensityResult(
            density=from_si(input_to_si(spec, "phase_density", phase_density), "kg/m**3"),
            warnings=tuple(warnings),
        )

    molar_mass = 0.0
    for name, fraction in zip(components, z, strict=True):
        entry = databank.entry(name)
        if entry.molar_mass is None:
            raise PropertyUnavailableError(
                entry.name,
                "molar mass",
                "the density is phase molar mass over the corrected molar volume",
            )
        molar_mass += fraction * float(entry.molar_mass.to("kg/mol").magnitude)

    correction = 0.0
    if use_volume_correction:
        correction = sum(
            fraction * input_to_si(spec, "volume_correction", value)
            for fraction, value in zip(z, volume_correction, strict=True)
        )
    denominator = molar_volume_si - correction
    if not math.isfinite(denominator) or denominator <= 0.0:
        raise OutOfRangeError(
            "molar_volume",
            molar_volume_si,
            f"the density denominator V - sum x_i dv_i is {denominator}; the class divides "
            f"by it unchecked and this refuses the state",
        )
    return SolidDensityResult(
        density=from_si(molar_mass / denominator, "kg/m**3"),
        warnings=tuple(warnings),
    )


__all__ = ["solid_density"]
