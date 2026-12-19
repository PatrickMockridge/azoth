"""``eos.eos_cg_vu_flash`` - pure-component EOS-CG volume/internal-energy flash."""

from __future__ import annotations

import math
from typing import Any

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import EosCgVuFlashResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.components import component as _component
from azoth.eos.reference import _eos_cg as eos

MODEL_ID = "eos.eos_cg_vu_flash"
TOLERANCE = 1.0e-8
MAX_ROOT_ITERATIONS = 80
BRACKET_SEARCH_ITERATIONS = 24
T_SCAN_POINTS = 60

Root = tuple[float, float, float]
Pair = tuple[Root, Root]


def _props(t: float, d: float, x: list[float]) -> dict[str, float] | None:
    if not (t > 0.0 and math.isfinite(t) and d > 0.0 and math.isfinite(d)):
        return None
    try:
        p = eos.properties(t, d, x)
    except (ValueError, ZeroDivisionError, OverflowError):
        return None
    if not all(math.isfinite(p[k]) for k in ("p", "u", "g")):
        return None
    return p


def _roots_at(t: float, pressure_bar: float, x: list[float], gas_scan: bool) -> list[Root]:
    target = pressure_bar * 100.0
    if gas_scan:
        d = eos.phase_density(False, t, target, x)
        if d is not None and d > 0.0 and math.isfinite(d):
            p, dp = eos.pressure_at(t, d, x)
            if abs(p - target) <= 1.0e-6 * max(target, 1.0) and dp > 0.0:
                props = _props(t, d, x)
                if props is not None:
                    return [(d, props["u"], props["g"])]
    else:
        d = eos.phase_density(True, t, target, x)
        if d is not None and d > 5.0 and math.isfinite(d):
            p, dp = eos.pressure_at(t, d, x)
            if abs(p - target) <= 1.0e-6 * max(target, 1.0) and dp > 0.0:
                props = _props(t, d, x)
                if props is not None:
                    return [(d, props["u"], props["g"])]
    if gas_scan:
        densities = [10.0 ** (-3.0 + 3.698970004336408 * i / 39.0) for i in range(40)]
    else:
        densities = [5.0 + 55.0 * i / 39.0 for i in range(40)]
    roots = []
    previous = None
    for d in densities:
        p, dp = eos.pressure_at(t, d, x)
        if not (math.isfinite(p) and math.isfinite(dp)):
            previous = None
            continue
        residual = p - target
        if previous is not None and residual * previous[1] < 0.0:
            lo, hi = previous[0], d
            f_lo = previous[1]
            for _ in range(40):
                mid = 0.5 * (lo + hi)
                pm, _ = eos.pressure_at(t, mid, x)
                fm = pm - target
                if f_lo * fm <= 0.0:
                    hi = mid
                else:
                    lo = mid
                    f_lo = fm
            root = 0.5 * (lo + hi)
            _, dpr = eos.pressure_at(t, root, x)
            if dpr > 0.0:
                props = _props(t, root, x)
                if props is not None:
                    roots.append((root, props["u"], props["g"]))
        previous = (d, residual)
    return roots


def _stable_pair(t: float, pressure_bar: float, x: list[float]) -> Pair | None:
    gas_roots = _roots_at(t, pressure_bar, x, True)
    liquid_roots = _roots_at(t, pressure_bar, x, False)
    if not gas_roots or not liquid_roots:
        return None
    gas, liquid = gas_roots[0], liquid_roots[-1]
    if gas[0] >= 0.5 * liquid[0]:
        return None
    return gas, liquid


def _bisect_saturation(
    pressure_bar: float, a_t: float, a_f: float, b_t: float, x: list[float]
) -> tuple[float, Root, Root] | None:
    lo, hi = a_t, b_t
    f_lo = a_f
    for _ in range(50):
        mid = 0.5 * (lo + hi)
        pair = _stable_pair(mid, pressure_bar, x)
        if pair is None:
            break
        f_mid = pair[1][2] - pair[0][2]
        if f_lo * f_mid <= 0.0:
            hi = mid
        else:
            lo = mid
            f_lo = f_mid
    t = 0.5 * (lo + hi)
    pair = _stable_pair(t, pressure_bar, x)
    if pair is None:
        return None
    return t, pair[0], pair[1]


