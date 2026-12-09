"""The AGA8-DETAIL arithmetic, as NeqSim's ``DETAIL`` carries it.

The detailed characterization method of AGA Report No. 8: a virial expansion with
eighteen second-virial terms and the residual terms 13 to 58, reduced by the
composition-dependent ``K3`` and ``U``. Native units are NeqSim's: temperature in K,
density in mol/L, pressure in kPa, and ``R = 8.31451`` J/(mol.K). The tables live in
:mod:`azoth.eos.reference._aga8_detail_data`; this module is the arithmetic.
"""

from __future__ import annotations

import math
from typing import NamedTuple

from azoth.eos.reference import _aga8_detail_data as data

RDETAIL = data.RDETAIL
NCDETAIL = data.NCDETAIL

COMPONENT_NAMES = (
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
)
_NAME_TO_INDEX = {name: i for i, name in enumerate(COMPONENT_NAMES) if name}


class Terms(NamedTuple):
    """The composition terms ``xTermsDetail`` computes, as the Rust ``Terms`` pairs them."""

    k3: float
    bs: list[float]
    csn: list[float]


def composition(components: list[str], z: list[float]) -> list[float]:
    """The DETAIL-order composition, refusing an unknown name."""
    from azoth.core.errors import InvalidInputError

    x = [0.0] * (NCDETAIL + 1)
    for name, fraction in zip(components, z, strict=True):
        index = _NAME_TO_INDEX.get(name)
        if index is None:
            raise InvalidInputError("components", f"unknown AGA8-DETAIL component {name!r}")
        x[index] += fraction
    return x


def molar_mass(x: list[float]) -> float:
    """The mixture's molar mass, g/mol."""
    return sum(x[i] * data.MMIDETAIL[i] for i in range(1, NCDETAIL + 1))


def x_terms(x: list[float]) -> Terms:
    """``xTermsDetail``: ``K3``, the second-virial terms ``Bs`` and ``Csn``."""
    k3 = 0.0
    u = 0.0
    g = 0.0
    q = 0.0
    f = 0.0
    bs = [0.0] * 19
    for i in range(1, NCDETAIL + 1):
        if x[i] > 0.0:
            xi2 = x[i] * x[i]
            k3 += x[i] * data.KI25[i]
            u += x[i] * data.EI25[i]
            g += x[i] * data.GI[i]
            q += x[i] * data.QI[i]
            f += xi2 * data.FI[i]
            for n in range(1, 19):
                bs[n] += xi2 * data.BSNIJ2[i][i][n]
    k3 *= k3
    u *= u
    for i in range(1, NCDETAIL):
        if x[i] > 0.0:
            for j in range(i + 1, NCDETAIL + 1):
                if x[j] > 0.0:
                    xij = 2.0 * x[i] * x[j]
                    k3 += xij * data.KIJ5[i][j]
                    u += xij * data.UIJ5[i][j]
                    g += xij * data.GIJ5[i][j]
                    for n in range(1, 19):
                        bs[n] += xij * data.BSNIJ2[i][j][n]
    k3 = math.pow(k3, 0.6)
    u = math.pow(u, 0.2)
    q2 = q * q
    csn = [0.0] * 59
    for n in range(13, 59):
        coefficient = data.AN[n] * math.pow(u, data.UN[n])
        if data.GN[n] == 1:
            coefficient *= g
        if data.QN[n] == 1:
            coefficient *= q2
        if data.FN[n] == 1:
            coefficient *= f
        csn[n] = coefficient
    return Terms(k3=k3, bs=bs, csn=csn)


def alpha0_detail(t: float, d: float, x: list[float]) -> list[float]:
    """``Alpha0Detail``: the ideal-gas Helmholtz energy and its temperature derivatives."""
    log_d = math.log(d) if d > data.EPSILON else math.log(data.EPSILON)
    log_t = math.log(t)
    a0 = [0.0, 0.0, 0.0]
    for i in range(1, NCDETAIL + 1):
        if x[i] > 0.0:
            log_xd = log_d + math.log(x[i])
            sum_hyp0 = 0.0
            sum_hyp1 = 0.0
            sum_hyp2 = 0.0
            for j in range(4, 8):
                if data.TH0I[i][j] > 0.0:
                    th0t = data.TH0I[i][j] / t
                    ep = math.exp(th0t)
                    em = 1.0 / ep
                    hsn = (ep - em) / 2.0
                    hcn = (ep + em) / 2.0
                    if j == 4 or j == 6:
                        log_hyp = math.log(abs(hsn))
                        sum_hyp0 += data.N0I[i][j] * log_hyp
                        sum_hyp1 += data.N0I[i][j] * (log_hyp - th0t * hcn / hsn)
                        sum_hyp2 += data.N0I[i][j] * (th0t / hsn) ** 2
                    else:
                        log_hyp = math.log(abs(hcn))
                        sum_hyp0 += -data.N0I[i][j] * log_hyp
                        sum_hyp1 += -data.N0I[i][j] * (log_hyp - th0t * hsn / hcn)
                        sum_hyp2 += data.N0I[i][j] * (th0t / hcn) ** 2
            a0[0] += x[i] * (
                log_xd + data.N0I[i][1] + data.N0I[i][2] / t - data.N0I[i][3] * log_t + sum_hyp0
            )
            a0[1] += x[i] * (log_xd + data.N0I[i][1] - data.N0I[i][3] * (1.0 + log_t) + sum_hyp1)
            a0[2] += -x[i] * (data.N0I[i][3] + sum_hyp2)
    a0[0] *= RDETAIL * t
    a0[1] *= RDETAIL
    a0[2] *= RDETAIL
    return a0


