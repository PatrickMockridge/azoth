"""``eos.eos_cg_phase`` - the EOS-CG phase state at a temperature, pressure and composition.

Spec: ``specs/models/eos/eos_cg_phase.toml``. The 28-component combustion-gas Helmholtz
model: composition-averaged reducing parameters, an ideal-gas and a residual Helmholtz
part, and a pairwise departure contribution. The density is solved in logarithmic volume.

The arithmetic lives in :mod:`azoth.eos.reference._eos_cg`; this module applies the
spec's checks and builds the result. It is a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import EosCgPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _eos_cg

MODEL_ID = "eos.eos_cg_phase"


def eos_cg_phase(T: Q, P: Q, components: list[str], z: list[float]) -> EosCgPhaseResult:
    """The EOS-CG phase state at a temperature, pressure and composition.

    Args:
        T: absolute temperature.
        P: absolute pressure.
        components: the EOS-CG component names, one per entry.
        z: the mole fractions, one per component, summing to one.

    Raises:
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        InvalidInputError: if a component name is not an EOS-CG component.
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
    x = _eos_cg.composition(components, z)
    total = sum(x[1:])
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the composition sums to {total}, not to one; renormalising here would hide "
            f"a caller's error",
        )
    molar_density = _eos_cg.solve_density(t_si, p_si / 1000.0, x)
    props = _eos_cg.properties(t_si, molar_density, x)

    return EosCgPhaseResult(
        z_factor=props["z"],
        u=from_si(props["u"], "J/mol"),
        h=from_si(props["h"], "J/mol"),
        s=from_si(props["s"], "J/(mol*K)"),
        cv=from_si(props["cv"], "J/(mol*K)"),
        cp=from_si(props["cp"], "J/(mol*K)"),
        g=from_si(props["g"], "J/mol"),
        warnings=tuple(warnings),
    )
