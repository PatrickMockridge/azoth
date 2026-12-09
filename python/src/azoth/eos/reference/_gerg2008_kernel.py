"""The GERG-2008 Helmholtz arithmetic, over a coefficient table set.

The base model and its hydrogen extension differ only in the composition-dependent tables:
``GERG2008H2.SetupGERG()`` overrides the parent's binary reducing parameters and departure
tables and leaves the pure-fluid data, the ideal-gas part and the density solve alone. The
arithmetic therefore lives here once, and each model selects its table set.

The pure-fluid and ideal-gas data, the binary reducing parameters and the pairwise
departure tables are per-set: the base set is the parent's 21 components, the hydrogen set
changes pair tables, and the ammonia set adds a 22nd component and its own term families.
"""

from __future__ import annotations

import math
from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.numerics import divide, natural_log
from azoth.eos.reference import _gerg2008_data as data
from azoth.eos.reference import _gerg2008_nh3_kernel as nh3_kernel
from azoth.eos.reference import _reference_eos_liquid_density as liquid_density

R = data.R
NCOMP = data.NCOMP
MAX_COMPONENTS = 22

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
    "ammonia",
]
_NAME_TO_INDEX = {name: i for i, name in enumerate(_COMPONENT_NAMES) if name}

_EPSILON = 1e-15


class Tables:
    """The coefficient tables a `SetupGERG()` fills.

    The component count, the pure-fluid and ideal-gas data, the binary reducing
    parameters, the pairwise departure tables, and the optional extension blocks.
    """

    __slots__ = (
        "BTIJ",
        "BVIJ",
        "CIJK",
        "COIK",
        "DC",
        "DIJK",
        "DOIK",
        "EIJK",
        "FIJ",
        "GAO",
        "GIJK",
        "GTIJ",
        "GVIJ",
        "KEXP",
        "KEXPIJ",
        "KPOL",
        "KPOLIJ",
        "MM",
        "MNUMB",
        "N0I",
        "NCOMP",
        "NH3_DEP",
        "NIJK",
        "NOIK",
        "TC",
        "TH0I",
        "TIJK",
        "TOIK",
    )

    def __init__(
        self,
        *,
        NCOMP: int,
        MM: list[float],
        DC: list[float],
        TC: list[float],
        KPOL: list[int],
        KEXP: list[int],
        COIK: list[list[int]],
        DOIK: list[list[int]],
        TOIK: list[list[float]],
        NOIK: list[list[float]],
        N0I: list[list[float]],
        TH0I: list[list[float]],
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
        GAO: dict[str, Any] | None,
        NH3_DEP: dict[str, Any] | None,
    ) -> None:
        self.NCOMP: int = NCOMP
        self.MM: list[float] = MM
        self.DC: list[float] = DC
        self.TC: list[float] = TC
        self.KPOL: list[int] = KPOL
        self.KEXP: list[int] = KEXP
        self.COIK: list[list[int]] = COIK
        self.DOIK: list[list[int]] = DOIK
        self.TOIK: list[list[float]] = TOIK
        self.NOIK: list[list[float]] = NOIK
        self.N0I: list[list[float]] = N0I
        self.TH0I: list[list[float]] = TH0I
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
        self.GAO: dict[str, Any] | None = GAO
        self.NH3_DEP: dict[str, Any] | None = NH3_DEP


BASE = Tables(
    NCOMP=data.NCOMP,
    MM=data.MM,
    DC=data.DC,
    TC=data.TC,
    KPOL=data.KPOL,
    KEXP=data.KEXP,
    COIK=data.COIK,
    DOIK=data.DOIK,
    TOIK=data.TOIK,
    NOIK=data.NOIK,
    N0I=data.N0I,
    TH0I=data.TH0I,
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
    GAO=None,
    NH3_DEP=None,
)


def component_index(name: str) -> int:
    """The GERG slot for a name; ``KeyError`` if it is not a GERG-2008 component."""
    return _NAME_TO_INDEX[name]


def is_component(name: str) -> bool:
    """Whether `name` is a GERG component at all, in any table set."""
    return name in _NAME_TO_INDEX


