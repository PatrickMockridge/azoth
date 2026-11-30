"""``eos.bns_phase`` - the Burgoyne-Nielsen-Stanko phase state.

Spec: ``specs/models/eos/bns_phase.toml``. NeqSim's ``PhaseBNS`` is Peng-Robinson with
per-component ``omega_a``/``omega_b``, a fixed ten-pair temperature-dependent BIP table
(``kij = k0 + slope*Tc_pair/T``, ``CLASSIC_T2``) and a volume translation
``c_i = vshift_i*b_i``. The component order is the class's: CO2, H2S, N2, H2, HC, He.
"""

from __future__ import annotations

from collections.abc import Sequence
from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BnsPhaseResult
from azoth.core.units import Q, from_si, input_to_si, ureg
from azoth.core.warnings import Warning
from azoth.eos.cubic import PR
from azoth.eos.mixture import Component, Mixture
from azoth.eos.reference._association import R
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters

MODEL_ID = "eos.bns_phase"
_PHASES = {"liquid": True, "vapour": False}

#: The class's fixed component order and ten-pair table.
_HYDROCARBON_INDEX = 4
_HELIUM_INDEX = 5
_PAIRS = ((4, 0), (4, 1), (4, 2), (4, 3), (0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3))
_CONSTS = (
    -0.145561,
    0.16852,
    -0.108,
    -0.0620119,
    0.248638,
    -0.25,
    -0.247153,
    -0.204414,
    0.0,
    -0.166253,
)
_SLOPES = (
    0.276572,
    -0.122378,
    0.0605506,
    0.0427873,
    -0.138185,
    0.11602,
    0.16377,
    0.234417,
    0.0,
    0.0788129,
)


def _deg_r_to_k(deg_r: float) -> float:
    return deg_r * 5.0 / 9.0


def _spec() -> dict[str, Any]:
    from azoth import _models_gen

    return _models_gen.model(MODEL_ID)


def _vector_si(values: Sequence[Any], spec: dict[str, Any], name: str) -> list[float]:
    """A vector in SI magnitudes, accepting quantities or already-SI floats.

    The public wrapper hands quantities to the reference backend and the generated
    model cases hand SI magnitudes to both; one reader takes both. **A quantity entry
    goes through `input_to_si`, the same boundary the generated Rust bridge uses for
    that vector** - so a non-finite entry is refused with the same error and the same
    input name on both backends rather than reaching arithmetic that cannot carry it.
    """
    out: list[float] = []
    for value in values:
        if isinstance(value, ureg.Quantity):
            out.append(input_to_si(spec, name, value))
        else:
            out.append(float(value))
    return out


def bns_phase(
    tc: Sequence[float],
    pc: Sequence[float],
    acentric_factor: Sequence[float],
    omega_a: Sequence[float],
    omega_b: Sequence[float],
    volume_shift: Sequence[float],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> BnsPhaseResult:
    """One BNS phase's state.

    The six vectors are in the class's fixed order; ``x`` is over the same slots.
    ``mixing_rule`` is fixed at ``CLASSIC_T2`` and the volume correction at ``True``,
    as ``SystemBnsEos`` sets them.

    Raises:
        InvalidInputError: for vectors of differing lengths, a composition of the wrong
            length or sum, or a root spelling the model does not have.
        OutOfRangeError: if ``T`` or ``P`` is not positive, or a vector entry is not
            finite.
    """
    spec = _spec()
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks_for(spec).on_input, {"T": t_si, "P": p_si}.get, warnings)

    tc_si = _vector_si(tc, spec, "tc")
    pc_si = _vector_si(pc, spec, "pc")
    acf = _vector_si(acentric_factor, spec, "acentric_factor")
    omega_a_si = _vector_si(omega_a, spec, "omega_a")
    omega_b_si = _vector_si(omega_b, spec, "omega_b")
    volume_shift_si = _vector_si(volume_shift, spec, "volume_shift")
    x_si = _vector_si(x, spec, "x")

    n = len(tc_si)
    for name, values in (
        ("pc", pc_si),
        ("acentric_factor", acf),
        ("omega_a", omega_a_si),
        ("omega_b", omega_b_si),
        ("volume_shift", volume_shift_si),
    ):
        if len(values) != n:
            raise InvalidInputError(name, f"{name!r} has {len(values)} entries but 'tc' has {n}")
    if compressed_phase not in _PHASES:
        raise InvalidInputError(
            "compressed_phase",
            f"is {compressed_phase!r}; the roots this model has are {sorted(_PHASES)}",
        )
    if len(x_si) != n:
        raise InvalidInputError(
            "x", f"a mixture of {n} components needs {n} mole fractions, but x has {len(x_si)}"
        )
    if any(value < 0.0 for value in x_si):
        raise InvalidInputError("x", "a mole fraction cannot be negative")
    total = sum(x_si)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "x",
            f"the mole fractions sum to {total}, not to one. Renormalising them here would "
            "make a composition error invisible in every number downstream, so it is "
            "refused instead",
        )

    components = tuple(
        Component(
            Tc=ureg.Quantity(tc_si[i], "K"),
            Pc=ureg.Quantity(pc_si[i], "Pa"),
            omega=acf[i],
        )
        for i in range(n)
    )
    mixture = Mixture(components=components)
    base = [[0.0 for _ in range(n)] for _ in range(n)]
    slope = [[0.0 for _ in range(n)] for _ in range(n)]
    if n > _HYDROCARBON_INDEX:
        hc_tc = tc_si[_HYDROCARBON_INDEX]
        tcs_pair = (
            hc_tc,
            hc_tc,
            hc_tc,
            hc_tc,
            _deg_r_to_k(547.416),
            _deg_r_to_k(547.416),
            _deg_r_to_k(547.416),
            _deg_r_to_k(672.12),
            _deg_r_to_k(672.12),
            _deg_r_to_k(227.16),
        )
        for k, (i, j) in enumerate(_PAIRS):
            if i >= n or j >= n:
                continue
            base[i][j] = base[j][i] = _CONSTS[k]
            t1 = _SLOPES[k] * tcs_pair[k]
            slope[i][j] = slope[j][i] = t1
    kij = tuple(tuple(base[i][j] + slope[i][j] / t_si for j in range(n)) for i in range(n))

    reduced = reduced_parameters(mixture, t_si, p_si)
    warnings.extend(reduced.warnings)
    for i in range(n):
        reduced.a[i] *= omega_a_si[i] / PR.omega_a
        reduced.b[i] *= omega_b_si[i] / PR.omega_b
    state = phase_state(reduced, kij, list(x_si), liquid=_PHASES[compressed_phase])

    ln_phi = list(state.ln_phi)
    translation = 0.0
    for i in range(n):
        ln_phi[i] -= volume_shift_si[i] * reduced.b[i]
        translation += x_si[i] * volume_shift_si[i] * reduced.b[i] * R * t_si / p_si

    return BnsPhaseResult(
        z_factor=state.z,
        ln_phi=tuple(ln_phi),
        molar_volume=from_si(state.z * R * t_si / p_si, "m**3/mol"),
        translation=from_si(translation, "m**3/mol"),
        warnings=tuple(warnings),
    )
