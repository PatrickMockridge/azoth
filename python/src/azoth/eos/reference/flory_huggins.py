"""The arithmetic ``FloryHugginsAsphalteneModel`` shares between its state and its scan.

Specs: ``specs/models/eos/flory_huggins_asphaltene.toml`` and
``specs/models/eos/flory_huggins_asphaltene_onset.toml``. The Rust kernel carries the
reasoning; this is the same arithmetic in SI floats.
"""

from __future__ import annotations

import math
from dataclasses import dataclass
from typing import TYPE_CHECKING, NamedTuple

from azoth.core.units import quantity
from azoth.eos.cubic import SRK
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference.pt_flash import _pt_flash

if TYPE_CHECKING:
    from azoth.eos.mixture import Component, Mixture

#: ``FloryHugginsAsphalteneModel.R_GAS``, the class's own literal.
R_GAS = 8.314

#: ``ThermodynamicConstantsInterface.R``, which ``Phase.getMolarVolume`` uses.
R_THERMO = 8.3144621

#: CODATA's molar gas constant, which the databank's shifts are built with.
R_CODATA = 8.31446261815324

#: The class's bisection cap and its tolerance on the onset, in bar.
ONSET_BISECTIONS = 50
ONSET_TOLERANCE_BAR = 1.0e-3

#: The gamma split's midpoint grid.
GAMMA_GRID = 20_000


@dataclass(frozen=True, slots=True)
class Config:
    """The model's configuration, in the class's own units."""

    asphalt_molar_volume_cm3: float
    delta_asphaltene: float
    delta_temperature_coefficient: float
    delta_reference_temperature: float
    asphaltene_molar_mass: float
    asphaltene_density: float
    asphaltene_mass_fraction: float
    delta_rho_a: float
    delta_rho_b: float
    use_eos: bool
    live_oil_basis: bool
    fractions: int
    shape: float

    def delta_asphaltene_at(self, temperature: float) -> float:
        """The asphaltene solubility parameter at a temperature, MPa^0.5."""
        return self.delta_asphaltene + self.delta_temperature_coefficient * (
            temperature - self.delta_reference_temperature
        )


class OilState(NamedTuple):
    """The oil-phase state the class's ``oilState`` collects."""

    density: float
    molar_volume_cm3: float
    delta_l: float
    mass_ratio: float
    molar_mass: float
    z_factor: float
    h_dep_rt: float


def make_config(
    asphalt_molar_volume_m3: float,
    asphaltene_solubility_parameter: float,
    asphaltene_molar_mass_kg: float,
    asphaltene_density: float,
    asphaltene_mass_fraction: float,
    delta_rho_coefficient_a: float,
    delta_rho_coefficient_b: float,
    reference_temperature: float,
    temperature_coefficient: float,
    solubility_parameter_method: str,
    live_oil_basis: bool,
    number_of_asphaltene_fractions: float,
    distribution_shape: float,
) -> Config:
    """The configuration from the spec's inputs, in the class's own units."""
    from azoth.core.errors import InvalidInputError

    if not (0.0 <= asphaltene_mass_fraction <= 1.0):
        raise InvalidInputError(
            "asphaltene_mass_fraction",
            f"{asphaltene_mass_fraction} is not a mass fraction between zero and one",
        )
    for name, value in (
        ("asphaltene_molar_mass", asphaltene_molar_mass_kg),
        ("asphaltene_density", asphaltene_density),
        ("asphalt_molar_volume", asphalt_molar_volume_m3),
    ):
        if not (value > 0.0):
            raise InvalidInputError(name, "a positive value is required")
    if not (distribution_shape > 0.0):
        raise InvalidInputError("distribution_shape", "the gamma split's shape is positive")
    if number_of_asphaltene_fractions < 1.0:
        raise InvalidInputError(
            "number_of_asphaltene_fractions", "the gamma split needs at least one slice"
        )
    if abs(number_of_asphaltene_fractions - round(number_of_asphaltene_fractions)) > 1.0e-9:
        raise InvalidInputError(
            "number_of_asphaltene_fractions",
            f"{number_of_asphaltene_fractions} is not a whole number of slices",
        )
    if solubility_parameter_method == "density_correlation":
        use_eos = False
    elif solubility_parameter_method == "eos":
        use_eos = True
    else:
        raise InvalidInputError(
            "solubility_parameter_method",
            f"`{solubility_parameter_method}` is not `density_correlation` or `eos`",
        )
    return Config(
        asphalt_molar_volume_cm3=asphalt_molar_volume_m3 * 1.0e6,
        delta_asphaltene=asphaltene_solubility_parameter,
        delta_temperature_coefficient=temperature_coefficient,
        delta_reference_temperature=reference_temperature,
        asphaltene_molar_mass=asphaltene_molar_mass_kg * 1000.0,
        asphaltene_density=asphaltene_density,
        asphaltene_mass_fraction=asphaltene_mass_fraction,
        delta_rho_a=delta_rho_coefficient_a,
        delta_rho_b=delta_rho_coefficient_b,
        use_eos=use_eos,
        live_oil_basis=live_oil_basis,
        fractions=round(number_of_asphaltene_fractions),
        shape=distribution_shape,
    )


