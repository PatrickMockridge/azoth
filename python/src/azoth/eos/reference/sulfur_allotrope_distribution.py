"""``eos.sulfur_allotrope_distribution`` - the S2-S8 equilibrium distribution.

Spec: ``specs/calcs/eos/sulfur_allotrope_distribution.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SulfurAllotropeDistributionResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._sulfur_data import allotrope_distribution

CALC_ID = "eos.sulfur_allotrope_distribution"


def sulfur_allotrope_distribution(
    T: Q, sulfur_partial_pressure: Q
) -> SulfurAllotropeDistributionResult:
    """The equilibrium mole fractions of S2-S8 and the mean atom count.

    Raises:
        OutOfRangeError: on a non-positive temperature or partial pressure.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "sulfur_partial_pressure": input_to_si(
            spec, "sulfur_partial_pressure", sulfur_partial_pressure
        ),
    }
    apply_checks(checks.on_input, values.get, warnings)

    pressure_bar = values["sulfur_partial_pressure"] / 1.0e5
    fractions, mean = allotrope_distribution(values["T"], pressure_bar)

    return SulfurAllotropeDistributionResult(
        s2_fraction=fractions[0],
        s3_fraction=fractions[1],
        s4_fraction=fractions[2],
        s5_fraction=fractions[3],
        s6_fraction=fractions[4],
        s7_fraction=fractions[5],
        s8_fraction=fractions[6],
        mean_sulfur_atoms=mean,
        warnings=tuple(warnings),
    )
