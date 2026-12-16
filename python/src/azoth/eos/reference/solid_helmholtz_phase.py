"""``eos.solid_helmholtz_phase`` - the one-phase pure-solid Helmholtz system state.

The Python mirror of ``crates/azoth-eos/src/solid_helmholtz_phase.rs``. The equations are
the already-ported argon and para-hydrogen solids; this layer is NeqSim's
``SystemSolidHelmholtzEos`` / ``PhaseSolidHelmholtzEos`` / ``ComponentSolidHelmholtzEos``
lifecycle around them, with ``R = 8.3144621`` for the phase's Z and the state's
``logFugacityCoefficient``.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SolidHelmholtzPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference import argon_solid_phase as _argon
from azoth.eos.reference import parahydrogen_solid_phase as _parahydrogen

MODEL_ID = "eos.solid_helmholtz_phase"

#: NeqSim's ``ThermodynamicConstantsInterface.R``, used by ``PhaseSolidHelmholtzEos``.
R_PHASE = 8.3144621


def solid_helmholtz_phase(
    components: list[str],
    equation: str,
    T: Q,
    P: Q,
) -> SolidHelmholtzPhaseResult:
    """One pure solid's phase state at a temperature and pressure."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    if len(components) != 1:
        raise InvalidInputError(
            "components",
            f"a pure-solid Helmholtz system carries exactly one component, not {len(components)}",
        )
    name = components[0].strip().lower()
    entry = databank.entry(name)
    if entry.molar_mass is None:
        raise PropertyUnavailableError(
            name,
            "molar mass",
            "the system's density is molar mass over molar volume, and this component carries none",
        )
    molar_mass = float(entry.molar_mass.to("kg/mol").magnitude)

    if equation == "argon":
        molar_volume = _argon._solve_volume(t_si, p_si)
        helmholtz = _argon._helmholtz(t_si, molar_volume)
    elif equation == "para-hydrogen":
        molar_volume = _parahydrogen._solve_volume(t_si, p_si)
        helmholtz = _parahydrogen._helmholtz(t_si, molar_volume)
    else:
        raise InvalidInputError(
            "equation",
            f"{equation!r} is not one of the solid Helmholtz equations this carries",
        )
    entropy = -helmholtz.dt
    internal_energy = helmholtz.value + t_si * entropy
    enthalpy = internal_energy + p_si * molar_volume
    gibbs = helmholtz.value + p_si * molar_volume
    cv = -t_si * helmholtz.dtt
    cp = cv + t_si * helmholtz.dtv * helmholtz.dtv / helmholtz.dvv
    ln_phi = gibbs / (R_PHASE * t_si) - math.log(p_si / 1.0e5)
    density = molar_mass / molar_volume
    z_factor = p_si * molar_volume / (R_PHASE * t_si)

    return SolidHelmholtzPhaseResult(
        molar_volume=from_si(molar_volume, "m**3/mol"),
        density=from_si(density, "kg/m**3"),
        z_factor=z_factor,
        helmholtz_energy=from_si(helmholtz.value, "J/mol"),
        internal_energy=from_si(internal_energy, "J/mol"),
        entropy=from_si(entropy, "J/(mol*K)"),
        enthalpy=from_si(enthalpy, "J/mol"),
        gibbs_energy=from_si(gibbs, "J/mol"),
        cp=from_si(cp, "J/(mol*K)"),
        cv=from_si(cv, "J/(mol*K)"),
        ln_fugacity_coefficient=ln_phi,
        fugacity_coefficient=math.exp(ln_phi),
        chemical_potential=from_si(gibbs, "J/mol"),
        warnings=tuple(warnings),
    )


__all__ = ["solid_helmholtz_phase"]