def _saturation_at(
    pressure_bar: float, x: list[float], t_triple: float, t_crit: float
) -> tuple[float, Root, Root] | None:
    if not (pressure_bar > 0.0 and t_crit > t_triple):
        return None
    span = t_crit - 0.05 - t_triple
    if span <= 0.0:
        return None
    step = max(1.0, span / T_SCAN_POINTS)
    temperature = t_crit - 0.05
    previous = None
    for _ in range(T_SCAN_POINTS + 1):
        if temperature <= t_triple:
            break
        pair = _stable_pair(temperature, pressure_bar, x)
        if pair is not None:
            f = pair[1][2] - pair[0][2]
            if previous is not None and f * previous[1] < 0.0:
                return _bisect_saturation(pressure_bar, previous[0], previous[1], temperature, x)
            previous = (temperature, f)
        temperature -= step
    return None


def _saturation_near(
    pressure_bar: float, guess: float, x: list[float], t_triple: float, t_crit: float
) -> tuple[float, Root, Root] | None:
    span = t_crit - 0.05 - t_triple
    step = max(1.0, span / T_SCAN_POINTS)
    previous = None
    for index in range(-7, 8):
        temperature = min(max(guess + index * step, t_triple), t_crit - 0.05)
        pair = _stable_pair(temperature, pressure_bar, x)
        if pair is None:
            continue
        f = pair[1][2] - pair[0][2]
        if previous is not None and f * previous[1] < 0.0:
            return _bisect_saturation(pressure_bar, previous[0], previous[1], temperature, x)
        previous = (temperature, f)
    return _saturation_at(pressure_bar, x, t_triple, t_crit)


def _outside_envelope(
    target_v: float,
    pressure_bar: float,
    x: list[float],
    triple_p: float,
    critical_p: float,
    triple_t: float,
    t_crit: float,
) -> bool:
    if pressure_bar >= critical_p:
        return True
    if pressure_bar <= triple_p:
        return False
    saturation = _saturation_at(pressure_bar, x, triple_t, t_crit)
    if saturation is None:
        return False
    gas, liquid = saturation[1], saturation[2]
    gas_v = 1.0 / (gas[0] * 1000.0)
    liquid_v = 1.0 / (liquid[0] * 1000.0)
    if gas_v - liquid_v <= TOLERANCE * max(gas_v, 1.0e-30):
        return False
    tolerance = TOLERANCE * max(abs(target_v), abs(gas_v), 1.0e-30)
    return target_v < liquid_v - tolerance or target_v > gas_v + tolerance


def _single_eval(t: float, density: float, target_u: float, x: list[float]) -> Root | None:
    props = _props(t, density, x)
    if props is None or props["p"] <= 0.0:
        return None
    return t, props["p"] / 100.0, props["u"] - target_u


def _meets_energy(residual: float, target_u: float) -> bool:
    return abs(residual) <= TOLERANCE * max(abs(target_u), 1.0)


def _bracket_single(
    initial: Root, direction: float, density: float, target_u: float, x: list[float]
) -> Pair | None:
    previous = initial
    step = max(1.0, 0.02 * initial[0])
    for _ in range(BRACKET_SEARCH_ITERATIONS):
        temperature = min(max(initial[0] + direction * step, 50.0), 5000.0)
        if temperature == previous[0]:
            break
        candidate = _single_eval(temperature, density, target_u, x)
        if candidate is None:
            valid = previous
            invalid = temperature
            for _ in range(MAX_ROOT_ITERATIONS):
                mid = 0.5 * (valid[0] + invalid)
                if mid == valid[0] or mid == invalid:
                    break
                trial = _single_eval(mid, density, target_u, x)
                if trial is None:
                    invalid = mid
                else:
                    valid = trial
            if (valid[2] > 0.0) != (initial[2] > 0.0):
                return initial, valid
            break
        if (candidate[2] > 0.0) != (initial[2] > 0.0):
            return initial, candidate
        previous = candidate
        step *= 1.8
    return None


def _interpolate(lower: Root, upper: Root) -> float:
    trange = upper[0] - lower[0]
    rrange = upper[2] - lower[2]
    if rrange == 0.0:
        return 0.5 * (lower[0] + upper[0])
    temperature = lower[0] - lower[2] * trange / rrange
    margin = 1.0e-12 * max(abs(trange), 1.0)
    if (
        not math.isfinite(temperature)
        or temperature <= lower[0] + margin
        or temperature >= upper[0] - margin
    ):
        return 0.5 * (lower[0] + upper[0])
    return temperature


