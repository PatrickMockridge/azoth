"""``eos.mercury_fluid_converter`` - a characterized fluid converted to UMR-PRU-MC.

Spec: ``specs/models/eos/mercury_fluid_converter.toml``. NeqSim's
``MercuryFluidConverter`` adds each source component to a ``SystemUMRPRUMCEos``
fluid: a databank substance by name, a TBP or plus fraction under its ``_PC`` name
with its own constants, and mercury at a stated content. The source's interaction
parameters are not used - the UMR rule reads its UNIFAC groups - and the result is
the converted slate, not a flashed state.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.record_outputs_gen import MercuryFluidComponentRow
from azoth.core.result_gen import MercuryFluidConverterResult
from azoth.core.units import from_si, input_records_to_si
from azoth.core.warnings import Warning, WarningCode
from azoth.eos.components import entry, normal_liquid_density

MODEL_ID = "eos.mercury_fluid_converter"

MERCURY = "mercury"
PSEUDO_SUFFIX = "_PC"
PROVISIONAL_MERCURY_MOLAR_MASS = 0.2006
MOLES_PER_SM3 = 42.29255785
MOLES_PER_NM3 = 44.61503


def _rackett_z(value: float, omega: float) -> float:
    """The class's ``getRacketZ``: the table's value, or the fallback where it is zero."""
    if abs(value) >= 1.0e-10:
        return value
    return 0.29056 - 0.08775 * omega


def _mole_fraction(content: float, molar_mass: float, unit: str) -> float:
    if unit == "mole fraction":
        return content
    if unit == "ppb":
        return content / 1.0e9
    if unit == "ug/Sm3":
        return content / (molar_mass * 1.0e9 * MOLES_PER_SM3)
    if unit == "ug/Nm3":
        return content / (molar_mass * 1.0e9 * MOLES_PER_NM3)
    raise InvalidInputError(
        "mercury_content_unit",
        f"unit {unit} is not supported for a mercury content; use mole fraction, ppb, "
        f"ug/Sm3, ug/Nm3 or ug/kg",
    )


def _row(
    name: str,
    pseudo: bool,
    moles: float,
    molar_mass: float,
    density: float,
    tc: float,
    pc: float,
    omega: float,
    tb: float,
    vc: float,
    parachor: float,
    rackett_z: float,
    volume_correction: float,
) -> MercuryFluidComponentRow:
    return MercuryFluidComponentRow(
        name=name,
        pseudo_component=pseudo,
        moles=from_si(moles, "mol"),
        molar_mass=from_si(molar_mass, "kg/mol"),
        normal_liquid_density=from_si(density, "kg/m**3"),
        critical_temperature=from_si(tc, "K"),
        critical_pressure=from_si(pc, "Pa"),
        acentric_factor=omega,
        normal_boiling_point=from_si(tb, "K"),
        critical_volume=from_si(vc, "m**3/mol"),
        parachor=parachor,
        rackett_z=rackett_z,
        volume_correction=volume_correction,
    )


def _from_database(name: str, moles: float) -> MercuryFluidComponentRow:
    """A databank row as the converted slate states it."""
    resolved = entry(name)
    molar_mass = float(resolved.molar_mass.magnitude) if resolved.molar_mass is not None else 0.0
    liquid_density = (
        float(resolved.liquid_density.magnitude) if resolved.liquid_density is not None else 0.0
    )
    critical_volume = (
        float(resolved.critical_volume.magnitude) if resolved.critical_volume is not None else 0.0
    )
    density = normal_liquid_density(liquid_density, molar_mass, critical_volume) * 1000.0
    return _row(
        name=name,
        pseudo=False,
        moles=moles,
        molar_mass=molar_mass,
        density=density,
        tc=float(resolved.Tc.magnitude),
        pc=float(resolved.Pc.magnitude),
        omega=resolved.omega,
        tb=resolved.normal_boiling_point,
        vc=critical_volume,
        parachor=resolved.parachor,
        rackett_z=_rackett_z(resolved.rackett_z, resolved.omega),
        volume_correction=0.0,
    )


def _from_pseudo(record: Mapping[str, Any]) -> MercuryFluidComponentRow:
    """A pseudo row renamed ``base_PC`` with every constant preserved."""
    name = str(record["name"])
    base = name[: -len(PSEUDO_SUFFIX)] if name.endswith(PSEUDO_SUFFIX) else name
    return _row(
        name=base + PSEUDO_SUFFIX,
        pseudo=True,
        moles=float(record["moles"]),
        molar_mass=float(record["molar_mass"]),
        density=float(record["normal_liquid_density"]),
        tc=float(record["critical_temperature"]),
        pc=float(record["critical_pressure"]),
        omega=float(record["acentric_factor"]),
        tb=float(record["normal_boiling_point"]),
        vc=float(record["critical_volume"]),
        parachor=float(record["parachor"]),
        rackett_z=_rackett_z(float(record["rackett_z"]), float(record["acentric_factor"])),
        volume_correction=float(record["volume_correction"]),
    )


def mercury_fluid_converter(
    component_records: Sequence[Mapping[str, Any]],
    mercury_content: float | None = None,
    mercury_content_unit: str | None = None,
) -> MercuryFluidConverterResult:
    """A characterized fluid converted to UMR-PRU-MC.

    Args:
        component_records: the source fluid's components, one record each, in source
            order.
        mercury_content: the mercury content of the whole fluid; ``None`` keeps the
            source's mercury and zero removes it.
        mercury_content_unit: ``mole fraction``, ``ppb``, ``ug/Sm3``, ``ug/Nm3`` or
            ``ug/kg``; absent with a content is ``mole fraction``.

    Returns:
        The converted slate and its mercury summary.

    Raises:
        InvalidInputError: for an empty fluid, an unresolved base component, a missing
            constant, or a content that is negative, non-finite or at least pure
            mercury.
    """
    spec = _models_gen.model(MODEL_ID)
    records: list[dict[str, Any]] = input_records_to_si(
        spec, "component_records", list(component_records)
    )
    if not records:
        raise InvalidInputError("component_records", "the fluid needs at least one component")
    if mercury_content is None and mercury_content_unit is not None:
        raise InvalidInputError(
            "mercury_content_unit",
            "a mercury unit is stated without a content; the one-argument conversion keeps "
            "the source's mercury",
        )
    if mercury_content is not None and (
        not math.isfinite(mercury_content) or mercury_content < 0.0
    ):
        raise InvalidInputError(
            "mercury_content",
            f"mercury content must be zero or positive, but is {mercury_content}",
        )
    replace = mercury_content is not None
    content = 0.0 if mercury_content is None else mercury_content
    unit = (mercury_content_unit or "mole fraction") if content > 0.0 else None

    warnings: list[Warning] = []
    converted: list[MercuryFluidComponentRow] = []
    other_moles = 0.0
    other_mass = 0.0
    for index, record in enumerate(records):
        moles = float(record["moles"])
        if not math.isfinite(moles) or moles < 0.0:
            raise InvalidInputError(
                f"component_records[{index}].moles",
                "a mole amount is finite and non-negative",
            )
        name = str(record["name"])
        mercury = name == MERCURY
        if mercury and replace:
            continue
        if not mercury:
            molar_mass = float(record["molar_mass"])
            if not math.isfinite(molar_mass) or molar_mass <= 0.0:
                raise InvalidInputError(
                    f"component_records[{index}].molar_mass",
                    "a component that contributes to the fluid's mass needs a finite "
                    "positive molar mass",
                )
            other_moles += moles
            other_mass += moles * molar_mass
        pseudo = bool(record["pseudo_component"]) or name.endswith(PSEUDO_SUFFIX)
        if pseudo:
            converted.append(_from_pseudo(record))
        else:
            if name in ("MEG", "DEG", "TEG"):
                warnings.append(
                    Warning(
                        WarningCode.OUT_OF_VALID_RANGE,
                        f"{name} is outside the range of the UMR-PRU-MC mercury parameters",
                        field=f"component_records[{index}].name",
                    )
                )
            converted.append(_from_database(name, moles))

    if unit is not None:
        if not (other_moles > 0.0):
            raise InvalidInputError(
                "component_records",
                "the fluid needs at least one component in addition to mercury",
            )
        mercury_entry = entry(MERCURY)
        mercury_molar_mass = (
            float(mercury_entry.molar_mass.magnitude)
            if mercury_entry.molar_mass is not None
            else PROVISIONAL_MERCURY_MOLAR_MASS
        )
        if unit == "ug/kg":
            mass_fraction = content * 1.0e-9
            if mass_fraction >= 1.0:
                raise InvalidInputError(
                    "mercury_content",
                    f"mercury content {content} ug/kg is not below pure mercury",
                )
            mercury_moles = mass_fraction / (1.0 - mass_fraction) * other_mass / mercury_molar_mass
        else:
            mole_fraction = _mole_fraction(content, mercury_molar_mass, unit)
            if mole_fraction >= 1.0:
                raise InvalidInputError(
                    "mercury_content",
                    f"mercury content {content} {unit} is not below pure mercury",
                )
            mercury_moles = mole_fraction / (1.0 - mole_fraction) * other_moles
        converted.append(_from_database(MERCURY, mercury_moles))

    converted_moles = sum(row.moles.magnitude for row in converted)
    mercury_moles = sum(row.moles.magnitude for row in converted if row.name == MERCURY)
    return MercuryFluidConverterResult(
        source_component_count=len(records),
        converted_component_count=len(converted),
        converted_moles=from_si(converted_moles, "mol"),
        mercury_moles=from_si(mercury_moles, "mol"),
        mercury_mole_fraction=(mercury_moles / converted_moles if converted_moles > 0.0 else 0.0),
        mercury_replaced=replace and content > 0.0,
        mercury_removed=replace and content == 0.0,
        converted=tuple(converted),
        warnings=tuple(warnings),
    )