def build_mixture(components: list[str], eos: str, z: list[float]) -> Mixture:
    """A validated feed's mixture."""
    from azoth.core.errors import InvalidInputError
    from azoth.eos.components import mixture_of

    if eos not in ("pr", "srk"):
        raise InvalidInputError("eos", f"`{eos}` is not `pr` or `srk`")
    n = len(components)
    if len(z) != n:
        raise InvalidInputError("z", f"a feed for {n} components has {len(z)} entries")
    if any(value < 0.0 for value in z):
        raise InvalidInputError("z", "a mole fraction cannot be negative")
    total = sum(z)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the mole fractions sum to {total}, not to one; they are checked, not renormalised",
        )
    mixture, _ = mixture_of(components, eos=eos)
    return mixture


def _component_molar_mass(component: Component) -> float:
    molar_mass = component.molar_mass
    if molar_mass is None:
        return 0.0
    return float(molar_mass.to_base_units().magnitude)


def _shift(mixture: Mixture, x: list[float]) -> float:
    """The Peneloux shift, converted from CODATA's gas constant to NeqSim's literal."""
    components = list(mixture.components)
    if mixture.cubic == SRK:
        raw = sum(
            fraction * component.volume_shift_srk
            for fraction, component in zip(x, components, strict=True)
        )
    else:
        raw = mixture.volume_shift(x)
    return raw * (R_THERMO / R_CODATA)


def oil_state(
    mixture: Mixture, temperature: float, pressure: float, z: list[float], config: Config
) -> OilState:
    """The oil phase at ``(T, P)``: the flashed liquid, else the feed at its reported root."""
    # NeqSim's ``TPflash`` returns its last iterate at the cap, so the model's state is the
    # non-strict flash's; ``eos.pt_flash``'s strict raising is that id's contract.
    flash = _pt_flash(
        mixture, quantity(temperature, "K"), quantity(pressure, "Pa"), z, strict=False
    )[0]
    if flash.phase.name == "TWO_PHASE":
        x = list(flash.x)
        liquid = True
    elif flash.phase.name == "ALL_VAPOUR":
        x = list(z)
        liquid = False
    else:
        x = list(z)
        liquid = True

    reduced = reduced_parameters(mixture, temperature, pressure)
    state = phase_state(reduced, mixture.effective_kij(temperature), x, liquid=liquid)

    components = list(mixture.components)
    molar_mass = sum(
        fraction * _component_molar_mass(component)
        for fraction, component in zip(x, components, strict=True)
    )
    if not (molar_mass > 0.0):
        raise ValueError("the oil phase's components carry no molar mass")

    volume_eos = state.z * R_THERMO * temperature / pressure
    if not (volume_eos > 0.0):
        raise ValueError(f"the cubic root {state.z} gives no positive volume")
    volume = volume_eos - _shift(mixture, x)
    if not (volume > 0.0):
        raise ValueError(f"the corrected molar volume {volume} is not positive")
    density = molar_mass / volume

    if config.use_eos:
        u_res = R_THERMO * temperature * (state.h_dep_rt - (state.z - 1.0))
        cohesive = -u_res / volume_eos
        if cohesive < 0.0:
            raise ValueError(
                "the residual energy is not negative, so the cohesive energy density is not a state"
            )
        delta_l = math.sqrt(cohesive) / 1.0e3
    else:
        delta_l = config.delta_rho_a * density + config.delta_rho_b

    if flash.phase.name == "TWO_PHASE":
        oil_fraction = 1.0 - float(flash.vapour_fraction or 0.0)
    else:
        oil_fraction = 1.0
    feed_molar_mass = sum(
        fraction * _component_molar_mass(component)
        for fraction, component in zip(z, components, strict=True)
    )
    mass_ratio = feed_molar_mass / (oil_fraction * molar_mass) if oil_fraction > 0.0 else 1.0

    return OilState(
        density=density,
        molar_volume_cm3=volume * 1.0e6,
        delta_l=delta_l,
        mass_ratio=mass_ratio,
        molar_mass=molar_mass,
        z_factor=state.z,
        h_dep_rt=state.h_dep_rt,
    )