def _single_phase(
    density: float,
    target_v: float,
    target_u: float,
    initial_temperature: float,
    x: list[float],
    triple_p: float,
    critical_p: float,
    triple_t: float,
    t_crit: float,
) -> tuple[Root, float] | None:
    initial_temperature = min(max(initial_temperature, 50.0), 5000.0)
    initial = _single_eval(initial_temperature, density, target_u, x)
    if initial is None:
        return None

    def stable(candidate: Root) -> bool:
        return _meets_energy(candidate[2], target_u) and _outside_envelope(
            target_v,
            candidate[1],
            x,
            triple_p,
            critical_p,
            triple_t,
            t_crit,
        )

    if _meets_energy(initial[2], target_u) and stable(initial):
        return initial, abs(initial[2]) / max(abs(target_u), 1.0)
    preferred = -1.0 if initial[2] > 0.0 else 1.0
    bracket = _bracket_single(initial, preferred, density, target_u, x) or _bracket_single(
        initial, -preferred, density, target_u, x
    )
    if bracket is None:
        return None
    lower, upper = bracket
    best = lower if abs(lower[2]) <= abs(upper[2]) else upper
    for _ in range(MAX_ROOT_ITERATIONS):
        candidate = _single_eval(_interpolate(lower, upper), density, target_u, x)
        if candidate is None:
            return None
        if abs(candidate[2]) < abs(best[2]):
            best = candidate
        if _meets_energy(candidate[2], target_u) and stable(candidate):
            return candidate, abs(candidate[2]) / max(abs(target_u), 1.0)
        if (candidate[2] > 0.0) == (lower[2] > 0.0):
            lower = candidate
        else:
            upper = candidate
    if _meets_energy(best[2], target_u) and stable(best):
        return best, abs(best[2]) / max(abs(target_u), 1.0)
    return None


def _sat_candidate(
    pressure: float,
    target_v: float,
    target_u: float,
    x: list[float],
    triple_t: float,
    t_crit: float,
    guess: float | None,
) -> dict[str, Any] | None:
    saturation = (
        _saturation_near(pressure, guess, x, triple_t, t_crit) if guess is not None else None
    )
    if saturation is None:
        saturation = _saturation_at(pressure, x, triple_t, t_crit)
    if saturation is None:
        return None
    t, gas, liquid = saturation
    diff = gas[1] - liquid[1]
    scale = max(abs(gas[1]), abs(liquid[1]), 1.0)
    if not math.isfinite(diff) or abs(diff) < TOLERANCE * scale:
        return None
    beta = (target_u - liquid[1]) / diff
    if not math.isfinite(beta):
        return None
    gas_v = 1.0 / (gas[0] * 1000.0)
    liquid_v = 1.0 / (liquid[0] * 1000.0)
    molar_v = beta * gas_v + (1.0 - beta) * liquid_v
    if not math.isfinite(molar_v) or molar_v <= 0.0:
        return None
    energy_res = beta * gas[1] + (1.0 - beta) * liquid[1] - target_u
    return {
        "pressure": pressure,
        "temperature": t,
        "beta": beta,
        "vres": molar_v - target_v,
        "eres": energy_res,
        "physical": 0.0 <= beta <= 1.0,
    }


