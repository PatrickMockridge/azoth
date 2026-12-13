"""``eos.amine_system`` - ``AmineSystem``'s builder slate and screening accessors.

Spec: ``specs/models/eos/amine_system.toml``. A *direct* model: the species walk is a fixed
enumeration, and the only loops - the Kent-Eisenberg bisection and the 50-step heat integral -
are the delegated calculations', called through :mod:`azoth.eos.reference._amine_absorption`.

``createSystem`` builds a ``SystemElectrolyteCPAstatoil`` and ``chemicalReactionInit`` appends
the reaction set's missing components at 1e-10 mol through
``ChemicalReactionOperations.addNewComponents``: CO2, the neutral amine for DEA/MDEA/aMDEA,
and H2S when the sulfide ions are present. The class's arithmetic is in K, bara and g/mol;
this mirror keeps those units and converts once at the boundary.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineSystemResult
from azoth.core.result_base import KentEisenbergAmineType
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._amine_absorption import (
    co2_heat,
    co2_partial_pressure,
    h2s_heat,
    molarity,
    total_heat,
)

MODEL_ID = "eos.amine_system"

#: The class's hardcoded amine molar masses, g/mol.
MEA_MOLAR_MASS = 61.08
DEA_MOLAR_MASS = 105.14
MDEA_MOLAR_MASS = 119.16
WATER_MOLAR_MASS = 18.015
PIPERAZINE_MOLAR_MASS = 86.14

#: The amount every explicitly added ion starts at, mol.
IONIC_TRACE_MOLES = 1.0e-20

#: The amount ``addNewComponents`` adds a missing reaction component at, mol.
REACTION_TRACE_MOLES = 1.0e-10

#: ``createSystem``'s water amount when the stored fraction is not positive.
FALLBACK_WATER_FRACTION = 0.7

#: The one-argument constructor's temperature, K.
DEFAULT_TEMPERATURE = 313.15

#: The one-argument constructor's pressure, bara.
DEFAULT_PRESSURE_BARA = 1.01325

#: The SI boundary: the class works in bara.
PASCALS_PER_BAR = 1.0e5

#: ``AmineHeatOfAbsorption``'s own initializers.
DEFAULT_HEAT_MASS_FRACTION = 0.30
DEFAULT_HEAT_CO2_LOADING = 0.0

#: The class's ``AmineType`` names and the Kent-Eisenberg analogue.
KINDS = ("mea", "dea", "mdea", "amdea")
KE_TYPES = {
    "mea": KentEisenbergAmineType.MEA,
    "dea": KentEisenbergAmineType.DEA,
    "mdea": KentEisenbergAmineType.MDEA,
    "amdea": KentEisenbergAmineType.MDEA,
}
AMINE_MOLAR_MASS = {
    "mea": MEA_MOLAR_MASS,
    "dea": DEA_MOLAR_MASS,
    "mdea": MDEA_MOLAR_MASS,
    "amdea": MDEA_MOLAR_MASS,
}
#: The species `createSystem` adds per type, in order; ``None`` is the neutral amine and
#: ``"piperazine"`` the blend's second solvent.
SPECIES = {
    "mea": ("MEA", "MEA+", "MEACOO-"),
    "dea": ("DEA", "DEA+", "DEACOO-"),
    "mdea": ("MDEA", "MDEA+"),
    "amdea": ("MDEA", "MDEA+", "Piperazine", "Piperazine+", "PZCOO-"),
}


def _fraction(part_mass_fraction: float, molar_mass: float) -> float:
    """The class's mass-fraction to mole-fraction conversion against water alone."""
    part = part_mass_fraction / molar_mass
    return part / (part + (1.0 - part_mass_fraction) / WATER_MOLAR_MASS)


def _push(components: list[str], amounts: list[float], name: str, amount: float) -> None:
    components.append(name)
    amounts.append(amount)


