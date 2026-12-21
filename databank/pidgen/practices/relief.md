# Pressure relief (REL)

Overpressure protection is the last layer of defence, after the control system and the alarms have failed. The drawing must show four things:
- that a relief path exists for every credible overpressure scenario
- that nobody can close that path by mistake
- that the discharge goes somewhere safe
- that the device can be tested and maintained

This skill does not size relief devices or decide the governing scenario. Those come from the relief study. The P&ID records the result and leaves a HOLD where the study is not done yet.

### REL-01 Every pressure-containing item has a stated relief path
- **Rule:** Every vessel, column, exchanger side, reactor and tank records how it is protected, in its `relief` field. The field takes one of three forms:
  - a relief device tag, such as `PSV-101`
  - `via <tag>`, when it is protected by a device on connected equipment that cannot be isolated from it
  - `none: <reason>`, such as "design pressure exceeds maximum source pressure, fire case not credible"
- **Why:** Credible overpressure scenarios include:
  - a blocked outlet
  - a control valve failing open
  - fire
  - thermal expansion
  - exchanger tube rupture
  - loss of cooling or reflux

  Code requires protection against every credible scenario, and a blank on the drawing is how a scenario gets missed.
- **Applies when:** The equipment is a vessel, column, reactor, exchanger, tank or drum.
- **Exceptions:** None. `none: <reason>` is itself a recorded decision.
- **Check:** auto.
- **See:** ASME BPVC Section VIII, API 521.

### REL-02 Nothing can close between a relief valve and what it protects, or on its outlet, unless locked open
- **Rule:** Every block valve upstream of a relief device (between it and the protected equipment) or downstream of it (between it and the disposal system) is marked CSO or LO.
- **Why:** A closed inlet block turns the relief valve into decoration. A closed outlet block creates back pressure that stops the relief valve opening. The car seal or lock makes opening the valve a deliberate, recorded act.
- **Applies when:** A line contains a `psv` or `rupture_disc`.
- **Exceptions:** None.
- **Check:** auto.
- **See:** ASME BPVC Section VIII (UG-135 and its successor articles), API 520 Part II.

### REL-03 Discharge to a safe location
- **Rule:** Relief devices in flammable or toxic service discharge to a closed system, such as a flare, scrubber or vent header. Discharge to atmosphere only for:
  - steam
  - air
  - nitrogen
  - other non-hazardous fluids

  An atmospheric discharge goes to a safe location, which is noted on the drawing.
- **Why:** A relief event releases the full contents at the worst possible moment, and an open discharge of a hazardous fluid puts it where people are.
- **Applies when:** The line contains a `psv` or `rupture_disc`.
- **Exceptions:** A dispersion study that justifies atmospheric discharge, recorded as a basis.
- **Check:** auto.
- **See:** API 521.

### REL-04 Thermal relief on liquid-full sections that can be blocked in and heated
- **Rule:** Provide a small thermal relief valve, typically 3/4 in. × 1 in., on any liquid-full piping or exchanger side that can be blocked in while heat is still applied. Heat sources include:
  - the sun
  - tracing
  - the hot side of an exchanger
  - fire
- **Why:** A trapped liquid gains pressure very quickly with temperature, often several bar per °C, and splits flanges and valve bodies.
- **Check:** review.

### REL-05 Telltale between a rupture disc and its relief valve
- **Rule:** When a rupture disc is installed upstream of a relief valve, put a pressure indicator or switch (PI, PSH or PAH) on the space between them, along with a bleed.
- **Why:** A pinhole or a burst disc lets pressure build up behind it, unseen. That pressure raises the effective burst pressure of the disc, and the PSV no longer protects at its set pressure. The telltale shows the leak.
- **Applies when:** A `rupture_disc` comes immediately before a `psv` in a line.
- **Exceptions:** None.
- **Check:** auto.
- **See:** ASME BPVC Section VIII, API 520 Part II.

### REL-06 Keep inlet losses low, and spare where the relief valve must be maintained online
- **Rule:** Keep relief valve inlet piping short and full bore. The non-recoverable inlet loss should stay below about 3% of set pressure.
- **Spare relief valves:** Where the protected equipment must run while a relief valve is serviced, provide a spare relief valve. Arrange the isolation so that one valve is always lined up: either interlocked three-way changeover valves, or one valve CSO and the other CSC.
- **Why:** A high inlet loss makes the valve chatter, which destroys its seat. Taking the only relief valve out leaves the equipment unprotected.
- **Check:** review.
- **See:** API 520 Part II.
