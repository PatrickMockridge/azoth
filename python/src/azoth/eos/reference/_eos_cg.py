"""The EOS-CG arithmetic shared by ``eos.eos_cg_phase``, ``eos.eos_cg_properties``
and ``eos.eos_cg_eos_phase``.

The 28-component combustion-gas Helmholtz model of Gernert and Span, as NeqSim's
``EOSCGModel`` carries it: composition-averaged reducing parameters, an ideal-gas and a
residual Helmholtz part, and a pairwise departure contribution. This module is the
pure-Python reference arithmetic; each model's module applies its own spec checks and
builds its own result.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError
from azoth.core.numerics import divide, natural_log
from azoth.eos.reference import _eos_cg_data as data
from azoth.eos.reference import _reference_eos_liquid_density as liquid_density

R = data.R
NCOMP = data.NCOMP

_COMPONENT_NAMES = [
    "",
    "methane",
    "nitrogen",
    "CO2",
    "ethane",
    "propane",
    "i-butane",
    "n-butane",
    "i-pentane",
    "n-pentane",
    "n-hexane",
    "n-heptane",
    "n-octane",
    "n-nonane",
    "nC10",
    "hydrogen",
    "oxygen",
    "CO",
    "water",
    "H2S",
    "helium",
    "argon",
    "SO2",
    "ammonia",
    "chlorine",
    "HCl",
    "MEA",
    "DEA",
    "MDEA",
]
_NAME_TO_INDEX = {name: i for i, name in enumerate(_COMPONENT_NAMES) if name}

_EPSILON = 1e-15


def composition(components: list[str], z: list[float]) -> list[float]:
    x = [0.0] * (NCOMP + 1)
    for name, fraction in zip(components, z, strict=True):
        index = _NAME_TO_INDEX.get(name)
        if index is None:
            raise InvalidInputError("components", f"unknown EOS-CG component {name!r}")
        x[index] += fraction
    return x


def reducing_parameters(x: list[float]) -> tuple[float, float]:
    tr = 0.0
    vr = 0.0
    for i in range(1, NCOMP + 1):
        if x[i] > _EPSILON:
            f = 1.0
            for j in range(i, NCOMP + 1):
                if x[j] > _EPSILON:
                    xij = f * (x[i] * x[j]) * (x[i] + x[j])
                    vr += xij * data.GVIJ[i][j] / (data.BVIJ[i][j] * x[i] + x[j])
                    tr += xij * data.GTIJ[i][j] / (data.BTIJ[i][j] * x[i] + x[j])
                    f = 2.0
    dr = 1.0 / vr if vr > _EPSILON else 0.0
    return tr, dr


def alpha0(t: float, d: float, x: list[float]) -> list[float]:
    log_d = natural_log(d) if d > _EPSILON else natural_log(_EPSILON)
    log_t = natural_log(t)
    a0 = [0.0, 0.0, 0.0]
    for i in range(1, NCOMP + 1):
        if x[i] > _EPSILON:
            log_xd = log_d + natural_log(x[i])
            sum_hyp0 = 0.0
            sum_hyp1 = 0.0
            sum_hyp2 = 0.0
            for j in range(4, 8):
                if data.TH0I[i][j] < -0.5:
                    term = data.N0I[i][j] * t / data.TC[i]
                    a0[0] += x[i] * term
                    a0[1] += x[i] * (-term)
                    a0[2] += x[i] * (2.0 * term)
                elif data.TH0I[i][j] > _EPSILON:
                    th0t = data.TH0I[i][j] / t
                    ep = math.exp(th0t)
                    em = 1.0 / ep
                    hsn = (ep - em) / 2.0
                    hcn = (ep + em) / 2.0
                    if j == 4 or j == 6:
                        log_hyp = natural_log(abs(hsn))
                        sum_hyp0 += data.N0I[i][j] * log_hyp
                        sum_hyp1 += data.N0I[i][j] * th0t * hcn / hsn
                        sum_hyp2 += data.N0I[i][j] * (th0t / hsn) * (th0t / hsn)
                    else:
                        log_hyp = natural_log(abs(hcn))
                        sum_hyp0 -= data.N0I[i][j] * log_hyp
                        sum_hyp1 -= data.N0I[i][j] * th0t * hsn / hcn
                        sum_hyp2 += data.N0I[i][j] * (th0t / hcn) * (th0t / hcn)
            a0[0] += x[i] * (
                log_xd + data.N0I[i][1] + data.N0I[i][2] / t - data.N0I[i][3] * log_t + sum_hyp0
            )
            a0[1] += x[i] * (data.N0I[i][3] + data.N0I[i][2] / t + sum_hyp1)
            a0[2] += -x[i] * (data.N0I[i][3] + sum_hyp2)
    return a0


def alphar(itau: bool, t: float, d: float, x: list[float]) -> list[list[float]]:
    ar = [[0.0] * 4 for _ in range(4)]
    tr, dr = reducing_parameters(x)
    del_ = divide(d, dr)
    tau = tr / t
    lntau = natural_log(tau)

    delp = [0.0] * 8
    expd = [0.0] * 8
    delp[1] = del_
    expd[1] = math.exp(-delp[1])
    for i in range(2, 8):
        delp[i] = delp[i - 1] * del_
        expd[i] = math.exp(-delp[i])

    # The tau-dependent parts, with the short-form sharing of the propane exponents.
    taup0 = [0.0] * 13
    for k in range(1, data.KPOL[5] + data.KEXP[5] + 1):
        taup0[k] = math.exp(data.TOIK[5][k] * lntau)
    taup = [[0.0] * 25 for _ in range(NCOMP + 1)]
    for i in range(1, NCOMP + 1):
        if x[i] > _EPSILON:
            short = i > 4 and i != 15 and i != 18 and i != 20 and i != 22 and i < 23
            for k in range(1, data.KPOL[i] + data.KEXP[i] + data.KGAUSS[i] + 1):
                if short:
                    taup[i][k] = data.NOIK[i][k] * taup0[k]
                else:
                    taup[i][k] = data.NOIK[i][k] * math.exp(data.TOIK[i][k] * lntau)

    # Pure-fluid contributions.
    for i in range(1, NCOMP + 1):
        if x[i] <= _EPSILON:
            continue
        for k in range(1, data.KPOL[i] + 1):
            ndt = x[i] * delp[data.DOIK[i][k]] * taup[i][k]
            ndtd = ndt * data.DOIK[i][k]
            ar[0][1] += ndtd
            ar[0][2] += ndtd * (data.DOIK[i][k] - 1)
            if itau:
                ndtt = ndt * data.TOIK[i][k]
                ar[0][0] += ndt
                ar[1][0] += ndtt
                ar[2][0] += ndtt * (data.TOIK[i][k] - 1.0)
                ar[1][1] += ndtt * data.DOIK[i][k]
                ar[1][2] += ndtt * data.DOIK[i][k] * (data.DOIK[i][k] - 1)
                ar[0][3] += ndtd * (data.DOIK[i][k] - 1) * (data.DOIK[i][k] - 2)
        for k in range(1 + data.KPOL[i], data.KPOL[i] + data.KEXP[i] + 1):
            ndt = x[i] * delp[data.DOIK[i][k]] * taup[i][k] * expd[data.COIK[i][k]]
            ex = data.COIK[i][k] * delp[data.COIK[i][k]]
            ex2 = data.DOIK[i][k] - ex
            ex3 = ex2 * (ex2 - 1.0)
            ar[0][1] += ndt * ex2
            ar[0][2] += ndt * (ex3 - data.COIK[i][k] * ex)
            if itau:
                ndtt = ndt * data.TOIK[i][k]
                ar[0][0] += ndt
                ar[1][0] += ndtt
                ar[2][0] += ndtt * (data.TOIK[i][k] - 1.0)
                ar[1][1] += ndtt * ex2
                ar[1][2] += ndtt * (ex3 - data.COIK[i][k] * ex)
                ar[0][3] += ndt * (
                    ex3 * (ex2 - 2.0) - ex * (3.0 * ex2 - 3.0 + data.COIK[i][k]) * data.COIK[i][k]
                )
        for k in range(
            1 + data.KPOL[i] + data.KEXP[i], data.KPOL[i] + data.KEXP[i] + data.KGAUSS[i] + 1
        ):
            d_val = data.DOIK[i][k]
            t_val = data.TOIK[i][k]
            eta = data.ETA_PURE[i][k]
            eps = data.EPSILON_PURE[i][k]
            beta = data.BETA_PURE[i][k]
            gam = data.GAMMA_PURE[i][k]
            delta = del_ - eps
            theta = tau - gam
            exp_val = math.exp(-eta * delta * delta - beta * theta * theta)
            ndt = x[i] * delp[d_val] * taup[i][k] * exp_val

            term_d = d_val - 2.0 * eta * del_ * delta
            ar[0][1] += ndt * term_d
            delta_term_d_prime = -2.0 * eta * del_ * (2.0 * del_ - eps)
            term_d2 = term_d * term_d - term_d + delta_term_d_prime
            ar[0][2] += ndt * term_d2

            if itau:
                ar[0][0] += ndt
                term_t = t_val - 2.0 * beta * tau * theta
                ar[1][0] += ndt * term_t
                tau_term_t_prime = -2.0 * beta * tau * (2.0 * tau - gam)
                term_t2 = term_t * term_t - term_t + tau_term_t_prime
                ar[2][0] += ndt * term_t2
                ar[1][1] += ndt * term_t * term_d
                ar[1][2] += ndt * term_t * term_d2
                delta2_term_d_double_prime = -4.0 * eta * del_ * del_
                delta_b_prime = 2.0 * term_d * delta_term_d_prime + delta2_term_d_double_prime
                term_d3 = term_d * term_d2 + delta_b_prime - 2.0 * term_d2
                ar[0][3] += ndt * term_d3

    # Mixture departure contributions.
    for i in range(1, NCOMP):
        if x[i] <= _EPSILON:
            continue
        for j in range(i + 1, NCOMP + 1):
            if x[j] <= _EPSILON:
                continue
            mn = data.MNUMB[i][j]
            if mn < 0:
                continue
            xijf = x[i] * x[j] * data.FIJ[i][j]
            for k in range(1, data.KPOLIJ[mn] + 1):
                taupijk = data.NIJK[mn][k] * math.exp(data.TIJK[mn][k] * lntau)
                ndt = xijf * delp[data.DIJK[mn][k]] * taupijk
                ndtd = ndt * data.DIJK[mn][k]
                ar[0][1] += ndtd
                ar[0][2] += ndtd * (data.DIJK[mn][k] - 1)
                if itau:
                    ndtt = ndt * data.TIJK[mn][k]
                    ar[0][0] += ndt
                    ar[1][0] += ndtt
                    ar[2][0] += ndtt * (data.TIJK[mn][k] - 1.0)
                    ar[1][1] += ndtt * data.DIJK[mn][k]
                    ar[1][2] += ndtt * data.DIJK[mn][k] * (data.DIJK[mn][k] - 1)
                    ar[0][3] += ndtd * (data.DIJK[mn][k] - 1) * (data.DIJK[mn][k] - 2)
            for k in range(1 + data.KPOLIJ[mn], data.KPOLIJ[mn] + data.KEXPIJ[mn] + 1):
                cij0 = data.CIJK[mn][k] * delp[2]
                eij0 = data.EIJK[mn][k] * del_
                ndt = (
                    xijf
                    * data.NIJK[mn][k]
                    * delp[data.DIJK[mn][k]]
                    * math.exp(cij0 + eij0 + data.GIJK[mn][k] + data.TIJK[mn][k] * lntau)
                )
                ex = data.DIJK[mn][k] + 2.0 * cij0 + eij0
                ex2 = ex * ex - data.DIJK[mn][k] + 2.0 * cij0
                ar[0][1] += ndt * ex
                ar[0][2] += ndt * ex2
                if itau:
                    ndtt = ndt * data.TIJK[mn][k]
                    ar[0][0] += ndt
                    ar[1][0] += ndtt
                    ar[2][0] += ndtt * (data.TIJK[mn][k] - 1.0)
                    ar[1][1] += ndtt * ex
                    ar[1][2] += ndtt * ex2
                    ar[0][3] += ndt * (
                        ex * (ex2 - 2.0 * (data.DIJK[mn][k] - 2.0 * cij0)) + 2.0 * data.DIJK[mn][k]
                    )

    return ar


def molar_mass(x: list[float]) -> float:
    return sum(x[i] * data.MM[i] for i in range(1, NCOMP + 1))


def properties(t: float, d: float, x: list[float]) -> dict[str, float]:
    mm = molar_mass(x)
    a0 = alpha0(t, d, x)
    ar = alphar(True, t, d, x)

    rt = R * t
    z = 1.0 + ar[0][1]
    pressure_kpa = d * rt * z
    dpdd = rt * (1.0 + 2.0 * ar[0][1] + ar[0][2])
    dpdt = d * R * (1.0 + ar[0][1] - ar[1][1])

    u = rt * (a0[1] + ar[1][0])
    h = rt * (1.0 + ar[0][1] + a0[1] + ar[1][0])
    s = R * (a0[1] + ar[1][0] - a0[0] - ar[0][0])
    cv = -R * (a0[2] + ar[2][0])
    g = rt * (1.0 + ar[0][1] + a0[0] + ar[0][0])

    d2pdtd = R * (1.0 + 2.0 * ar[0][1] + ar[0][2] - 2.0 * ar[1][1] - ar[1][2])
    cp = cv + t * (dpdt / d) * (dpdt / d) / dpdd if d > _EPSILON else cv + R
    if d > _EPSILON:
        d2pdd2 = rt * (2.0 * ar[0][1] + 4.0 * ar[0][2] + ar[0][3]) / d
        jt = (t / d * dpdt / dpdd - 1.0) / cp / d
    else:
        d2pdd2 = 0.0
        jt = 1.0e20
    w = math.sqrt(max(0.0, 1000.0 * cp / cv * dpdd / mm)) if cv > _EPSILON else 0.0
    kappa = w * w * mm / (rt * 1000.0 * z)

    return {
        "z": z,
        "p": pressure_kpa,
        "dp_dd": dpdd,
        "d2p_dd2": d2pdd2,
        "d2p_dtd": d2pdtd,
        "dp_dt": dpdt,
        "u": u,
        "h": h,
        "s": s,
        "cv": cv,
        "cp": cp,
        "g": g,
        "w": w,
        "jt": jt,
        "kappa": kappa,
    }


def pressure_at(t: float, d: float, x: list[float]) -> tuple[float, float]:
    ar = alphar(False, t, d, x)
    z = 1.0 + ar[0][1]
    return d * R * t * z, R * t * (1.0 + 2.0 * ar[0][1] + ar[0][2])


def pseudo_critical(x: list[float]) -> tuple[float, float]:
    tcx = sum(x[i] * data.TC[i] for i in range(1, NCOMP + 1))
    vcx = sum(x[i] / data.DC[i] for i in range(1, NCOMP + 1))
    dcx = 1.0 / vcx if vcx > _EPSILON else 0.0
    return tcx, dcx


def density_eoscg(
    flag: int, t: float, pressure_kpa: float, x: list[float]
) -> tuple[float, bool]:
    """The density with ``DensityEOSCG``'s flag and error status.

    ``flag`` is 0 for the gas root without checks, 1 with the two-phase check, and 2 for
    the liquid search with it. The boolean is the class's ``ierr``; on it the returned
    density is the ideal-gas estimate.
    """
    if pressure_kpa < _EPSILON:
        return 0.0, False
    _, dcx = pseudo_critical(x)
    ideal = pressure_kpa / R / t
    d = dcx * 3.0 if flag == 2 else ideal
    if not d > 0.0:
        d = ideal
    plog = natural_log(pressure_kpa)
    vlog = -natural_log(d)
    n_fail = 0
    i_fail = 0
    ierr = False

    for it in range(1, 51):
        if not -7.0 <= vlog <= 100.0 or it in (20, 30, 40) or i_fail == 1:
            i_fail = 0
            if n_fail > 2:
                ierr = True
                d = ideal
            n_fail += 1
            if n_fail == 1:
                d = dcx * 3.0
            elif n_fail == 2:
                d = dcx * 2.5
            elif n_fail == 3:
                d = dcx * 2.0
            vlog = -natural_log(d)
        d = math.exp(-vlog)
        p2, dpdd = pressure_at(t, d, x)
        if dpdd < _EPSILON or p2 < _EPSILON:
            vinc = -0.1 if d > dcx else 0.1
            if it > 5:
                vinc /= 2.0
            if 10 < it < 20:
                vinc /= 5.0
            vlog += vinc
        else:
            dpdlv = -d * dpdd
            vdiff = (natural_log(p2) - plog) * p2 / dpdlv
            vlog += -vdiff
            if abs(vdiff) < 1.0e-7:
                if dpdd < 0.0:
                    i_fail = 1
                else:
                    density = math.exp(-vlog)
                    if flag > 0:
                        props = properties(t, density, x)
                        if (
                            props["p"] <= 0.0
                            or props["dp_dd"] <= 0.0
                            or props["d2p_dtd"] <= 0.0
                            or props["cv"] <= 0.0
                            or props["cp"] <= 0.0
                            or props["w"] <= 0.0
                        ):
                            return ideal, True
                    return density, ierr
    return ideal, True


def solve_density(t: float, pressure_kpa: float, x: list[float]) -> float:
    """The gas root, the ``eos.eos_cg_phase`` entry point."""
    return density_eoscg(0, t, pressure_kpa, x)[0]


def phase_density(liquid: bool, t: float, p_kpa: float, x: list[float]) -> float | None:
    """The root ``NeqSimEOSCG.getMolarDensity(PhaseType)`` selects, or ``None``."""
    if not (t > 0.0 and math.isfinite(t) and p_kpa > 0.0 and math.isfinite(p_kpa)):
        return None
    if liquid:
        last_slope = [0.0]

        def pressure_at_density(d: float) -> float:
            p, dpdd = pressure_at(t, d, x)
            last_slope[0] = dpdd
            return p

        density = liquid_density.solve_with_slope(
            p_kpa, pressure_at_density, lambda: last_slope[0]
        )
        if density > 0.0 and math.isfinite(density):
            return density
        fallback, ierr = density_eoscg(2, t, p_kpa, x)
        return None if ierr else fallback
    density, ierr = density_eoscg(0, t, p_kpa, x)
    if ierr or not density > 0.0 or not math.isfinite(density):
        return None
    return density
