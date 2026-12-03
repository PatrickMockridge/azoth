"""``characterization.wax_characterise`` - the wax-forming split of a component slate.

Spec: ``specs/models/characterization/wax_characterise.toml``. Oracle:
``validation/neqsim/captures/wax_row_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/wax_characterise.rs`` line for line.

# The class mutates a fluid; this returns the slate

``WaxCharacterise.PedersenWaxModel.addTBPWax`` adds ``wax<name>`` pseudo-components to a
``SystemInterface``, moves their moles out of the TBP and plus parents, and writes the fusion
data into every phase. The id takes the fluid's component rows and answers with the post-state,
which is what makes the re-split a function rather than a piece of class state: feeding the
answer back in is the class's own pair branch.

# The three branches, in the class's order

1. a named wax former whose fusion data are the databank's placeholders is correlated;
2. a ``wax<name>`` row re-splits the pair on its total moles;
3. a TBP or plus row with no child gets one appended.

**The two fusion multipliers enter at different places** - a new child's heat of fusion reads the
unmultiplied triple-point correlation the TBP constructor wrote, a named former's reads the
multiplied one - and the pair branch reads the child's input temperature before overwriting it.
That is the class's arithmetic, not a simplification of it.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import WaxCharacteriseResult
from azoth.core.units import from_si, input_records_to_si
from azoth.core.warnings import Warning

MODEL_ID = "characterization.wax_characterise"

#: The class's ``PedersenWaxModel`` split parameters, ``A``, ``B`` and ``C``.
SPLIT_A = 1.074
SPLIT_B = 6.584e-6
SPLIT_C = 0.1915

#: ``0.1426 / 0.238845``: the cal-per-mol fusion fit over the calorie, as the class states it.
FUSION_PER_CALORIE = 0.1426 / 0.238845

#: The databank's placeholder fusion data, tested by exact equality.
PLACEHOLDER_TRIPLE_POINT = 273.0
PLACEHOLDER_HEAT_OF_FUSION = 6000.0

#: ``calcParaffinDensity``: the n-paraffin density at a molar mass, in g/cm3.
PARAFFIN_INTERCEPT = 0.3915
PARAFFIN_SLOPE = 0.0675

#: ``calcPCwax``'s exponent.
WAX_PRESSURE_EXPONENT = 3.46


def _grams_per_mole(molar_mass: float) -> float:
    """The molar mass in g/mol, which every correlation in the class reads."""
    return molar_mass * 1000.0


def _paraffin_density(molar_mass_grams: float) -> float:
    """``calcParaffinDensity``: ``0.3915 + 0.0675 ln M``, in g/cm3."""
    if not (math.isfinite(molar_mass_grams) and molar_mass_grams > 0.0):
        raise InvalidInputError(
            "components", f"a molar mass of {molar_mass_grams} g/mol has no n-paraffin density"
        )
    density = PARAFFIN_INTERCEPT + PARAFFIN_SLOPE * math.log(molar_mass_grams)
    if not (math.isfinite(density) and density > 0.0):
        raise InvalidInputError(
            "components",
            f"a molar mass of {molar_mass_grams} g/mol has no positive n-paraffin density",
        )
    return density


def _wax_former_fraction(
    molar_mass_grams: float, density_grams_per_cm3: float, split: tuple[float, float, float]
) -> float:
    """``calcWaxFormerFraction``: the share of a fraction that forms wax, in ``[0, 1]``."""
    a, b, c = split
    paraffin = _paraffin_density(molar_mass_grams)
    if density_grams_per_cm3 <= paraffin:
        return 1.0
    non_wax: float = (a + b * molar_mass_grams) * (
        (density_grams_per_cm3 - paraffin) / paraffin
    ) ** c
    if not math.isfinite(non_wax):
        raise InvalidInputError(
            "components",
            f"the Pedersen split is not finite for a molar mass of {molar_mass_grams} g/mol "
            f"and a density of {density_grams_per_cm3} g/cm3",
        )
    return min(1.0, max(0.0, 1.0 - non_wax))


def _pedersen_triple_point(molar_mass_grams: float) -> float:
    """``calcTriplePointTemperature``, before the model multiplier."""
    if not (math.isfinite(molar_mass_grams) and molar_mass_grams > 0.0):
        raise InvalidInputError(
            "components", "a wax former needs a positive molar mass for its fusion temperature"
        )
    return 374.5 + 0.02617 * molar_mass_grams - 20172.0 / molar_mass_grams


def _row_fraction(row: Mapping[str, Any], split: tuple[float, float, float]) -> float:
    """Read one row's molar mass and density as the class's correlations state them."""
    molar_mass_grams = _grams_per_mole(float(row["molar_mass"]))
    density_grams_per_cm3 = float(row["density"]) / 1000.0
    if not (math.isfinite(molar_mass_grams) and molar_mass_grams > 0.0):
        raise InvalidInputError("components", f"{row['name']} carries no positive molar mass")
    if not (math.isfinite(density_grams_per_cm3) and density_grams_per_cm3 > 0.0):
        raise InvalidInputError(
            "components", f"{row['name']} carries no positive normal liquid density"
        )
    return _wax_former_fraction(molar_mass_grams, density_grams_per_cm3, split)


def wax_characterise(
    components: Sequence[Mapping[str, Any]],
    split_a: float | None = None,
    split_b: float | None = None,
    split_c: float | None = None,
    heat_of_fusion_multiplier: float | None = None,
    triple_point_multiplier: float | None = None,
) -> WaxCharacteriseResult:
    """The wax-forming split of a component slate.

    ``components`` is a list of records, one per component, keyed by the field names the spec
    declares - each in the unit that field's declaration fixes. ``wax<name>`` children are
    appended after the last input row, and a repeated name is refused.

    Raises:
        InvalidInputError: for a repeated name, a non-finite or negative amount, or a row the
            split reads without a positive molar mass or density.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    rows: list[dict[str, Any]] = list(input_records_to_si(spec, "components", components))
    apply_checks(checks.on_input, lambda _name: None, warnings)

    split = (
        SPLIT_A if split_a is None else float(split_a),
        SPLIT_B if split_b is None else float(split_b),
        SPLIT_C if split_c is None else float(split_c),
    )
    heat_multiplier = 1.0 if heat_of_fusion_multiplier is None else float(heat_of_fusion_multiplier)
    triple_point_multiplier = (
        1.0 if triple_point_multiplier is None else float(triple_point_multiplier)
    )
    if not all(math.isfinite(value) for value in split) or not (
        math.isfinite(heat_multiplier) and math.isfinite(triple_point_multiplier)
    ):
        raise InvalidInputError(
            "split_a", "the split parameters and the fusion multipliers must be finite"
        )

    for index, row in enumerate(rows):
        moles = float(row["moles"])
        if not (math.isfinite(moles) and moles >= 0.0):
            raise InvalidInputError(
                "components",
                f"{row['name']} is row {index} and its amount is not a non-negative number",
            )
        if any(seen["name"] == row["name"] for seen in rows[:index]):
            raise InvalidInputError("components", f"{row['name']} appears more than once")

    out = [dict(row) for row in rows]
    count = len(out)

    # 1. The named placeholders, before any split, as `addNamedWaxFormerProperties` runs.
    for row in out:
        if not row["wax_former"] or row["pseudo_component"] or str(row["name"]).startswith("wax"):
            continue
        placeholder = (
            row["triple_point_temperature"] == PLACEHOLDER_TRIPLE_POINT
            and row["heat_of_fusion"] == PLACEHOLDER_HEAT_OF_FUSION
        )
        if not placeholder:
            continue
        molar_mass_grams = _grams_per_mole(float(row["molar_mass"]))
        triple_point = triple_point_multiplier * _pedersen_triple_point(molar_mass_grams)
        row["triple_point_temperature"] = triple_point
        row["heat_of_fusion"] = (
            heat_multiplier * FUSION_PER_CALORIE * molar_mass_grams * triple_point
        )

    # 2. An existing pair re-splits on its total moles, its pressure unchanged.
    names = [str(row["name"]) for row in out]
    for index in range(count):
        name = names[index]
        if not name.startswith("wax"):
            continue
        parent_name = name[3:]
        if parent_name not in names[:count]:
            continue
        parent = names.index(parent_name)
        fraction = _row_fraction(out[index], split)
        total = float(out[parent]["moles"]) + float(out[index]["moles"])
        wax_moles = total * fraction
        change = wax_moles - float(out[index]["moles"])
        out[parent]["moles"] = float(out[parent]["moles"]) - change
        out[index]["moles"] = float(out[index]["moles"]) + change
        molar_mass_grams = _grams_per_mole(float(out[index]["molar_mass"]))
        input_triple_point = (
            0.0
            if out[index]["triple_point_temperature"] is None
            else float(out[index]["triple_point_temperature"])
        )
        out[index]["heat_of_fusion"] = (
            heat_multiplier * FUSION_PER_CALORIE * molar_mass_grams * input_triple_point
        )
        out[index]["triple_point_temperature"] = triple_point_multiplier * _pedersen_triple_point(
            molar_mass_grams
        )
        out[index]["wax_former"] = True

    # 3. A parent with no child gets one appended in parent order.
    additions: list[dict[str, Any]] = []
    for row in out[:count]:
        if not row["pseudo_component"] or str(row["name"]).startswith("wax"):
            continue
        if any(child["name"] == f"wax{row['name']}" for child in rows):
            continue
        fraction = _row_fraction(row, split)
        molar_mass_grams = _grams_per_mole(float(row["molar_mass"]))
        density_grams_per_cm3 = float(row["density"]) / 1000.0
        paraffin = _paraffin_density(molar_mass_grams)
        wax_moles = float(row["moles"]) * fraction
        triple_point = _pedersen_triple_point(molar_mass_grams)
        additions.append(
            {
                "name": f"wax{row['name']}",
                "moles": wax_moles,
                "molar_mass": float(row["molar_mass"]),
                "density": float(row["density"]),
                "critical_pressure": float(row["critical_pressure"])
                * (paraffin / density_grams_per_cm3) ** WAX_PRESSURE_EXPONENT,
                "pseudo_component": True,
                "wax_former": True,
                # The unmultiplied correlation, which is the value `addTBPfraction` wrote before
                # the class overwrote the triple point with the multiplied one.
                "triple_point_temperature": triple_point_multiplier * triple_point,
                "heat_of_fusion": (
                    heat_multiplier * FUSION_PER_CALORIE * molar_mass_grams * triple_point
                ),
            }
        )
        row["moles"] = float(row["moles"]) - wax_moles
    out.extend(additions)

    apply_checks(checks.derived, lambda _name: None, warnings)

    return WaxCharacteriseResult(
        components=tuple(_output_row(row) for row in out),
        warnings=tuple(warnings),
    )


def _output_row(row: Mapping[str, Any]) -> Any:
    """One transformed row, in the units the spec's output fields declare."""
    from azoth.core.result import WaxFraction

    return WaxFraction(
        name=str(row["name"]),
        moles=from_si(float(row["moles"]), "mol"),
        molar_mass=from_si(float(row["molar_mass"]), "kg/mol"),
        density=from_si(float(row["density"]), "kg/m**3"),
        critical_pressure=from_si(float(row["critical_pressure"]), "Pa"),
        pseudo_component=bool(row["pseudo_component"]),
        wax_former=bool(row["wax_former"]),
        triple_point_temperature=(
            None
            if row["triple_point_temperature"] is None
            else from_si(float(row["triple_point_temperature"]), "K")
        ),
        heat_of_fusion=(
            None
            if row["heat_of_fusion"] is None
            else from_si(float(row["heat_of_fusion"]), "J/mol")
        ),
    )
