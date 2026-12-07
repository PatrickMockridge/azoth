"""``eos.gerg2008_phase`` - the GERG-2008 phase state at a temperature, pressure and composition.

Spec: ``specs/models/eos/gerg2008_phase.toml``. The 21-component wide-range Helmholtz
model: composition-averaged reducing parameters, an ideal-gas and a residual Helmholtz
part, and a pairwise departure contribution. The density is solved in logarithmic volume.

The arithmetic is ``_gerg2008_kernel``'s over the base table set; this module maps the
inputs and the result.
"""

from __future__ import annotations

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Gerg2008PhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _gerg2008_kernel as kernel

MODEL_ID = "eos.gerg2008_phase"


def gerg2008_phase(T: Q, P: Q, components: list[str], z: list[float]) -> Gerg2008PhaseResult:
    """The GERG-2008 phase state at a temperature, pressure and composition.

    Args:
        T: absolute temperature.
        P: absolute pressure.
        components: the GERG-2008 component names, one per entry.
        z: the mole fractions, one per component, summing to one.

    Raises:
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        InvalidInputError: if a component name is not a GERG-2008 component.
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
    tables = kernel.BASE
    try:
        x = kernel.composition(components, z, tables.NCOMP)
    except KeyError as error:
        name = error.args[0]
        detail = (
            f"{name!r} is not a component of this GERG-2008 set"
            if kernel.is_component(name)
            else f"unknown GERG-2008 component {name!r}"
        )
        raise InvalidInputError("components", detail) from error
    total = sum(x[1:])
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the composition sums to {total}, not to one; renormalising here would hide "
            f"a caller's error",
        )
    molar_density = kernel.solve_density(t_si, p_si / 1000.0, x, tables)
    props = kernel.properties(t_si, molar_density, x, tables)

    return Gerg2008PhaseResult(
        z_factor=props["z"],
        u=from_si(props["u"], "J/mol"),
        h=from_si(props["h"], "J/mol"),
        s=from_si(props["s"], "J/(mol*K)"),
        cv=from_si(props["cv"], "J/(mol*K)"),
        cp=from_si(props["cp"], "J/(mol*K)"),
        g=from_si(props["g"], "J/mol"),
        warnings=tuple(warnings),
    )