def chi(
    molar_volume_cm3: float, delta_liquid: float, temperature: float, delta_asphaltene: float
) -> float:
    """The Flory-Huggins interaction parameter."""
    difference = (delta_asphaltene - delta_liquid) * 1.0e3
    return molar_volume_cm3 * 1.0e-6 * difference * difference / (R_GAS * temperature)


def _residual(u: float, chi_value: float, ratio: float) -> float:
    one_minus = -math.expm1(u)
    return u + (1.0 - ratio) * one_minus + chi_value * one_minus * one_minus


def solubility_limit(chi_value: float, ratio: float) -> float:
    """The dissolved asphaltene volume fraction the oil can hold."""
    if not (chi_value > 0.0) or not (ratio > 0.0) or math.isinf(chi_value) or math.isinf(ratio):
        return 1.0
    a = 2.0 * chi_value
    b = ratio - 1.0 - 2.0 * chi_value
    discriminant = b * b - 4.0 * a
    if not (discriminant >= 0.0):
        return 1.0
    root = math.sqrt(discriminant)
    q = -0.5 * (b + math.copysign(root, b))
    if q == 0.0:
        return 1.0
    best_phi = math.nan
    best_g = -math.inf
    for phi in (q / a, 1.0 / q):
        if 0.0 < phi < 1.0:
            one_minus = 1.0 - phi
            value = math.log(phi) + (1.0 - ratio) * one_minus + chi_value * one_minus * one_minus
            if value > best_g:
                best_g = value
                best_phi = phi
    if not (best_g > 0.0):
        return 1.0
    low = -1.0e3
    high = math.log(best_phi)
    for _ in range(200):
        if high - low <= 1.0e-13 * max(1.0, abs(low)):
            break
        mid = 0.5 * (low + high)
        if _residual(mid, chi_value, ratio) > 0.0:
            high = mid
        else:
            low = mid
    return math.exp(0.5 * (low + high))


def gamma_split(
    mean_mw: float, min_mw: float, shape: float, slices: int
) -> tuple[list[float], list[float]]:
    """``PedersenAsphalteneCharacterization.gammaSplit``: equal-mole slices."""
    if not (mean_mw > min_mw) or not (min_mw >= 0.0) or not (shape > 0.0) or slices < 1:
        raise ValueError(
            "the gamma split needs meanMW > minMW >= 0, shape > 0 and at least one slice"
        )
    beta = (mean_mw - min_mw) / shape
    upper = beta * (shape + 40.0 * math.sqrt(shape) + 40.0)
    h = upper / GAMMA_GRID
    cumulative = [0.0] * (GAMMA_GRID + 1)
    cumulative_mass = [0.0] * (GAMMA_GRID + 1)
    for k in range(1, GAMMA_GRID + 1):
        x = (k - 0.5) * h
        density = math.exp((shape - 1.0) * math.log(x) - x / beta)
        cumulative[k] = cumulative[k - 1] + density * h
        cumulative_mass[k] = cumulative_mass[k - 1] + density * h * (min_mw + x)
    total = cumulative[GAMMA_GRID]
    mw = [0.0] * slices
    fraction = [0.0] * slices
    start = 0
    for i in range(slices):
        target = total * (i + 1) / slices
        end = GAMMA_GRID if i == slices - 1 else start
        while end < GAMMA_GRID and cumulative[end] < target:
            end += 1
        moles = cumulative[end] - cumulative[start]
        mass = cumulative_mass[end] - cumulative_mass[start]
        fraction[i] = moles / total
        mw[i] = mass / moles if moles > 0.0 else min_mw
        start = end
    mean = sum(f * m for f, m in zip(fraction, mw, strict=True))
    mw = [min_mw + (value - min_mw) * (mean_mw - min_mw) / (mean - min_mw) for value in mw]
    return mw, fraction


