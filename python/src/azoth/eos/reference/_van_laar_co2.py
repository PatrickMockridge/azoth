"""The CO2-carryover helpers of ``SystemVanLaarActivitySRK``.

Private: the six registered ids each import one function from here, so the
acid/water solubility arithmetic has one expression.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import (
    AcidSolubilityInCo2PpmResult,
    Co2NitricAcidKijFromDensityResult,
    Co2NitricAcidKijResult,
    Co2SrkDensityResult,
    Co2SulfuricAcidKijResult,
    ComponentSolubilityInCo2PpmResult,
)
from azoth.core.units import Q, from_si, input_to_si, quantity
from azoth.core.warnings import Warning
from azoth.eos.components import ge_van_laar_acid_phase_parameters, mixture_of
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference.ge_van_laar_acid_phase import ge_van_laar_acid_phase

R = 8.3144621
WATER_MOLAR_MASS = 18.01528
NITRIC_MOLAR_MASS = 63.01284
SULFURIC_MOLAR_MASS = 98.07848
NEGLIGIBLE_MOLES = 1.0e-30


def _acid_index(name: str) -> int:
    match name.strip().lower():
        case "nitric acid" | "hno3":
            return 1
        case "sulfuric acid" | "sulphuric acid" | "h2so4":
            return 2
        case other:
            raise InvalidInputError(
                "source_acid",
                f"`{other}` is not an acid this model covers; it is nitric acid or sulfuric acid",
            )


def _component_index(name: str) -> int:
    match name.strip().lower():
        case "water" | "h2o":
            return 0
        case "nitric acid" | "hno3":
            return 1
        case "sulfuric acid" | "sulphuric acid" | "h2so4":
            return 2
        case other:
            raise InvalidInputError(
                "component",
                f"`{other}` is not a component the Van Laar acid phase covers",
            )


def co2_srk_density(T: Q, P: Q) -> Co2SrkDensityResult:
    calc_id = "eos.co2_srk_density"
    spec = _spec_for(calc_id)
    warnings: list[Warning] = []
    t = input_to_si(spec, "T", T)
    p = input_to_si(spec, "P", P)
    apply_checks(checks_for(spec).on_input, {"T": t, "P": p}.get, warnings)

    mixture, _ = mixture_of(["CO2"], eos="srk")
    reduced = reduced_parameters(mixture, t, p)
    kij = mixture.effective_kij(t)
    vapour = phase_state(reduced, kij, [1.0], liquid=False)
    liquid = phase_state(reduced, kij, [1.0], liquid=True)
    stable = liquid if liquid.ln_phi[0] < vapour.ln_phi[0] else vapour
    molar_mass = mixture.components[0].molar_mass
    if molar_mass is None:
        raise InvalidInputError("components", "CO2 has no molar mass in the databank")
    volume = stable.z * R * t / p - mixture.components[0].volume_shift_srk
    density = molar_mass.to_base_units().magnitude / volume
    return Co2SrkDensityResult(
        density_kg_per_m3=from_si(density, "kg/m**3"),
        z_factor=stable.z,
        molar_volume=from_si(volume, "m**3/mol"),
        warnings=tuple(warnings),
    )


def co2_nitric_acid_kij_from_density(
    density_kg_per_m3: Q,
) -> Co2NitricAcidKijFromDensityResult:
    calc_id = "eos.co2_nitric_acid_kij_from_density"
    spec = _spec_for(calc_id)
    warnings: list[Warning] = []
    density = input_to_si(spec, "density_kg_per_m3", density_kg_per_m3)
    apply_checks(checks_for(spec).on_input, {"density_kg_per_m3": density}.get, warnings)
    clamped = min(max(density, 319.0), 1054.0)
    kij = 9.17377e-7 * clamped * clamped - 0.00132671 * clamped + 0.614188
    return Co2NitricAcidKijFromDensityResult(
        kij=kij,
        clamped_density=from_si(clamped, "kg/m**3"),
        warnings=tuple(warnings),
    )


def co2_sulfuric_acid_kij(T: Q) -> Co2SulfuricAcidKijResult:
    calc_id = "eos.co2_sulfuric_acid_kij"
    spec = _spec_for(calc_id)
    warnings: list[Warning] = []
    t = input_to_si(spec, "T", T)
    apply_checks(checks_for(spec).on_input, {"T": t}.get, warnings)
    return Co2SulfuricAcidKijResult(
        kij=0.13751412 - 0.00181899 * (t - 273.15 - 47.5),
        warnings=tuple(warnings),
    )


def co2_nitric_acid_kij(T: Q, P: Q) -> Co2NitricAcidKijResult:
    calc_id = "eos.co2_nitric_acid_kij"
    spec = _spec_for(calc_id)
    warnings: list[Warning] = []
    t = input_to_si(spec, "T", T)
    p = input_to_si(spec, "P", P)
    apply_checks(checks_for(spec).on_input, {"T": t, "P": p}.get, warnings)
    state = co2_srk_density(T, P)
    density = state.density_kg_per_m3.to_base_units().magnitude
    clamped = min(max(density, 319.0), 1054.0)
    kij = 9.17377e-7 * clamped * clamped - 0.00132671 * clamped + 0.614188
    return Co2NitricAcidKijResult(
        kij=kij,
        density_kg_per_m3=state.density_kg_per_m3,
        warnings=tuple(warnings),
    )


def _solubility(
    component: str,
    source_acid: str,
    acid_weight_percent: float,
    water_weight_percent: float,
    T: Q,
    P: Q,
    calc_id: str,
) -> tuple[float, float, float, list[Warning]]:
    from azoth import _models_gen

    spec = _models_gen.model(calc_id)
    warnings: list[Warning] = []
    t = input_to_si(spec, "T", T)
    p = input_to_si(spec, "P", P)
    apply_checks(
        checks_for(spec).on_input,
        {
            "T": t,
            "P": p,
            "acid_weight_percent": acid_weight_percent,
            "water_weight_percent": water_weight_percent,
        }.get,
        warnings,
    )
    acid = _acid_index(source_acid)
    target = _component_index(component)
    if not (math.isfinite(acid_weight_percent) and acid_weight_percent > 0.0):
        raise InvalidInputError(
            "acid_weight_percent", "must be finite and positive; a source liquid needs an acid"
        )
    if not (math.isfinite(water_weight_percent) and water_weight_percent >= 0.0):
        raise InvalidInputError("water_weight_percent", "must be finite and non-negative")

    names = ["water", "nitric acid", "sulfuric acid"]
    composition = [
        water_weight_percent / WATER_MOLAR_MASS,
        acid_weight_percent / NITRIC_MOLAR_MASS if acid == 1 else NEGLIGIBLE_MOLES,
        acid_weight_percent / SULFURIC_MOLAR_MASS if acid == 2 else NEGLIGIBLE_MOLES,
    ]
    total = sum(composition)
    composition = [value / total for value in composition]
    params = ge_van_laar_acid_phase_parameters(names)
    phase = ge_van_laar_acid_phase(params, T, quantity(1.0e5, "Pa"), composition)
    liquid_fugacity = composition[target] * math.exp(phase.ln_phi[target]) * 1.0e5

    from azoth.eos.reference.ge_flash import _trace_ln_phi

    trace = _trace_ln_phi(t, p, acid == 2)
    carrier_phi = math.exp(trace[target + 1])
    ppm = liquid_fugacity / (carrier_phi * p) * 1.0e6
    return ppm, liquid_fugacity, carrier_phi, warnings


def acid_solubility_in_co2_ppm(
    acid: str,
    acid_weight_percent: float,
    water_weight_percent: float,
    T: Q,
    P: Q,
) -> AcidSolubilityInCo2PpmResult:
    ppm, liquid_fugacity, carrier_phi, warnings = _solubility(
        acid,
        acid,
        acid_weight_percent,
        water_weight_percent,
        T,
        P,
        "eos.acid_solubility_in_co2_ppm",
    )
    return AcidSolubilityInCo2PpmResult(
        ppm=ppm,
        liquid_fugacity=from_si(liquid_fugacity, "Pa"),
        carrier_fugacity_coefficient=carrier_phi,
        warnings=tuple(warnings),
    )


def component_solubility_in_co2_ppm(
    component: str,
    source_acid: str,
    acid_weight_percent: float,
    water_weight_percent: float,
    T: Q,
    P: Q,
) -> ComponentSolubilityInCo2PpmResult:
    ppm, liquid_fugacity, carrier_phi, warnings = _solubility(
        component,
        source_acid,
        acid_weight_percent,
        water_weight_percent,
        T,
        P,
        "eos.component_solubility_in_co2_ppm",
    )
    return ComponentSolubilityInCo2PpmResult(
        ppm=ppm,
        liquid_fugacity=from_si(liquid_fugacity, "Pa"),
        carrier_fugacity_coefficient=carrier_phi,
        warnings=tuple(warnings),
    )
