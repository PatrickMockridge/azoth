"""``standards.iso6976_2016`` - the 2016 revision of ISO 6976 gas quality.

Spec: ``specs/models/standards/iso6976_2016.toml``

The Python twin of ``crates/azoth-standards/src/iso6976_2016.rs``. The sums are shared with
``standards.iso6976``; the 2016 revision differs by its table, gas constant, air compression
factors and explicit 60 F summation column.
"""

from __future__ import annotations

from azoth.core.result import Iso69762016Result
from azoth.core.units import Q, from_si
from azoth.standards.reference.iso6976 import (
    Iso6976Revision,
    _evaluate,
)

ISO6976_2016_CSV = "data/standards/iso6976_2016.csv"

REVISION_2016 = Iso6976Revision(
    table_path=ISO6976_2016_CSV,
    gas_constant=8.3144621,
    air_compression_factors=(
        (0.0, 0.999419),
        (15.0, 0.999595),
        (15.55, 0.999601),
        (20.0, 0.999645),
    ),
    volumetric_60f=True,
)


def iso6976_2016(
    components: list[str],
    z: list[float],
    volumetric_reference_temperature: Q,
    energy_reference_temperature: Q,
) -> Iso69762016Result:
    """The calorific values and density of a natural gas under ISO 6976:2016.

    Returns the mixture's molar mass, compression factor, relative density, two densities and
    two molar calorific values. The reference temperatures are in kelvin; the volumetric set
    is 273.15, 288.15, 288.7 and 293.15 K, and the energy set adds 298.15 K. A component with
    no row in the 2016 table is refused rather than given a surrogate row.
    """
    states, warnings = _evaluate(
        components,
        z,
        volumetric_reference_temperature,
        energy_reference_temperature,
        REVISION_2016,
        "standards.iso6976_2016",
    )

    return Iso69762016Result(
        molar_mass=from_si(states.molar_mass, "kg/mol"),
        compression_factor=states.compression_factor,
        relative_density=states.relative_density,
        density_ideal=from_si(states.density_ideal, "kg/m**3"),
        density_real=from_si(states.density_real, "kg/m**3"),
        superior_calorific_value=from_si(states.superior_calorific_value, "J/mol"),
        inferior_calorific_value=from_si(states.inferior_calorific_value, "J/mol"),
        warnings=warnings,
    )
