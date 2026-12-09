"""``eos.gerg2008_eos_phase`` - the GERG-2008 phase state with fugacity coefficients.

Spec: ``specs/models/eos/gerg2008_eos_phase.toml``. The density root is the phase
class's (``compressed_phase`` selects it), the properties are the equation's, and the
fugacity coefficients are the class's composition-perturbation difference of the
residual Helmholtz energy at constant molar density.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Gerg2008EosPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _gerg2008_h2_data as h2_data
from azoth.eos.reference import _gerg2008_kernel as kernel
from azoth.eos.reference import _gerg2008_nh3_data as nh3_data

MODEL_ID = "eos.gerg2008_eos_phase"

COMPOSITION_PERTURBATION_FLOOR = 1.0e-6
RELATIVE_COMPOSITION_PERTURBATION = 1.0e-4


def gerg2008_eos_phase(
    components: list[str],
    T: Q,
    P: Q,
    z: list[float],
    gerg_model: str,
    compressed_phase: str,
) -> Gerg2008EosPhaseResult:
    """The GERG-2008 phase state at the requested density root.

    Args:
        components: the GERG-2008 component names, one per entry.
        T: absolute temperature.
        P: absolute pressure.
        z: the mole fractions, one per component, summing to one.
        gerg_model: ``standard``, ``hydrogen_enhanced`` or ``ammonia_extended``.
        compressed_phase: ``liquid`` or ``vapour``.

    Raises:
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        InvalidInputError: if a name, a fraction or an enum input is not usable.
        SolverNotConvergedError: if the liquid root has no stable pressure-closed density.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    tables = {
        "standard": kernel.BASE,
        "hydrogen_enhanced": h2_data.h2(),
        "ammonia_extended": nh3_data.nh3(),
    }.get(gerg_model)
    if tables is None:
        raise InvalidInputError("gerg_model", f"unknown GERG-2008 parameter set {gerg_model!r}")
    liquid = {"liquid": True, "vapour": False}.get(compressed_phase)
    if liquid is None:
        raise InvalidInputError(
            "compressed_phase",
            f"{compressed_phase!r} is not a density root; use 'liquid' or 'vapour'",
        )

    if len(components) != len(z):
        raise InvalidInputError(
            "z", f"{len(components)} components but {len(z)} fractions; the two must match"
        )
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
    if not math.isfinite(total):
        raise InvalidInputError(
            "z", "the composition is not finite; every mole fraction must be a number"
        )
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the composition sums to {total}, not to one; renormalising here would hide "
            f"a caller's error",
        )

    density = kernel.phase_density(liquid, t_si, p_si / 1000.0, x, tables)
    if density is None:
        raise SolverNotConvergedError(0, math.nan, 1.0e-7)
    props = kernel.properties(t_si, density, x, tables)
    if not props["z"] > 0.0 or not math.isfinite(props["z"]):
        raise SolverNotConvergedError(0, math.nan, 1.0e-7)
    ln_phi = _log_fugacity_coefficients(components, t_si, density, x, tables, props["z"])

    return Gerg2008EosPhaseResult(
        z_factor=props["z"],
        molar_volume=from_si(1.0e-3 / density, "m**3/mol"),
        ln_phi=tuple(ln_phi),
        u=from_si(props["u"], "J/mol"),
        h=from_si(props["h"], "J/mol"),
        s=from_si(props["s"], "J/(mol*K)"),
        cv=from_si(props["cv"], "J/(mol*K)"),
        cp=from_si(props["cp"], "J/(mol*K)"),
        g=from_si(props["g"], "J/mol"),
        w=from_si(props["w"], "m/s"),
        kappa=props["kappa"],
        warnings=tuple(warnings),
    )


def _log_fugacity_coefficients(
    components: list[str],
    t: float,
    density: float,
    x: list[float],
    tables: kernel.Tables,
    z: float,
) -> list[float]:
    """The fugacity coefficients as logarithms, one per named component."""
    ln_z = math.log(z)
    ln_phi: list[float] = []
    for name in components:
        component = kernel.component_index(name)
        perturbation = max(
            COMPOSITION_PERTURBATION_FLOOR,
            x[component] * RELATIVE_COMPOSITION_PERTURBATION,
        )
        if x[component] > 2.0 * perturbation:
            plus = _perturbed_mole_energy(t, density, x, component, perturbation, tables)
            minus = _perturbed_mole_energy(t, density, x, component, -perturbation, tables)
            residual_chemical_potential = (plus - minus) / (2.0 * perturbation)
        else:
            plus_moles = 1.0 + perturbation
            plus_composition = _perturb_composition(x, component, perturbation, plus_moles)
            plus_alpha = kernel.residual_energy(t, density * plus_moles, plus_composition, tables)
            base_alpha = kernel.residual_energy(t, density, x, tables)
            residual_chemical_potential = (plus_moles * plus_alpha - base_alpha) / perturbation
        ln_phi.append(residual_chemical_potential - ln_z)
    return ln_phi


def _perturbed_mole_energy(
    t: float,
    density: float,
    x: list[float],
    component: int,
    change: float,
    tables: kernel.Tables,
) -> float:
    """``n alpha^r`` after perturbing one component at constant volume."""
    moles = 1.0 + change
    composition = _perturb_composition(x, component, change, moles)
    return moles * kernel.residual_energy(t, density * moles, composition, tables)


def _perturb_composition(
    x: list[float], component: int, change: float, total: float
) -> list[float]:
    """Normalize a composition after perturbing one component on a one-mole basis."""
    perturbed = [0.0] * (kernel.MAX_COMPONENTS + 1)
    for i in range(1, kernel.MAX_COMPONENTS + 1):
        perturbed[i] = x[i] / total
    perturbed[component] = (x[component] + change) / total
    return perturbed
