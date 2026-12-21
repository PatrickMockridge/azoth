# Vessels and drums (VSL)

Drums, separators, knock-out drums, receivers, spheres and bullets. Their default traits are
`liquid-inventory` and `gas-space`; `feeds-pump`, `hazardous` and `light-ends` are derived
from the model. Most of what a drum needs comes from those traits (`traits.md`) and from
SYS-01. These are the vessel's own rules.

### VSL-01 A pump suction nozzle has a vortex breaker
- **Rule:** A liquid outlet that feeds a pump has a vortex breaker, shown as a note at the nozzle.
- **Why:** A vortex at the outlet draws vapour into the pump suction long before the level is low, which cavitates the pump and misleads the operator about how much liquid is left.
- **Applies when:** A nozzle on an item with the `feeds-pump` trait.
- **Exceptions:** None.
- **Check:** review.
- **See:** general practice.

### VSL-02 A drum that feeds a pump states its elevation
- **Rule:** The P&ID notes the minimum elevation of the drum above the pumps it feeds, or that it is set by the pump NPSH.
- **Why:** NPSH available comes mostly from static head. A drum set too low is the most expensive mistake in a pumping system to fix after construction.
- **Applies when:** Trait `feeds-pump`.
- **Exceptions:** None.
- **Check:** review.
- **See:** API 610 practice.

### VSL-03 A knock-out drum before a compressor trips it on high-high level
- **Rule:** A knock-out drum in a compressor suction has a high-high level trip that stops the compressor, on a sensor independent of the level control.
- **Why:** Liquid carried into a compressor destroys it, and the casing failure releases the gas inventory.
- **Applies when:** A vessel whose vapour outlet feeds a compressor.
- **Exceptions:** None.
- **Check:** review.
- **See:** API 617 and API 618 practice.

### VSL-04 Free water has a boot and a draw-off
- **Rule:** A hydrocarbon drum where free water can collect has a water boot with an interface level and a draw-off to the oily water system.
- **Why:** Water carried with a light hydrocarbon product freezes in valves and puts product off spec; water in a reflux drum returns to the column and upsets it.
- **Applies when:** Hydrocarbon service with water in the feed or a steam source upstream.
- **Exceptions:** Dry feeds; record that the feed is dry.
- **Check:** review.
- **See:** general practice.
