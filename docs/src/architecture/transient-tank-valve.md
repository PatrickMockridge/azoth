# Transient tank and valve: the behaviour to port

This is the behaviour table for the first transient process chunk: a gas tank with a wall,
discharging through a control valve. It is read from NeqSim at the port pin
`d9957c3fe5cad6a209326be03cb62c761425e4e7`; no kernel is written from it until a capture at
that pin fills the open rows below.

## Tank — `Tank.runTransient`

| Row | Behaviour | Source |
|---|---|---|
| Carried state | Total moles by component, internal energy and wall temperature. Temperature and pressure are re-derived, not carried. | `Tank.runTransient` |
| Volume | The volume passed to the flash is the fluid's own volume **before** the step, not the design volume. A gas-only tank therefore holds that volume fixed. | `volume1 = thermoSystem.getVolume()` |
| Streams read | The inlet mixer's outlet stream, the gas outlet and the liquid outlet are refreshed to third order before their enthalpies and moles are read. | `init(3)` block |
| Enthalpy change | Inlet total enthalpy less both outlets' total enthalpies. This is a rate because the streams carry the step's flow. | `deltaEnergy` |
| Wall exchange | `heatTransferNumber * steelWallArea * (Tw − T) * dt`. Zero mass disables the exchange. | `wallHeatTransfer` |
| Wall update | `Tw -= wallHeatTransfer / (steelCp * steelWallMass)`. The fluid receives the heat the wall loses. | next line |
| Energy update | `U += dt * deltaEnergy + wallHeatTransfer`. | `newEnergy` |
| Mole update | Each component gains `dt * (inlet moles − gas outlet moles − liquid outlet moles)`. | component loop |
| Flash | `VUflash(volume1, newEnergy)`, cold start for cubic fluids and warm start only where the model allows it. | `VUflash` call |
| Outlets after flash | Outlet compositions are copied from the gas and oil phases; both outlets and the inlet mixer are set to the new temperature and pressure, then the streams are rerun. | `setOutComposition`, `setTempPres` |
| Steady bypass | If steady-state calculation is selected, the step is `run` and the clock advances; it is not a transient update. | first branch |
| Liquid level | The level is oil volume over total liquid-plus-gas vessel volume; with no oil it is `1e-10`. | after the flash |

## Valve — the gas branch of `ThrottlingValve.runTransient`

| Row | Behaviour | Source |
|---|---|---|
| Inlet refresh | The inlet fluid is initialised for properties, its enthalpy is held, and it is cloned for the valve's own state. | start of body |
| Pressure | The outlet pressure is the downstream stream's. A negative drop is refused unless the valve accepts it; with a non-negative drop the valve state is set to downstream pressure. | `deltaP`, pressure block |
| Flow coefficient | `Kv` is taken through the configured characterization at the opening and reduced by the fouling fraction. This chunk carries the already-adjusted `Kv`; characterization is not part of it. | `adjustKv` |
| Gas test | A valve is a gas valve when a gas phase exists and occupies more than half the volume. This chunk admits one gas phase only. | `setGasValve` branch |
| Gas flow | Default `ControlValveSizing`: `N9 = 24.6`, `xT = 0.137`, `allowChoked = false`. `x = (P1 − P2) / P1`, `Fγ = γ / 1.40`, `Y = max(1 − x / (3 Fγ xT), 2/3)`, standard flow in m³/h from `Kv·N9·P1·Y / sqrt(M·T·Z/x)`, then converted to actual flow at `P1, T, Z`. Molar flow is actual flow times inlet density over molar mass. | `ControlValveSizing.calculateMolarFlow` |
| Choked branch | Present in the class and reachable only when the valve setting allows choking. Not this chunk. | same |
| Zero flow | A non-positive pressure drop or zero adjusted `Kv` publishes zero flow; a low-flow inlet is handled before the flow formula. | `runTransient` guards |
| Isenthalpic outlet | The valve clones the inlet, sets the outlet pressure and runs an `H` flash at the retained inlet enthalpy. | clone and `PHflash` path |

## Order — `ProcessSystem.runTransient`

| Row | Behaviour | Source |
|---|---|---|
| Unit order | Units run once in the order they were added. There is no upstream-topological sort. In a list of tank then valve, the tank consumes the flow the valve last published, then the valve evaluates the new tank state for the following step. | equipment loop in `runTransientInternal` |
| Clock | The clock advances before equipment runs, by one `dt`. Events and field inputs are read before units. | `increaseTime` and following block |
| Time step | A non-finite or non-positive `dt` is refused before any state changes. | `validateTransientTimestep` |
| Second pass | A semi-implicit setting runs the equipment loop a second time in the same step. The default does not. | `SEMI_IMPLICIT` branch |

## Rows still open

These need a capture at the pin rather than another reading of the source:

- the exact initial stream state NeqSim gives a tank and valve before the first transient
  step, after a steady run and after a direct transient setup;
- the default valve characterization at an opening, which sits outside the sizing formula;
- the sign and point at which the outlet stream's flow is published, so the first tank step
  reads a known quantity;
- the near-empty and zero-flow guards' actual threshold values;
- the `PHflash` retry path's temperature and multiphase flags when the first solve fails.

## What the first capture settled

`validation/neqsim/captures/process_tank_valve_transient.tsv`, taken at the pin with a pure
methane tank at 50 bar and 300 K, a `Kv` of 0.01 and a 5 s step, settles the valve gas
formula. With the inlet density read from NeqSim's Peneloux-corrected molar volume
(`35.2554 kg/m3`), the formula gives `0.150971462 mol/s` against the capture's
`0.150971472 mol/s`. The compressibility and molar mass agree directly, and the gamma
difference (`1.25035` in NeqSim, the isentropic exponent, against the `cp/cv` value) does
not change the flow because the expansion factor sits on its `2/3` floor here.

It also leaves the tank volume row open, and that is why no kernel has been written:

- the tank starts with `33340.4764672 mol`, yet the volume its transient step passes to
  `VUflash` is `1.5e6 m3`, so the carried moles, the fluid state and the volume the flash
  is given are not mutually consistent;
- the pressure nevertheless moves by only `0.00148 bar` in the first step, while a
  fixed-volume flash at the fluid's own molar volume moves it by `0.76 bar`;
- configuring a separator diameter and length before the steady initialization changes
  neither the moles nor the volume passed to the flash, although the `Tank` Javadoc says
  they define its fixed volume.

This was reported as [NeqSim #6293](https://github.com/equinor/neqsim/issues/6293) and
fixed by [NeqSim #6295](https://github.com/equinor/neqsim/pull/6295): the transient now
uses the configured cylinder volume for the initial inventory and every VU flash, and
removes the console diagnostics. At the fixed state the same cylinder gives
`15.707963 m3`, starts at `34914.06531 mol` and ends at `34913.31045 mol` and
`49.998551 bara` after 5 s. The port in `azoth-process` follows that corrected state:
it sizes the inventory from the EOS molar volume at the cylinder volume and holds the
cylinder volume fixed through the discharge.

*Enforcement: check — `crates/azoth-process/src/transient.rs` is held by the test to the cylinder volume, initial inventory and first-step pressure to the fixed NeqSim capture, and a flash that leaves one gas phase is refused.*