def precipitated_mass_fraction(state: OilState, temperature: float, config: Config) -> float:
    """The precipitated asphaltene mass fraction of the oil."""
    delta_asphaltene = config.delta_asphaltene_at(temperature)
    total = config.asphaltene_mass_fraction * (state.mass_ratio if config.live_oil_basis else 1.0)
    total = min(total, 1.0)

    if config.fractions <= 1:
        mws = [config.asphaltene_molar_mass]
        shares = [1.0]
    else:
        mws, mole = gamma_split(
            config.asphaltene_molar_mass,
            0.5 * config.asphaltene_molar_mass,
            config.shape,
            config.fractions,
        )
        shares = [f * m / config.asphaltene_molar_mass for f, m in zip(mole, mws, strict=True)]

    precipitated = 0.0
    for index, mass in enumerate(mws):
        molar_volume = (
            config.asphalt_molar_volume_cm3
            if config.fractions <= 1
            else mass / config.asphaltene_density * 1000.0
        )
        phi = solubility_limit(
            chi(molar_volume, state.delta_l, temperature, delta_asphaltene),
            molar_volume / state.molar_volume_cm3,
        )
        max_mass = (
            phi
            * config.asphaltene_density
            / (phi * config.asphaltene_density + (1.0 - phi) * state.density)
        )
        present = total * shares[index]
        if present > max_mass:
            precipitated += present - max_mass
    return precipitated


def precipitated_at(
    mixture: Mixture, temperature: float, pressure: float, z: list[float], config: Config
) -> float | None:
    """The precipitated mass fraction, or None where the flash cannot answer."""
    try:
        state = oil_state(mixture, temperature, pressure, z, config)
    except (ValueError, ArithmeticError):
        return None
    return precipitated_mass_fraction(state, temperature, config)


def onset_pressures(
    mixture: Mixture,
    temperature: float,
    start_pressure: float,
    min_pressure: float,
    z: list[float],
    config: Config,
    step_bar: float,
    threshold: float,
    tolerance_bar: float,
) -> tuple[float | None, float | None]:
    """The class's pressure scan: an upper onset and, after it, a lower one."""
    step = step_bar * 1.0e5
    previous_pressure = start_pressure
    previous_was_stable = False
    upper: float | None = None
    pressure = start_pressure
    while pressure >= min_pressure:
        precipitated = precipitated_at(mixture, temperature, pressure, z, config)
        if precipitated is not None and math.isfinite(precipitated) and precipitated > threshold:
            if not previous_was_stable:
                upper = pressure
                break
            upper = _bisect_upper(
                mixture,
                temperature,
                previous_pressure,
                pressure,
                z,
                config,
                threshold,
                tolerance_bar,
            )
            break
        if precipitated is None:
            previous_was_stable = False
        else:
            previous_pressure = pressure
            previous_was_stable = True
        if pressure == min_pressure:
            break
        pressure = max(min_pressure, pressure - step)

    lower: float | None = None
    if upper is not None:
        unstable: float | None = upper
        pressure = max(min_pressure, upper - step)
        while pressure >= min_pressure:
            precipitated = precipitated_at(mixture, temperature, pressure, z, config)
            if (
                precipitated is not None
                and math.isfinite(precipitated)
                and precipitated > threshold
            ):
                unstable = pressure
            elif precipitated is None:
                unstable = None
            elif unstable is not None:
                lower = _bisect_lower(
                    mixture,
                    temperature,
                    pressure,
                    unstable,
                    z,
                    config,
                    threshold,
                    tolerance_bar,
                )
                break
            if pressure == min_pressure:
                break
            pressure = max(min_pressure, pressure - step)
    return upper, lower


def _bisect_upper(
    mixture: Mixture,
    temperature: float,
    stable_pressure: float,
    unstable_pressure: float,
    z: list[float],
    config: Config,
    threshold: float,
    tolerance_bar: float,
) -> float | None:
    tolerance = tolerance_bar * 1.0e5
    high = stable_pressure
    low = unstable_pressure
    for _ in range(ONSET_BISECTIONS):
        if high - low <= tolerance:
            break
        middle = 0.5 * (high + low)
        precipitated = precipitated_at(mixture, temperature, middle, z, config)
        if precipitated is None:
            return None
        if precipitated > threshold:
            low = middle
        else:
            high = middle
    return 0.5 * (high + low)


def _bisect_lower(
    mixture: Mixture,
    temperature: float,
    stable_pressure: float,
    unstable_pressure: float,
    z: list[float],
    config: Config,
    threshold: float,
    tolerance_bar: float,
) -> float | None:
    tolerance = tolerance_bar * 1.0e5
    low = stable_pressure
    high = unstable_pressure
    for _ in range(ONSET_BISECTIONS):
        if high - low <= tolerance:
            break
        middle = 0.5 * (high + low)
        precipitated = precipitated_at(mixture, temperature, middle, z, config)
        if precipitated is None:
            return None
        if precipitated > threshold:
            high = middle
        else:
            low = middle
    return 0.5 * (high + low)


__all__ = [
    "Config",
    "OilState",
    "chi",
    "gamma_split",
    "oil_state",
    "onset_pressures",
    "precipitated_at",
    "precipitated_mass_fraction",
    "solubility_limit",
]