def composition(components: list[str], z: list[float], ncomp: int = NCOMP) -> list[float]:
    """Map the component names to the fixed GERG-2008 order, within `ncomp` components."""
    if len(components) != len(z):
        raise InvalidInputError(
            "z", f"{len(components)} components but {len(z)} fractions; the two must match"
        )
    x = [0.0] * (MAX_COMPONENTS + 1)
    for name, fraction in zip(components, z, strict=True):
        index = _NAME_TO_INDEX.get(name)
        if index is None or index > ncomp:
            raise KeyError(name)
        x[index] += fraction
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
    return x


def reducing_parameters(x: list[float], tables: Tables) -> tuple[float, float]:
    """The composition-averaged reducing temperature and density."""
    tr = 0.0
    vr = 0.0
    for i in range(1, tables.NCOMP + 1):
        if x[i] > _EPSILON:
            f = 1.0
            for j in range(i, tables.NCOMP + 1):
                if x[j] > _EPSILON:
                    xij = f * (x[i] * x[j]) * (x[i] + x[j])
                    vr += xij * tables.GVIJ[i][j] / (tables.BVIJ[i][j] * x[i] + x[j])
                    tr += xij * tables.GTIJ[i][j] / (tables.BTIJ[i][j] * x[i] + x[j])
                    f = 2.0
    dr = 1.0 / vr if vr > _EPSILON else 0.0
    return tr, dr


def alpha0(t: float, d: float, x: list[float], tables: Tables) -> list[float]:
    """The ideal-gas Helmholtz energy and its first two `tau` derivatives."""
    log_d = natural_log(d) if d > _EPSILON else natural_log(_EPSILON)
    log_t = natural_log(t)
    a0 = [0.0, 0.0, 0.0]
    for i in range(1, tables.NCOMP + 1):
        if x[i] > _EPSILON:
            log_xd = log_d + natural_log(x[i])
            sum_hyp0 = 0.0
            sum_hyp1 = 0.0
            sum_hyp2 = 0.0
            for j in range(4, 8):
                if tables.TH0I[i][j] > _EPSILON:
                    th0t = tables.TH0I[i][j] / t
                    ep = math.exp(th0t)
                    em = 1.0 / ep
                    hsn = (ep - em) / 2.0
                    hcn = (ep + em) / 2.0
                    if j == 4 or j == 6:
                        log_hyp = natural_log(abs(hsn))
                        sum_hyp0 += tables.N0I[i][j] * log_hyp
                        sum_hyp1 += tables.N0I[i][j] * th0t * hcn / hsn
                        sum_hyp2 += tables.N0I[i][j] * (th0t / hsn) * (th0t / hsn)
                    else:
                        log_hyp = natural_log(abs(hcn))
                        sum_hyp0 -= tables.N0I[i][j] * log_hyp
                        sum_hyp1 -= tables.N0I[i][j] * th0t * hsn / hcn
                        sum_hyp2 += tables.N0I[i][j] * (th0t / hcn) * (th0t / hcn)
            a0[0] += x[i] * (
                log_xd
                + tables.N0I[i][1]
                + tables.N0I[i][2] / t
                - tables.N0I[i][3] * log_t
                + sum_hyp0
            )
            a0[1] += x[i] * (tables.N0I[i][3] + tables.N0I[i][2] / t + sum_hyp1)
            a0[2] += -x[i] * (tables.N0I[i][3] + sum_hyp2)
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
    for k in range(1, tables.KPOL[5] + tables.KEXP[5] + 1):
        taup0[k] = math.exp(tables.TOIK[5][k] * lntau)
    taup = [[0.0] * 25 for _ in range(MAX_COMPONENTS + 1)]
    for i in range(1, tables.NCOMP + 1):
        if x[i] > _EPSILON:
            short = i > 4 and i != 15 and i != 18 and i != 20
            for k in range(1, tables.KPOL[i] + tables.KEXP[i] + 1):
                if short:
                    taup[i][k] = tables.NOIK[i][k] * taup0[k]
                else:
                    taup[i][k] = tables.NOIK[i][k] * math.exp(tables.TOIK[i][k] * lntau)

    # Pure-fluid contributions.
    for i in range(1, tables.NCOMP + 1):
        if x[i] <= _EPSILON:
            continue
        for k in range(1, tables.KPOL[i] + 1):
            ndt = x[i] * delp[tables.DOIK[i][k]] * taup[i][k]
            ndtd = ndt * tables.DOIK[i][k]
            ar[0][1] += ndtd
            ar[0][2] += ndtd * (tables.DOIK[i][k] - 1)
            if itau:
                ndtt = ndt * tables.TOIK[i][k]
                ar[0][0] += ndt
                ar[1][0] += ndtt
                ar[2][0] += ndtt * (tables.TOIK[i][k] - 1.0)
                ar[1][1] += ndtt * tables.DOIK[i][k]
                ar[1][2] += ndtt * tables.DOIK[i][k] * (tables.DOIK[i][k] - 1)
                ar[0][3] += ndtd * (tables.DOIK[i][k] - 1) * (tables.DOIK[i][k] - 2)
        for k in range(1 + tables.KPOL[i], tables.KPOL[i] + tables.KEXP[i] + 1):
            ndt = x[i] * delp[tables.DOIK[i][k]] * taup[i][k] * expd[tables.COIK[i][k]]
            ex = tables.COIK[i][k] * delp[tables.COIK[i][k]]
            ex2 = tables.DOIK[i][k] - ex
            ex3 = ex2 * (ex2 - 1.0)
            ar[0][1] += ndt * ex2
            ar[0][2] += ndt * (ex3 - tables.COIK[i][k] * ex)
            if itau:
                ndtt = ndt * tables.TOIK[i][k]
                ar[0][0] += ndt
                ar[1][0] += ndtt
                ar[2][0] += ndtt * (tables.TOIK[i][k] - 1.0)
                ar[1][1] += ndtt * ex2
                ar[1][2] += ndtt * (ex3 - tables.COIK[i][k] * ex)
                ar[0][3] += ndt * (
                    ex3 * (ex2 - 2.0)
                    - ex * (3.0 * ex2 - 3.0 + tables.COIK[i][k]) * tables.COIK[i][k]
                )

    # Mixture departure contributions.
    for i in range(1, tables.NCOMP):
        if x[i] <= _EPSILON:
            continue
        for j in range(i + 1, tables.NCOMP + 1):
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

    if tables.GAO is not None:
        nh3_kernel.gao_terms(ar, del_, tau, x[tables.GAO["index"]], itau, tables.GAO)
    if tables.NH3_DEP is not None:
        nh3_kernel.nh3_departure(ar, del_, tau, x, itau, tables.NH3_DEP)

    return ar


