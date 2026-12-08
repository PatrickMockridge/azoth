"""``eos.hydrogen_phase`` - the Leachman hydrogen phase state at a temperature and pressure.

Spec: ``specs/models/eos/hydrogen_phase.toml``. A multiparameter Helmholtz equation with a
Planck-Einstein ideal-gas part and polynomial, exponential and Gaussian residual terms, for
the three hydrogen spin-isomers (normal, para, ortho), in reduced variables ``tau = Tc/T``
and ``delta = rho/rho_c``.

This is the pure-Python reference: a second, independent expression of the same physics
as the Rust kernel, held to it by ``test_cross_impl.py``. The coefficient tables and the
Helmholtz evaluation live in ``_leachman_kernel``, shared with the phase surface.
"""

from __future__ import annotations

from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HydrogenPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._leachman_kernel import (
    _TYPES,
    _properties,
    _solve_density,
    _solve_density_dense,
)

MODEL_ID = "eos.hydrogen_phase"


def hydrogen_phase(
    T: Q, P: Q, hydrogen_type: str = "normal", compressed_phase: str = "vapour"
) -> HydrogenPhaseResult:
    """The Leachman hydrogen phase state at a temperature and pressure.

    Args:
        T: absolute temperature.
        P: absolute pressure.
        hydrogen_type: the spin-isomer, one of ``normal``, ``para`` or ``ortho``.
        compressed_phase: which root of the isotherm is wanted. Below the critical
            temperature the two are different states at the same temperature and pressure -
            at 13.8 K and 7042 Pa they are ``Z = 0.985`` and ``Z = 0.0016``.

    Raises:
        OutOfRangeError: if ``T`` or ``P`` is not positive, or the dense root was asked for
            at a state whose dense root is outside the range the equation is fitted to.
        InvalidInputError: if ``hydrogen_type`` is not a known isomer, or
            ``compressed_phase`` is neither ``liquid`` nor ``vapour``.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    ht = hydrogen_type.strip().lower()
    if ht not in _TYPES:
        raise InvalidInputError(
            "hydrogen_type",
            f"unknown hydrogen type {hydrogen_type!r}; expected normal, para or ortho",
        )

    if compressed_phase == "vapour":
        rho = _solve_density(t_si, p_si, ht)
    elif compressed_phase == "liquid":
        dense = _solve_density_dense(t_si, p_si, ht)
        if dense is None:
            raise OutOfRangeError(
                "compressed_phase",
                p_si,
                "the dense root was asked for, and this state has none within the density "
                "range the equation is fitted to: the isotherm does not cross the pressure "
                "there below the ceiling the solve brackets from. `vapour` is the root such a "
                "state is on.",
            )
        rho = dense
    else:
        raise InvalidInputError(
            "compressed_phase",
            f"{compressed_phase!r}; expected `liquid` or `vapour`",
        )
    props = _properties(t_si, rho, ht)

    return HydrogenPhaseResult(
        z_factor=props["z"],
        u=from_si(props["u"], "J/mol"),
        h=from_si(props["h"], "J/mol"),
        s=from_si(props["s"], "J/(mol*K)"),
        cv=from_si(props["cv"], "J/(mol*K)"),
        cp=from_si(props["cp"], "J/(mol*K)"),
        g=from_si(props["g"], "J/mol"),
        warnings=tuple(warnings),
    )
