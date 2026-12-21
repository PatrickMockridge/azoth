# Isolation (ISO)

You isolate something so a person can work on it safely while the hazard stays on the other side. The questions are:
- What is the energy or substance behind the valve: pressure, heat, toxicity, flammability?
- What happens if one barrier leaks?
- Who is exposed when it does?

One closed valve is one barrier. Valves leak through over time: seats erode, debris holds them open, and someone can open the wrong one. So the riskier the service, the more independent barriers you need, and the more you need a way to **prove** the barrier holds.

### ISO-01 Provide isolation for everything maintained while the plant runs
- **Rule:** Every item that will be removed or opened while the rest of the unit runs gets block valves on every process connection. Typical items:
  - spared pumps
  - control valves with a bypass
  - strainers and filters with a spare
  - instruments
  - spare relief valves
  - analyzers and sample systems
- **Why:** Without its own isolation, the item can only be maintained by shutting down and draining the system around it. Shutdowns cost money, and people work around them unsafely.
- **Applies when:** The item has a spare or a bypass, or its maintenance interval is shorter than the turnaround interval.
- **Exceptions:** Items maintained only at turnaround, when the whole system is drained and blinded, need no individual blocks.
- **Check:** review. The checks for pumps (PMP-01, PMP-02), control valves (CV-02) and instruments (INS-03) enforce the common cases.
- **See:** OSHA 29 CFR 1910.147.

### ISO-02 Positive isolation for vessel entry and hot work
- **Rule:** Before a person enters a vessel or does hot work on a system, every process connection must be **positively isolated**: a spectacle blind or blind flange is turned, or a spool is removed and the open ends blanked. Show spectacle blinds, or a note naming the spool, at the process nozzles of any equipment with a manway.
- **Why:** Valves are not a barrier for confined-space entry: they leak. A blind is a solid plate that cannot leak through.
- **Applies when:** The equipment has a manway, or it is entered for inspection or cleaning.
- **Exceptions:** Small connections (2 in. and smaller) on non-hazardous services, where the owner's entry procedure accepts a valve with its line disconnected.
- **Check:** review.
- **See:** OSHA 29 CFR 1910.146, API 2217A.

### ISO-03 Double block and bleed where one valve is not enough
- **Rule:** Use two block valves in series with a bleed valve between them (DBB) when a single valve's leakage is not acceptable. The bleed lets you:
  - depressurize the space between the valves
  - **prove** the first valve is holding, because nothing comes out of the opened bleed
- **Why:** A single valve fails silently. With DBB, an upstream leak drains through the open bleed instead of reaching the work. The bleed also shows whether isolation is holding before anyone breaks a flange.
- **Applies when** any of these hold:
  - the fluid is toxic, or flammable above its flash point
  - the fluid is above about 60 °C, or at high pressure (ASME Class 600 and higher is a common company trigger)
  - two systems that must never mix meet, such as a utility into process or a product into a different product (see UTL-02)
  - an analyzer or sample system ties into a hazardous line
  - an instrument is removed online in hazardous service
  - fuel gas sits ahead of a burner
- **Exceptions:**
  - Benign utilities, such as cooling water, plant air or low-pressure condensate, accept a single block.
  - Where DBB still is not enough, add a blind or a spool removal. ISO-02 and DBB complement each other.
- **Bleed destination:** The bleed goes to a safe place: a closed drain or flare for hazardous fluids. Never point it at a walkway.
- **Check:** review. UTL-02 enforces DBB at utility connections. Other DBB triggers depend on the task, so record the decision as a `basis`.
- **Policy:** `dbb_hazards`, `dbb_min_class`.
- **See:** API 6D (definitions of DBB and DIB valves), OSHA 29 CFR 1910.147.

### ISO-04 Block valve and blind at every battery limit
- **Rule:** Every line that crosses the unit battery limit gets a block valve and a spectacle blind at the limit, plus a drain or bleed between them where the line is hazardous.
- **Why:** The battery limit is where responsibility changes hands, and where the unit is cut off from the rest of the site for a turnaround. The blind gives positive isolation without draining the header.
- **Applies when:** A line starts or ends at `bl:`.
- **Exceptions:** Gravity drain lines, and vents to atmosphere.
- **Check:** auto.
- **See:** owner practice.

### ISO-05 Show the normal position of valves that matter
- **Rule:** Mark normally closed valves NC. Mark valves whose position is critical to safety CSO/CSC (car-sealed open or closed) or LO/LC (locked open or closed). Typical cases:
  - relief isolation (REL-02)
  - bypasses of safety valves (CV-04)
  - cross-connections between systems
  - drains on hazardous systems
- **Why:** Operators read the P&ID for the line-up. An unmarked valve is assumed open, and a wrong line-up is a leading cause of releases.
- **Applies when:** A valve's position is not obvious from its function.
- **Exceptions:** None.
- **Check:** review.
