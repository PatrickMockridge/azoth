# Heat exchangers (HX)

Shell-and-tube, plate, double-pipe and hairpin exchangers, air coolers, condensers and
reboilers. Their default trait is `two-fluids`; condensers add `heat-removal`, reboilers
`heat-input`, and a kettle reboiler also `liquid-inventory`. Tube rupture (TR-07) and thermal
relief (TR-08) are trait rules. These are the exchanger's own.

### HX-01 Each side states its fluid and design conditions
- **Rule:** The model says which fluid is on which side (`contents` for one side, `fluid` on the other side's nozzles), and the design pressure of both sides.
- **Why:** Tube rupture, thermal relief and material selection all depend on which fluid is where. A reviewer cannot check them from a symbol.
- **Applies when:** Every exchanger.
- **Exceptions:** None.
- **Check:** review. TR-07 checks that both design pressures are stated.
- **See:** TEMA.

### HX-02 A kettle reboiler controls its level on the overflow side
- **Rule:** A kettle reboiler holds a liquid level over its tube bundle, set by an internal weir. Product is drawn from the overflow side of the weir, and that level is the one controlled, by the bottoms product valve. The column sump then floats, overflowing by gravity into the kettle; record that as the SYS-01 basis on the column, and keep a level indication with alarms on the sump.
- **Why:** The weir keeps the bundle covered whatever the product rate. Controlling the column sump level instead leaves the overflow compartment uncontrolled: it can drain the bottoms pumps or back up over the weir.
- **Applies when:** Reboiler type `kettle` (the default).
- **Exceptions:** None.
- **Check:** review. SYS-01 checks that the kettle has a level loop.
- **See:** distillation design texts (Kister).

### HX-03 Large steam users drain condensate through a level-controlled pot
- **Rule:** A steam-heated exchanger with a large or variable duty drains its condensate through a condensate pot with level control, or through a pump-trap, rather than a single steam trap. Small duties use a trap station (STM-03).
- **Why:** At low duty the steam pressure in the exchanger falls below the condensate back-pressure, a trap cannot discharge, and condensate backs up into the bundle (stall, STM-05). A controlled pot keeps the bundle drained at every load.
- **Applies when:** Steam-heated exchangers. The duty that divides trap from pot is an owner decision; record the choice.
- **Exceptions:** None.
- **Check:** review.
- **See:** steam system design guides; STM-05.
- **Confidence:** Medium. The threshold differs between owners.

### HX-04 Condensers vent what does not condense
- **Rule:** A condenser, or the drum after it, has a vent for non-condensable gas, to flare or to a recovery system where the gas is hazardous.
- **Why:** Non-condensables collect on the condensing surface and blanket it. Duty falls and column pressure rises with no obvious cause.
- **Applies when:** Trait `heat-removal` on a condenser.
- **Exceptions:** A system shown to be free of inerts, such as a closed refrigeration loop; record it.
- **Check:** review.
- **See:** general practice.

### HX-05 Air coolers show fan control and status
- **Rule:** An air cooler shows its fan drivers, the means of controlling the duty (variable pitch, variable speed or louvres), and fan running status.
- **Why:** Air coolers lose a large part of their duty on a hot day and over-cool on a cold one. The duty control is part of the process control scheme.
- **Applies when:** Kind `air-cooler`.
- **Exceptions:** None.
- **Check:** review.
- **See:** API 661.
