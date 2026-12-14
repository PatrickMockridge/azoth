"""``eos.amine_physical_properties`` - NeqSim's ``AminePhysicalProperties`` at a phase state.

Spec: ``specs/models/eos/amine_physical_properties.toml``. The Python twin of
``crates/azoth-eos/src/amine_physical_properties.rs``, composing the same reference kernels
in the same order.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AminePhysicalPropertiesResult
from azoth.core.units import Q, from_si, input_to_si, ureg
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference.amine_diffusivity import amine_diffusivity
from azoth.eos.reference.amine_viscosity import amine_viscosity
from azoth.eos.reference.filippov_conductivity import filippov_conductivity

MODEL_ID = "eos.amine_physical_properties"

#: ``FilippovConductivityMethod``'s default interaction coefficient.
FILIPPOV_COEFFICIENT = 0.72


def amine_physical_properties(
    components: Sequence[str],
    T: Q,
    P: Q,
    z: Sequence[float],
    molar_volume: Q,
    volume_correction: Sequence[Q],
    use_volume_correction: bool,
) -> AminePhysicalPropertiesResult:
    """One amine phase's physical properties by ``AminePhysicalProperties``.

    Args:
        components: the aqueous phase's substances, by name.
        T: absolute temperature.
        P: absolute pressure.
        z: the phase's mole fractions.
        molar_volume: the phase's own molar volume from the EOS.
        volume_correction: each component's ``Density`` summand at ``T``.
        use_volume_correction: whether the density calculator applies the weighted sum.

    Returns:
        The viscosity, conductivity, density, kinematic viscosity and diffusivities.

    Raises:
        InvalidInputError: if the vectors are not one entry per component, ``z`` is not a
            composition, a component carries no molar mass, or the slate has no CO2.
        OutOfRangeError: from a declared input range or a non-positive density denominator.

    See :func:`azoth.eos.reference.amine_viscosity`,
    :func:`azoth.eos.reference.filippov_conductivity` and
    :func:`azoth.eos.reference.amine_diffusivity`.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    names = [str(name) for name in components]
    n = len(names)
    if len(z) != n or len(volume_correction) != n:
        raise InvalidInputError(
            "z",
            f"a mixture of {n} component(s) needs {n} mole fraction(s) and {n} volume "
            f"correction(s), got {len(z)} and {len(volume_correction)}",
        )
    if any(value < 0.0 for value in z) or abs(sum(z) - 1.0) > 1.0e-9:
        raise InvalidInputError("z", "mole fractions must be non-negative and sum to one")

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    molar_volume_si = input_to_si(spec, "molar_volume", molar_volume)
    correction_si = [input_to_si(spec, "volume_correction", value) for value in volume_correction]
    apply_checks(
        checks.on_input,
        {
            "T": t_si,
            "P": p_si,
            "z": min(float(value) for value in z),
            "molar_volume": molar_volume_si,
        }.get,
        warnings,
    )

    mixture, _ = databank.mixture_of_with_ions(names)
    entries = [databank.entry(name) for name in names]
    masses: list[float] = []
    molar_masses: list[Q] = []
    for record in entries:
        mass = record.molar_mass
        if mass is None:
            raise InvalidInputError(
                "components",
                "a component carries no molar mass, and these correlations are functions of one",
            )
        molar_masses.append(mass)
        masses.append(float(mass.to("kg/mol").magnitude))
    mixture_mass = sum(x * m for x, m in zip(z, masses, strict=True))
    if not math.isfinite(mixture_mass) or mixture_mass <= 0.0:
        raise InvalidInputError("z", "the mixture molar mass is not positive")

    mu = float(amine_viscosity(mixture, T, list(z)).mu.to("Pa*s").magnitude)
    k = float(
        filippov_conductivity(
            [record.liquid_conductivity for record in entries],
            molar_masses,
            list(z),
            [record.Tc for record in entries],
            [record.Pc for record in entries],
            T,
            P,
            FILIPPOV_COEFFICIENT,
            True,
        )
        .k.to("W/(m*K)")
        .magnitude
    )

    phase_density = mixture_mass / molar_volume_si
    correction = (
        sum(x * c for x, c in zip(z, correction_si, strict=True)) if use_volume_correction else 0.0
    )
    denominator = molar_volume_si - correction
    if not math.isfinite(denominator) or denominator <= 0.0:
        raise OutOfRangeError(
            "molar_volume",
            molar_volume_si,
            f"the density denominator V - sum z*dv is {denominator}; the class's `Density` "
            f"divides by it unchecked and this refuses the state",
        )
    density = mixture_mass / denominator
    kinematic_viscosity = mu / phase_density

    co2_index = mixture.index_of("CO2")
    if co2_index is None:
        raise InvalidInputError(
            "components",
            'the amine diffusivity\'s matrix reads `getComponent("CO2")` on every non-MDEA '
            "row, and this component list carries no CO2; the class throws there and this "
            "refuses the state",
        )
    mdea_index = mixture.index_of("MDEA")
    mdea_ion_index = mixture.index_of("MDEA+")
    if mdea_index is not None and mdea_ion_index is not None:
        diffusivity = amine_diffusivity(
            T,
            ureg.Quantity(phase_density, "kg/m**3"),
            ureg.Quantity(mixture_mass, "kg/mol"),
            list(z),
            ureg.Quantity(mu, "Pa*s"),
            mdea_index,
            mdea_ion_index,
            co2_index,
        )
        d_co2 = float(diffusivity.d_co2.to("m**2/s").magnitude)
        d_mdea = float(diffusivity.d_mdea.to("m**2/s").magnitude)
        d_binary = diffusivity.d_binary
    else:
        d_co2 = 0.0
        d_mdea = 0.0
        d_binary = tuple(tuple(from_si(0.0, "m**2/s") for _ in range(n)) for _ in range(n))
    d_effective = tuple(
        from_si(d_mdea if index == mdea_index else d_co2, "m**2/s") for index in range(n)
    )

    return AminePhysicalPropertiesResult(
        mu=from_si(mu, "Pa*s"),
        k=from_si(k, "W/(m*K)"),
        density=from_si(density, "kg/m**3"),
        kinematic_viscosity=from_si(kinematic_viscosity, "m**2/s"),
        d_co2=from_si(d_co2, "m**2/s"),
        d_mdea=from_si(d_mdea, "m**2/s"),
        d_effective=d_effective,
        d_binary=d_binary,
        warnings=tuple(warnings),
    )
