"""``eos.bns_characterization`` - ``SystemBnsEos``'s characterisation.

Spec: ``specs/models/eos/bns_characterization.toml``. The six slots are CO2, H2S, N2,
H2, hydrocarbon, helium; the helium row is ``PhaseBNS.addComponent``'s fixed set. The
hydrocarbon's acentric factor, Omega pair and volume shift are **not** updated.
"""

from __future__ import annotations

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BnsCharacterizationResult
from azoth.core.units import from_si
from azoth.core.warnings import Warning

MODEL_ID = "eos.bns_characterization"

_R = 8.3144621
_MW_AIR = 28.97
_MW_CH4 = 16.0425
_HELIUM_MOLAR_MASS = 4.003
_TC_CH4 = 343.008 * 5.0 / 9.0
_PC_CH4_BAR = 667.029 * 0.06894757293168

_TCS = [547.416 * 5.0 / 9.0, 672.120 * 5.0 / 9.0, 227.160 * 5.0 / 9.0, 47.430 * 5.0 / 9.0, 1.0]
_PCS_BAR = [
    1069.51 * 0.06894757293168,
    1299.97 * 0.06894757293168,
    492.84 * 0.06894757293168,
    187.53 * 0.06894757293168,
    1.0,
]
_MWS = [44.01 / 1000.0, 34.082 / 1000.0, 28.014 / 1000.0, 2.016 / 1000.0, 0.0]
_ACFS = [0.12253, 0.04909, 0.037, -0.217, -0.03899]
_OMEGA_A = [0.427671, 0.436725, 0.457236, 0.457236, 0.457236]
_OMEGA_B = [0.0696397, 0.0724345, 0.0777961, 0.0777961, 0.0777961]
_VSHIFT = [-0.27607, -0.22901, -0.21066, -0.36270, -0.19076]

_HELIUM_TC = 6.35 * 5.0 / 9.0
_HELIUM_PC_BAR = 32.9236 * 0.06894757293168
_HELIUM_ACF = -0.17984
_HELIUM_OMEGA_A = 0.457236
_HELIUM_OMEGA_B = 0.0777961
_HELIUM_VSHIFT = -0.078082

_CP_BASE = (
    (2.725473196, 0.004103751, 1.5602e-5, -4.19321e-8, 3.10542e-11),
    (4.446031265, -0.005296052, 2.0533e-5, -2.58993e-8, 1.25555e-11),
    (3.423811591, 0.001007461, -4.58491e-6, 8.4252e-9, -4.38083e-12),
    (1.421468418, 0.018192108, -6.04285e-5, 9.08033e-8, -5.18972e-11),
    (5.369051342, -0.014851371, 4.86358e-5, -3.70187e-8, 1.80641e-12),
    (2.5, 0.0, 0.0, 0.0, 0.0),
)
_CP_A0 = (7.8570e-4, 1.3123e-3, 9.8133e-4, 1.6463e-3, 1.7306e-2)
_CP_A1 = (-8.1649e-3, 5.5485e-3, 8.3258e-2, 2.0635e-1, 2.5551)


def _hydrocarbon_sg(z: list[float], helium: float, sg: float) -> float:
    if z[4] <= 0.0:
        return 0.75
    non_hc = helium * _HELIUM_MOLAR_MASS
    for i in range(4):
        non_hc += z[i] * _MWS[i] * 1000.0
    return max(_MW_CH4 / _MW_AIR, (sg - non_hc / _MW_AIR) / z[4])


def _pseudo_critical(sg_hc: float, associated: bool) -> tuple[float, float]:
    x = max(0.0, _MW_AIR * sg_hc - _MW_CH4)
    if associated:
        tpc = (2695.14765 * x / (274.341701 + x) + 343.008) * 5.0 / 9.0
        slope = 0.177497835 * 0.0283168466 / 453.59237
    else:
        tpc = (1098.10948 * x / (101.529237 + x) + 343.008) * 5.0 / 9.0
        slope = 0.170931432 * 0.0283168466 / 453.59237
    vc_on_zc = slope * x + _R * _TC_CH4 / (_PC_CH4_BAR * 1.0e5)
    return tpc, _R * tpc / vc_on_zc / 1.0e5


def bns_characterization(
    sg: float,
    y_co2: float,
    y_h2s: float,
    y_n2: float,
    y_h2: float,
    y_he: float,
    associated_gas: str,
) -> BnsCharacterizationResult:
    """One ``SystemBnsEos`` characterisation at a composition and relative density."""
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    apply_checks(
        checks_for(spec).on_input,
        {
            "sg": sg,
            "y_co2": y_co2,
            "y_h2s": y_h2s,
            "y_n2": y_n2,
            "y_h2": y_h2,
            "y_he": y_he,
        }.get,
        warnings,
    )
    if associated_gas == "associated_gas":
        associated = True
    elif associated_gas == "gas_condensate":
        associated = False
    else:
        raise InvalidInputError(
            "associated_gas",
            f"is {associated_gas!r}; it is 'associated_gas' or 'gas_condensate'",
        )

    total = y_co2 + y_h2s + y_n2 + y_h2 + y_he
    if total > 1.0:
        raise InvalidInputError("y_co2", f"the supplied mole fractions sum to {total}, above one")

    z = [y_co2, y_h2s, y_n2, y_h2, 1.0 - total]
    sg_hc = _hydrocarbon_sg(z, y_he, sg)
    tc_hc, pc_hc_bar = _pseudo_critical(sg_hc, associated)
    tcs = [*_TCS[:4], tc_hc, _HELIUM_TC]
    pcs = [*_PCS_BAR[:4], pc_hc_bar, _HELIUM_PC_BAR]
    mws = [*_MWS[:4], sg_hc * _MW_AIR / 1000.0, _HELIUM_MOLAR_MASS / 1000.0]

    cp = [[value * _R for value in row] for row in _CP_BASE]
    x_mw = mws[4] * 1000.0 - _MW_CH4
    for k in range(5):
        cp[4][k] *= _CP_A0[k] * x_mw * x_mw + _CP_A1[k] * x_mw + 1.0

    return BnsCharacterizationResult(
        component_count=6 if y_he > 0.0 else 5,
        x=tuple([*z, y_he]),
        tc=tuple(from_si(value, "K") for value in tcs),
        pc=tuple(from_si(value * 1.0e5, "Pa") for value in pcs),
        molar_mass=tuple(from_si(value, "kg/mol") for value in mws),
        acentric_factor=tuple([*_ACFS, _HELIUM_ACF]),
        omega_a=tuple([*_OMEGA_A, _HELIUM_OMEGA_A]),
        omega_b=tuple([*_OMEGA_B, _HELIUM_OMEGA_B]),
        volume_shift=tuple([*_VSHIFT, _HELIUM_VSHIFT]),
        cp_a=tuple(from_si(row[0], "J/(mol*K)") for row in cp),
        cp_b=tuple(from_si(row[1], "J/(mol*K**2)") for row in cp),
        cp_c=tuple(from_si(row[2], "J/(mol*K**3)") for row in cp),
        cp_d=tuple(from_si(row[3], "J/(mol*K**4)") for row in cp),
        cp_e=tuple(from_si(row[4], "J/(mol*K**5)") for row in cp),
        hydrocarbon_sg=sg_hc,
        warnings=tuple(warnings),
    )
