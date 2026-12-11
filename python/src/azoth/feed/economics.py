"""Economics with the AACE band and the open-risk gate.

The class band belongs to the capital cost estimate. It is applied there and the economics
is rerun at the low and high edges; it is never applied to the result directly. An open risk
covered by the band or a stated contingency is carried; a risk with no coverage that affects
a headline blocks the gate.

The fractions are the ones `azoth-process`'s `EstimateClass` carries;
`tools/check_feed_economics.py` holds the two copies together.
"""

from __future__ import annotations

from typing import Any

SCHEMA = "azoth.feed-economics/1"

#: AACE 18R-97 accuracy fractions, mirrored from `EstimateClass` in
#: `crates/azoth-process/src/costing/records.rs`.
ACCURACY: dict[int, tuple[float, float]] = {
    1: (-0.10, 0.15),
    2: (-0.15, 0.20),
    3: (-0.20, 0.30),
    4: (-0.30, 0.50),
    5: (-0.50, 1.00),
}

HEADLINE_METRICS = ("capex", "opex", "levelised", "npv")


def _number(value: Any, name: str, *, positive: bool = False) -> float:
    try:
        number = float(value)
    except (TypeError, ValueError) as exc:
        raise ValueError(f"{name} must be a number") from exc
    if not number == number or number in (float("inf"), float("-inf")):
        raise ValueError(f"{name} must be finite")
    if positive and number <= 0.0:
        raise ValueError(f"{name} must be positive")
    return number


def _band(spec: Any, name: str) -> tuple[float, float]:
    if not isinstance(spec, dict):
        raise ValueError(f"{name} must be an object {{low, high}}")
    low = _number(spec.get("low"), f"{name}.low")
    high = _number(spec.get("high"), f"{name}.high")
    if low > high:
        raise ValueError(f"{name}.low must not exceed high")
    return low, high


def capital_recovery_factor(discount_rate: float, life_years: int) -> float:
    """The CRF `r(1+r)^n / ((1+r)^n - 1)`; zero discount is `1/n`."""
    if life_years <= 0:
        raise ValueError("life_years must be positive")
    if discount_rate == 0.0:
        return 1.0 / life_years
    factor = (1.0 + discount_rate) ** life_years
    return discount_rate * factor / (factor - 1.0)


