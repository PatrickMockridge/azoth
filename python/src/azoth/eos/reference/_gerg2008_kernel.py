"""The GERG-2008 Helmholtz arithmetic, over a coefficient table set.

The base model and its hydrogen extension differ only in the composition-dependent tables:
``GERG2008H2.SetupGERG()`` overrides the parent's binary reducing parameters and departure
tables and leaves the pure-fluid data, the ideal-gas part and the density solve alone. The
arithmetic therefore lives here once, and each model selects its table set.

The pure-fluid tables and the ideal-gas data are shared and stay in ``_gerg2008_data``.
"""

from __future__ import annotations

import math

from azoth.core.numerics import divide, natural_log
from azoth.eos.reference import _gerg2008_data as data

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
]
_NAME_TO_INDEX = {name: i for i, name in enumerate(_COMPONENT_NAMES) if name}

_EPSILON = 1e-15


class Tables:
    """The composition-dependent coefficient tables.

    The binary reducing parameters and the pairwise departure tables; the pure-fluid and
    ideal-gas data stay in ``_gerg2008_data``, as in the Rust kernel.
    """

    __slots__ = (
        "BTIJ",
        "BVIJ",
        "CIJK",
        "DIJK",
        "EIJK",
        "FIJ",
        "GIJK",
        "GTIJ",
        "GVIJ",
        "KEXPIJ",
        "KPOLIJ",
        "MNUMB",
        "NIJK",
        "TIJK",
    )

    def __init__(
        self,
        *,
        BVIJ: list[list[float]],
        GVIJ: list[list[float]],
        BTIJ: list[list[float]],
        GTIJ: list[list[float]],
        FIJ: list[list[float]],
        MNUMB: list[list[int]],
        KPOLIJ: list[int],
        KEXPIJ: list[int],
        NIJK: list[list[float]],
        DIJK: list[list[int]],
        TIJK: list[list[float]],
        CIJK: list[list[float]],
        EIJK: list[list[float]],
        GIJK: list[list[float]],
    ) -> None:
        self.BVIJ: list[list[float]] = BVIJ
        self.GVIJ: list[list[float]] = GVIJ
        self.BTIJ: list[list[float]] = BTIJ
        self.GTIJ: list[list[float]] = GTIJ
        self.FIJ: list[list[float]] = FIJ
        self.MNUMB: list[list[int]] = MNUMB
        self.KPOLIJ: list[int] = KPOLIJ
        self.KEXPIJ: list[int] = KEXPIJ
        self.NIJK: list[list[float]] = NIJK
        self.DIJK: list[list[int]] = DIJK
        self.TIJK: list[list[float]] = TIJK
        self.CIJK: list[list[float]] = CIJK
        self.EIJK: list[list[float]] = EIJK
        self.GIJK: list[list[float]] = GIJK


BASE = Tables(
    BVIJ=data.BVIJ,
    GVIJ=data.GVIJ,
    BTIJ=data.BTIJ,
    GTIJ=data.GTIJ,
    FIJ=data.FIJ,
    MNUMB=data.MNUMB,
    KPOLIJ=data.KPOLIJ,
    KEXPIJ=data.KEXPIJ,
    NIJK=data.NIJK,
    DIJK=data.DIJK,
    TIJK=data.TIJK,
    CIJK=data.CIJK,
    EIJK=data.EIJK,
    GIJK=data.GIJK,
)


def composition(components: list[str], z: list[float]) -> list[float]:
    """Map the component names to the fixed GERG-2008 order."""
    x = [0.0] * (NCOMP + 1)
    for name, fraction in zip(components, z, strict=True):
        index = _NAME_TO_INDEX.get(name)
        if index is None:
            raise KeyError(name)
        x[index] += fraction
    return x


def reducing_parameters(x: list[float], tables: Tables) -> tuple[float, float]:
    """The composition-averaged reducing temperature and density."""
    tr = 0.0
    vr = 0.0
    for i in range(1, NCOMP + 1):
        if x[i] > _EPSILON:
            f = 1.0
            for j in range(i, NCOMP + 1):
                if x[j] > _EPSILON:
                    xij = f * (x[i] * x[j]) * (x[i] + x[j])
                    vr += xij * tables.GVIJ[i][j] / (tables.BVIJ[i][j] * x[i] + x[j])
                    tr += xij * tables.GTIJ[i][j] / (tables.BTIJ[i][j] * x[i] + x[j])
                    f = 2.0
    dr = 1.0 / vr if vr > _EPSILON else 0.0
    return tr, dr


def alpha0(t: float, d: float, x: list[float]) -> list[float]:
    """The ideal-gas Helmholtz energy and its first two `tau` derivatives."""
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
                if data.TH0I[i][j] > _EPSILON:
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


