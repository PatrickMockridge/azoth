"""``eos.amine_diffusivity`` - the aqueous amine effective diffusivities.

Spec: ``specs/models/eos/amine_diffusivity.toml``. The class's Siddiqi-Lucas super
call does not reach these outputs: the matrix is overwritten and the two coefficients
are state-only.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineDiffusivityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "eos.amine_diffusivity"


def amine_diffusivity(
    T: Q,
    density: Q,
    molar_mass: Q,
    x: Sequence[float],
    viscosity: Q,
    mdea_index: int,
    mdea_ion_index: int,
    co2_index: int,
) -> AmineDiffusivityResult:
    """The two state-only coefficients and the matrix the class builds.

    Args:
        T: absolute temperature.
        density: the phase's own mass density.
        molar_mass: the mixture molar mass.
        x: the phase's mole fractions.
        viscosity: the phase's own dynamic viscosity.
        mdea_index: the MDEA component's index.
        mdea_ion_index: the MDEA+ component's index.
        co2_index: the CO2 component's index.

    Returns:
        The CO2 and MDEA coefficients and the matrix, in ``m**2/s``.

    Raises:
        InvalidInputError: if ``x`` is not a composition, an index is out of range, or a
            coefficient is not finite.
        OutOfRangeError: if ``T``, ``density`` or ``viscosity`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = amine_diffusivity(
        ...     q(313.15, "K"), q(808.3210316614086, "kg/m**3"), q(0.03449459532, "kg/mol"),
        ...     [0.15, 0.0001, 0.0499, 0.8], q(0.00532924127512007, "Pa*s"), 0, 1, 2)
        >>> round(r.d_mdea.magnitude, 16)
        4.616321576598657e-10
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    rho = input_to_si(spec, "density", density)
    m_mix = input_to_si(spec, "molar_mass", molar_mass)
    eta = input_to_si(spec, "viscosity", viscosity)
    apply_checks(
        checks.on_input,
        {"T": t_si, "density": rho, "viscosity": eta}.get,
        warnings,
    )

    mdea_index = int(mdea_index)
    mdea_ion_index = int(mdea_ion_index)
    co2_index = int(co2_index)
    count = len(x)
    if any(index >= count for index in (mdea_index, mdea_ion_index, co2_index)):
        raise InvalidInputError(
            "mdea_index", "the component indices must be inside the composition"
        )
    if any(value < 0.0 for value in x) or abs(sum(x) - 1.0) > 1.0e-9:
        raise InvalidInputError("x", "mole fractions must be non-negative and sum to one")
    if not m_mix > 0.0:
        raise InvalidInputError("molar_mass", "the mixture molar mass must be positive")

    mol_cons_mdea = (x[mdea_index] + x[mdea_ion_index]) * rho / m_mix
    co2_water = 0.03389 * math.exp(-2213.7 / t_si) * 1.0e-4
    n2o_water = 0.03168 * math.exp(-2209.4 / t_si) * 1.0e-4
    n2o_amine = 5.533e-8 * t_si / eta**0.545 * 1.0e-4
    d_co2 = n2o_amine * co2_water / n2o_water
    d_mdea = 0.0207 * math.exp(-2360.7 / t_si - 24.727e-5 * mol_cons_mdea) * 1.0e-4
    if not math.isfinite(d_co2) or not math.isfinite(d_mdea):
        raise InvalidInputError("viscosity", "the amine coefficients are not finite")
    d_binary = tuple(
        tuple(from_si(d_mdea if row == mdea_index else d_co2, "m**2/s") for _ in range(count))
        for row in range(count)
    )
    apply_checks(
        checks.derived,
        lambda name: d_co2 if name == "d_co2" else (d_mdea if name == "d_mdea" else None),
        warnings,
    )

    return AmineDiffusivityResult(
        d_co2=from_si(d_co2, "m**2/s"),
        d_mdea=from_si(d_mdea, "m**2/s"),
        d_binary=d_binary,
        warnings=tuple(warnings),
    )
