"""``reactions.reactive_ps_flash`` - the reactive PS flash as a model.

The pure-Python implementation, the twin of ``crates/azoth-reactions/src/
reactive_ps_flash.rs``. The loop is
:func:`azoth.reactions.reference._reactive_ph_flash.solve_entropy_spec`, and everything it
walks over is a piece the namespace already carries: the reactive TP flash for the inner step,
and ``azoth.eos``' molar entropy and heat capacity for the state.

**SRK, and the vapour root on every phase**, for the reason the PH model gives.

**The specification is the fluid's total absolute entropy, J/K.** It is compared directly
with the inner flash's entropy; there is no formation-inventory convention.
"""

from __future__ import annotations

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ReactivePsFlashResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import IdealGasModel, molar_enthalpy_entropy
from azoth.eos import ps_flash as eos_ps_flash
from azoth.eos.components import entry, from_names
from azoth.reactions.reference import _tables
from azoth.reactions.reference._linalg import rank_of_integer_matrix
from azoth.reactions.reference._reactive_ph_flash import PsState, solve_entropy_spec
from azoth.reactions.reference.reactive_tp_flash import _element_matrix
from azoth.reactions.reference.reactive_tp_flash import reactive_tp_flash as tp_flash

__all__ = ["reactive_ps_flash"]


def _spec() -> dict[str, object]:
    """The generated spec, imported here so the module has no import-time cycle."""
    from azoth._models_gen import model

    return model("reactions.reactive_ps_flash")


def _si(spec: dict[str, object], name: str, value: float | Q) -> float:
    """A declared input as its SI magnitude, quantity or not."""
    from azoth.reactions.reference.chemical_equilibrium import _si as shared

    return shared(spec, name, value)


