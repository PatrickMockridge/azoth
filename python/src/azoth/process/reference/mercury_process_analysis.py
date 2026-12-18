"""``process.mercury_process_analysis`` - mercury through a recorded process.

The Python twin of ``crates/azoth-process/src/models/mercury_process_analysis.rs``
and its kernel. ``MercuryProcessAnalyzer`` walks a live ``ProcessSystem``; this port
takes the same information as recorded rows - the streams' states, the units and the
unit graph. The discovery, the labels and the feed/product rule follow
``analyzeUnits``; the per-stream distribution is ``eos.mercury_phase_equilibrium``;
and a separator's free-mercury accumulator is the caller's recorded value.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from typing import Any

from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.result import (
    MercuryProcessAnalysisResult,
    MercuryProcessPhaseRow,
    MercuryProcessStreamRow,
    MercuryProcessUnitRow,
)
from azoth.core.units import Q, from_si, input_records_to_si, input_to_si
from azoth.eos.components import entry
from azoth.eos.reference.mercury_phase_equilibrium import mercury_phase_equilibrium

MODEL_ID = "process.mercury_process_analysis"

MINIMUM_MASS_FLOW = 1.0e-12
FREE_MERCURY_TOLERANCE = 1.0e-3
DEFAULT_MOLAR_MASS = 0.20059
COMPOSITION_TOLERANCE = 1.0e-9

EOS_NAMES = {"umr_pru_mc", "srk", "pr", "srk_twucoon_statoil"}


def _spec() -> dict[str, Any]:
    """The generated spec, imported here so the module has no import-time cycle."""
    from azoth._models_gen import model

    return model(MODEL_ID)


def _whole(name: str, value: Any) -> int:
    number = float(value)
    if not (math.isfinite(number) and abs(number - round(number)) <= 1.0e-9 and number >= 0.0):
        raise InvalidInputError(
            name, f"a row index is a non-negative whole number, and {number} is not"
        )
    return round(number)


def _mercury_index(components: Sequence[str]) -> int | None:
    for index, name in enumerate(components):
        if name.lower() == "mercury":
            return index
    return None


def _stream_row(
    label: str,
    stream_name: str,
    source_unit: str,
    feed: bool,
    product: bool,
    temperature: float,
    pressure: float,
    mass_flow: float,
    mercury: int | None,
    components: Sequence[str],
    eos: str,
    n: float,
    z: Sequence[float],
) -> tuple[MercuryProcessStreamRow, list[MercuryProcessPhaseRow]]:
    status = "ok"
    mercury_flow = 0.0
    free_mercury_flow = 0.0
    dissolved_mercury_flow = 0.0
    saturation_ratio = 0.0
    free_mercury_state = "none"
    phases: list[MercuryProcessPhaseRow] = []
    if not mass_flow > MINIMUM_MASS_FLOW:
        mass_flow = 0.0
        status = "no flow"
    elif mercury is None:
        status = "no mercury"
    else:
        total = n * z[mercury]
        if not total > 0.0:
            status = "no mercury"
        else:
            mercury_flow = total
            try:
                equilibrium = mercury_phase_equilibrium(
                    list(components),
                    eos,
                    from_si(temperature, "K"),
                    from_si(pressure, "Pa"),
                    list(z),
                    from_si(n, "mol"),
                )
            except Exception as error:
                status = f"failed: {error}"
                dissolved_mercury_flow = total
            else:
                saturation_ratio = equilibrium.saturation_ratio
                free = equilibrium.free_mercury_moles.to("mol").magnitude
                if free > FREE_MERCURY_TOLERANCE * total:
                    free_mercury_flow = free
                    free_mercury_state = equilibrium.free_mercury_state
                dissolved_mercury_flow = total - free_mercury_flow
                for index, phase_type in enumerate(equilibrium.phase_kinds):
                    phases.append(
                        MercuryProcessPhaseRow(
                            stream_label=label,
                            phase_index=index,
                            phase_type=phase_type,
                            mercury_mole_fraction=equilibrium.phase_mercury_mole_fractions[index],
                            mercury_flow=from_si(
                                equilibrium.phase_mercury_moles[index].to("mol").magnitude,
                                "mol/s",
                            ),
                            phase_molar_mass=from_si(
                                equilibrium.phase_molar_masses[index].to("kg/mol").magnitude,
                                "kg/mol",
                            ),
                            mercury_ug_sm3=equilibrium.phase_mercury_ug_sm3[index],
                            mercury_ug_nm3=equilibrium.phase_mercury_ug_nm3[index],
                            mercury_ug_per_kg=equilibrium.phase_mercury_ug_per_kg[index],
                            mercury_ppb=equilibrium.phase_mercury_ppb[index],
                        )
                    )
    row = MercuryProcessStreamRow(
        label=label,
        stream_name=stream_name,
        source_unit=source_unit,
        feed=feed,
        product=product,
        status=status,
        temperature=from_si(temperature, "K"),
        pressure=from_si(pressure, "Pa"),
        mass_flow=from_si(mass_flow, "kg/s"),
        mercury_flow=from_si(mercury_flow, "mol/s"),
        free_mercury_flow=from_si(free_mercury_flow, "mol/s"),
        dissolved_mercury_flow=from_si(dissolved_mercury_flow, "mol/s"),
        saturation_ratio=saturation_ratio,
        free_mercury_state=free_mercury_state,
        phase_count=len(phases),
    )
    return row, phases


def mercury_process_analysis(
    components: list[str],
    eos: str,
    stream_labels: list[str],
    stream_n: list[Q],
    stream_z: list[list[float]],
    stream_p: list[Q],
    stream_t: list[Q],
    stream_mass_flow: list[Q],
    units: list[dict[str, object]],
    edges: list[dict[str, object]],
) -> MercuryProcessAnalysisResult:
    """Mercury through one recorded process.

    Args:
        components: the union component slate.
        eos: the fluid model, one of ``umr_pru_mc``, ``srk``, ``pr`` or
            ``srk_twucoon_statoil``.
        stream_labels: each stream's NeqSim name.
        stream_n: each fluid's total molar flow.
        stream_z: each stream's overall composition on the slate.
        stream_p: each stream's absolute pressure.
        stream_t: each stream's absolute temperature.
        stream_mass_flow: each stream's mass flow.
        units: the unit rows: name, unit_class, is_stream, optional stream_index,
            is_separator, free_mercury_state and free_mercury_accumulation.
        edges: the graph rows: unit_name, unit_order, stream_index, side and
            stream_order.

    Returns:
        The stream, phase and unit rows, the process balances, the maximum
        saturation ratio and the free-mercury flag.

    Raises:
        InvalidInputError: mismatched array lengths, a composition that does not sum
            to one, a malformed unit or edge row, an unknown EOS, or an index out of
            range.
        PropertyUnavailableError: the databank has no mercury molar mass.
    """
    spec = _spec()
    if eos not in EOS_NAMES:
        raise InvalidInputError("eos", f"{eos!r} is not a fluid model this analysis has")
    labels = [str(value) for value in stream_labels]
    n = [input_to_si(spec, "stream_n", value) for value in stream_n]
    p = [input_to_si(spec, "stream_p", value) for value in stream_p]
    t = [input_to_si(spec, "stream_t", value) for value in stream_t]
    mass = [input_to_si(spec, "stream_mass_flow", value) for value in stream_mass_flow]
    z = [[float(value) for value in composition] for composition in stream_z]
    count = len(labels)
    for name, length in (
        ("stream_n", len(n)),
        ("stream_z", len(z)),
        ("stream_p", len(p)),
        ("stream_t", len(t)),
        ("stream_mass_flow", len(mass)),
    ):
        if length != count:
            raise InvalidInputError(name, f"{length} entries against {count} stream labels")
    for index, composition in enumerate(z):
        if len(composition) != len(components):
            raise InvalidInputError(
                "stream_z",
                f"stream {index} has {len(composition)} entries for {len(components)} components",
            )
        if any(not math.isfinite(value) or value < 0.0 for value in composition):
            raise InvalidInputError(
                "stream_z", f"stream {index} carries a negative or non-finite mole fraction"
            )
        total = sum(composition)
        if abs(total - 1.0) > COMPOSITION_TOLERANCE:
            raise InvalidInputError("stream_z", f"stream {index} sums to {total} rather than one")
        if not (math.isfinite(p[index]) and p[index] > 0.0):
            raise InvalidInputError(
                "stream_p", f"stream {index}'s pressure is positive, and {p[index]} is not"
            )
        if not (math.isfinite(t[index]) and t[index] > 0.0):
            raise InvalidInputError(
                "stream_t", f"stream {index}'s temperature is positive, and {t[index]} is not"
            )
        if not (math.isfinite(n[index]) and n[index] >= 0.0):
            raise InvalidInputError("stream_n", f"stream {index}'s molar flow is non-negative")
        if not (math.isfinite(mass[index]) and mass[index] >= 0.0):
            raise InvalidInputError(
                "stream_mass_flow", f"stream {index}'s mass flow is non-negative"
            )

    unit_rows: list[dict[str, Any]] = input_records_to_si(spec, "units", units)
    stream_indices: list[int | None] = []
    for index, unit in enumerate(unit_rows):
        is_stream = bool(unit["is_stream"])
        raw = unit.get("stream_index")
        stream_index = None if raw is None else _whole(f"units[{index}].stream_index", raw)
        if is_stream and stream_index is None:
            raise InvalidInputError(
                "units.stream_index", f"stream unit {index} needs its own stream index"
            )
        if not is_stream and stream_index is not None:
            raise InvalidInputError(
                "units.stream_index", f"unit {index} is not a stream and carries a stream index"
            )
        state = str(unit["free_mercury_state"])
        if state not in {"none", "liquid", "solid"}:
            raise InvalidInputError(
                "units.free_mercury_state",
                f"unit {index}'s state {state!r} is not none, liquid or solid",
            )
        accumulation = float(unit["free_mercury_accumulation"])
        if not bool(unit["is_separator"]) and (accumulation != 0.0 or state != "none"):
            raise InvalidInputError(
                "units.free_mercury_accumulation",
                f"unit {index} is not a separator and carries free mercury",
            )
        stream_indices.append(stream_index)

    edge_rows: list[dict[str, Any]] = input_records_to_si(spec, "edges", edges)
    inlets: list[list[int]] = [[] for _ in unit_rows]
    outlets: list[list[int]] = [[] for _ in unit_rows]
    for edge_index, edge in enumerate(edge_rows):
        unit_index = _whole(f"edges[{edge_index}].unit_order", edge["unit_order"])
        stream_index = _whole(f"edges[{edge_index}].stream_index", edge["stream_index"])
        _whole(f"edges[{edge_index}].stream_order", edge["stream_order"])
        if unit_index >= len(unit_rows):
            raise InvalidInputError(
                "edges.unit_order",
                f"edge {edge_index} names unit {unit_index} of {len(unit_rows)}",
            )
        if str(unit_rows[unit_index]["name"]) != str(edge["unit_name"]):
            raise InvalidInputError(
                "edges.unit_name",
                f"edge {edge_index} names {edge['unit_name']!r} at unit {unit_index}, "
                f"which is {unit_rows[unit_index]['name']!r}",
            )
        if stream_index >= count:
            raise InvalidInputError(
                "edges.stream_index",
                f"edge {edge_index} names stream {stream_index} of {count}",
            )
        side = str(edge["side"])
        if side == "inlet":
            inlets[unit_index].append(edge_index)
        elif side == "outlet":
            outlets[unit_index].append(edge_index)
        else:
            raise InvalidInputError("edges.side", f"{side!r} is not `inlet` or `outlet`")
    for group in (*inlets, *outlets):
        group.sort(key=lambda edge_index: int(edge_rows[edge_index]["stream_order"]))
        for position, edge_index in enumerate(group):
            if int(edge_rows[edge_index]["stream_order"]) != position:
                raise InvalidInputError(
                    "edges.stream_order", "a unit's stream orders are a permutation of 0..n"
                )

    source: list[str | None] = [None] * count
    used = [False] * count
    seen = [False] * count
    order: list[int] = []

    def register(index: int) -> None:
        if not seen[index]:
            seen[index] = True
            order.append(index)

    for unit_index, unit in enumerate(unit_rows):
        incoming = inlets[unit_index]
        outgoing = outlets[unit_index]
        if bool(unit["is_stream"]):
            own = stream_indices[unit_index]
            if own is None:
                continue
            register(own)
            for edge_index in incoming:
                inlet = int(edge_rows[edge_index]["stream_index"])
                if inlet == own:
                    continue
                register(inlet)
                used[inlet] = True
                if source[own] is None:
                    source[own] = labels[inlet]
        else:
            for edge_index in incoming:
                inlet = int(edge_rows[edge_index]["stream_index"])
                register(inlet)
                used[inlet] = True
            for edge_index in outgoing:
                outlet = int(edge_rows[edge_index]["stream_index"])
                register(outlet)
                if source[outlet] is None:
                    source[outlet] = str(unit["name"])
    if any(not seen[index] for index in range(count)):
        index = next(index for index in range(count) if not seen[index])
        raise InvalidInputError("units", f"stream {index} ({labels[index]}) is named by no unit")

    counts: dict[str, int] = {}
    for index in order:
        counts[labels[index]] = counts.get(labels[index], 0) + 1
    taken: set[str] = set()
    labels_by_index: list[str | None] = [None] * count
    for index in order:
        name = labels[index]
        base = f"{source[index]}.{name}" if counts[name] > 1 and source[index] is not None else name
        label = base
        number = 2
        while label in taken:
            label = f"{base} ({number})"
            number += 1
        taken.add(label)
        labels_by_index[index] = label

    mercury = _mercury_index(components)
    stream_rows: dict[int, MercuryProcessStreamRow] = {}
    phases_by_index: dict[int, list[MercuryProcessPhaseRow]] = {}
    for index in range(count):
        row, stream_phases = _stream_row(
            label=labels_by_index[index] or labels[index],
            stream_name=labels[index],
            source_unit=source[index] or "",
            feed=source[index] is None,
            product=not used[index],
            temperature=t[index],
            pressure=p[index],
            mass_flow=mass[index],
            mercury=mercury,
            components=components,
            eos=eos,
            n=n[index],
            z=z[index],
        )
        stream_rows[index] = row
        phases_by_index[index] = stream_phases

    unit_outcomes: list[MercuryProcessUnitRow] = []
    for unit_index, unit in enumerate(unit_rows):
        if bool(unit["is_stream"]):
            continue
        incoming = inlets[unit_index]
        outgoing = outlets[unit_index]
        if not incoming and not outgoing:
            continue
        mercury_in = sum(
            stream_rows[int(edge_rows[edge_index]["stream_index"])]
            .mercury_flow.to("mol/s")
            .magnitude
            for edge_index in incoming
        )
        mercury_out = sum(
            stream_rows[int(edge_rows[edge_index]["stream_index"])]
            .mercury_flow.to("mol/s")
            .magnitude
            for edge_index in outgoing
        )
        if bool(unit["is_separator"]):
            free = float(unit["free_mercury_accumulation"])
            state = str(unit["free_mercury_state"])
        else:
            free = 0.0
            state = "none"
        unit_outcomes.append(
            MercuryProcessUnitRow(
                name=str(unit["name"]),
                unit_class=str(unit["unit_class"]),
                mercury_in=from_si(mercury_in, "mol/s"),
                mercury_out=from_si(mercury_out, "mol/s"),
                mercury_retained=from_si(mercury_in - mercury_out, "mol/s"),
                free_mercury_accumulation=from_si(free, "mol/s"),
                free_mercury_state=state,
            )
        )

    feed_mercury_flow = 0.0
    product_mercury_flow = 0.0
    maximum_saturation_ratio = 0.0
    for index in order:
        row = stream_rows[index]
        if source[index] is None:
            feed_mercury_flow += row.mercury_flow.to("mol/s").magnitude
        if not used[index]:
            product_mercury_flow += row.mercury_flow.to("mol/s").magnitude
        maximum_saturation_ratio = max(maximum_saturation_ratio, row.saturation_ratio)
    retained_mercury_flow = sum(row.mercury_retained.to("mol/s").magnitude for row in unit_outcomes)
    free_mercury_accumulation = sum(
        row.free_mercury_accumulation.to("mol/s").magnitude for row in unit_outcomes
    )
    balance_error = feed_mercury_flow - product_mercury_flow - retained_mercury_flow
    has_free_mercury = any(
        row.free_mercury_flow.to("mol/s").magnitude > 0.0 for row in stream_rows.values()
    ) or any(row.free_mercury_accumulation.to("mol/s").magnitude > 0.0 for row in unit_outcomes)

    if mercury is None:
        molar_mass = DEFAULT_MOLAR_MASS
    else:
        stated = entry("mercury").molar_mass
        if stated is None:
            raise PropertyUnavailableError(
                "mercury", "molar_mass", "the databank entry carries none"
            )
        molar_mass = stated.to("kg/mol").magnitude

    phases = [phase for index in order for phase in phases_by_index[index]]
    return MercuryProcessAnalysisResult(
        streams=tuple(stream_rows[index] for index in order),
        phases=tuple(phases),
        units=tuple(unit_outcomes),
        feed_mercury_flow=from_si(feed_mercury_flow, "mol/s"),
        product_mercury_flow=from_si(product_mercury_flow, "mol/s"),
        retained_mercury_flow=from_si(retained_mercury_flow, "mol/s"),
        free_mercury_accumulation=from_si(free_mercury_accumulation, "mol/s"),
        balance_error=from_si(balance_error, "mol/s"),
        maximum_saturation_ratio=maximum_saturation_ratio,
        has_free_mercury=has_free_mercury,
        mercury_molar_mass=from_si(molar_mass, "kg/mol"),
        warnings=(),
    )
