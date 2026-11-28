"""``eos.mercury_hydrocarbon_bip`` - the mercury-hydrocarbon interaction parameter.

Spec: ``specs/calcs/eos/mercury_hydrocarbon_bip.toml``, which records the eligibility
gate and why an ineligible pair is a returned ``0.0`` rather than a refusal.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import MercuryHydrocarbonBipResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.mercury_hydrocarbon_bip"

#: The source's six ``(A, B, C)`` rows, keyed by the category and the cubic set.
COEFFICIENTS: dict[tuple[str, str], tuple[float, float, float]] = {
    ("paraffinic", "srk_twu"): (-0.00041, -0.00025, 0.17611),
    ("naphthenic", "srk_twu"): (0.00140, -0.00452, -0.06382),
    ("aromatic", "srk_twu"): (0.00313, -0.00693, -0.48925),
    ("paraffinic", "pr_mc"): (-0.00041, -0.00038, 0.17513),
    ("naphthenic", "pr_mc"): (0.00117, -0.00432, -0.00973),
    ("aromatic", "pr_mc"): (0.00296, -0.00666, -0.46288),
}

HYDROCARBON_TYPES = frozenset({"paraffinic", "naphthenic", "aromatic"})
CUBIC_SETS = frozenset({"srk_twu", "pr_mc"})


def mercury_hydrocarbon_bip(
    normal_boiling_point: Q,
    molar_mass: Q,
    hydrocarbon_type: str,
    cubic: str,
) -> MercuryHydrocarbonBipResult:
    """The mercury-hydrocarbon interaction parameter from the Tb/MW correlation.

    Args:
        normal_boiling_point: the hydrocarbon's normal boiling point.
        molar_mass: the hydrocarbon's molar mass.
        hydrocarbon_type: ``paraffinic``, ``naphthenic`` or ``aromatic``.
        cubic: ``srk_twu`` or ``pr_mc``.

    Returns:
        The estimated kij and whether the pair satisfies the source's gates.

    Raises:
        InvalidInputError: if either enum names an unsupported value.
        OutOfRangeError: if the molar mass is not positive or the boiling point is
            negative. A zero boiling point is the source's ineligibility boundary and is
            returnable.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = mercury_hydrocarbon_bip(
        ...     q(444.67, "K"), q(0.14, "kg/mol"), "paraffinic", "srk_twu"
        ... )
        >>> r.eligible
        True
        >>> round(r.kij, 12)
        -0.0412047
    """
    if hydrocarbon_type not in HYDROCARBON_TYPES:
        raise InvalidInputError(
            "hydrocarbon_type",
            f"unknown hydrocarbon type {hydrocarbon_type!r}; expected one of "
            f"{sorted(HYDROCARBON_TYPES)}",
        )
    if cubic not in CUBIC_SETS:
        raise InvalidInputError(
            "cubic", f"unknown cubic set {cubic!r}; expected one of {sorted(CUBIC_SETS)}"
        )

    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "normal_boiling_point": input_to_si(spec, "normal_boiling_point", normal_boiling_point),
        "molar_mass": input_to_si(spec, "molar_mass", molar_mass),
    }
    apply_checks(checks.on_input, values.get, warnings)

    tb = values["normal_boiling_point"]
    mw = values["molar_mass"] * 1000.0
    eligible = mw > 30.07 and tb > 0.0
    a, b, c = COEFFICIENTS[(hydrocarbon_type, cubic)]
    kij = a * tb + b * mw + c if eligible else 0.0

    apply_checks(checks.derived, lambda name: kij if name == "kij" else None, warnings)

    return MercuryHydrocarbonBipResult(kij=kij, eligible=eligible, warnings=tuple(warnings))
