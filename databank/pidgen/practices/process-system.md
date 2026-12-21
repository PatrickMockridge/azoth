# Process system rules (SYS)

These rules apply to the design as a whole, not to one component. They are the questions a
process engineer asks first when a P&ID set lands on the desk: is every inventory controlled,
what happens on each way the system can overpressure, and does the unit go to a safe state when
the utilities fail.

The other process design files build on these: `traits.md` (rules by what equipment does) and
one file per equipment family (`columns.md`, `vessels.md`, `exchangers.md`, `pumps.md`).
`scripts/pidgen/families.py` says which traits each kind of equipment has.

### SYS-01 Every inventory is controlled
- **Rule:** Every liquid holdup has its level controlled, and every gas or vapour space has its pressure controlled. An inventory may float on a neighbour only when the model records, as a `basis`, which controller holds it.
- **Why:** An uncontrolled level drifts until a vessel overfills into a vapour line or drains a pump dry. An uncontrolled pressure drifts until the relief valve lifts. Each inventory is a degree of freedom; leaving one free means the process runs away from its design point.
- **Applies when:** Equipment with the `liquid-inventory` trait needs a level loop measuring it. Every pressure system with a `gas-space` item needs a pressure loop measuring somewhere in it. A pressure system is the items linked by `relief: "via <tag>"`: nothing can isolate them from each other, so one controller can serve them all.
- **Exceptions:** A level that floats by design, such as a column sump that overflows by gravity into a kettle reboiler whose level is controlled. A pressure that floats on a header. Record which controller holds the inventory.
- **Check:** auto.
- **See:** plantwide control texts (Luyben, Skogestad) on inventory control and degrees of freedom.

### SYS-02 Every overpressure cause has a safeguard
- **Rule:** For each pressure system, go through the causes of overpressure and record for each one whether the relief device covers it, a trip prevents it, or it is not credible, and why. The causes are: blocked outlet, control valve failure (open or closed), loss of cooling, loss of reflux, power failure, instrument air failure, external fire, tube rupture, abnormal heat input, check valve failure and reverse flow, thermal expansion of trapped liquid, runaway reaction, and a valve opened in error.
- **Why:** A relief valve is sized for one case. A set that shows a PSV but never asked which case it serves gives false comfort: the governing case is often not the obvious one.
- **Applies when:** Every pressure-containing system.
- **Exceptions:** None. The walk-through is done; the answers are judgment.
- **Check:** review. The relief study is outside this skill, so the P&ID carries a hold naming each relief device whose case is unconfirmed. TR-07 and TR-08 check the two causes code can see: tube rupture and blocked-in liquid.
- **See:** API 521.

### SYS-03 Fail positions agree with each other
- **Rule:** On loss of instrument air or power, the control valves together drive the unit to a safe, stable state. Heat input closes, cooling and reflux stay on, feed stops, and nothing traps liquid between two closed valves.
- **Why:** Each fail position is chosen valve by valve (CV-01), but a unit is safe only if the choices agree. Steam that fails open while feed fails closed boils the column dry and lifts the relief valve.
- **Applies when:** Every unit with more than one control valve.
- **Exceptions:** None.
- **Check:** review.
- **See:** API 521 (utility failure cases).

### SYS-04 Start-up, shutdown and maintenance connections
- **Rule:** Show how each system is purged, emptied, depressured and made safe for maintenance: nitrogen or steam purge points, a route to flare for depressuring, and drains to a closed system where the inventory is hazardous.
- **Why:** A plant spends hours being made safe for every hour of maintenance. Connections that are not on the P&ID are made later with hoses and temporary pipe, which is where many releases happen.
- **Applies when:** Every system with a hazardous inventory.
- **Exceptions:** Utility systems.
- **Check:** review.
- **See:** owner standards; practice differs between companies.

### SYS-05 Each safety trip is complete and independent
- **Rule:** A safety trip has a cause and an effect. A safety instrumented trip has its own sensor and its own final element, separate from the control loop it backs up.
- **Why:** A trip that shares its transmitter with the control loop fails with it: the failure that causes the hazard also blinds the protection.
- **Applies when:** Every interlock. The independence part applies to interlocks marked `sis`.
- **Exceptions:** A motor trip acts on the pump's own starter; a pump tag is an acceptable effect.
- **Check:** auto.
- **See:** IEC 61511 / ISA-84; INS-06 covers the control-loop side.

### SYS-06 Every product can be sampled
- **Rule:** Every process stream leaving the battery limit has a sample point. A controller that acts on product quality has an analyzer or a stated sampling routine behind it.
- **Why:** Off-spec product is found by sampling. A product line with no sample point is sampled at the tank, after the damage is done.
- **Applies when:** A process line that ends at a battery limit.
- **Exceptions:** A stream sampled at an adjacent unit; record where.
- **Check:** auto.
- **See:** general practice.

### SYS-07 Every equipment item belongs to a family
- **Rule:** Every equipment kind maps to a family in `pidgen/families.py`, and every trait override names a known trait. An item with no family is flagged for a by-hand process design check.
- **Why:** The family gives the item its rules. An item the rulebook does not know passes every family check by default, which looks like a clean bill of health when it is no check at all.
- **Applies when:** Every equipment item.
- **Exceptions:** None.
- **Check:** auto.
