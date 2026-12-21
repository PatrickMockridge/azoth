# Valve selection (VLV)

Choose the body from what the valve must **do** and what the fluid will **do to it**.

What the valve must do:
- isolate, which means on/off with tight shutoff
- throttle, which means hold a partial opening
- prevent backflow
- divert flow

What the fluid does to the valve: solids erode seats and settle in cavities, corrosives attack metal trim, high temperature rules out soft seats, and flashing liquids wear out trim.

The piping specification normally names the allowed valve types for each class. Pick from the class first, then use these rules to choose between the options.

| Body | Isolate | Throttle | Typical use | Avoid |
|---|---|---|---|---|
| Gate | Yes, full bore, low ΔP | **No** | General block valves, mostly 2 in. and larger, clean fluids | Throttling, slurries (solids pack the seat pocket), frequent operation |
| Globe | Fair | **Yes** | Manual throttling, control valve bypasses, trap bypasses, fill and vent lines | Main isolation on large lines (high ΔP, cost) |
| Ball | Yes, quarter-turn, tight | No (V-port only) | Quick shutoff, small and medium sizes, on/off automated valves, pigged lines (full port) | Throttling with a standard ball, liquids that expand when trapped in the cavity |
| Butterfly | Fair (good if high-performance or triple-offset) | Limited | Large lines (about 6 in. and larger) for water, cooling water, air and low-pressure gas | Small sizes, pigged lines, high-ΔP throttling |
| Plug | Yes | Limited | Slurries, dirty or sticky service, multiport diversion | High temperature with lubricated plugs |
| Diaphragm / pinch | Yes | Fair | Corrosive, slurry and sanitary services | High pressure or temperature (the liner limits it) |
| Needle | Yes | Fine | Instrument roots and manifolds, small fine-control lines, 1 in. and smaller | Anything larger than 1 in. |
| Check | Backflow only | — | Pump discharges, utility connections, parallel sources | Relying on one as an isolation valve (it is not one) |

### VLV-01 Never throttle with a gate valve
- **Rule:** Gate valves are on/off only. Do not use them for bypasses or any throttling duty.
- **Why:** When a gate is partly open, the disc sits in a high-velocity stream. The flow wire-draws the seats and makes the disc vibrate, so the valve no longer shuts off tightly when it is needed.
- **Applies when:** A valve has the role `bypass` or `throttle`.
- **Exceptions:** None.
- **Check:** auto.
- **See:** API 600 and API 602 (gate valve design scope).

### VLV-02 Throttling valves are globe, or needle in small sizes
- **Rule:** A manual valve that must hold a partial opening is a globe valve, or a needle valve at 1 in. and smaller. This covers control valve bypasses, trap bypasses and flow-adjustment valves.
- **Why:** A globe valve's plug moves perpendicular to its seat, so flow changes gradually with stroke and the seat is not cut by flow along its face. A gate or ball valve passes almost all of its flow in the first few percent of opening and gets damaged throttling.
- **Applies when:** A valve has the role `bypass` or `throttle`.
- **Exceptions:**
  - Characterized (V-port) ball valves, recorded as a basis.
  - Butterfly bypasses on very large utility lines, recorded as a basis.
- **Check:** auto.

### VLV-03 Ball valves: tight quick shutoff, with care about the cavity
- **Rule:**
  - Use ball valves for frequent or quick on/off duty and for automated on/off valves (XV).
  - Use full port in pigged lines and where low ΔP matters.
  - In flammable service, specify a fire-safe design.
  - In liquid service that can be heated while closed, specify cavity relief, because liquid trapped in the body cavity expands.
- **Why:** A quarter turn closes the valve, and soft seats seal tightly. But the cavity holds liquid when the valve is closed, and liquid expanding with heat can over-pressurize the body.
- **Check:** review.
- **See:** API 6D, API 607.

### VLV-04 Butterfly valves for large, low-pressure, clean services
- **Rule:**
  - Use butterfly valves for isolation on large water, cooling water, air and low-pressure gas lines, typically 6 in. and larger.
  - Where tight shutoff or hydrocarbon service is needed, use high-performance (double-offset) or triple-offset designs.
  - Do not use them in pigged lines.
- **Why:** They are compact, light and cheap at large sizes. But the disc stays in the flow path, which raises ΔP and blocks pigs. A concentric rubber-lined butterfly also does not tolerate heat or hydrocarbons.
- **Check:** review.

### VLV-05 Plug valves for dirty, sticky and diverting services
- **Rule:** Use plug valves, lubricated or sleeved, for slurries, polymers and other fluids that would foul a gate valve's seat pocket. Use multiport plugs where one valve must divert flow.
- **Why:** The plug wipes its seat as it turns, so solids cannot pack the seat closed, and there is no pocket for them to collect in.
- **Check:** review.

### VLV-06 Diaphragm and pinch valves for corrosive and slurry services
- **Rule:** Use diaphragm or pinch valves where the fluid would attack metal trim, or where abrasive solids would destroy a seat. Stay within the pressure and temperature limits of the liner.
- **Why:** Only the elastomer or lined body touches the fluid. There are no crevices or metal sealing surfaces to erode.
- **Check:** review.

### VLV-07 Needle valves 1 in. and smaller
- **Rule:** Needle valves are for instrument connections and very small flows, 1 in. and smaller.
- **Why:** The long tapered stem gives fine control. But the flow path is tiny, and larger needle valves are neither made nor practical.
- **Applies when:** The body is `needle`.
- **Exceptions:** None.
- **Check:** auto.

### VLV-08 Choose the check valve type for the flow and the hazard
- **Rule:**
  - Swing checks suit horizontal or vertical-upflow lines of about 2 in. and larger.
  - Lift or piston checks suit small lines.
  - Dual-plate wafer checks suit tight spaces.
  - On pump discharges, use non-slam (nozzle or spring-assisted) checks where reverse flow could slam the valve and cause surge.
  - Never install a swing check in vertical downflow.
- **Why:** A check valve closes only when the flow reverses. How fast and how hard it closes determines whether you get water hammer.
- **Check:** review.

### VLV-09 Full-bore isolation where flow or maintenance needs it
- **Rule:** Use full-bore valves in the following cases. Reduced bore is acceptable elsewhere.
  - pigged lines
  - pump suctions with tight NPSH margins
  - gravity and slurry lines
  - relief valve inlets, where reduced bore would add to the inlet pressure loss (REL-06)
- **Why:** A reduced bore adds pressure drop, and gives solids a place to collect.
- **Check:** review.
