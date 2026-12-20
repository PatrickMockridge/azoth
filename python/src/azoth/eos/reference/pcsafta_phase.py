"""``eos.pcsafta_phase`` - associating PC-SAFT's phase state, pure Python."""

from __future__ import annotations

import math
from collections.abc import Sequence
from typing import NamedTuple

from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import PcsaftaPhaseResult
from azoth.core.units import Q, input_to_si, ureg
from azoth.core.warnings import Warning
from azoth.eos.components import entry, pcsaft_kij_for
from azoth.eos.reference.pcsaft_rahmat_phase import AVOGADRO, R, _Component, _State
from azoth.eos.reference.pcsaft_rahmat_phase import (
    _molar_volume as _base_molar_volume,
)

MODEL_ID = "eos.pcsafta_phase"

_CHARGES: dict[str, tuple[int, ...]] = {
    "4C": (1, 1, -1, -1),
    "2B": (1, -1),
    "1A": (-1,),
    "2A": (-1, -1),
}


class _AssocComponent(NamedTuple):
    base: _Component
    energy: float
    volume: float
    sites: int
    scheme: str | None


def _within(scheme: str, a: int, b: int) -> bool:
    if scheme in ("1A", "2A"):
        return True
    charges = _CHARGES[scheme]
    return charges[a] * charges[b] < 0


def _across(scheme_a: str, scheme_b: str, a: int, b: int) -> bool:
    return _CHARGES[scheme_a][a] * _CHARGES[scheme_b][b] < 0


def _association_layout(
    components: Sequence[_AssocComponent],
) -> tuple[list[int], int]:
    offsets: list[int] = []
    total = 0
    for component in components:
        offsets.append(total)
        total += component.sites if component.sites > 0 and component.scheme else 0
    return offsets, total


def _solve_association(
    components: Sequence[_AssocComponent],
    offsets: Sequence[int],
    x: Sequence[float],
    t: float,
    v: float,
    site_x: list[float],
) -> tuple[float, float, float, list[float], float]:
    total_sites = len(site_x)
    if total_sites == 0:
        return 0.0, 0.0, 1.0, [0.0] * len(components), 0.0
    md3 = sum(
        fraction * component.base.m * _d(component.base, t) ** 3
        for fraction, component in zip(x, components, strict=True)
    )
    eta = math.pi / 6.0 * AVOGADRO * md3 / v
    if not (eta > 0.0 and eta < 1.0):
        raise OutOfRangeError("v", v, f"the PC-SAFTa packing fraction is {eta}, outside (0, 1)")
    one = 1.0 - eta
    g = (1.0 - eta / 2.0) / one**3
    dg_deta = (2.5 - eta) / one**4
    gcpav = dg_deta / g * (-eta / v)

    def comp_of(site: int) -> int:
        return sum(1 for offset in offsets if offset <= site) - 1

    def local_site(site: int) -> int:
        return site - offsets[comp_of(site)]

    def sites_of(component: int) -> range:
        count = (
            components[component].sites
            if components[component].sites > 0 and components[component].scheme
            else 0
        )
        return range(offsets[component], offsets[component] + count)

    def allowed(a: int, b: int) -> bool:
        ia, ib = comp_of(a), comp_of(b)
        sa = components[ia].scheme
        sb = components[ib].scheme
        # claim-ok: test_python_and_rust_agree
        assert sa is not None and sb is not None
        if ia == ib:
            return _within(sa, local_site(a), local_site(b))
        return _across(sa, sb, local_site(a), local_site(b))

    delta = [0.0] * (total_sites * total_sites)
    for a in range(total_sites):
        ia = comp_of(a)
        ca = components[ia]
        for b in range(total_sites):
            if not allowed(a, b):
                continue
            ib = comp_of(b)
            cb = components[ib]
            energy = 0.5 * (ca.energy + cb.energy)
            sigma = 0.5 * (ca.base.sigma + cb.base.sigma)
            size = math.sqrt(ca.base.sigma * cb.base.sigma) / sigma
            beta = math.sqrt(ca.volume * cb.volume) * size**3
            exponent = math.exp(energy / (R * t)) - 1.0
            delta[a * total_sites + b] = exponent * sigma**3 * AVOGADRO * beta * g

    next_x = [0.0] * total_sites
    for _ in range(100):
        error = 0.0
        for component_index, _component in enumerate(components):
            for site in sites_of(component_index):
                old = site_x[site]
                sum_delta = 0.0
                for partner_component in range(len(components)):
                    for partner in sites_of(partner_component):
                        if allowed(site, partner):
                            sum_delta += (
                                x[partner_component]
                                * site_x[partner]
                                * delta[site * total_sites + partner]
                            )
                target = 1.0 / (1.0 + sum_delta / v)
                if not (target > 0.0 and target <= 1.0):
                    raise OutOfRangeError("v", v, "a site fraction target is outside (0, 1]")
                next_x[site] = math.sqrt(old * target)
                error = max(error, abs(old / target - 1.0))
        if error < 1.0e-12:
            break
        site_x[:] = next_x
    else:
        raise OutOfRangeError("v", v, "the PC-SAFTa site balance did not converge")

    hcpatot = 0.0
    f_assoc = 0.0
    for component_index, _component in enumerate(components):
        h = sum(1.0 - site_x[site] for site in sites_of(component_index))
        f = sum(
            math.log(site_x[site]) - 0.5 * site_x[site] + 0.5 for site in sites_of(component_index)
        )
        hcpatot += x[component_index] * h
        f_assoc += x[component_index] * f
    d_f_dn: list[float] = []
    for component_index, component in enumerate(components):
        sum_ln = sum(math.log(site_x[site]) for site in sites_of(component_index))
        d = _d(component.base, t)
        deta_dn = math.pi / 6.0 * AVOGADRO * component.base.m * d**3 / v
        dlogg_dn = dg_deta / g * deta_dn
        d_f_dn.append(sum_ln - 0.5 * hcpatot * dlogg_dn)
    d_f_dv = hcpatot / (2.0 * v) * (1.0 - v * gcpav)
    return hcpatot, f_assoc, g, d_f_dn, d_f_dv


