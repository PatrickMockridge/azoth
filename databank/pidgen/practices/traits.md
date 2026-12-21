# Trait rules (TR)

Rules attached to what equipment **does**, not to what it is called. Each equipment kind gets
its traits from its family in `scripts/pidgen/families.py`; some are derived from the model
(`feeds-pump` from the lines, `hazardous` and `light-ends` from the fluid), and the model can
add or remove one on a single item with `Equipment.traits`, recording why in `basis`.

Where a rule proposes a safeguard that needs judgment (a trip, an emergency isolation valve),
the skill adds it as a proposal for the safety review, or records why not. It does not do HAZOP
or LOPA, and it never assigns a safety integrity level.

### TR-01 A liquid level has alarms and a local gauge
- **Rule:** An item with the `liquid-inventory` trait has high and low level alarms, and a local level gauge the operator can read in the field.
- **Why:** The alarm gives the operator time to act before the level reaches a trip or a relief. The gauge is the independent check on the transmitter, used every time the transmitter is in doubt.
- **Applies when:** Trait `liquid-inventory`.
- **Exceptions:** A gauge is often omitted in toxic service, where a glass is a leak path; use a second transmitter instead and record it.
- **Check:** auto (warning).
- **See:** general practice.

### TR-02 A vessel that feeds a pump trips the pump on low-low level
- **Rule:** An item that supplies a pump suction has a low-low level trip that stops the pumps it feeds, using a level sensor independent of the level control loop.
- **Why:** A centrifugal pump that loses suction runs dry in seconds. The mechanical seal overheats and fails, and the vessel inventory leaks out of the failed seal, often as a flammable spray. The level controller cannot prevent this: its own failure is a common cause.
- **Applies when:** Trait `feeds-pump`, derived from the lines.
- **Exceptions:** A pump that is safe to run dry (some PD and magnetic-drive designs, with dry-run protection of their own), or a source that cannot empty (a large tank with a low-low level well above the nozzle). Record the reason.
- **Check:** auto. Add it as an interlock with an `LSLL` (or an LT with an `LL` alarm) as the cause and the pumps as effects.
- **See:** API 610 and API 682 practice; IEC 61511 for the trip itself.
- **Confidence:** Medium. A low-low level pump trip is common practice in hazardous service; whether it is a safety instrumented function is the LOPA's decision.

### TR-03 A gas space shows its pressure locally
- **Rule:** An item with a `gas-space` trait has a local pressure indication and a high pressure alarm on the pressure controller.
- **Why:** The operator walking the plant reads the gauge to confirm the control room. The high alarm comes before the relief valve lifts.
- **Applies when:** Trait `gas-space`.
- **Exceptions:** Items that share one pressure system need one gauge between them.
- **Check:** review.
- **See:** general practice.

### TR-04 Heat input is controlled from a process variable
- **Rule:** The heating medium to a reboiler, heater or jacket is controlled from a process variable (a tray or outlet temperature, a composition, or a pressure) directly or as the master of a flow cascade. A fixed flow of steam is not a control scheme.
- **Why:** The duty a process needs changes with feed rate and composition. A fixed steam flow over-boils at low rates, flooding the column, and under-boils at high rates, putting product off spec.
- **Applies when:** Trait `heat-input`.
- **Exceptions:** A heat input set as a ratio to feed, by design. Record it.
- **Check:** auto.
- **See:** distillation control texts (Shinskey, Kister).

### TR-05 Heat input is cut off on high pressure or temperature
- **Rule:** A trip cuts the heating medium when the heated system reaches a high pressure or temperature, acting on a valve of its own.
- **Why:** Abnormal heat input is one of the commonest relief cases, and the relief valve then discharges a large flammable load to flare. Cutting the heat removes the cause; the relief valve becomes the last line rather than the first.
- **Applies when:** Trait `heat-input`.
- **Exceptions:** Where the relief valve is the agreed safeguard, record it.
- **Check:** auto (warning).
- **See:** API 521 (abnormal heat input).
- **Confidence:** Medium. Common on reboilers in hydrocarbon service; whether it is required is for the safety review.

### TR-06 A cooled item shows its coolant return temperature
- **Rule:** The coolant return line from a cooled exchanger has a temperature indicator.
- **Why:** Return temperature shows the duty and the approach to fouling, and a cooling water return that is too hot scales the tubes and breaks the cooling tower's limits.
- **Applies when:** Trait `heat-removal` with a liquid coolant.
- **Exceptions:** None.
- **Check:** auto (warning).
- **See:** general practice.

