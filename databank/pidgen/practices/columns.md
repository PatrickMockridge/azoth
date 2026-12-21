# Columns (COL)

Distillation columns, absorbers, strippers and tray scrubbers. A column's default traits are
`liquid-inventory` (the sump) and `gas-space`; its reboiler and condenser bring `heat-input`
and `heat-removal`. The trait rules in `traits.md` and the system rules in
`process-system.md` apply first. These are the column's own.

### COL-01 Column pressure is controlled by a named scheme
- **Rule:** The column's pressure controller belongs to a recognised scheme, named in the loop's `note` or a `basis`:
  - **Hot vapour bypass:** a control valve in a line from the overhead vapour to the reflux drum vapour space; the condenser outlet enters the drum below the liquid surface. Common for total condensers on light hydrocarbons such as LPG.
  - **Flooded condenser:** a control valve on the condensate outlet floods part of the condenser surface.
  - **Coolant throttling:** a control valve on the coolant. Avoided with cooling water, which fouls when it runs hot and slow.
  - **Vent or inert bleed:** a control valve venting non-condensables from the drum, for partial condensers and inerts.
  - **Vacuum:** control of the vacuum source by bleed or motive steam.
- **Why:** Pressure sets every tray's temperature and the relative volatility, so a column whose pressure wanders cannot hold either product on spec. Each scheme has known failure modes. Naming it tells the reviewer which ones to check.
- **Applies when:** Every column.
- **Exceptions:** None. SYS-01 checks that a pressure loop exists.
- **Check:** review.
- **See:** distillation control texts (Kister, Shinskey).

### COL-02 Column nozzles name their trays
- **Rule:** Each process nozzle on the column shell (feed, reflux, side draws, recycle returns) states the tray it serves, counted from the top. The equipment description states the number of trays.
- **Why:** Feed tray location decides separation. A reviewer checks it against the simulation, and the piping designer needs it to place the nozzle.
- **Applies when:** Every trayed column.
- **Exceptions:** Packed columns: state the bed instead, in the nozzle id or a note.
- **Check:** auto (warning). Set `tray` on the nozzle.
- **See:** general practice.

### COL-03 Differential pressure across the column
- **Rule:** A differential pressure measurement across the column, or across each bed or section.
- **Why:** Rising differential pressure is the first sign of flooding or fouling, well before the products go off spec.
- **Applies when:** Every column.
- **Exceptions:** Very small or atmospheric columns, where a pressure gauge at top and bottom serves.
- **Check:** auto (warning).
- **See:** general practice.

### COL-04 A temperature profile
- **Rule:** At least three temperature measurements: the top (or overhead vapour), the bottom (or reboiler return), and the control tray.
- **Why:** The temperature profile is how operators see where the separation is happening. A single control tray thermowell cannot show a profile that has moved.
- **Applies when:** Every column.
- **Exceptions:** None.
- **Check:** auto (warning).
- **See:** general practice.

### COL-05 The column, condenser, drum and reboiler are one relief system
- **Rule:** Where no valve can isolate them, the column, its condenser, reflux drum and reboiler share one relief device, located on the column overhead or the drum. Record each item's relief as `via` the column. Any valve that could isolate one of them adds its own relief device.
- **Why:** The governing relief cases (loss of cooling, loss of reflux, reboiler failure) act on the whole loop at once. Relief devices scattered across it make the sizing harder to check and may not see the case that governs.
- **Applies when:** Every column with its own overhead system.
- **Exceptions:** None.
- **Check:** review. REL-01 checks that each item has a relief path.
- **See:** API 521.
