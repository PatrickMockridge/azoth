# Pumps (PMP)

A centrifugal pump fails in a few known ways:
- It runs backward when flow reverses through it.
- It cavitates when suction pressure is too low.
- It overheats at too little flow.
- It is ruined by debris left in the pipe at startup.

A positive displacement (PD) pump adds one more: it keeps raising pressure against a closed valve until something breaks. The pump arrangement on a P&ID is the defence against each of these.

### PMP-01 Suction block valve on every pump
- **Rule:** Each pump, including each of a spared A/B pair, has its own block valve on the suction line.
- **Why:** You cannot take a pump out for maintenance while its suction is open to a vessel that is full of liquid and still running.
- **Valve choice:** Full-bore gate or ball valves on small and medium lines. A butterfly is acceptable on large clean-liquid suction lines (VLV-04, VLV-09).
- **Applies when:** The equipment is a pump.
- **Exceptions:** A pump drawing from a dedicated tank that is always drained with it, recorded as a basis.
- **Check:** auto.
- **See:** API 610, API 686.

### PMP-02 Discharge check valve, then block valve
- **Rule:** On the discharge side, the check valve comes first, nearest the pump, and the block valve comes after it.
- **Why:**
  - The check valve stops reverse flow from the header or the running spare. Reverse flow spins the idle pump backward and can drain the system.
  - Putting the check valve inside the block valve lets you isolate and service the check valve itself without shutting down the header.
- **Applies when:** The equipment is a pump.
- **Exceptions:**
  - A single pump with no other pressure source on its discharge and no static head to drain back. Record this as a basis.
  - Metering pumps with an integral check. Record this as a basis.
- **Check:** auto.

### PMP-03 Suction strainer
- **Rule:**
  - **Centrifugal pumps:** a temporary cone strainer in the suction, between the block valve and the pump, used during commissioning.
  - **PD pumps:** a permanent Y-type or basket strainer.
- **Why:**
  - New piping is full of weld slag and debris, and the first run through a centrifugal impeller destroys the impeller and the seals.
  - PD pumps have close running clearances and are damaged by solids at any time, not only at startup.
- **Applies when:** The equipment is a pump.
- **Exceptions:** Slurry services; recorded as a basis.
- **Check:** auto.

### PMP-04 Relief on every PD pump discharge
- **Rule:** A positive displacement pump has a relief valve on its discharge, upstream of the first block valve. It discharges back to the suction source, not to the pump suction line. An integral relief valve, if the pump has one, is recorded as a basis.
- **Why:** A PD pump moves a fixed volume per stroke whatever the pressure. Against a closed valve, the pressure rises until the pump, its driver or the piping fails. Returning to the source instead of the suction line keeps the recirculating liquid from heating up in a closed loop.
- **Applies when:** The equipment is a PD pump.
- **Exceptions:** None.
- **Check:** auto.
- **See:** API 674, API 675, API 676.

### PMP-05 Minimum-flow protection where the pump can run below its minimum flow
- **Rule:** When the process can throttle a centrifugal pump below its minimum continuous stable flow, provide a minimum-flow recycle to the suction source. Three ways to do it:
  - a continuous bypass through a restriction orifice
  - an automatic recirculation (ARC) valve
  - a flow-controlled recycle (FIC and FV)
- **Why:** At low flow, the pump's energy turns into heat in the casing. The liquid flashes, the pump recirculates internally, and the bearings and seals fail.
- **Applies when:** The pump has `min_flow_risk: true`, meaning its discharge has a control valve or can be closed in while running.
- **Exceptions:** None.
- **Check:** auto.

### PMP-06 Eccentric reducer flat-on-top at the pump suction
- **Rule:** When the suction line is bigger than the pump nozzle, use an **eccentric** reducer, installed flat side up.
- **Why:** A concentric reducer leaves a high pocket at the top of the larger pipe. Vapor collects there and is drawn into the eye of the impeller as a slug, which causes cavitation and vapor lock.
- **Applies when:** The pump's suction line contains a reducer.
- **Exceptions:** None.
- **Check:** auto.

### PMP-07 Discharge pressure gauge between the pump and the check valve
- **Rule:** Put a pressure indicator (a PI or PG with its root valve) on the discharge, between the pump nozzle and the check valve.
- **Why:** This is the only reading that tells an operator whether the pump is actually making head:
  - a dead-headed pump
  - a pump running backward
  - a pump that has lost its prime
  
  Downstream of the check valve, the header pressure from other pumps hides it.
- **Applies when:** The equipment is a pump.
- **Exceptions:** None.
- **Check:** auto.
