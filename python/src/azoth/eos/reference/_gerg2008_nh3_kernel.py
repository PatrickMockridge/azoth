"""The GERG-2008 ammonia extension's arithmetic, as NeqSim's `GERG2008NH3` carries it.

The extension adds two blocks to the base Helmholtz kernel: the Gao et al. (2020) 20-term
reference equation for pure ammonia, evaluated at the mixture's reduced density and
temperature and weighted by the ammonia fraction; and the GBS departure functions for
Ar+NH3 and H2+NH3, whose non-integer density exponents and quadratic tau-Gaussian damping
cannot be expressed in the parent's departure arrays.

Both blocks fill the same ``ar[tau-order][delta-order]`` table the base kernel fills, in
its scaled convention: ``ar[0][k] = delta^k d^k/delta^k``, ``ar[k][0] = tau^k d^k/dtau^k``.
"""

from __future__ import annotations

import math
from typing import Any

_EPSILON = 1e-15


def gao_terms(
    ar: list[list[float]],
    delta: float,
    tau: float,
    xi: float,
    itau: bool,
    rules: dict[str, Any],
) -> None:
    """Add the pure-ammonia Gao residual and its derivatives, weighted by ``xi``."""
    if xi <= _EPSILON:
        return
    lntau = math.log(tau)
    delta2 = delta * delta
    delp = [1.0, delta, delta2, delta2 * delta, delta2 * delta2]
    exp_del1 = math.exp(-delta)
    exp_del2 = math.exp(-delta2)

    # Power terms: five polynomial and three exponential.
    for k in range(8):
        d = float(rules["pow_d"][k])
        t = rules["pow_t"][k]
        ndt = xi * rules["pow_n"][k] * delp[rules["pow_d"][k]] * math.exp(t * lntau)
        if rules["pow_l"][k] == 0:
            ar[0][1] += ndt * d
            ar[0][2] += ndt * d * (d - 1.0)
            if itau:
                ar[0][0] += ndt
                ar[1][0] += ndt * t
                ar[2][0] += ndt * t * (t - 1.0)
                ar[1][1] += ndt * t * d
                ar[1][2] += ndt * t * d * (d - 1.0)
                ar[0][3] += ndt * d * (d - 1.0) * (d - 2.0)
        else:
            l = rules["pow_l"][k]
            ndt *= exp_del1 if l == 1 else exp_del2
            ex = float(l) * delp[l]
            ex2 = d - ex
            ex3 = ex2 * (ex2 - 1.0)
            ar[0][1] += ndt * ex2
            ar[0][2] += ndt * (ex3 - float(l) * ex)
            if itau:
                ar[0][0] += ndt
                ar[1][0] += ndt * t
                ar[2][0] += ndt * t * (t - 1.0)
                ar[1][1] += ndt * t * ex2
                ar[1][2] += ndt * t * (ex3 - float(l) * ex)
                ar[0][3] += ndt * (ex3 * (ex2 - 2.0) - ex * (3.0 * ex2 - 3.0 + float(l)) * float(l))

    # Gaussian terms.
    for k in range(10):
        d = float(rules["gauss_d"][k])
        t = rules["gauss_t"][k]
        eta = rules["gauss_eta"][k]
        eps = rules["gauss_eps"][k]
        bet = rules["gauss_beta"][k]
        gam = rules["gauss_gamma"][k]
        d_diff = delta - eps
        t_diff = tau - gam
        sig_del = math.exp(-eta * d_diff * d_diff)
        sig_tau = math.exp(-bet * t_diff * t_diff)
        ndt = (
            xi
            * rules["gauss_n"][k]
            * delp[rules["gauss_d"][k]]
            * math.exp(t * lntau)
            * sig_del
            * sig_tau
        )
        cij0 = -eta * delta2
        eij0 = 2.0 * eta * eps * delta
        xid = d + 2.0 * cij0 + eij0
        xi2 = xid * xid - d + 2.0 * cij0
        ar[0][1] += ndt * xid
        ar[0][2] += ndt * xi2
        if itau:
            omega = t - 2.0 * bet * tau * t_diff
            omega2 = omega * omega - t - 2.0 * bet * tau * tau
            ar[0][0] += ndt
            ar[1][0] += ndt * omega
            ar[2][0] += ndt * omega2
            ar[1][1] += ndt * omega * xid
            ar[1][2] += ndt * omega * xi2
            ar[0][3] += ndt * (xid * (xi2 - 2.0 * (d + 2.0 * cij0)) + 2.0 * d)

    # GaoB near-critical terms.
    for k in range(2):
        d = float(rules["b_d"][k])
        t = rules["b_t"][k]
        eta = rules["b_eta"][k]
        eps = rules["b_eps"][k]
        bet = rules["b_beta"][k]
        gam = rules["b_gamma"][k]
        b = rules["b_b"][k]
        d_diff = delta - eps
        t_diff = tau - gam
        psi_del = math.exp(eta * d_diff * d_diff)
        big_d = b + bet * t_diff * t_diff
        psi_tau = math.exp(1.0 / big_d)
        ndt = xi * rules["b_n"][k] * delp[rules["b_d"][k]] * math.exp(t * lntau) * psi_del * psi_tau
        cij0 = eta * delta2
        eij0 = -2.0 * eta * eps * delta
        xid = d + 2.0 * cij0 + eij0
        xi2 = xid * xid - d + 2.0 * cij0
        ar[0][1] += ndt * xid
        ar[0][2] += ndt * xi2
        if itau:
            big_d2 = big_d * big_d
            big_d3 = big_d2 * big_d
            dhdtau = -2.0 * bet * t_diff / big_d2
            ct = t + tau * dhdtau
            d2hdtau2 = -2.0 * bet / big_d2 + 8.0 * bet * bet * t_diff * t_diff / big_d3
            dctdtau = dhdtau + tau * d2hdtau2
            ct2 = ct * ct - ct + tau * dctdtau
            ar[0][0] += ndt
            ar[1][0] += ndt * ct
            ar[2][0] += ndt * ct2
            ar[1][1] += ndt * ct * xid
            ar[1][2] += ndt * ct * xi2
            ar[0][3] += ndt * (xid * (xi2 - 2.0 * (d + 2.0 * cij0)) + 2.0 * d)


