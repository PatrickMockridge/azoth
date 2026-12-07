"""The composition-level per-salt equilibrium shared by the brine models.

``scale_saturation_ratio`` is the scalar form: one salt, the caller's mole fractions and
activity coefficients. A brine model holds the whole composition, so it takes its
coefficients from ``pitzer_phase`` and this module locates the ions, the water and the
hydrogen. NeqSim reads ``getActivityCoefficient`` off the phase it is pointed at, which is
the same choice.

**The hydromagnesite row is the one four-term product.** NeqSim's
``ScaleSaltEquilibrium.computeHydromagnesiteSR`` states ``Mg``, ``CO3``, water and ``OH-``
terms rather than the general two-ion form; the scalar calc cannot express it, so it is
carried here.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth.core.errors import InvalidInputError
from azoth.core.units import Q, from_si
from azoth.eos import components as databank
from azoth.eos.reference.pitzer_phase import pitzer_phase
from azoth.eos.reference.scale_saturation_ratio import (
    LN_SR_CLAMP,
    MIN_MOLALITY,
    scale_saturation_ratio,
)

#: The salt whose ion activity product the class states with four terms.
HYDROMAGNESITE = "hydromagnesite (3MgCO3-Mg(OH)2-3H2O)"


def applicable(components: Sequence[str], record: databank.SaltRecord) -> bool:
    """Whether the brine carries the species a ``compsalt`` row needs.

    Both ions and water, and ``H3O+`` for ``FeS`` alone: that is the class's
    ``applicable``.
    """

    def has(name: str) -> bool:
        key = name.strip().lower()
        return any(candidate.strip().lower() == key for candidate in components)

    return (
        has(record.cation)
        and has(record.anion)
        and has("water")
        and (record.name.lower() != "fes" or has("h3o+"))
    )


def salt_state(
    components: Sequence[str],
    z: Sequence[float],
    record: databank.SaltRecord,
    T: Q,
    P: Q,
) -> tuple[float, float]:
    """One row's saturation ratio and solubility product at a composition.

    The coefficients are ``pitzer_phase``'s over the same names and state, and the ratio
    is ``scale_saturation_ratio``'s; the hydromagnesite row takes the four-term product the
    class states for it.
    """
    n = len(components)
    if len(z) != n:
        raise InvalidInputError(
            "z", f"a brine of {n} components needs {n} mole fractions and got {len(z)}"
        )

    def index(name: str) -> int:
        key = name.strip().lower()
        for position, candidate in enumerate(components):
            if candidate.strip().lower() == key:
                return position
        raise InvalidInputError(
            "components",
            f"`{record.name}` is built from `{name}`, and this brine does not carry it",
        )

    first, second, water = index(record.cation), index(record.anion), index("water")
    water_mass = databank.entry("water").molar_mass
    if water_mass is None:
        raise InvalidInputError(
            "components", "water carries no molar mass, and a molality is per kilogram of it"
        )
    molar_mass_water = float(water_mass.to("kg/mol").magnitude)
    hydrogen = next(
        (
            z[position] / (z[water] * molar_mass_water)
            for position, candidate in enumerate(components)
            if candidate.strip().lower() == "h3o+"
        ),
        None,
    )

    coefficients = pitzer_phase(components, T, P, z)
    general = scale_saturation_ratio(
        record.name,
        z[first],
        z[second],
        z[water],
        coefficients.gamma[first],
        coefficients.gamma[second],
        z[water] * coefficients.gamma[water],
        T,
        P,
        h3o_molality=None if hydrogen is None else from_si(hydrogen, "mol/kg"),
    )

    if record.name == HYDROMAGNESITE:
        oh = next(
            (
                position
                for position, candidate in enumerate(components)
                if candidate.strip().lower() == "oh-"
            ),
            None,
        )
        ratio = _hydromagnesite_ratio(
            z,
            record,
            coefficients.gamma,
            water,
            first,
            second,
            oh,
            molar_mass_water,
            general.solubility_product,
        )
        return ratio, general.solubility_product
    return general.saturation_ratio, general.solubility_product


def _hydromagnesite_ratio(
    z: Sequence[float],
    record: databank.SaltRecord,
    gamma: Sequence[float],
    water: int,
    first: int,
    second: int,
    oh: int | None,
    molar_mass_water: float,
    ksp: float,
) -> float:
    """The class's four-term product for hydromagnesite.

    ``ln IAP = stoc1 ln(g1 m1) + stoc2 ln(g2 m2) + 3 ln(g3 m3) + 2 ln(g4 m4)``, where
    ``m3`` is water's molality and ``m4`` the hydrogen ion's. The 3 and 2 are the class's
    own; the two stoichiometries are the row's.
    """
    if oh is None:
        return 0.0
    solvent = z[water] * molar_mass_water
    if not solvent > 0.0 or not ksp > 0.0 or not math.isfinite(ksp):
        return 0.0
    m1 = z[first] / solvent
    m2 = z[second] / solvent
    m3 = z[water] / solvent
    m4 = z[oh] / solvent
    if m1 < MIN_MOLALITY or m2 < MIN_MOLALITY or m3 < MIN_MOLALITY or m4 < MIN_MOLALITY:
        return 0.0

    def positive(value: float) -> bool:
        return math.isfinite(value) and value > 0.0

    g1, g2, g3, g4 = gamma[first], gamma[second], gamma[water], gamma[oh]
    if not (positive(g1) and positive(g2) and positive(g3) and positive(g4)):
        return 0.0
    ln_iap = (
        record.cation_stoichiometry * math.log(g1 * m1)
        + record.anion_stoichiometry * math.log(g2 * m2)
        + 3.0 * math.log(g3 * m3)
        + 2.0 * math.log(g4 * m4)
    )
    ln_sr = ln_iap - math.log(ksp)
    if ln_sr < -LN_SR_CLAMP:
        return 0.0
    if ln_sr > LN_SR_CLAMP:
        return math.exp(LN_SR_CLAMP)
    return math.exp(ln_sr)


__all__ = ["applicable", "salt_state"]
