# Steam and condensate (STM)

Steam gives up its latent heat and turns into water. That water has to leave the system as fast as it forms. Condensate that stays behind causes three problems:
- It blankets heat-transfer surfaces.
- It lets carbon dioxide dissolve into it and form carbonic acid.
- Steam moving at 30 m/s or more picks it up in slugs, which hit fittings as water hammer.

A steam trap lets condensate (and air) out while keeping live steam in. Every rule below follows from that.

### STM-01 Drain the steam mains at every place condensate collects
- **Rule:** On steam distribution lines, show a drip leg with a trap at each of these places:
  - every low point
  - the end of every main
  - the foot of every riser
  - upstream of control valves and isolation valves that may be closed
  - at intervals along long horizontal runs, typically every 30–50 m
- **How to draw the drip leg:** Make it a full-diameter pocket on mains up to about 4 in., and at least half the main's diameter on larger mains. Take the trap off the side of the pocket, above its bottom, so dirt settles below the trap inlet.
- **Why:** Condensate runs along the bottom of the pipe and collects at low points and closed valves. A small tee at the bottom of the pipe lets most of it run past, and a pocket catches it.
- **Applies when:** The line is a steam main or branch.
- **Check:** review. Line profiles and elevations are not in the model.

### STM-02 Trap each steam user on its own
- **Rule:** Every steam-heated item gets its own trap or its own condensate control on its condensate outlet. That includes each exchanger, coil, jacket, reboiler and tracer circuit.
- **What not to do:** Never let two users share one trap ("group trapping").
- **Large users:** On large reboilers, a condensate pot with level control replaces the trap.
- **Why:** Two users never have exactly the same pressure drop. The one with the lower drop sends steam through to the shared trap and holds its condensate back from the other, which then floods and loses capacity. This is called short circuiting.
- **Applies when:** A condensate line leaves a piece of equipment.
- **Exceptions:** None.
- **Check:** auto.

### STM-03 Trap station: isolate, protect, and make it testable
- **Rule:** Each trap gets these parts, in flow order:
  1. an inlet block valve
  2. a strainer, unless the trap has one built in
  3. the trap
  4. a test valve or sight glass, recommended so the trap can be checked
  5. a check valve, when it discharges into a common or elevated return (see STM-06)
  6. an outlet block valve, when it discharges into a header

  **Bypasses:** Avoid a bypass around the trap, because a bypass left open wastes live steam continuously. Use one only where stopping condensate removal is unacceptable, and then make it a globe valve normally closed (NC).
- **Why:**
  - The block valves let the trap be replaced without shutting off the steam to the user.
  - The strainer stops pipe scale from holding the trap's seat open.
  - The test point is how you find a failed trap.
- **Applies when:** The item is a `steam_trap`.
- **Exceptions:** A trap that vents to atmosphere or a drain hub needs no outlet block.
- **Check:** auto.

### STM-04 Choose the trap type for the duty
- **Rule:**
  - **Float and thermostatic:** modulating process heat exchangers and any user where the steam pressure varies. It discharges continuously and vents air.
  - **Inverted bucket:** steam mains and drips. It is robust and resists water hammer.
  - **Thermodynamic:** mains drips and tracers at moderate pressure. It is small and cheap.
  - **Thermostatic:** tracers and air venting, where holding some condensate back is acceptable.
- **Why:** Traps differ in how they react to changing load and pressure, to air and to water hammer. The wrong type either holds water in the user or lets steam through.
- **Check:** review.

### STM-05 Prevent stall on temperature-controlled exchangers
- **Rule:** Where a control valve throttles the steam supply, the steam-side pressure can fall below the condensate return pressure, and the exchanger floods. This is called stall. When the loop can turn the steam pressure down below the back pressure, provide one of these:
  - a pump-trap or condensate pump
  - a vacuum breaker, when the trap drains by gravity to an atmospheric receiver
  - condensate-side control instead of steam-side control
- **Why:** A trap only discharges when the pressure upstream is higher than the pressure downstream. A stalled exchanger loses heat transfer, hammers and corrodes.
- **Check:** review.

### STM-06 Check valve after traps that lift or join a common return
- **Rule:** Fit a check valve downstream of a trap that discharges into an elevated return or a return header shared with other traps. Many traps have one built in.
- **Why:** When the steam to the user is shut off, condensate in the header drains back through the trap and floods the user.
- **Check:** review.
