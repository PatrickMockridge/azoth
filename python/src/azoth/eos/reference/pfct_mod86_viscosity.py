"""``eos.pfct_mod86_viscosity`` - the Pedersen 1986 (PFCT Mod86) liquid viscosity.

Spec: ``specs/models/eos/pfct_mod86_viscosity.toml``. The methane reference is composed
from the state rather than carried as the class's mutated work system.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import PfctMod86ViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference.viscosity import _METHANE_M, _METHANE_PC, _METHANE_TC, _methane_srk_density

MODEL_ID = "eos.pfct_mod86_viscosity"

_GVCOEF = (
    -2.090975e5,
    2.647269e5,
    -1.472818e5,
    4.716740e4,
    -9.491872e3,
    1.219979e3,
    -9.627993e1,
    4.274152,
    -8.141531e-2,
)
_VIS_REF_A = 1.696985927
_VIS_REF_B = -0.133372346
_VIS_REF_C = 1.4
_VIS_REF_F = 168.0
_VISC_REF_J = (
    -1.035060586e1,
    1.7571599671e1,
    -3.0193918656e3,
    1.8873011594e2,
    4.2903609488e-2,
    1.4529023444e2,
    6.1276818706e3,
)
_VISC_REF_K = (-9.74602, 18.0834, -4126.66, 44.6055, 0.976544, 81.8134, 15649.9)
_CRIT_REF_DENSITY = 0.16266


def _get_ref_component_viscosity(t0: float, p0_pa: float) -> float:
    rho = _methane_srk_density(t0, p0_pa)
    mol_dens = rho * 1.0e-3
    red_mol_dens = (mol_dens - _CRIT_REF_DENSITY) / _CRIT_REF_DENSITY

    visc_ref_o = (
        _GVCOEF[0] * t0**-1
        + _GVCOEF[1] * t0 ** (-2.0 / 3.0)
        + _GVCOEF[2] * t0 ** (-1.0 / 3.0)
        + _GVCOEF[3]
        + _GVCOEF[4] * t0 ** (1.0 / 3.0)
        + _GVCOEF[5] * t0 ** (2.0 / 3.0)
        + _GVCOEF[6] * t0
        + _GVCOEF[7] * t0 ** (4.0 / 3.0)
        + _GVCOEF[8] * t0 ** (5.0 / 3.0)
    )
    visc_ref_1 = (
        _VIS_REF_A + _VIS_REF_B * (_VIS_REF_C - math.log(t0 / _VIS_REF_F)) ** 2
    ) * mol_dens
    temp_1 = mol_dens**0.1 * (_VISC_REF_J[1] + _VISC_REF_J[2] / t0**1.5)
    temp_2 = (
        red_mol_dens
        * math.sqrt(mol_dens)
        * (_VISC_REF_J[4] + _VISC_REF_J[5] / t0 + _VISC_REF_J[6] / t0**2)
    )
    temp_3 = math.exp(temp_1 + temp_2)
    visc_ref_2 = math.exp(_VISC_REF_J[0] + _VISC_REF_J[3] / t0) * (temp_3 - 1.0)
    temp_4 = mol_dens**0.1 * (_VISC_REF_K[1] + _VISC_REF_K[2] / t0**1.5)
    temp_5 = (
        red_mol_dens
        * math.sqrt(mol_dens)
        * (_VISC_REF_K[4] + _VISC_REF_K[5] / t0 + _VISC_REF_K[6] / t0**2)
    )
    temp_6 = math.exp(temp_4 + temp_5)
    visc_ref_3 = 0.0 * math.exp(_VISC_REF_K[0] + _VISC_REF_K[3] / t0) * (temp_6 - 1.0)
    return float((visc_ref_o + visc_ref_1 + visc_ref_2 + visc_ref_3) / 1.0e7)


def pfct_mod86_viscosity(
    mixture: Mixture, T: Q, P: Q, z: list[float], csp_factors: list[float]
) -> PfctMod86ViscosityResult:
    """The PFCT Mod86 liquid viscosity of a mixture.

    Args:
        mixture: the components and their interaction parameters.
        T: absolute temperature.
        P: absolute pressure.
        z: the mixture's mole fractions.
        csp_factors: the four corresponding-states correction factors.

    Returns:
        The liquid dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if the composition is wrong or ``csp_factors`` is not four
            finite values.
        OutOfRangeError: if ``T`` or ``P`` is not positive.

    Example:
        >>> import azoth
        >>> from azoth.eos.mixture import from_names
        >>> q = azoth.ureg.Quantity
        >>> r = pfct_mod86_viscosity(
        ...     from_names(["methane"]), q(300.0, "K"), q(1.0e6, "Pa"), [1.0],
        ...     [1.0, 1.0, 1.0, 1.0])
        >>> round(r.mu.magnitude, 16)
        1.1403910796393128e-05
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    if len(csp_factors) != 4 or any(not math.isfinite(value) for value in csp_factors):
        raise InvalidInputError(
            "csp_factors", "the CSP correction needs exactly four finite factors"
        )
    components = mixture.components
    if len(z) != len(components):
        raise InvalidInputError(
            "z", f"a mixture of {len(components)} components needs {len(components)} mole fractions"
        )
    if any(value < 0.0 for value in z) or abs(sum(z) - 1.0) > 1.0e-9:
        raise InvalidInputError("z", "mole fractions must be non-negative and sum to one")

    n = len(components)
    temp_tc1 = 0.0
    temp_tc2 = 0.0
    mw_temp = 0.0
    mm_temp = 0.0
    for i in range(n):
        mass_quantity = components[i].molar_mass
        if mass_quantity is None:
            raise PropertyUnavailableError(
                "component", "molar mass", "a card-added component needs its own molar mass"
            )
        mass_i = mass_quantity.to_base_units().magnitude
        tc_i = components[i].Tc.to_base_units().magnitude
        pc_i = components[i].Pc.to_base_units().magnitude / 1.0e5
        for j in range(n):
            tc_j = components[j].Tc.to_base_units().magnitude
            pc_j = components[j].Pc.to_base_units().magnitude / 1.0e5
            temp_var = (
                z[i] * z[j] * ((tc_i / pc_i) ** (1.0 / 3.0) + (tc_j / pc_j) ** (1.0 / 3.0)) ** 3
            )
            temp_tc1 += temp_var * math.sqrt(tc_i * tc_j)
            temp_tc2 += temp_var
        mw_temp += z[i] * mass_i**2
        mm_temp += z[i] * mass_i
    if temp_tc2 < 1.0e-10:
        return PfctMod86ViscosityResult(mu=from_si(0.0, "Pa*s"), warnings=tuple(warnings))
    pc_mix = 8.0 * temp_tc1 / (temp_tc2 * temp_tc2)
    tc_mix = temp_tc1 / temp_tc2
    m_mix = (mm_temp + 1.304e-4 * ((mw_temp / mm_temp) ** 2.303 - mm_temp**2.303)) * 1.0e3

    pressure_bar = p_si / 1.0e5
    tc0 = _METHANE_TC
    pc0_bar = _METHANE_PC / 1.0e5
    t_scaled = t_si * tc0 / tc_mix
    p_scaled_bar = pressure_bar * pc0_bar / pc_mix
    rho_scaled = _methane_srk_density(t_scaled, p_scaled_bar * 1.0e5)
    mol_dens = rho_scaled / _METHANE_M * 1.0e-3
    red_dens = mol_dens / 10.15
    alfa_mix = 1.0 + 7.378e-3 * red_dens**1.847 * m_mix**0.5173
    alfa0 = 1.0 + 7.378e-3 * red_dens**1.847 * (_METHANE_M * 1.0e3) ** 0.5173
    t0 = t_si * tc0 / tc_mix * alfa0 / alfa_mix
    p0_bar = pressure_bar * pc0_bar / pc_mix * alfa0 / alfa_mix
    reference = _get_ref_component_viscosity(t0, p0_bar * 1.0e5)
    mu = (
        reference
        * (tc_mix / tc0) ** (-1.0 / 6.0 * csp_factors[0])
        * (pc_mix / pc0_bar) ** (2.0 / 3.0 * csp_factors[1])
        * (m_mix / (_METHANE_M * 1.0e3)) ** (0.5 * csp_factors[2])
        * (alfa_mix / alfa0) ** csp_factors[3]
    )
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return PfctMod86ViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
