"""``eos.corresponding_states_diffusivity`` - the corresponding-states pair diffusivity.

Spec: ``specs/calcs/eos/corresponding_states_diffusivity.toml``. Only a ``liquid``
phase takes the liquid branch; every other kind takes the class's ``1.8e-5/P`` fallback.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import CorrespondingStatesDiffusivityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.corresponding_states_diffusivity"


def corresponding_states_diffusivity(
    eta: Q,
    normal_liquid_density_i: Q,
    molar_mass_i: Q,
    normal_liquid_density_j: Q,
    molar_mass_j: Q,
    T: Q,
    P: Q,
    phase_type: str,
) -> CorrespondingStatesDiffusivityResult:
    """A pair's limiting binary diffusion coefficient.

    Args:
        eta: the phase's own dynamic viscosity.
        normal_liquid_density_i: the first component's normal liquid density.
        molar_mass_i: the first component's molar mass.
        normal_liquid_density_j: the second component's normal liquid density.
        molar_mass_j: the second component's molar mass.
        T: absolute temperature.
        P: absolute pressure.
        phase_type: the phase's NeqSim type.

    Returns:
        The pair's binary diffusion coefficient, in ``m**2/s``.

    Raises:
        InvalidInputError: if a density, molar mass or the viscosity is not positive.
        OutOfRangeError: if ``T`` or ``P`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = corresponding_states_diffusivity(
        ...     q(4.737362992355563e-4, "Pa*s"), q(664.0, "kg/m**3"), q(0.086177, "kg/mol"),
        ...     q(734.0, "kg/m**3"), q(0.142285, "kg/mol"), q(313.15, "K"), q(1.0e5, "Pa"), "oil")
        >>> round(r.d.magnitude, 16)
        1.8e-05
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    eta_si = input_to_si(spec, "eta", eta)
    rho_i = input_to_si(spec, "normal_liquid_density_i", normal_liquid_density_i)
    m_i = input_to_si(spec, "molar_mass_i", molar_mass_i)
    rho_j = input_to_si(spec, "normal_liquid_density_j", normal_liquid_density_j)
    m_j = input_to_si(spec, "molar_mass_j", molar_mass_j)
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    if not (eta_si > 0.0 and rho_i > 0.0 and m_i > 0.0 and rho_j > 0.0 and m_j > 0.0):
        raise InvalidInputError(
            "eta", "the pair needs positive viscosity, normal liquid densities and molar masses"
        )
    if phase_type == "liquid":
        d = (
            1.0e-4
            * 9.89e-8
            * (eta_si * 1.0e3) ** -0.907
            * (m_i * 1.0e6 / rho_i) ** -0.45
            * (m_j * 1.0e6 / rho_j) ** 0.265
            * t_si
        )
    else:
        d = 1.8e-5 / (p_si / 1.0e5)
    apply_checks(checks.derived, lambda name: d if name == "d" else None, warnings)

    return CorrespondingStatesDiffusivityResult(d=from_si(d, "m**2/s"), warnings=tuple(warnings))
