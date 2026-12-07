"""``eos.add_ion_to_scale_saturation`` - the ion a brine needs to reach saturation.

NeqSim's ``AddIonToScaleSaturation.adjustIonDose``: a signed dose of one ion, bracketed on
the starting side of saturation and bisected to ``|SR - 1| <= 1e-6``, with the closest
finite trial kept when the bracket straddles one. Then the class's ``compsalt`` walk
reports every applicable salt at the dosed state.

**The brine is the aqueous phase.** The class clones the system and re-flashes after every
trial; this takes that phase's own composition, as ``salt_precipitation`` does.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AddIonToScaleSaturationResult, ScaleSaltRow
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.reference import _salt_equilibrium

MODEL_ID = "eos.add_ion_to_scale_saturation"

#: The class's stopping rule on `|SR - 1|`.
SATURATION_TOLERANCE = 1.0e-6

#: The class's cap on the dose trials.
MAX_DOSE_TRIALS = 36

#: The class's seed when the dosed ion's own inventory is the smaller start.
INITIAL_DOSE_FLOOR = 1.0e-6

#: The class's bracket expansion while the ratio stays on the adding side.
DOSE_EXPANSION = 4.0


def add_ion_to_scale_saturation(
    components: list[str],
    z: list[float],
    salt: str,
    ion: str,
    T: Q,
    P: Q,
) -> AddIonToScaleSaturationResult:
    """The ion one brine needs to reach a mineral's saturation, and every salt's ratio after.

    Raises:
        InvalidInputError: if the salt is not in the table, the target's ions are not in the
            brine, the dose ion is not a component, or a table row has no finite ratio.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    n = len(components)
    if len(z) != n:
        raise InvalidInputError(
            "z", f"a brine of {n} components needs {n} mole fractions and got {len(z)}"
        )

    record = databank.salt(salt)
    if record is None:
        raise InvalidInputError(
            "salt", f"`{salt}` is not a row of `compsalt`, so it has no solubility product"
        )
    if not _salt_equilibrium.applicable(components, record):
        raise InvalidInputError(
            "salt", f"`{record.name}` is built from species this brine does not carry"
        )
    ion_index = next(
        (
            position
            for position, candidate in enumerate(components)
            if candidate.strip().lower() == ion.strip().lower()
        ),
        None,
    )
    if ion_index is None:
        raise InvalidInputError("ion", f"`{ion}` is not one of the brine's components")

    initial, _ = _salt_equilibrium.salt_state(components, z, record, T, P)

    # The class's guard: already at saturation, or a ratio that is not a number or is
    # negative, takes no dose. **Zero is not excluded**: it walks the same bracket with an
    # infinite starting error, and the first finite on-side trial wins.
    best_dose = 0.0
    iterations = 0
    if math.isfinite(initial) and initial >= 0.0 and abs(initial - 1.0) > SATURATION_TOLERANCE:
        water = next(
            (
                position
                for position, candidate in enumerate(components)
                if candidate.strip().lower() == "water"
            ),
            None,
        )
        if water is None:
            raise InvalidInputError(
                "components",
                "the brine carries no water, and the dose's seed is per kilogram of it",
            )
        water_mass = databank.entry("water").molar_mass
        if water_mass is None:
            raise InvalidInputError(
                "components",
                "water carries no molar mass, and the dose's seed is per kilogram of it",
            )
        available = z[ion_index]
        water_kg = z[water] * float(water_mass.to("kg/mol").magnitude)
        adding = initial < 1.0
        low = 0.0
        high = math.nan
        amount = max(available, INITIAL_DOSE_FLOOR * water_kg) if adding else available
        best_error = abs(math.log(initial)) if initial > 0.0 else math.inf

        while iterations < MAX_DOSE_TRIALS and amount > 0.0:
            iterations += 1
            dose = amount if adding else -amount
            ratio = _trial_ratio(components, z, ion_index, dose, record, T, P)
            if (
                math.isfinite(ratio)
                and ratio > 0.0
                and (ratio <= 1.0 if adding else ratio >= 1.0)
                and abs(math.log(ratio)) < best_error
            ):
                best_dose = dose
                best_error = abs(math.log(ratio))
            if abs(ratio - 1.0) <= SATURATION_TOLERANCE:
                best_dose = dose
                break
            if not math.isfinite(ratio) or ratio < 0.0 or (ratio > 1.0 if adding else ratio < 1.0):
                high = amount
            else:
                low = amount
            if math.isfinite(high):
                following = low + 0.5 * (high - low)
                if following <= low or following >= high:
                    break
                amount = following
            elif adding:
                amount *= DOSE_EXPANSION
            else:
                break

    dosed_z = _apply_dose(z, ion_index, best_dose) if best_dose != 0.0 else list(z)
    if best_dose != 0.0:
        achieved, _ = _salt_equilibrium.salt_state(components, dosed_z, record, T, P)
    else:
        achieved = initial
    converged = math.isfinite(achieved) and abs(achieved - 1.0) <= SATURATION_TOLERANCE

    salts = []
    for row in databank.salts():
        if not _salt_equilibrium.applicable(components, row):
            continue
        ratio, solubility_product = _salt_equilibrium.salt_state(components, dosed_z, row, T, P)
        if not math.isfinite(ratio):
            raise InvalidInputError(
                "salts", f"the `{row.name}` row has no finite ratio at the dosed composition"
            )
        salts.append(
            ScaleSaltRow(
                ions=f"{row.cation_name} {row.anion_name}",
                saturation_ratio=ratio,
                solubility_product=solubility_product,
            )
        )

    return AddIonToScaleSaturationResult(
        dosed_z=tuple(dosed_z),
        dose=best_dose,
        initial_saturation_ratio=initial,
        achieved_saturation_ratio=achieved,
        converged=converged,
        iterations=iterations,
        salts=tuple(salts),
        warnings=tuple(warnings),
    )


def _trial_ratio(
    components: list[str],
    z: list[float],
    ion: int,
    dose: float,
    record: databank.SaltRecord,
    T: Q,
    P: Q,
) -> float:
    """The target's ratio with one signed dose applied and the composition renormalised."""
    return _salt_equilibrium.salt_state(components, _apply_dose(z, ion, dose), record, T, P)[0]


def _apply_dose(z: list[float], ion: int, dose: float) -> list[float]:
    """One signed dose applied to the brine's moles, renormalised to mole fractions."""
    moles = list(z)
    moles[ion] += dose
    total = sum(moles)
    return [value / total for value in moles]