### TR-07 Tube rupture is covered on the low-pressure side
- **Rule:** When one side of an exchanger is designed for a much higher pressure than the other, the low-pressure side, including the piping and systems connected to it, has a relief device for a tube rupture. The alternative is to design the low-pressure side for the high side's pressure.
- **Why:** A ruptured tube puts the high-pressure fluid straight into the low-pressure side. Relief is needed when the low side's corrected hydrotest pressure is below the high side's design pressure. With a hydrotest at 1.3 times design, this means the high side's design pressure is above 1.3 times the low side's (the "10/13" rule). A hydrocarbon in a cooling water system also reaches the cooling tower, where it is released.
- **Applies when:** Trait `two-fluids`. The model states both sides' design pressures (`design_p_barg`, `design_p2_barg`).
- **Exceptions:** None; the choice is between relief and a higher design pressure.
- **Check:** auto. The ratio is the profile policy `tube_rupture_ratio` (default 1.3).
- **See:** API 521.

### TR-08 The coolant side of an exchanger has thermal relief if it can be blocked in
- **Rule:** A liquid side that can be blocked in by valves at both inlet and outlet while the other side is hot has a thermal relief valve.
- **Why:** Trapped liquid that is heated expands far more than the pipe; the pressure rises until a gasket or a tube joint fails. Closing both cooling water valves on a condenser in service is an ordinary maintenance step.
- **Applies when:** Traits `two-fluids` or `heat-removal`, with block valves on both coolant lines.
- **Exceptions:** None. A tube rupture valve on the same side (TR-07) covers it.
- **Check:** auto.
- **See:** API 521; REL-04.

### TR-09 A rotating machine in hazardous service states its seal system
- **Rule:** A pump or compressor in hazardous service states its seal arrangement (for example API 682 Plan 11, 52 or 53A) beside the equipment, and shows the seal pot or support system where there is one.
- **Why:** The seal is the most frequent leak point in a pumping system. The plan decides whether a single seal failure releases to atmosphere or to a contained barrier.
- **Applies when:** Trait `rotating` and trait `hazardous`.
- **Exceptions:** Sealless pumps (canned or magnetic drive): state that instead.
- **Check:** auto (warning).
- **See:** API 682.

### TR-10 A positive displacement machine relieves its discharge
- **Rule:** A positive displacement pump, compressor or blower has a relief valve on its discharge, upstream of the first block valve.
- **Why:** It delivers its flow against any pressure. Against a closed valve the pressure rises until something breaks.
- **Applies when:** Trait `positive-displacement`.
- **Exceptions:** An integral relief valve fitted by the vendor; note it.
- **Check:** review. PMP-04 checks it for pumps.
- **See:** API 674, 675, 618.

### TR-11 A reacting inventory has independent ways to stop the reaction
- **Rule:** A reactor has redundant temperature measurement, a trip that stops the feed on high temperature or pressure, and, where the chemistry allows, an emergency cooling, quench or kill system. Runaway relief sizing is a hold until the reaction has been characterised.
- **Why:** A runaway can outpace any relief valve sized for a non-reacting case. The reaction must be stopped, not just vented.
- **Applies when:** Trait `reacting`.
- **Exceptions:** None.
- **Check:** review.
- **See:** CCPS guidelines; DIERS methodology.
- **Confidence:** Medium. The arrangement depends heavily on the chemistry.

### TR-12 A large hazardous inventory can be isolated remotely
- **Rule:** Consider an emergency isolation valve, operable from the control room, at the outlet of a vessel holding a large flammable or toxic inventory, and route operational vents and drains to closed systems.
- **Why:** In a fire or a leak, nobody can walk up to the manual valve. The inventory then feeds the fire for as long as it lasts.
- **Applies when:** Trait `hazardous`.
- **Exceptions:** Small inventories; the threshold is an owner decision.
- **Check:** review.
- **See:** owner standards; API 2510 for LPG.
- **Confidence:** Medium. Thresholds vary widely between companies.

### TR-13 Drains in light-ends service have two valves
- **Rule:** Every drain and bleed in light-ends service (a liquid that boils at ambient conditions, such as LPG) has two valves in series, then the closure.
- **Why:** Light ends flash and auto-refrigerate as they leave the valve. Water and hydrates in the drain freeze the valve open, and a single valve cannot then be closed. The second valve, opened first and closed last, is the one that can still be shut.
- **Applies when:** Trait `light-ends`, from a fluid with the `light-ends` hazard.
- **Exceptions:** A drain piped to a closed system.
- **Check:** auto. Set `double` on the drain item; the templates do this for light-ends fluids.
- **See:** API 2510.
- **Confidence:** Medium. Widely practised for LPG; check the edition of API 2510 and the owner's standard for spacing and valve type.