def _saturation_phase(
    target_v: float,
    target_u: float,
    x: list[float],
    triple_p: float,
    critical_p: float,
    triple_t: float,
    t_crit: float,
) -> tuple[dict[str, Any], float, float] | None:
    low = max(triple_p + 1.0e-6, 0.01)
    high = critical_p - max(critical_p * 1.0e-8, 1.0e-6)
    if not low < high:
        return None
    previous = None
    bracket = None
    guess = None
    for index in range(33):
        pressure = low + (high - low) * index / 32.0
        candidate = _sat_candidate(pressure, target_v, target_u, x, triple_t, t_crit, guess)
        if candidate is None:
            continue
        guess = candidate["temperature"]
        if candidate["physical"] and abs(candidate["vres"]) <= TOLERANCE * abs(target_v):
            return (
                candidate,
                abs(candidate["vres"]) / max(abs(target_v), 1.0e-30),
                abs(candidate["eres"]) / max(abs(target_u), 1.0),
            )
        if previous is not None:
            if (previous["vres"] > 0.0) != (candidate["vres"] > 0.0):
                bracket = (previous, candidate)
                break
            if candidate["physical"]:
                previous = candidate
        elif candidate["physical"]:
            previous = candidate
    if bracket is None:
        return None
    lower, upper = bracket
    best = lower if abs(lower["vres"]) <= abs(upper["vres"]) else upper
    for _ in range(MAX_ROOT_ITERATIONS):
        pressure = 0.5 * (lower["pressure"] + upper["pressure"])
        candidate = _sat_candidate(pressure, target_v, target_u, x, triple_t, t_crit, guess)
        if candidate is None:
            return None
        guess = candidate["temperature"]
        if candidate["physical"] and abs(candidate["vres"]) < abs(best["vres"]):
            best = candidate
        if candidate["physical"] and abs(candidate["vres"]) <= TOLERANCE * abs(target_v):
            return (
                candidate,
                abs(candidate["vres"]) / max(abs(target_v), 1.0e-30),
                abs(candidate["eres"]) / max(abs(target_u), 1.0),
            )
        if (candidate["vres"] > 0.0) == (lower["vres"] > 0.0):
            lower = candidate
        else:
            upper = candidate
    if best["physical"] and abs(best["vres"]) <= TOLERANCE * abs(target_v):
        return (
            best,
            abs(best["vres"]) / max(abs(target_v), 1.0e-30),
            abs(best["eres"]) / max(abs(target_u), 1.0),
        )
    return None


def eos_cg_vu_flash(
    component: str,
    molar_volume: Q,
    molar_internal_energy: Q,
    initial_temperature: Q,
) -> EosCgVuFlashResult:
    """The pure-component EOS-CG volume and internal-energy flash."""
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    target_v = input_to_si(spec, "molar_volume", molar_volume)
    target_u = input_to_si(spec, "molar_internal_energy", molar_internal_energy)
    initial_t = input_to_si(spec, "initial_temperature", initial_temperature)
    apply_checks(
        checks.on_input,
        {"molar_volume": target_v, "initial_temperature": initial_t}.get,
        warnings,
    )
    index = eos._NAME_TO_INDEX.get(component)
    if index is None:
        raise InvalidInputError("component", f"{component!r} is not an EOS-CG component")
    x = [0.0] * (eos.NCOMP + 1)
    x[index] = 1.0
    entry = _component(component)
    t_crit = entry.Tc.to("K").magnitude
    critical_p = entry.Pc.to("Pa").magnitude / 1.0e5
    triple_t = entry.triple_point_temperature if entry.triple_point_temperature > 0.0 else 50.0
    triple_p = (
        entry.triple_point_pressure.to("Pa").magnitude / 1.0e5
        if entry.triple_point_pressure is not None and entry.triple_point_pressure.magnitude > 0.0
        else 0.01
    )
    if target_v <= 0.0:
        raise InvalidInputError("molar_volume", "must be positive")
    density = 1.0 / (target_v * 1000.0)
    single = _single_phase(
        density,
        target_v,
        target_u,
        initial_t,
        x,
        triple_p,
        critical_p,
        triple_t,
        t_crit,
    )
    if single is not None:
        candidate, _ = single
        rho_crit = (
            1.0 / (entry.critical_volume.to("m**3/mol").magnitude * 1000.0)
            if entry.critical_volume is not None
            else 10.0
        )
        liquid = density > rho_crit
        return EosCgVuFlashResult(
            branch="single_phase",
            phase_type="liquid" if liquid else "gas",
            temperature=from_si(candidate[0], "K"),
            pressure=from_si(candidate[1] * 1.0e5, "Pa"),
            gas_fraction=0.0 if liquid else 1.0,
            warnings=tuple(warnings),
        )
    saturation = _saturation_phase(target_v, target_u, x, triple_p, critical_p, triple_t, t_crit)
    if saturation is not None:
        sat_candidate, _, _ = saturation
        return EosCgVuFlashResult(
            branch="two_phase",
            phase_type="two_phase",
            temperature=from_si(sat_candidate["temperature"], "K"),
            pressure=from_si(sat_candidate["pressure"] * 1.0e5, "Pa"),
            gas_fraction=sat_candidate["beta"],
            warnings=tuple(warnings),
        )
    raise SolverNotConvergedError(MAX_ROOT_ITERATIONS, math.nan, TOLERANCE)