def molar_mass(x: list[float], tables: Tables) -> float:
    """The molar mass of a composition, g/mol."""
    return sum(x[i] * tables.MM[i] for i in range(1, tables.NCOMP + 1))


def properties(t: float, d: float, x: list[float], tables: Tables) -> dict[str, float]:
    """The property set at a temperature (K), density (mol/L) and composition."""
    mm = molar_mass(x, tables)
    a0 = alpha0(t, d, x, tables)
    ar = alphar(True, t, d, x, tables)

    rt = R * t
    z = 1.0 + ar[0][1]
    pressure_kpa = d * rt * z
    dpdd = rt * (1.0 + 2.0 * ar[0][1] + ar[0][2])
    dpdt = d * R * (1.0 + ar[0][1] - ar[1][1])
    d2pdtd = R * (1.0 + 2.0 * ar[0][1] + ar[0][2] - 2.0 * ar[1][1] - ar[1][2])

    u = rt * (a0[1] + ar[1][0])
    h = rt * (1.0 + ar[0][1] + a0[1] + ar[1][0])
    s = R * (a0[1] + ar[1][0] - a0[0] - ar[0][0])
    cv = -R * (a0[2] + ar[2][0])
    g = rt * (1.0 + ar[0][1] + a0[0] + ar[0][0])

    if d > _EPSILON:
        cp = cv + divide(t * (dpdt / d) * (dpdt / d), dpdd)
        d2pdd2 = rt * (2.0 * ar[0][1] + 4.0 * ar[0][2] + ar[0][3]) / d
        jt = divide(divide(divide(t / d * dpdt, dpdd) - 1.0, cp), d)
    else:
        cp = cv + R
        d2pdd2 = 0.0
        jt = 1.0e20
    w = math.sqrt(max(0.0, 1000.0 * cp / cv * dpdd / mm)) if cv > _EPSILON else 0.0
    kappa = divide(w * w * mm, rt * 1000.0 * z)

    return {
        "z": z,
        "p": pressure_kpa,
        "dpdd": dpdd,
        "d2pdd2": d2pdd2,
        "dpdt": dpdt,
        "d2pdtd": d2pdtd,
        "jt": jt,
        "kappa": kappa,
        "u": u,
        "h": h,
        "s": s,
        "cv": cv,
        "cp": cp,
        "g": g,
        "w": w,
    }