def compute(inputs: dict[str, Any], risks: list[dict[str, Any]] | None = None) -> dict[str, Any]:
    """The economics envelope: central, banded, with the risk gate."""
    estimate_class = int(inputs.get("estimate_class", 4))
    if estimate_class not in ACCURACY:
        raise ValueError("estimate_class must be 1..5")
    low_fraction, high_fraction = ACCURACY[estimate_class]

    capex = _number(inputs.get("capex_musd"), "capex_musd", positive=True)
    opex = _number(inputs.get("opex_musd_per_year"), "opex_musd_per_year", positive=True)
    production = _number(inputs.get("production_per_year"), "production_per_year", positive=True)
    production_unit = str(inputs.get("production_unit", "unit/year"))
    discount = _number(inputs.get("discount_rate", 0.08), "discount_rate")
    life = int(inputs.get("life_years", 20))
    crf = capital_recovery_factor(discount, life)
    opex_low_fraction, opex_high_fraction = _band(inputs.get("opex_band"), "opex_band")
    production_low_fraction, production_high_fraction = _band(
        inputs.get("production_band"), "production_band"
    )

    contingency = 0.0
    contingency_low = 0.0
    contingency_high = 0.0
    carried: list[str] = []
    blocking: list[str] = []
    entries: list[dict[str, Any]] = []
    for risk in risks or []:
        identifier = str(risk.get("id", "?"))
        coverage = str(risk.get("coverage", "none"))
        affected = [str(item) for item in risk.get("affected", [])]
        gates = risk.get("gate") == "blocks-headline" or any(
            metric in affected for metric in HEADLINE_METRICS
        )
        if coverage == "none":
            if gates:
                blocking.append(identifier)
            entries.append({"id": identifier, "coverage": "none", "carried": False})
            continue
        if coverage == "estimate-band":
            carried.append(identifier)
            entries.append({"id": identifier, "coverage": "estimate-band", "carried": True})
            continue
        if coverage != "contingency":
            raise ValueError(
                f"risk {identifier}: coverage must be estimate-band, contingency or none"
            )
        probability = _number(risk.get("probability", 0.0), f"risk {identifier} probability")
        if not 0.0 <= probability <= 1.0:
            raise ValueError(f"risk {identifier}: probability must be 0..1")
        cost = risk.get("cost_range")
        if not isinstance(cost, dict):
            raise ValueError(f"risk {identifier}: a contingency needs a cost_range")
        cost_low = _number(cost.get("low"), f"risk {identifier} cost low")
        cost_high = _number(cost.get("high"), f"risk {identifier} cost high")
        mid = 0.5 * (cost_low + cost_high)
        contingency += probability * mid
        contingency_low += probability * cost_low
        contingency_high += probability * cost_high
        carried.append(identifier)
        entries.append(
            {
                "id": identifier,
                "coverage": "contingency",
                "probability": probability,
                "expected_musd": probability * mid,
                "carried": True,
            }
        )

    capex_low = capex * (1.0 + low_fraction)
    capex_high = capex * (1.0 + high_fraction)
    opex_low = opex * (1.0 + opex_low_fraction)
    opex_high = opex * (1.0 + opex_high_fraction)

    def levelised(
        capex_value: float, opex_value: float, production_value: float, extra: float
    ) -> float:
        return (capex_value * crf + opex_value + extra) / production_value

    levelised_central = levelised(capex, opex, production, contingency)
    levelised_low = levelised(
        capex_low,
        opex_low,
        production * (1.0 + production_high_fraction),
        contingency_low,
    )
    levelised_high = levelised(
        capex_high,
        opex_high,
        production * (1.0 + production_low_fraction),
        contingency_high,
    )

    npv_block: dict[str, Any] | None = None
    if inputs.get("price_per_unit") is not None:
        price = _number(inputs.get("price_per_unit"), "price_per_unit")
        price_low_fraction, price_high_fraction = _band(inputs.get("price_band"), "price_band")

        def npv(
            capex_value: float,
            opex_value: float,
            production_value: float,
            price_value: float,
            extra: float,
        ) -> float:
            value = -capex_value - extra
            for year in range(1, life + 1):
                value += (price_value * production_value - opex_value) / (1.0 + discount) ** year
            return value

        npv_block = {
            "central": npv(capex, opex, production, price, contingency),
            "low": npv(
                capex_high,
                opex_high,
                production * (1.0 + production_low_fraction),
                price * (1.0 + price_low_fraction),
                contingency_high,
            ),
            "high": npv(
                capex_low,
                opex_low,
                production * (1.0 + production_high_fraction),
                price * (1.0 + price_high_fraction),
                contingency_low,
            ),
            "unit": "MUSD",
            "basis": "coherent corners; CAPEX, OPEX, production and price",
        }

    return {
        "schema": SCHEMA,
        "estimate_class": estimate_class,
        "accuracy": {
            "low_fraction": low_fraction,
            "high_fraction": high_fraction,
            "source": f"AACE 18R-97 / EstimateClass::Class{estimate_class}",
            "not_a_confidence_interval": True,
        },
        "capex": {
            "central": capex,
            "low": capex_low,
            "high": capex_high,
            "unit": "MUSD",
            "basis": "AACE class band on the installed cost",
        },
        "opex": {
            "central": opex,
            "low": opex_low,
            "high": opex_high,
            "unit": "MUSD/y",
            "basis": "stated OPEX band",
        },
        "levelised": {
            "central": levelised_central * 1.0e6,
            "low": levelised_low * 1.0e6,
            "high": levelised_high * 1.0e6,
            "unit": f"USD/{production_unit}",
            "basis": "CRF over the stated life; coherent low and high corners",
        },
        "npv": npv_block,
        "risk": {
            "contingency_musd": contingency,
            "contingency_low_musd": contingency_low,
            "contingency_high_musd": contingency_high,
            "entries": entries,
        },
        "headline_gate": {
            "status": "blocked" if blocking else "clear",
            "blocking": blocking,
            "carried": carried,
        },
    }
