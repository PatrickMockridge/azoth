"""``eos.eos_cg_eos_phase`` - the EOS-CG phase state on the caller's root.

Spec: ``specs/models/eos/eos_cg_eos_phase.toml``. ``NeqSimEOSCG.getMolarDensity``: a
liquid request takes the reference-EOS liquid solver and falls back to the class's
liquid density search, and a vapour request is the gas Newton root.

The arithmetic lives in :mod:`azoth.eos.reference._eos_cg`; this module applies the
spec's checks and builds the result.
"""

from __future__ import annotations

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import EosCgEosPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _eos_cg

MODEL_ID = "eos.eos_cg_eos_phase"

_PHASES = {"liquid": True, "vapour": False}


def eos_cg_eos_phase(
    components: list[str],
    T: Q,
    P: Q,
    z: list[float],
    compressed_phase: str,
) -> EosCgEosPhaseResult:
    """The EOS-CG phase state on the requested root.

    Args:
        components: the EOS-CG component names, one per entry.
        T: absolute temperature.
        P: absolute pressure.
        z: the mole fractions, one per component, summing to one.
        compressed_phase: ``"liquid"`` or ``"vapour"``.

    Raises:
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        InvalidInputError: if a component name is not an EOS-CG component, or the root
            spelling is not one this model has.
        SolverNotConvergedError: if no mechanically stable root is found.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    if compressed_phase not in _PHASES:
        raise InvalidInputError(
            "compressed_phase",
            f"is {compressed_phase!r}; the roots this model has are {sorted(_PHASES)}",
        )
    if len(components) != len(z):
        raise InvalidInputError(
            "z", f"{len(components)} components but {len(z)} fractions; the two must match"
        )
    x = _eos_cg.composition(components, z)
    total = sum(x[1:])
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the composition sums to {total}, not to one; renormalising here would hide "
            f"a caller's error",
        )
    density = _eos_cg.phase_density(_PHASES[compressed_phase], t_si, p_si / 1000.0, x)
    if density is None:
        raise SolverNotConvergedError(iterations=50, residual=float("nan"), tolerance=1.0e-7)
    props = _eos_cg.properties(t_si, density, x)

    return EosCgEosPhaseResult(
        molar_density=from_si(density * 1000.0, "mol/m**3"),
        molar_volume=from_si(1.0 / (density * 1000.0), "m**3/mol"),
        molar_mass=from_si(_eos_cg.molar_mass(x) / 1000.0, "kg/mol"),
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