def nh3_departure(
    ar: list[list[float]],
    delta: float,
    tau: float,
    x: list[float],
    itau: bool,
    dep: dict[str, Any],
) -> None:
    """Add the GBS departure functions for the ammonia pairs."""
    xi = x[dep["nh3_index"]]
    if xi <= _EPSILON:
        return
    lndel = math.log(delta)
    lntau = math.log(tau)
    delta2 = delta * delta

    for pair in dep["pairs"]:
        xj = x[pair["lower"]]
        if xj <= _EPSILON:
            continue
        xijf = xj * xi * pair["fij"]

        for k in range(pair["kpol"]):
            d = pair["pol_d"][k]
            t = pair["pol_t"][k]
            ndt = xijf * pair["pol_n"][k] * math.exp(d * lndel + t * lntau)
            ar[0][1] += ndt * d
            ar[0][2] += ndt * d * (d - 1.0)
            if itau:
                ar[0][0] += ndt
                ar[1][0] += ndt * t
                ar[2][0] += ndt * t * (t - 1.0)
                ar[1][1] += ndt * t * d
                ar[1][2] += ndt * t * d * (d - 1.0)
                ar[0][3] += ndt * d * (d - 1.0) * (d - 2.0)

        for k in range(pair["kgbs"]):
            d = pair["gbs_d"][k]
            t = pair["gbs_t"][k]
            eta = pair["gbs_eta"][k]
            eps = pair["gbs_eps"][k]
            bet = pair["gbs_beta"][k]
            gam = pair["gbs_gamma"][k]
            d_diff = delta - eps
            t_diff = tau - gam
            sig_del = math.exp(-eta * d_diff * d_diff)
            sig_tau = math.exp(-bet * t_diff * t_diff)
            ndt = xijf * pair["gbs_n"][k] * math.exp(d * lndel + t * lntau) * sig_del * sig_tau
            cij0 = -eta * delta2
            eij0 = 2.0 * eta * eps * delta
            xid = d + 2.0 * cij0 + eij0
            xi2 = xid * xid - d + 2.0 * cij0
            ar[0][1] += ndt * xid
            ar[0][2] += ndt * xi2
            if itau:
                omega = t - 2.0 * bet * tau * t_diff
                omega2 = omega * omega - t - 2.0 * bet * tau * tau
                ar[0][0] += ndt
                ar[1][0] += ndt * omega
                ar[2][0] += ndt * omega2
                ar[1][1] += ndt * omega * xid
                ar[1][2] += ndt * omega * xi2
                ar[0][3] += ndt * (xid * (xi2 - 2.0 * (d + 2.0 * cij0)) + 2.0 * d)


__all__ = ["gao_terms", "nh3_departure"]
