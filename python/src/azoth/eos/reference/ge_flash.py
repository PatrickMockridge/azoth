"""``eos.ge_nrtl_flash`` - the isothermal flash of a cubic vapour over an NRTL liquid.

Spec: ``specs/models/eos/ge_nrtl_flash.toml``

NeqSim's ``SystemNRTL`` pairs ``PhaseSrkEos`` with ``PhaseGENRTL``, and the K-value its
gamma-phi iteration updates is ``K_i = phi_i^L / phi_i^V`` - see ``TPflash``'s
``sucsSubsGammaPhi``. For an activity-coefficient liquid ``phi_i^L`` is
``gamma_i P0_i / P``, which is :mod:`azoth.eos.reference.ge_nrtl_phase` exactly, so the
liquid half of this model is that model and the vapour half is the cubic.

The scaffold - Wilson K-values, the Rachford-Rice bracket and bisection, the
convergence measure, what a trivial solution is - is
:mod:`azoth.eos.reference._mixture_state`'s, shared with
:mod:`azoth.eos.reference.pt_flash`. What is here is the one line that differs.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math
from collections.abc import Callable, Sequence
from dataclasses import replace

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import GeFlashResult, Phase
from azoth.core.units import Q, input_to_si, quantity
from azoth.core.warnings import Warning
from azoth.eos.components import (
    ge_nrtl_phase_parameters,
    ge_unifac_phase_parameters,
    ge_van_laar_acid_phase_parameters,
    ge_wilson_phase_parameters,
    mixture_of,
)
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import (
    compositions,
    is_trivial,
    negative_flash_warning,
    normalise,
    phase_state,
    rachford_rice,
    rachford_rice_bounds,
    reduced_parameters,
    rms_delta,
    single_phase_warning,
    trivial_warning,
    wilson_k,
)
from azoth.eos.reference.ge_nrtl_phase import ge_nrtl_phase
from azoth.eos.reference.ge_unifac_phase import ge_unifac_phase
from azoth.eos.reference.ge_unifac_psrk_phase import ge_unifac_psrk_phase
from azoth.eos.reference.ge_van_laar_acid_phase import ge_van_laar_acid_phase
from azoth.eos.reference.ge_wilson_phase import ge_wilson_phase

MODEL_ID = "eos.ge_flash"

#: The ``ln K`` below which the iteration has found the trivial solution.
TRIVIAL_TOLERANCE = 1.0e-08

_HNO3_TC = 578.433819
_HNO3_PC = 107.435001e5
_HNO3_OMEGA = 0.849356
_TRACE_NAMES = ["CO2", "water", "nitric acid", "sulfuric acid"]


def _co2_water_kij(t: float) -> float:
    return 0.46851 - 98.73906 / t


def _co2_nitric_kij_from_density(density: float) -> float:
    density = min(max(density, 319.0), 1054.0)
    return 9.17377e-7 * density * density - 0.00132671 * density + 0.614188


def _co2_sulfuric_kij(t_celsius: float) -> float:
    return 0.13751412 - 0.00181899 * (t_celsius - 47.5)


def _pure_co2_density(t: float, p: float) -> float:
    mixture, _ = mixture_of(["CO2"], eos="srk")
    reduced = reduced_parameters(mixture, t, p)
    state_v = phase_state(reduced, mixture.effective_kij(t), [1.0], liquid=False)
    state_l = phase_state(reduced, mixture.effective_kij(t), [1.0], liquid=True)
    z = state_l.z if state_l.ln_phi[0] < state_v.ln_phi[0] else state_v.z
    molar_mass = mixture.components[0].molar_mass
    if molar_mass is None:
        raise InvalidInputError("components", "CO2 has no molar mass in the databank")
    volume = z * 8.3144621 * t / p - mixture.components[0].volume_shift_srk
    return molar_mass.to_base_units().magnitude / volume


def _carrier_mixture(names: list[str], t: float, p: float) -> Mixture:
    mixture, _ = mixture_of(names, eos="srk")
    components = list(mixture.components)
    key = [name.strip().lower() for name in names]

    def find(*needles: str) -> int | None:
        return next((i for i, name in enumerate(key) if name in needles), None)

    if (nitric := find("nitric acid", "hno3")) is not None:
        components[nitric] = replace(
            components[nitric],
            Tc=quantity(_HNO3_TC, "K"),
            Pc=quantity(_HNO3_PC, "Pa"),
            omega=_HNO3_OMEGA,
        )
    matrix = [list(row) for row in mixture.effective_kij(t)]
    co2, water = find("co2"), find("water")
    sulfuric = find("sulfuric acid", "sulphuric acid", "h2so4")

    def set_pair(i: int, j: int, value: float) -> None:
        matrix[i][j] = value
        matrix[j][i] = value

    if co2 is not None and water is not None:
        set_pair(co2, water, _co2_water_kij(t))
    if co2 is not None and nitric is not None:
        set_pair(
            co2,
            nitric,
            _co2_nitric_kij_from_density(_pure_co2_density(t, p)),
        )
        if water is not None:
            set_pair(nitric, water, 0.0)
    if co2 is not None and sulfuric is not None:
        set_pair(co2, sulfuric, _co2_sulfuric_kij(t - 273.15))
        if water is not None:
            set_pair(sulfuric, water, 0.0)
    return replace(
        mixture,
        components=tuple(components),
        kij=tuple(tuple(row) for row in matrix),
    )


def _trace_ln_phi(t: float, p: float, dominant_is_sulfuric: bool) -> list[float]:
    mixture = _carrier_mixture(_TRACE_NAMES, t, p)
    y = [
        0.999999,
        1.0e-8,
        1.0e-30 if dominant_is_sulfuric else 1.0e-10,
        1.0e-10 if dominant_is_sulfuric else 1.0e-30,
    ]
    total = sum(y)
    y = [value / total for value in y]
    reduced = reduced_parameters(mixture, t, p)
    return list(phase_state(reduced, mixture.effective_kij(t), y, liquid=False).ln_phi)


class _Carrier:
    """The state ``SystemVanLaarActivitySRK`` adds to the loop."""

    def __init__(self, names: list[str], t: float, p: float, z: list[float], total_moles: float):
        if not (math.isfinite(total_moles) and total_moles > 0.0):
            raise InvalidInputError(
                "total_moles",
                f"is {total_moles}; the carrier's trace-collapse thresholds are stated in "
                "moles, so the feed's amount must be finite and positive",
            )
        key = [name.strip().lower() for name in names]

        def find(*needles: str) -> int | None:
            return next((i for i, name in enumerate(key) if name in needles), None)

        def z_of(index: int | None) -> float:
            return z[index] if index is not None else 0.0

        self.co2 = find("co2")
        self.water = find("water")
        self.nitric = find("nitric acid", "hno3")
        self.sulfuric = find("sulfuric acid", "sulphuric acid", "h2so4")
        self.total_moles = total_moles
        self.initial_k: list[float | None] = [None] * len(names)
        if self.co2 is not None:
            self.initial_k[self.co2] = 1.0e20
        if self.water is not None:
            self.initial_k[self.water] = 1.0e-5
        if self.nitric is not None:
            self.initial_k[self.nitric] = 1.0e-10
        if self.sulfuric is not None:
            self.initial_k[self.sulfuric] = 1.0e-30
        self.clamp_nitric = (
            self.nitric if self.nitric is not None and z[self.nitric] > 1.0e-12 else None
        )
        trace = _trace_ln_phi(t, p, z_of(self.sulfuric) > z_of(self.nitric))
        trace_index = {name.lower(): i for i, name in enumerate(_TRACE_NAMES)}
        self.carrier_ln_phi: list[float | None] = [None] * len(names)
        for index, name in enumerate(key):
            needle = (
                "water"
                if name in ("water", "h2o")
                else "nitric acid"
                if name in ("nitric acid", "hno3")
                else "sulfuric acid"
                if name in ("sulfuric acid", "sulphuric acid", "h2so4")
                else None
            )
            if needle is not None and needle in trace_index:
                self.carrier_ln_phi[index] = trace[trace_index[needle]]


def ge_flash(
    components: Sequence[str],
    cubic: str,
    liquid_model: str,
    T: Q,
    P: Q,
    z: list[float],
    total_moles: float,
) -> GeFlashResult:
    """The isothermal flash of a mixture whose liquid is an NRTL phase.

    ``K_i = phi_i^L / phi_i^V``, where ``phi_i^L = gamma_i P0_i / P`` comes from
    :func:`azoth.eos.reference.ge_nrtl_phase` and ``phi_i^V`` from the cubic the
    mixture carries.

    Args:
        params: the resolved NRTL phase parameters, by component.
        cubic: the cubic the vapour is, by name. A gamma-phi flash is defined by the
            pair, so this is part of the model rather than the caller's convenience.
        T: absolute temperature.
        P: absolute pressure.
        z: the feed's mole fractions. Checked rather than renormalised.

    Returns:
        The vapour fraction, both compositions, the K-values, both sets of fugacity
        coefficients, the vapour root and the convergence report.

    Raises:
        InvalidInputError: if ``params``, ``mixture`` and ``z`` disagree in length, or
            ``z`` is not a composition.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
        SolverNotConvergedError: if the iteration hits its cap or a K-value becomes
            non-finite.

    Example:
        >>> import azoth
        >>> from azoth.eos.components import mixture_of
        >>> q = azoth.ureg.Quantity
        >>> names = ["CO2", "water", "nitric acid", "sulfuric acid"]
        >>> r = ge_flash(
        ...     names,
        ...     "srk",
        ...     "van_laar_acid",
        ...     q(273.15, "K"),
        ...     q(1.0e5, "Pa"),
        ...     [0.9090909090909091, 0.06363636363636363, 0.013636363636363636,
        ...      0.013636363636363636],
        ...     total_moles=1.0,
        ... )
        >>> r.phase.value
        'two_phase'
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    names = list(components)
    if liquid_model == "van_laar_acid":
        if cubic != "srk":
            raise InvalidInputError(
                "cubic",
                "SystemVanLaarActivitySRK is an SRK vapour model; its tuned nitric acid "
                "constants and acid interaction fits are SRK parameters",
            )
        mixture = _carrier_mixture(names, t_si, p_si)
    else:
        mixture, _ = mixture_of(names, eos=cubic)
    n = len(mixture.components)
    # The liquid's own parameters, resolved by whichever model is named. A model this
    # library does not carry is refused rather than defaulted.
    liquid_ln_phi: Callable[[list[float]], Sequence[float]]
    if liquid_model == "nrtl":
        nrtl = ge_nrtl_phase_parameters(names)
        liquid_ln_phi = lambda x: ge_nrtl_phase(nrtl, T, P, x).ln_phi  # noqa: E731
    elif liquid_model == "unifac":
        unifac = ge_unifac_phase_parameters(names)
        liquid_ln_phi = lambda x: ge_unifac_phase(unifac, T, P, x).ln_phi  # noqa: E731
    elif liquid_model == "wilson":
        wilson = ge_wilson_phase_parameters(names)
        liquid_ln_phi = lambda x: ge_wilson_phase(wilson, mixture, T, P, x).ln_phi  # noqa: E731
    elif liquid_model == "unifac_psrk":

        def liquid_ln_phi(x: list[float]) -> Sequence[float]:
            return ge_unifac_psrk_phase(list(names), T, P, x).ln_phi
    elif liquid_model == "van_laar_acid":
        acid = ge_van_laar_acid_phase_parameters(names)
        liquid_ln_phi = lambda x: ge_van_laar_acid_phase(acid, T, P, x).ln_phi  # noqa: E731
    else:
        raise InvalidInputError(
            "liquid_model",
            f"`{liquid_model}` is not an activity-coefficient phase this library carries; "
            "the five are nrtl, unifac, wilson, unifac_psrk and van_laar_acid",
        )
    z = list(z)
    if len(z) != n:
        raise InvalidInputError("z", f"a feed for {n} components has {len(z)} entries")
    if any(value < 0.0 for value in z):
        bad = next(i for i, value in enumerate(z) if value < 0.0)
        raise InvalidInputError("z", f"z[{bad}] is {z[bad]} but a mole fraction cannot be negative")
    if abs(sum(z) - 1.0) > 1.0e-09:
        raise InvalidInputError(
            "z",
            f"the feed's mole fractions sum to {sum(z)}, not to one. Renormalising them "
            "here would make a composition error invisible in every number downstream, "
            "so it is refused instead",
        )

    total_moles = (
        input_to_si(spec, "total_moles", total_moles)
        if hasattr(total_moles, "to_base_units")
        else float(total_moles)
    )
    if not (math.isfinite(total_moles) and total_moles > 0.0):
        raise InvalidInputError(
            "total_moles", f"is {total_moles}; a phase's amount must be finite and positive"
        )
    carrier = (
        _Carrier(names, t_si, p_si, z, total_moles) if liquid_model == "van_laar_acid" else None
    )

    min_t_over_tc = min(
        t_si / component.Tc.to_base_units().magnitude for component in mixture.components
    )
    apply_checks(checks.derived, {"min_t_over_tc": min_t_over_tc}.get, warnings)

    algorithm = spec["algorithm"]
    inner = algorithm["inner"]
    tolerance = float(algorithm["tolerance"])

    reduced = reduced_parameters(mixture, t_si, p_si)
    warnings.extend(reduced.warnings)
    kij = mixture.effective_kij(reduced.t_kelvin)

    k = wilson_k(mixture, t_si, p_si)
    if carrier is not None:
        for index, initial in enumerate(carrier.initial_k):
            if initial is not None:
                k[index] = initial
    iterations = 0
    residual = math.nan
    settled: str | None = None

    for step in range(1, int(algorithm["max_iterations"]) + 1):
        iterations = step

        # Both guards run *before* the Rachford-Rice solve, because both are cases
        # where the bracket is a division by zero: `K_i = 1` puts a pole at infinity,
        # and K-values all on one side of one put a bracket end there.
        if is_trivial(k, TRIVIAL_TOLERANCE):
            settled = "trivial"
            break
        # A K-value that is not finite and positive is the iteration diverging rather
        # than a state to diagnose: every path below treats the K-values as a
        # composition ratio, and `nan > 1.0` being false would otherwise report a
        # diverged iteration as a single-phase feed.
        if any(not math.isfinite(value) or value <= 0.0 for value in k):
            raise SolverNotConvergedError(iterations, residual, tolerance)
        bounds = rachford_rice_bounds(k)
        if bounds is None:
            settled = "all_vapour" if all(value > 1.0 for value in k) else "all_liquid"
            break

        beta = rachford_rice(z, k, bounds, inner["tolerance"], inner["max_iterations"])
        if carrier is not None:
            beta = min(max(beta, 1.0e-12), 1.0 - 1.0e-12)
        x, y = compositions(z, k, beta)
        if carrier is not None:
            x, y = normalise(x), normalise(y)

        # The one line that makes this a gamma-phi flash rather than `eos.pt_flash`:
        # the liquid's coefficients are the activity model's and the vapour's are the
        # cubic's.
        liquid_ln_phi_values = liquid_ln_phi(x)
        vapour = phase_state(reduced, kij, y, liquid=False)
        ln_phi_vapour = list(vapour.ln_phi)
        if carrier is not None and carrier.co2 is not None and y[carrier.co2] >= 0.80:
            for index, value in enumerate(carrier.carrier_ln_phi):
                if value is not None:
                    ln_phi_vapour[index] = value

        if carrier is None:
            ln_k_new = [
                left - right
                for left, right in zip(liquid_ln_phi_values, ln_phi_vapour, strict=True)
            ]
            residual = rms_delta(ln_k_new, k)
            k = [math.exp(value) for value in ln_k_new]
        else:
            damping = 0.05 if min(beta, 1.0 - beta) < 1.0e-4 else 0.25
            deviation = 0.0
            next_k: list[float] = []
            for index in range(n):
                target = math.exp(liquid_ln_phi_values[index] - ln_phi_vapour[index])
                if index == carrier.clamp_nitric:
                    target = min(target, 0.45)
                old = k[index]
                if old > 0.0 and math.isfinite(old) and target > 0.0 and math.isfinite(target):
                    ln_old = math.log(old)
                    ln_new = ln_old + damping * (math.log(target) - ln_old)
                    deviation += abs(ln_new - ln_old)
                    next_k.append(math.exp(ln_new))
                else:
                    next_k.append(target)
            residual = deviation
            k = next_k

        if residual <= tolerance:
            break

    beta_out: float | None
    if settled == "trivial" or (settled is None and is_trivial(k, TRIVIAL_TOLERANCE)):
        # Stated *exactly* - x = y = z and K = 1 - rather than as the last iterate
        # that approached it, which is a function of where the bisection stopped on an
        # identically-zero function and is not reproducible.
        k = [1.0] * n
        x, y = list(z), list(z)
        phase = Phase.TRIVIAL
        beta_out = None
        warnings.append(trivial_warning())
    elif settled is not None:
        x, y = list(z), list(z)
        phase = Phase.ALL_VAPOUR if settled == "all_vapour" else Phase.ALL_LIQUID
        beta_out = None
        warnings.append(single_phase_warning(phase))
    elif residual > tolerance:
        raise SolverNotConvergedError(iterations, residual, tolerance)
    else:
        bounds = rachford_rice_bounds(k)
        if bounds is None:  # pragma: no cover - guarded above
            raise SolverNotConvergedError(iterations, residual, tolerance)
        beta_out = rachford_rice(z, k, bounds, inner["tolerance"], inner["max_iterations"])
        x, y = compositions(z, k, beta_out)
        if carrier is not None:
            x, y = normalise(x), normalise(y)
        if beta_out < 0.0:
            phase = Phase.ALL_LIQUID
        elif beta_out > 1.0:
            phase = Phase.ALL_VAPOUR
        else:
            phase = Phase.TWO_PHASE
        if phase is not Phase.TWO_PHASE:
            warnings.append(negative_flash_warning(phase, beta_out))

    # `SystemVanLaarActivitySRK.finishGammaPhiFlash` collapses a numerical trace phase
    # before it tests the fugacity consistency: a phase holding at most `1e-5` of the
    # feed, at most `5` moles of water and acid, and at most `1e-5` moles of sulfuric
    # acid is not a phase.
    if (
        carrier is not None
        and phase is Phase.TWO_PHASE
        and beta_out is not None
        and min(beta_out, 1.0 - beta_out) <= 1.0e-5
    ):
        small = x if beta_out <= 0.5 else y
        small_moles = min(beta_out, 1.0 - beta_out) * carrier.total_moles
        acid_water = sum(
            small[index] * small_moles
            for index in (carrier.water, carrier.nitric, carrier.sulfuric)
            if index is not None
        )
        sulfuric = small[carrier.sulfuric] * small_moles if carrier.sulfuric is not None else 0.0
        if acid_water <= 5.0 and sulfuric <= 1.0e-5:
            beta_out = None
            x, y = list(z), list(z)
            k = [1.0] * n
            phase = Phase.ALL_VAPOUR

    # The one state the result reports, at the compositions actually returned.
    liquid_ln_phi_values = liquid_ln_phi(x)
    vapour = phase_state(reduced, kij, y, liquid=False)
    ln_phi_vapour = list(vapour.ln_phi)
    if carrier is not None and carrier.co2 is not None and y[carrier.co2] >= 0.80:
        for index, value in enumerate(carrier.carrier_ln_phi):
            if value is not None:
                ln_phi_vapour[index] = value

    return GeFlashResult(
        vapour_fraction=beta_out,
        x=tuple(x),
        y=tuple(y),
        k=tuple(k),
        ln_phi_liquid=tuple(liquid_ln_phi_values),
        ln_phi_vapour=tuple(ln_phi_vapour),
        z_vapour=vapour.z,
        min_t_over_tc=min_t_over_tc,
        phase=phase,
        iterations=iterations,
        residual=residual,
        warnings=tuple(warnings),
    )