def pressure(t: float, d: float, x: list[float], tables: Tables) -> tuple[float, float]:
    """The pressure (kPa) and its density derivative."""
    ar = alphar(False, t, d, x, tables)
    z = 1.0 + ar[0][1]
    return d * R * t * z, R * t * (1.0 + 2.0 * ar[0][1] + ar[0][2])


def pseudo_critical(x: list[float], tables: Tables) -> tuple[float, float]:
    """The pseudo-critical temperature and density."""
    tcx = sum(x[i] * tables.TC[i] for i in range(1, tables.NCOMP + 1))
    vcx = sum(x[i] / tables.DC[i] for i in range(1, tables.NCOMP + 1))
    dcx = 1.0 / vcx if vcx > _EPSILON else 0.0
    return tcx, dcx


def solve_density(t: float, pressure_kpa: float, x: list[float], tables: Tables) -> float:
    """Solve `P(D) = pressure_kpa` for the molar density (mol/L)."""
    _, dcx = pseudo_critical(x, tables)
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


def residual_energy(t: float, d: float, x: list[float], tables: Tables) -> float:
    """The dimensionless residual Helmholtz energy ``alpha^r`` at ``(T, D, x)``."""
    return alphar(True, t, d, x, tables)[0][0]


def density_gerg(flag: int, t: float, pressure_kpa: float, x: list[float], tables: Tables) -> float:
    """The molar density (mol/L) at ``(T, p)`` by ``DensityGERG``'s log-volume Newton."""
    if pressure_kpa < _EPSILON:
        return 0.0
    _, dcx = pseudo_critical(x, tables)
    d = dcx * 3.0 if flag == 2 else pressure_kpa / R / t
    plog = natural_log(pressure_kpa)
    vlog = -natural_log(d)
    n_fail = 0
    i_fail = 0

    for it in range(1, 51):
        if not -7.0 <= vlog <= 100.0 or it in (20, 30, 40) or i_fail == 1:
            i_fail = 0
            if n_fail > 2:
                d = pressure_kpa / R / t
            n_fail += 1
            if n_fail == 1:
                d = dcx * 3.0
            elif n_fail == 2:
                d = dcx * 2.5
            elif n_fail == 3:
                d = dcx * 2.0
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
                    d = math.exp(-vlog)
                    if flag > 0:
                        props = properties(t, d, x, tables)
                        if (
                            props["p"] <= 0.0
                            or props["dpdd"] <= 0.0
                            or props["d2pdtd"] <= 0.0
                            or props["cv"] <= 0.0
                            or props["cp"] <= 0.0
                            or props["w"] <= 0.0
                        ):
                            return pressure_kpa / R / t
                    return d
    return pressure_kpa / R / t


def phase_density(
    liquid: bool, t: float, pressure_kpa: float, x: list[float], tables: Tables
) -> float | None:
    """The density root ``GERG2008.phaseDensity`` selects, in mol/L, or ``None``."""
    if not (t > 0.0 and math.isfinite(t) and pressure_kpa > 0.0 and math.isfinite(pressure_kpa)):
        return None
    flag = 2 if liquid else 0
    density = math.nan
    if flag == 2:
        last_slope = [0.0]

        def pressure_at(trial: float) -> float:
            p, dpdd = pressure(t, trial, x, tables)
            last_slope[0] = dpdd
            return p

        density = liquid_density.solve_with_slope(pressure_kpa, pressure_at, lambda: last_slope[0])
    if not (density > 0.0 and math.isfinite(density)):
        density = density_gerg(flag, t, pressure_kpa, x, tables)
        p_calc, dpdd = pressure(t, density, x, tables)
        if not (
            density > 0.0 and dpdd > 0.0 and abs(p_calc - pressure_kpa) <= 1.0e-7 * pressure_kpa
        ):
            if flag == 2:
                return None
            return phase_density(True, t, pressure_kpa, x, tables)
    return density


__all__ = [
    "BASE",
    "MAX_COMPONENTS",
    "NCOMP",
    "R",
    "Tables",
    "alphar",
    "component_index",
    "composition",
    "density_gerg",
    "is_component",
    "molar_mass",
    "phase_density",
    "pressure",
    "properties",
    "reducing_parameters",
    "residual_energy",
    "solve_density",
]