def alphar(itau: bool, t: float, d: float, x: list[float], tables: Tables) -> list[list[float]]:
    """The residual Helmholtz derivatives, indexed `ar[tau-order][delta-order]`."""
    ar = [[0.0] * 4 for _ in range(4)]
    tr, dr = reducing_parameters(x, tables)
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
            short = i > 4 and i != 15 and i != 18 and i != 20
            for k in range(1, data.KPOL[i] + data.KEXP[i] + 1):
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

    # Mixture departure contributions.
    for i in range(1, NCOMP):
        if x[i] <= _EPSILON:
            continue
        for j in range(i + 1, NCOMP + 1):
            if x[j] <= _EPSILON:
                continue
            mn = tables.MNUMB[i][j]
            if mn < 0:
                continue
            xijf = x[i] * x[j] * tables.FIJ[i][j]
            for k in range(1, tables.KPOLIJ[mn] + 1):
                taupijk = tables.NIJK[mn][k] * math.exp(tables.TIJK[mn][k] * lntau)
                ndt = xijf * delp[tables.DIJK[mn][k]] * taupijk
                ndtd = ndt * tables.DIJK[mn][k]
                ar[0][1] += ndtd
                ar[0][2] += ndtd * (tables.DIJK[mn][k] - 1)
                if itau:
                    ndtt = ndt * tables.TIJK[mn][k]
                    ar[0][0] += ndt
                    ar[1][0] += ndtt
                    ar[2][0] += ndtt * (tables.TIJK[mn][k] - 1.0)
                    ar[1][1] += ndtt * tables.DIJK[mn][k]
                    ar[1][2] += ndtt * tables.DIJK[mn][k] * (tables.DIJK[mn][k] - 1)
                    ar[0][3] += ndtd * (tables.DIJK[mn][k] - 1) * (tables.DIJK[mn][k] - 2)
            for k in range(1 + tables.KPOLIJ[mn], tables.KPOLIJ[mn] + tables.KEXPIJ[mn] + 1):
                cij0 = tables.CIJK[mn][k] * delp[2]
                eij0 = tables.EIJK[mn][k] * del_
                ndt = (
                    xijf
                    * tables.NIJK[mn][k]
                    * delp[tables.DIJK[mn][k]]
                    * math.exp(cij0 + eij0 + tables.GIJK[mn][k] + tables.TIJK[mn][k] * lntau)
                )
                ex = tables.DIJK[mn][k] + 2.0 * cij0 + eij0
                ex2 = ex * ex - tables.DIJK[mn][k] + 2.0 * cij0
                ar[0][1] += ndt * ex
                ar[0][2] += ndt * ex2
                if itau:
                    ndtt = ndt * tables.TIJK[mn][k]
                    ar[0][0] += ndt
                    ar[1][0] += ndtt
                    ar[2][0] += ndtt * (tables.TIJK[mn][k] - 1.0)
                    ar[1][1] += ndtt * ex
                    ar[1][2] += ndtt * ex2
                    ar[0][3] += ndt * (
                        ex * (ex2 - 2.0 * (tables.DIJK[mn][k] - 2.0 * cij0))
                        + 2.0 * tables.DIJK[mn][k]
                    )

    return ar


def molar_mass(x: list[float]) -> float:
    """The molar mass of a composition, g/mol."""
    return sum(x[i] * data.MM[i] for i in range(1, NCOMP + 1))


def properties(t: float, d: float, x: list[float], tables: Tables) -> dict[str, float]:
    """The property set at a temperature (K), density (mol/L) and composition."""
    mm = molar_mass(x)
    a0 = alpha0(t, d, x)
    ar = alphar(True, t, d, x, tables)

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

    cp = cv + t * (dpdt / d) * (dpdt / d) / dpdd if d > _EPSILON else cv + R
    w = math.sqrt(max(0.0, 1000.0 * cp / cv * dpdd / mm)) if cv > _EPSILON else 0.0

    return {"z": z, "p": pressure_kpa, "u": u, "h": h, "s": s, "cv": cv, "cp": cp, "g": g, "w": w}


def pressure(t: float, d: float, x: list[float], tables: Tables) -> tuple[float, float]:
    """The pressure (kPa) and its density derivative."""
    ar = alphar(False, t, d, x, tables)
    z = 1.0 + ar[0][1]
    return d * R * t * z, R * t * (1.0 + 2.0 * ar[0][1] + ar[0][2])


def pseudo_critical(x: list[float]) -> tuple[float, float]:
    """The pseudo-critical temperature and density."""
    tcx = sum(x[i] * data.TC[i] for i in range(1, NCOMP + 1))
    vcx = sum(x[i] / data.DC[i] for i in range(1, NCOMP + 1))
    dcx = 1.0 / vcx if vcx > _EPSILON else 0.0
    return tcx, dcx


def solve_density(t: float, pressure_kpa: float, x: list[float], tables: Tables) -> float:
    """Solve `P(D) = pressure_kpa` for the molar density (mol/L)."""
    _, dcx = pseudo_critical(x)
    d = pressure_kpa / R / t
    plog = natural_log(pressure_kpa)
    vlog = -natural_log(d)
    n_fail = 0
    i_fail = 0

    for it in range(1, 51):
        if not -7.0 <= vlog <= 100.0 or it in (20, 30, 40) or i_fail == 1:
            i_fail = 0
            if n_fail > 2:
                return pressure_kpa / R / t
            n_fail += 1
            d = {1: dcx * 3.0, 2: dcx * 2.5}.get(n_fail, dcx * 2.0)
            vlog = -natural_log(d)
        d = math.exp(-vlog)
        p2, dpdd = pressure(t, d, x, tables)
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
                    return math.exp(-vlog)
    return pressure_kpa / R / t


__all__ = [
    "BASE",
    "NCOMP",
    "R",
    "Tables",
    "alphar",
    "composition",
    "molar_mass",
    "pressure",
    "properties",
    "reducing_parameters",
    "solve_density",
]
