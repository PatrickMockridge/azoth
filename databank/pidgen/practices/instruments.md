# Instruments (INS)

Every instrument has to be:
- identified unambiguously, so everyone means the same device
- connected to the process in a way that lets it be removed safely
- part of a complete loop, if it is there to control something

Safety instruments must also be independent of the control system they back up.

### INS-01 Every instrument tag is a valid ISA-5.1 identification
- **Rule:** Tags are written as `<letters>-<loop number>[suffix]`, for example `FIC-101` or `LSHH-2001A`.
  - The first letter is the measured or initiating variable.
  - Any modifier letter follows the first letter.
  - The readout and output function letters come next.
- **Why:**
  - The letters tell an operator what the device does before they read anything else.
  - Every downstream list relies on parsing them: the instrument index, the loop drawings and the DEXPI file.
- **Applies when:** Every instrument and instrumented valve, including CV, PSV and XV.
- **Exceptions:** None.
- **Check:** auto.
- **See:** ANSI/ISA-5.1.

### INS-02 Tags are unique across the set
- **Rule:** No two devices share a tag anywhere in the drawing set. A and B suffixes distinguish redundant devices in the same loop.
- **Why:** If two devices share a tag, then work permits, calibration records and alarm responses all go to the wrong device half the time.
- **Applies when:** All tagged items: equipment, instruments and valves.
- **Exceptions:** None.
- **Check:** auto.

### INS-03 Root valve at every pressure, level, analyzer and DP process connection
- **Rule:** Each impulse or process connection for a pressure, differential pressure, level, analyzer or pressure-gauge instrument has a root (block) valve at the process.
  - Use a gate or ball valve in line sizes, and a needle valve for small instrument tubing.
  - Add DBB (a manifold) where ISO-03 applies.
- **Why:** The instrument must come out for calibration or replacement while the line stays full and pressurized.
- **Applies when:** A `tap` whose instrument's first letter is P, L, A, D, or a PD/PG-type device.
- **Exceptions:**
  - Thermowells (INS-04).
  - Inline flow elements: an orifice plate's taps do need roots, but a magmeter or coriolis meter is part of the line.
- **Check:** auto.

### INS-04 Temperature elements go in thermowells
- **Rule:** A temperature element (TE) measuring the process sits in a thermowell, not directly in the fluid. Draw the tap as a `thermowell`.
- **Why:** The well is the pressure barrier. Without one, the element cannot be removed from a live line, and a broken element opens a leak.
- **Applies when:** A `tap` for an instrument whose first letter is T.
- **Exceptions:**
  - Skin (surface) temperature elements.
  - Elements in non-pressurized atmospheric tanks, recorded as a basis.
- **Check:** auto.

### INS-05 Control loops are complete
- **Rule:** Every control loop names three parts that exist in the model:
  - a measurement (transmitter or element)
  - a controller
  - at least one final element (a valve, a VFD or a damper)

  In a cascade, the master controller's output is the slave's setpoint.
- **Why:** A loop missing any part either doesn't work or isn't drawn the way it works. Either way, the operator is misled.
- **Applies when:** Every loop.
- **Exceptions:** None.
- **Check:** auto.

### INS-06 Safety instrumented functions are independent of the control system
- **Rule:** A sensor or final element that belongs to a safety instrumented function (`sis: true`) is not also used by a basic process control (BPCS) loop. Draw SIS devices with the SIS symbol and give them their own tags.
- **Why:** If one transmitter feeds both the control loop and the trip, its failure causes the upset and also disables the protection against it. This is a common-cause failure, and the hazard analysis did not allow for it.
- **Applies when:** A loop's measurement or final element is an SIS device, and the loop's controller is not.
- **Exceptions:** None without a recorded IEC 61511 justification.
- **Check:** auto.
- **See:** IEC 61511 / ISA-84.

### INS-07 Show alarms and trips with their action
- **Rule:**
  - Mark alarm functions (H, HH, L, LL) at the instrument.
  - Show every interlock or trip as a numbered interlock symbol, with lines to its causes and effects.
  - Reference the cause-and-effect matrix.
- **Why:** The P&ID is where operators and the hazard review see what protects what.
- **Check:** review.