def _d(component: _Component, t: float) -> float:
    return component.sigma * (1.0 - 0.12 * math.exp(-3.0 * component.epsik / t))


def _molar_volume_associating(
    base: Sequence[_Component],
    assoc: Sequence[_AssocComponent],
    offsets: Sequence[int],
    kij: Sequence[float],
    x: Sequence[float],
    t: float,
    p: float,
    side: str,
    site_x: list[float],
) -> tuple[float, float, float, float, list[float]]:
    md3 = sum(
        fraction * component.m * _d(component, t) ** 3
        for fraction, component in zip(x, base, strict=True)
    )
    packed_si = math.pi / 6.0 * AVOGADRO * md3
    gas = side == "vapour"
    eta = min(0.1, packed_si * p / (R * t)) if gas else 0.6
    lower = 0.0
    upper = 0.95
    bracketed = False
    for _ in range(500):
        v = packed_si / eta
        hcpatot, f_assoc, _, d_f_dn, d_f_dv = _solve_association(assoc, offsets, x, t, v, site_x)
        _ = hcpatot
        base_over_rt = _State(base, kij, x, t, v).pressure_over_rt()
        residual = R * t * (base_over_rt - d_f_dv) - p
        if not math.isfinite(residual):
            raise OutOfRangeError("P", p, "the PC-SAFTa pressure residual is not finite")
        if abs(residual) < 1.0e-10 * max(1.0e5, p):
            return v, p * v / (R * t), f_assoc, 0.0, d_f_dn
        if residual > 0.0:
            upper = eta
            bracketed |= gas
        else:
            lower = eta
            bracketed |= not gas
        eta = (lower + upper) / 2.0 if bracketed else (min(upper, eta * 1.1) if gas else eta / 1.1)
    raise OutOfRangeError("P", p, "the PC-SAFTa volume solve reached its 500-step cap")


def pcsafta_phase(
    components: list[str],
    T: Q,
    P: Q,
    z: list[float],
    compressed_phase: str,
) -> PcsaftaPhaseResult:
    """One associating PC-SAFT phase's state at a temperature, pressure and composition.

    See :func:`azoth.eos.reference.pcsafta_phase`.
    """
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)
    if compressed_phase.strip().lower() not in ("liquid", "vapour", "vapor"):
        raise InvalidInputError(
            "compressed_phase",
            f'{compressed_phase!r} is not a side. The spec\'s values are "liquid" and "vapour"',
        )
    side = "liquid" if compressed_phase.strip().lower() == "liquid" else "vapour"
    if len(components) != len(z):
        raise InvalidInputError(
            "z", f"{len(components)} components but {len(z)} fractions; the two must match"
        )
    total = sum(z)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the mole fractions sum to {total}, not to one. Renormalising them here would "
            f"make a composition error invisible in every number downstream, so it is "
            f"refused instead",
        )

    base: list[_Component] = []
    assoc: list[_AssocComponent] = []
    for name in components:
        record = entry(name)
        component = _Component(record.m_saft, record.sigma_saft, record.epsik_saft)
        if not component.has_parameters():
            raise InvalidInputError(
                "components",
                f"`{name}` has no PC-SAFT parameters (m, sigma and epsilon/k are the "
                "table's zero marker)",
            )
        base.append(component)
        scheme_name = (record.association_scheme or "").strip()
        assoc.append(
            _AssocComponent(
                base=component,
                energy=record.association_energy_pcsaft,
                volume=record.association_volume_pcsaft,
                sites=round(record.association_sites),
                scheme=scheme_name if scheme_name in _CHARGES else None,
            )
        )
    offsets, total_sites = _association_layout(assoc)
    pairs = pcsaft_kij_for(tuple(components))
    n = len(components)
    kij = [0.0] * (n * n)
    for (i, j), value in pairs.items():
        kij[i * n + j] = value
        kij[j * n + i] = value

    if total_sites == 0:
        v, z_factor, _ = _base_molar_volume(base, kij, z, t_si, p_si, side)
        f_assoc = 0.0
        d_f_dn = [0.0] * n
    else:
        v, z_factor, f_assoc, _, d_f_dn = _molar_volume_associating(
            base, assoc, offsets, kij, z, t_si, p_si, side, [1.0] * total_sites
        )
    state = _State(base, kij, z, t_si, v)
    z_base = state.pressure_over_rt() * v
    ln_phi = [
        value + d_f_dn[index] + math.log(z_base) - math.log(z_factor)
        for index, value in enumerate(state.ln_fugacity_coefficients())
    ]
    t_d_f = state.t_d_helmholtz_rt_dt()
    h_over_rt = z_factor - 1.0 - t_d_f
    s_over_r = math.log(z_factor) - t_d_f - state.f()
    return PcsaftaPhaseResult(
        z_factor=z_factor,
        ln_phi=tuple(ln_phi),
        v=ureg.Quantity(v, "m**3/mol"),
        h_res=ureg.Quantity(h_over_rt * R * t_si, "J/mol"),
        s_res=ureg.Quantity((s_over_r - f_assoc) * R, "J/(mol*K)"),
        warnings=tuple(warnings),
    )


__all__ = ["pcsafta_phase"]