def reactive_ps_flash(
    components: list[str],
    T: Q,
    P: Q,
    moles: list[Q],
    entropy: Q,
    max_phases: float,
    cubic: str | None = None,
) -> ReactivePsFlashResult:
    """The temperature at which a reactive fluid's entropy matches a specification.

    Args:
        components: the substances the fluid is made of, by name. **A charged one is
            refused**, because the inner flash's ionic branch is blocked on the upstream phase
            state issue.
        T: the temperature the search starts from.
        P: absolute pressure, held fixed while the temperature moves.
        moles: the overall component amounts, the same input ``reactive_tp_flash`` takes.
        entropy: **the total entropy specification**, compared with the flashed state's
            entropy directly.
        max_phases: the inner flash's phase ceiling.
        cubic: the cubic the fluid and its inner ``reactive_tp_flash`` are flashed with.
            Omitted means ``"srk"``.

    Returns:
        The temperature, whether the loop converged, and the passes it cost.

    Raises:
        InvalidInputError: for a charged component, a shape disagreement, or a component the
            databank does not carry.
        OutOfRangeError: for a temperature, pressure or ceiling the spec bounds.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = reactive_ps_flash(
        ...     ["CO", "water", "CO2", "hydrogen"],
        ...     q(500.0, "K"),
        ...     q(1.0, "bar"),
        ...     [q(0.25, "mol")] * 4,
        ...     q(36.87564406709486, "J/K"),
        ...     2.0,
        ... )
        >>> round(float(r.temperature.magnitude), 3)
        600.000
    """
    spec = _spec()
    checks = checks_for(spec)
    warnings: list[Warning] = []
    temperature = input_to_si(spec, "T", T)
    pressure = input_to_si(spec, "P", P)
    ceiling = int(max_phases)

    apply_checks(
        checks.on_input,
        {"T": temperature, "P": pressure, "max_phases": float(ceiling)}.get,
        warnings,
    )

    if not components:
        raise InvalidInputError("components", "a fluid with no component has no state")
    if len(components) != len(moles):
        raise InvalidInputError(
            "moles", f"{len(moles)} entry(ies) against {len(components)} component(s)"
        )
    if not moles:
        raise InvalidInputError("moles", "the feed holds no component")

    specified = input_to_si(spec, "entropy", entropy)
    amounts = [_si(spec, "moles", value) for value in moles]
    total_moles = sum(amounts)
    if total_moles <= 0.0:
        raise InvalidInputError("moles", "the feed holds no moles")

    charges = []
    for name in components:
        charge = _tables.ionic_charge(name)
        if charge is None:
            raise InvalidInputError(
                "components",
                f"`{name}` has no row in the component databank, so its charge is unknown",
            )
        charges.append(charge)
    has_ions = any(charge != 0.0 for charge in charges)

    fluid = from_names(list(components), eos="srk" if cubic is None else cubic)
    coefficients = []
    for name in components:
        cp = entry(name).cp
        if cp is None:
            raise InvalidInputError(
                "components",
                f"`{name}` has no heat-capacity polynomial, so its entropy cannot be "
                f"evaluated at a trial temperature",
            )
        coefficients.append(cp)

    ideal = IdealGasModel(
        cp_a=tuple(c[0] for c in coefficients),
        cp_b=tuple(c[1] for c in coefficients),
        cp_c=tuple(c[2] for c in coefficients),
        cp_d=tuple(c[3] for c in coefficients),
        cp_e=tuple(c[4] for c in coefficients),
    )

    if not has_ions:
        matrix = _element_matrix(list(components))
        independent_reactions = len(components) - rank_of_integer_matrix(matrix)
        could_have_vle = any(
            component.Tc.to("K").magnitude > temperature for component in fluid.components
        )
        if independent_reactions == 0 and could_have_vle:
            composition = [amount / total_moles for amount in amounts]
            flashed = eos_ps_flash(
                fluid,
                ideal,
                _quantity(pressure, "Pa"),
                _quantity(specified / total_moles, "J/(mol*K)"),
                composition,
            )
            return ReactivePsFlashResult(
                temperature=flashed.T,
                converged=True,
                outer_iterations=1,
                total_inner_iterations=0,
                warnings=tuple(warnings),
            )

    def inner(trial: float) -> PsState:
        """The inner flash at a trial temperature: its passes, entropy and heat capacity."""
        outcome = tp_flash(list(components), _quantity(trial, "K"), P, moles, float(ceiling), cubic)
        value = 0.0
        heat_capacity = 0.0
        for row in outcome.phase_moles:
            held = sum(float(item.to("mol").magnitude) for item in row)
            if held <= 0.0:
                continue
            composition = [float(item.to("mol").magnitude) / held for item in row]
            z = _compressibility(fluid, trial, pressure, composition)
            state = molar_enthalpy_entropy(
                fluid, ideal, _quantity(trial, "K"), _quantity(pressure, "Pa"), composition, z
            )
            value += held * float(state.s.to("J/(mol*K)").magnitude)
            heat_capacity += held * float(state.cp.to("J/(mol*K)").magnitude)
        return PsState(
            iterations=outcome.total_iterations,
            entropy=value,
            cp=heat_capacity,
        )

    outcome = solve_entropy_spec(temperature, specified, inner)
    return ReactivePsFlashResult(
        temperature=from_si(outcome.temperature, "K"),
        converged=outcome.converged,
        outer_iterations=outcome.outer_iterations,
        total_inner_iterations=outcome.total_inner_iterations,
        warnings=tuple(warnings),
    )


def _quantity(magnitude: float, unit: str) -> Q:
    """A pint quantity, built without importing the registry into this module's namespace."""
    import azoth

    return azoth.ureg.Quantity(magnitude, unit)


def _compressibility(fluid: object, temperature: float, pressure: float, z: list[float]) -> float:
    """The cubic's vapour root at a composition, which is the root every phase takes."""
    from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

    reduced = reduced_parameters(fluid, temperature, pressure)  # type: ignore[arg-type]
    return float(phase_state(reduced, fluid.kij, z, liquid=False).z)  # type: ignore[attr-defined]