def amine_system(
    amine_type: str,
    temperature: Q | None = None,
    pressure: Q | None = None,
    amine_mass_fraction: float | None = None,
    co2_loading: float | None = None,
    h2s_loading: float | None = None,
    piperazine_mass_fraction: float | None = None,
) -> AmineSystemResult:
    """The slate and screening values of one NeqSim amine solvent system.

    Raises:
        InvalidInputError: on an unknown amine type, a non-finite input, or an amine
            molarity the class's Kent-Eisenberg call cannot enter.
        OutOfRangeError: from the declared input ranges.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    if amine_type not in KINDS:
        raise InvalidInputError(
            "amine_type",
            f"{amine_type} is not one of mea, dea, mdea or amdea",
        )

    t_si = None if temperature is None else input_to_si(spec, "temperature", temperature)
    p_si = None if pressure is None else input_to_si(spec, "pressure", pressure)
    values = {
        "temperature": t_si,
        "pressure": p_si,
        "amine_mass_fraction": amine_mass_fraction,
        "co2_loading": co2_loading,
        "h2s_loading": h2s_loading,
        "piperazine_mass_fraction": piperazine_mass_fraction,
    }
    for name, value in values.items():
        if value is not None and not math.isfinite(value):
            raise InvalidInputError(name, f"{value} is not a finite number")
    apply_checks(checks_for(spec).on_input, values.get, warnings)

    t = DEFAULT_TEMPERATURE if t_si is None else t_si
    pressure_bara = DEFAULT_PRESSURE_BARA if p_si is None else p_si / PASCALS_PER_BAR
    molar_mass_g = AMINE_MOLAR_MASS[amine_type]

    if amine_mass_fraction is None:
        amine_mol, water_mol = 0.0, 0.0
    else:
        amine_mol = _fraction(amine_mass_fraction, molar_mass_g)
        water_mol = 1.0 - amine_mol
    co2_mol = (0.0 if co2_loading is None else co2_loading) * amine_mol
    h2s_mol = (0.0 if h2s_loading is None else h2s_loading) * amine_mol
    has_h2s = h2s_loading is not None and h2s_loading > 0.0
    piperazine_mol = (
        0.0
        if piperazine_mass_fraction is None
        else _fraction(piperazine_mass_fraction, PIPERAZINE_MOLAR_MASS)
    )
    effective_water = water_mol if water_mol > 0.0 else FALLBACK_WATER_FRACTION
    heat_mass_fraction = (
        DEFAULT_HEAT_MASS_FRACTION if amine_mass_fraction is None else amine_mass_fraction
    )
    heat_loading = DEFAULT_HEAT_CO2_LOADING if co2_loading is None else co2_loading

    components: list[str] = []
    amounts: list[float] = []
    if co2_mol > 0.0:
        _push(components, amounts, "CO2", co2_mol)
    if h2s_mol > 0.0:
        _push(components, amounts, "H2S", h2s_mol)
    _push(components, amounts, "water", effective_water)
    for species in SPECIES[amine_type]:
        if species == "Piperazine":
            amount = piperazine_mol
        elif species.endswith(("+", "-")):
            amount = IONIC_TRACE_MOLES
        else:
            amount = amine_mol
        if amount > 0.0:
            _push(components, amounts, species, amount)
    for ion in ("H3O+", "OH-", "HCO3-", "CO3--"):
        _push(components, amounts, ion, IONIC_TRACE_MOLES)
    if has_h2s:
        _push(components, amounts, "HS-", IONIC_TRACE_MOLES)
        _push(components, amounts, "S--", IONIC_TRACE_MOLES)
    # `chemicalReactionInit`'s additions, in the reaction list's measured order.
    if amine_type == "dea":
        if "DEA" not in components:
            _push(components, amounts, "DEA", REACTION_TRACE_MOLES)
        if "CO2" not in components:
            _push(components, amounts, "CO2", REACTION_TRACE_MOLES)
    elif amine_type in ("mdea", "amdea"):
        if "CO2" not in components:
            _push(components, amounts, "CO2", REACTION_TRACE_MOLES)
        if "MDEA" not in components:
            _push(components, amounts, "MDEA", REACTION_TRACE_MOLES)
    else:
        if "CO2" not in components:
            _push(components, amounts, "CO2", REACTION_TRACE_MOLES)
    if has_h2s and "H2S" not in components:
        _push(components, amounts, "H2S", REACTION_TRACE_MOLES)

    total_moles = sum(amounts)

    ke_type = KE_TYPES[amine_type]
    mass_fraction_for_molarity = 0.0 if amine_mass_fraction is None else amine_mass_fraction
    amine_molarity = molarity(mass_fraction_for_molarity, molar_mass_g / 1000.0)
    partial_pressure = None
    if amine_molarity > 0.0:
        loading_for_partial = 0.0 if co2_loading is None else co2_loading
        partial_pressure = from_si(
            co2_partial_pressure(ke_type.value, t, amine_molarity, loading_for_partial)
            * PASCALS_PER_BAR,
            "Pa",
        )

    return AmineSystemResult(
        temperature=from_si(t, "K"),
        pressure=from_si(pressure_bara * PASCALS_PER_BAR, "Pa"),
        components=tuple(components),
        component_moles=tuple(from_si(amount, "mol") for amount in amounts),
        total_moles=from_si(total_moles, "mol"),
        amine_mol_fraction=amine_mol,
        water_mol_fraction=water_mol,
        effective_water_mol_fraction=effective_water,
        co2_mol_fraction=co2_mol,
        h2s_mol_fraction=h2s_mol,
        piperazine_mol_fraction=piperazine_mol,
        heat_amine_mass_fraction=heat_mass_fraction,
        heat_co2_loading=heat_loading,
        amine_molar_mass=from_si(molar_mass_g / 1000.0, "kg/mol"),
        has_h2s=has_h2s,
        ke_amine_type=ke_type,
        co2_partial_pressure=partial_pressure,
        heat_of_absorption_co2=from_si(
            co2_heat(amine_type, heat_mass_fraction, heat_loading, t) * 1000.0, "J/mol"
        ),
        heat_of_absorption_h2s=from_si(h2s_heat(t) * 1000.0, "J/mol"),
        total_heat_released=from_si(
            total_heat(amine_type, heat_mass_fraction, heat_loading, t) * 1000.0, "J/mol"
        ),
        warnings=tuple(warnings),
    )
