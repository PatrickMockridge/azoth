"""``eos.eos_cg_properties`` - the EOS-CG property vector at a molar density.

Spec: ``specs/models/eos/eos_cg_properties.toml``. This is the numeric surface of
NeqSim's ``NeqSimEOSCG.propertiesEOSCG(double)``, converted from its kPa and
mol-per-litre units to SI. The string-keyed ``getProperties`` is misindexed upstream and
is not the contract.

The arithmetic lives in :mod:`azoth.eos.reference._eos_cg`; this module applies the
spec's checks and builds the result.
"""

from __future__ import annotations

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import EosCgPropertiesResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _eos_cg

MODEL_ID = "eos.eos_cg_properties"


def eos_cg_properties(
    components: list[str],
    T: Q,
    molar_density: Q,
    z: list[float],
) -> EosCgPropertiesResult:
    """The EOS-CG property vector of a mixture at a molar density.

    Args:
        components: the EOS-CG component names, one per entry.
        T: absolute temperature.
        molar_density: the molar density at which the vector is evaluated.
        z: the mole fractions, one per component, summing to one.

    Raises:
        OutOfRangeError: if ``T`` or ``molar_density`` is not positive.
        InvalidInputError: if a component name is not an EOS-CG component.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    density_si = input_to_si(spec, "molar_density", molar_density)
    apply_checks(checks.on_input, {"T": t_si, "molar_density": density_si}.get, warnings)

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
    density = density_si / 1000.0
    if not density > 0.0 or not density < float("inf"):
        raise InvalidInputError("molar_density", "the molar density must be finite and positive")
    props = _eos_cg.properties(t_si, density, x)

    return EosCgPropertiesResult(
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