def alphar_detail(itau: bool, t: float, d: float, terms: Terms) -> list[list[float]]:
    """``AlpharDetail``: the residual Helmholtz energy and its derivatives at ``(T, D, x)``."""
    ar = [[0.0] * 4 for _ in range(4)]
    tun = [0.0] * 59
    for n in range(1, 59):
        tun[n] = math.pow(t, -data.UN[n])
    d_red = terms.k3 * d
    dknn = [0.0] * 10
    dknn[0] = 1.0
    for n in range(1, 10):
        dknn[n] = d_red * dknn[n - 1]
    expn = [0.0] * 5
    expn[0] = 1.0
    for n in range(1, 5):
        expn[n] = math.exp(-dknn[n])
    rt = RDETAIL * t

    sum_b = [0.0] * 59
    sum0 = [0.0] * 59
    coef_d1 = [0.0] * 59
    coef_d2 = [0.0] * 59
    coef_d3 = [0.0] * 59
    coef_t1 = [0.0] * 59
    coef_t2 = [0.0] * 59
    for n in range(1, 59):
        coef_t1[n] = RDETAIL * (data.UN[n] - 1.0)
        coef_t2[n] = coef_t1[n] * data.UN[n]
        if n <= 18:
            value = terms.bs[n] * d
            if n >= 13:
                value += -terms.csn[n] * d_red
            sum_b[n] = value * tun[n]
        if n >= 13:
            sum0[n] = terms.csn[n] * dknn[data.BN[n]] * tun[n] * expn[data.KN[n]]
            bkd = data.BN[n] - data.KN[n] * dknn[data.KN[n]]
            ckd = data.KN[n] * data.KN[n] * dknn[data.KN[n]]
            coef_d1[n] = bkd
            coef_d2[n] = bkd * (bkd - 1.0) - ckd
            coef_d3[n] = (bkd - 2.0) * coef_d2[n] + ckd * (1.0 - data.KN[n] - 2.0 * bkd)
    for n in range(1, 59):
        s0 = sum0[n] + sum_b[n]
        s1 = sum0[n] * coef_d1[n] + sum_b[n]
        s2 = sum0[n] * coef_d2[n]
        s3 = sum0[n] * coef_d3[n]
        ar[0][0] += rt * s0
        ar[0][1] += rt * s1
        ar[0][2] += rt * s2
        ar[0][3] += rt * s3
        if itau:
            ar[1][0] -= coef_t1[n] * s0
            ar[1][1] -= coef_t1[n] * s1
            ar[2][0] += coef_t2[n] * s0
    return ar


def pressure_detail(t: float, d: float, terms: Terms) -> tuple[float, float, float]:
    """``PressureDetail``: pressure (kPa), compressibility and ``dP/dD``."""
    ar = alphar_detail(False, t, d, terms)
    z = 1.0 + ar[0][1] / RDETAIL / t
    p = d * RDETAIL * t * z
    dpdd = RDETAIL * t + 2.0 * ar[0][1] + ar[0][2]
    return p, z, dpdd


def density_detail(t: float, p_kpa: float, terms: Terms) -> tuple[float, bool]:
    """``DensityDetail``: the density (mol/L) at ``(T, P)``, and the class's ``ierr``."""
    if abs(p_kpa) < data.EPSILON:
        return 0.0, False
    ideal = p_kpa / RDETAIL / t
    d = ideal
    plog = math.log(p_kpa)
    vlog = -math.log(d)
    for _ in range(1, 21):
        if not -7.0 <= vlog <= 100.0:
            return ideal, True
        d = math.exp(-vlog)
        p2, _z, dpddsave = pressure_detail(t, d, terms)
        if dpddsave < data.EPSILON or p2 < data.EPSILON:
            vlog += 0.1
        else:
            dpdlv = -d * dpddsave
            vdiff = (math.log(p2) - plog) * p2 / dpdlv
            vlog -= vdiff
            if abs(vdiff) < 1.0e-7:
                return math.exp(-vlog), False
    return ideal, True


def properties_detail(t: float, d: float, x: list[float], terms: Terms) -> dict[str, float]:
    """``PropertiesDetail`` at ``(T, D, x)``, in the class's units."""
    mm = molar_mass(x)
    a0 = alpha0_detail(t, d, x)
    ar = alphar_detail(True, t, d, terms)
    rt = RDETAIL * t
    z = 1.0 + ar[0][1] / rt
    pressure_kpa = d * rt * z
    dpdd = rt + 2.0 * ar[0][1] + ar[0][2]
    dpdt = d * RDETAIL + d * ar[1][1]
    helmholtz = a0[0] + ar[0][0]
    s = -a0[1] - ar[1][0]
    u = helmholtz + t * s
    cv = -(a0[2] + ar[2][0])
    if d > data.EPSILON:
        h = u + pressure_kpa / d
        g = helmholtz + pressure_kpa / d
        cp = cv + t * (dpdt / d) ** 2 / dpdd
        d2pdd2 = (2.0 * ar[0][1] + 4.0 * ar[0][2] + ar[0][3]) / d
        jt = (t / d * dpdt / dpdd - 1.0) / cp / d
    else:
        h = u + rt
        g = helmholtz + rt
        cp = cv + RDETAIL
        d2pdd2 = 0.0
        jt = 1.0e20
    w = 1000.0 * cp / cv * dpdd / mm
    if w < 0.0:
        w = 0.0
    w = math.sqrt(w)
    kappa = w * w * mm / (rt * 1000.0 * z)
    return {
        "p": pressure_kpa,
        "z": z,
        "dp_dd": dpdd,
        "d2p_dd2": d2pdd2,
        "d2p_dtd": 0.0,
        "dp_dt": dpdt,
        "u": u,
        "h": h,
        "s": s,
        "cv": cv,
        "cp": cp,
        "w": w,
        "g": g,
        "jt": jt,
        "kappa": kappa,
    }