### TR-14 Combustion equipment has a burner management system
- **Rule:** Fired equipment shows its burner management system as a package: fuel double block and vent, flame detection, purge and the main trips.
- **Why:** Most fired equipment explosions happen at light-off, when fuel accumulates in a firebox with no flame.
- **Applies when:** Trait `combustion`.
- **Exceptions:** None. The detail is a specialist package; the P&ID shows its boundary and trips.
- **Check:** review.
- **See:** NFPA 85 and 86; API 556.

### TR-21 Fired equipment controls fuel and air together, cross-limited
- **Rule:** Fired equipment has a fuel flow loop and an air flow loop, both set from one firing rate demand (a boiler master or the process temperature controller) and cross-limited: the fuel setpoint is the lower of the demand and the measured air flow divided by the air/fuel ratio, the air setpoint the higher of the demand and the measured fuel flow times the ratio. An O2 analyzer trims the ratio within a clamped band; it never sets the air flow on its own.
- **Why:** Air and fuel move at different speeds. Without the cross-limit, a load increase opens the fuel valve before the air damper catches up and the burner runs fuel-rich, making CO and soot and risking a firebox explosion when air then arrives. An O2 trim alone is far too slow to keep up, and a failed analyzer would set the air flow wrong.
- **Applies when:** Trait `combustion`.
- **Exceptions:** A small burner on a single-point positioning (jackshaft or linkage) package, or a burner whose combustion control is entirely inside the vendor package: record it as a `basis` on the equipment.
- **Check:** auto. Each fuel and air flow controller must take its setpoint through a `selector` loop, and no analyzer controller may set the air flow controller directly.
- **See:** NFPA 85 annex (metered cross-limited combustion control), ISA-77.41.

### TR-15 Atmospheric storage breathes and cannot overfill
- **Rule:** An atmospheric tank has pressure and vacuum relief (PVRV), emergency venting, an independent high-high level that stops the filling, and a flame arrester where the vapour space is flammable.
- **Why:** A tank is a thin-walled vessel. It is damaged by a small pressure or vacuum, and overfilling is the leading cause of large tank fires.
- **Applies when:** Trait `atmospheric-storage`.
- **Exceptions:** None.
- **Check:** review.
- **See:** API 2000, API 2350, NFPA 30.

### TR-16 Vacuum equipment is designed for it
- **Rule:** An item under vacuum is designed for full vacuum or has a vacuum breaker, and the vacuum source has its own control.
- **Why:** A vessel not designed for vacuum collapses. Air leaking in is also a load on the vacuum system and can make the vapour space flammable.
- **Applies when:** Trait `vacuum`.
- **Exceptions:** None.
- **Check:** review.
- **See:** API 521.

### TR-17 Solids handling is protected against dust explosions and bridging
- **Rule:** Solids handling shows non-contacting level measurement, a means to break bridges, isolation by rotary valve or airlock, and explosion venting or suppression where the dust is combustible.
- **Why:** Combustible dust in an enclosure is an explosion hazard, and solids that bridge stop flow without any instrument showing why.
- **Applies when:** Trait `solids`.
- **Exceptions:** Non-combustible solids.
- **Check:** review.
- **See:** NFPA 652, 68, 69.

### TR-18 Fouling equipment shows its differential pressure
- **Rule:** Filters, strainers and other fouling equipment show differential pressure, flush connections, and a spare or bypass where they must be cleaned with the plant running.
- **Why:** Differential pressure tells the operator when to clean before flow is lost.
- **Applies when:** Trait `fouling`.
- **Exceptions:** Temporary start-up strainers.
- **Check:** review.
- **See:** general practice.

### TR-19 Two liquid phases have their own interface control
- **Rule:** An item that separates two liquid phases has an interface level with its own control and a draw-off for the heavy phase to the right drain system.
- **Why:** Water carried with a hydrocarbon product freezes, corrodes and puts product off spec; hydrocarbon carried with water goes to the sewer.
- **Applies when:** Trait `two-liquid-phases`.
- **Exceptions:** None.
- **Check:** review.
- **See:** general practice.

### TR-20 Lines that can freeze are traced
- **Rule:** Lines and instruments that can freeze, solidify or turn waxy show heat tracing and an insulation code, and low points can be drained.
- **Why:** A frozen line bursts, and a frozen instrument lead reads a false value.
- **Applies when:** Trait `freezing`.
- **Exceptions:** None.
- **Check:** review.
- **See:** general practice.
