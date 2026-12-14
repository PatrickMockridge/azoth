"""Shared stream-record and component helpers for the simple amine models."""

from __future__ import annotations

import math
from dataclasses import dataclass

from azoth.core.errors import InvalidInputError
from azoth.eos import components as _components
from azoth.eos.reference._entropy_state import molar_mass_of
from azoth.eos.reference.ph_flash import enthalpy_at


@dataclass(frozen=True, slots=True)
class StreamState:
    """A validated inlet stream record, before it is flashed."""

    components: list[str]
    z: list[float]
    n: float
    p: float
    t: float


@dataclass(frozen=True, slots=True)
class OutletRecord:
    """A flashed outlet record in SI."""

    n: float
    z: list[float]
    p: float
    t: float
    h: float


def require_finite(name: str, value: float) -> None:
    """Refuse a non-finite numeric input."""
    if not math.isfinite(value):
        raise InvalidInputError(
            name, "a non-finite value is not a number this calculation publishes"
        )


def clamp(value: float, low: float, high: float) -> float:
    """The class's ``Math.min(high, Math.max(low, value))`` on finite values."""
    return min(high, max(low, value))


def find_component(components: list[str], name: str) -> int | None:
    """Find a component by canonical name, case-insensitively."""
    lower = name.lower()
    for index, component in enumerate(components):
        if component.lower() == lower:
            return index
    return None


def is_amine_component(name: str) -> bool:
    """Whether a component name is one of the class's counted amine species."""
    return name.lower() in {"mdea", "dea", "mea", "amdea", "piperazine"}


def collect_stream(
    components: list[str] | None,
    n: float | None,
    z: list[float] | None,
    p: float | None,
    t: float | None,
    prefix: str,
) -> StreamState | None:
    """Validate a stream group: absent when all four record fields are absent.

    A component list alone with no record fields is ignored as an absent stream.
    """
    if n is None and z is None and p is None and t is None:
        return None
    names = [] if components is None else list(components)
    if not names:
        raise InvalidInputError(f"{prefix}_components", "a present stream needs its component list")
    if n is None:
        raise InvalidInputError(f"{prefix}_n", "a present stream needs its molar flow")
    if z is None:
        raise InvalidInputError(f"{prefix}_z", "a present stream needs its composition vector")
    if p is None:
        raise InvalidInputError(f"{prefix}_p", "a present stream needs its pressure")
    if t is None:
        raise InvalidInputError(f"{prefix}_t", "a present stream needs its temperature")
    require_finite(f"{prefix}_n", n)
    require_finite(f"{prefix}_p", p)
    require_finite(f"{prefix}_t", t)
    composition = [float(value) for value in z]
    if len(composition) != len(names):
        raise InvalidInputError(
            f"{prefix}_z",
            f"the composition has {len(composition)} entries against {len(names)} components",
        )
    for index, value in enumerate(composition):
        require_finite(f"{prefix}_z[{index}]", value)
        if value < 0.0:
            raise InvalidInputError(f"{prefix}_z[{index}]", "a mole fraction is not negative")
    total = sum(composition)
    if not total > 0.0 or not math.isfinite(total):
        raise InvalidInputError(f"{prefix}_z", "the composition sums to no positive finite amount")
    return StreamState(components=names, z=composition, n=float(n), p=float(p), t=float(t))


def component_flows(state: StreamState) -> list[float]:
    """The stream's component molar flows, on its ``n`` mol/s basis."""
    return [state.n * zi for zi in state.z]


def normalise(flows: list[float]) -> tuple[float, list[float]] | None:
    """Normalise component molar flows into ``(total, z)``, absent when non-positive."""
    total = sum(flows)
    if not total > 0.0 or not math.isfinite(total):
        return None
    return total, [flow / total for flow in flows]


def flash_outlet(
    components: list[str], z: list[float], n: float, p: float, t: float
) -> OutletRecord | None:
    """Flash an outlet record at a known temperature and pressure; zero total is absent."""
    if not n > 0.0 or not math.isfinite(n):
        return None
    mixture, ideal_gas = _components.mixture_of(components, eos="pr")
    h, _ = enthalpy_at(mixture, ideal_gas, t, p, z)
    return OutletRecord(n=n, z=list(z), p=p, t=t, h=float(h))


def mass_flow(components: list[str], z: list[float], n: float) -> float:
    """Molar flow times the mixture molar mass, kg/s, without a flash."""
    mixture, _ = _components.mixture_of(components, eos="pr")
    return n * molar_mass_of(mixture, z)
