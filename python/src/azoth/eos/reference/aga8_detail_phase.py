"""``eos.aga8_detail_phase`` - NeqSim's ``NeqSimAGA8Detail`` phase state.

Spec: ``specs/models/eos/aga8_detail_phase.toml``. The detailed AGA8 method: the
density root at ``(T, P)`` from the virial terms, then the caloric properties.

The arithmetic lives in :mod:`azoth.eos.reference._aga8_detail`; this module applies
the spec's checks and builds the result.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Aga8DetailPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning, WarningCode
from azoth.eos.reference import _aga8_detail

MODEL_ID = "eos.aga8_detail_phase"


def aga8_detail_phase(
    components: list[str],
    T: Q,
    P: Q,
    z: list[float],
) -> Aga8DetailPhaseResult:
    """The AGA8-DETAIL phase state at a temperature, pressure and composition.

    Args:
        components: the DETAIL component names, one per entry.
        T: absolute temperature.
        P: absolute pressure.
        z: the mole fractions, one per component, summing to one.

    Raises:
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        InvalidInputError: if a component name is not a DETAIL component.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    if len(components) != len(z):
        raise InvalidInputError(
            "z", f"{len(components)} components but {len(z)} fractions; the two must match"
        )
    x = _aga8_detail.composition(components, z)
    total = sum(x[1:])
    if not math.isfinite(total) or abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the composition sums to {total}, not to one; renormalising here would hide "
            f"a caller's error",
        )
    terms = _aga8_detail.x_terms(x)
    density, ierr = _aga8_detail.density_detail(t_si, p_si / 1000.0, terms)
    if ierr:
        # **The class's own fallback, warned rather than silent.** `DensityDetail`
        # returns the ideal-gas density with `ierr = 1`, and `NeqSimAGA8Detail` does not
        # read the flag; the state is still produced, so the caller is told the density
        # is the fallback rather than a root.
        warnings.append(
            Warning(
                code=WarningCode.SOLVER_NOT_CONVERGED,
                message=(
                    "the DETAIL density solve did not converge; the returned state is at "
                    "the ideal-gas density"
                ),
            )
        )
    props = _aga8_detail.properties_detail(t_si, density, x, terms)
    molar_mass = _aga8_detail.molar_mass(x) / 1000.0

    return Aga8DetailPhaseResult(
        molar_density=from_si(density * 1000.0, "mol/m**3"),
        molar_volume=from_si(1.0 / (density * 1000.0), "m**3/mol"),
        molar_mass=from_si(molar_mass, "kg/mol"),
        pressure=from_si(props["p"] * 1000.0, "Pa"),
        z_factor=props["z"],
        dp_dd=from_si(props["dp_dd"], "J/mol"),
        d2p_dd2=from_si(props["d2p_dd2"] * 1.0e-3, "Pa*m**6/mol**2"),
        d2p_dtd=from_si(props["d2p_dtd"], "J/(mol*K)"),
        dp_dt=from_si(props["dp_dt"] * 1000.0, "Pa/K"),
        u=from_si(props["u"], "J/mol"),
        h=from_si(props["h"], "J/mol"),
        s=from_si(props["s"], "J/(mol*K)"),
        cv=from_si(props["cv"], "J/(mol*K)"),
        cp=from_si(props["cp"], "J/(mol*K)"),
        w=from_si(props["w"], "m/s"),
        g=from_si(props["g"], "J/mol"),
        jt=from_si(props["jt"] * 1.0e-3, "K/Pa"),
        kappa=props["kappa"],
        warnings=tuple(warnings),
    )
