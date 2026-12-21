# Control valves (CV)

A control valve is the moving part of a control loop, and the part most likely to need maintenance while the plant is running. Two questions decide how it is drawn:
- **Where must it go when the signal or the air fails?** That is the fail position.
- **Must the process keep running while it is out?** That decides the block valves and the bypass.

### CV-01 Every control valve has a fail position, chosen from the safe state
- **Rule:** Mark every control and on/off valve with what it does on loss of air or signal:
  - FC (fail closed)
  - FO (fail open)
  - FL (fail last, locked in place)
  - FI (fail indeterminate)
- **How to choose:** Ask what is safest for the **whole system** if this valve's actuator dies.
  | Valve | Fail position | Reason |
  |---|---|---|
  | Fuel or heating steam | FC | Removes energy |
  | Cooling water or quench | FO | Keeps removing heat |
  | Feed to a reactor or vessel that could overfill | FC | Stops the feed |
  | Vessel outlet that holds back a gas blowby path | FC | Prevents gas blowby |
  | Compressor anti-surge recycle | FO | Protects the machine |
  | Column reflux | FO | Usually; a hot, uncooled column is the bigger hazard |
- **Why:** Instrument air, power and signals all fail eventually, and the fail position is the valve's last command. A wrong choice can turn a utility outage into a release.
- **Applies when:** Any valve with a control or on/off actuator: CV, XV, SDV or BDV.
- **Exceptions:** None. FI must be justified as a basis.
- **Check:** auto.
- **See:** ISA-75, ISA-5.1.

### CV-02 Block valves, and a bypass where the process must keep running
- **Rule:** Draw the control valve station that the process needs.
  - **Full station:** an upstream and a downstream block valve, plus a manual globe bypass around the control valve and both blocks. Use it where the loop must keep running, under manual bypass control, while the control valve is removed.
  - **Blocks only:** isolation for removal without a bypass. Use it where a manual bypass would be unsafe or useless, or where the unit can tolerate the loop being out.
  - **Nothing:** no blocks and no bypass. Use it where the valve is only maintained during shutdowns, typically on large or expensive valves.
- **When not to bypass:**
  - **The valve has a safety function**, such as an SIS valve, an XV/SDV trip valve, or a pressure letdown whose bypass could overpressure the downstream system. Bypassing it defeats the protection. See CV-04.
  - **Severe service**, such as slurry, flashing, cavitation or high ΔP. The globe bypass would wear out in hours and leak from then on.
  - **Large valves**, above the profile's size limit (6 in. by default). A bypass of the same size is costly, and manual control at that size is not realistic.
  - **Spared trains** exist, so the whole train can be taken out instead.
  - **The downstream system is in a lower-rated piping class** than the upstream system. A wide-open bypass would push upstream pressure into it.
- **Why:** A control valve without isolation can only be maintained by shutting the unit down. But a bypass is also a path for uncontrolled flow, so it must exist only where an operator can control the process safely by hand.
- **Applies when:** The item is a `control_valve`.
- **Exceptions:** Any departure from the policy station type must be recorded as a basis citing CV-02.
- **Check:** auto.
- **Policy:**
  - `cv_station` sets the default station: `full`, `blocks_only` or `none`.
  - `cv_bypass_max_size_in` is the largest valve that gets a bypass; larger valves get blocks only.

### CV-03 Bleed or drain between the block valves
- **Rule:** When a control valve has blocks on both sides, show a drain or bleed valve between the upstream block and the control valve. In hazardous service, also show one between the control valve and the downstream block. Each bleed ends in a cap, plug or blind, or goes to a closed system.
- **Why:** Once the station is blocked in, liquid and pressure are still trapped in the control valve body and the spool. Without a bleed, the first loosened flange is how the station gets depressurized, toward the fitter. The bleed also proves both blocks are holding.
- **Applies when:** The control valve has a block valve on each side.
- **Exceptions:** Clean utility service below 2 in., recorded as a basis.
- **Check:** auto.

### CV-04 Never bypass a safety-instrumented valve without a car seal
- **Rule:** A valve that is part of a safety instrumented function (SIS, ESD, SDV or a high-integrity trip) gets no bypass. If operations need one anyway, for example for startup, the bypass is car-sealed or locked closed (CSC or LC) and administratively controlled.
- **Why:** An open bypass silently removes the protection layer that the hazard analysis took credit for. IEC 61511 requires bypassing to be controlled and visible.
- **Applies when:** A valve has `sis: true`.
- **Exceptions:** None without a recorded hazard-review reference.
- **Check:** auto.
- **See:** IEC 61511 / ISA-84.

### CV-05 Show the accessories the loop depends on
- **Rule:** Draw these accessories when they are part of the design:
  - a positioner, where the valve throttles
  - a solenoid valve (XY), where a trip vents the actuator
  - limit switches (ZSO and ZSC), on on/off valves whose position is confirmed by the control system
  - a handwheel, only where the valve must be operated by hand without a bypass
  - an I/P converter, where a 4–20 mA signal drives a pneumatic actuator
- **Why:** These accessories change how the valve fails and how it is tested, so operators and the SIS designer need to see them.
- **Check:** review.

### CV-06 The bypass is sized and rated like the control valve
- **Rule:**
  - Size the globe bypass to pass about the control valve's normal flow, with similar capacity (Cv).
  - Give the bypass the higher of the two piping classes, upstream or downstream.
  - Show reducers where the control valve or the bypass is smaller than the line.
- **Why:** An undersized bypass cannot carry the process while the control valve is out. A bypass rated for the downstream class can be overpressured from upstream.
- **Check:** review. LIN-05 checks the reducers.
