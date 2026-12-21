# Utility connections (UTL)

Utility headers serve the whole site. Common ones are nitrogen, steam, plant air, instrument air, water and process water.

When a utility connects to a process, the danger is **backflow**: process fluid running back into the header. It happens whenever the process pressure rises above the utility pressure. Some ways it happens:
- the header is shut down
- a utility compressor trips
- the process is pressurized

Once process fluid is in the header, it reaches every other user on it. Examples are hydrocarbon in a nitrogen hose, or acid in a safety shower supply. The defences, in increasing strength, are:
- a check valve
- double block and bleed
- a blind, or a removable spool and a hose

### UTL-01 Permanent utility connections have a check valve and a block valve
- **Rule:** A hard-piped utility line into a process line or process equipment has a block valve and a check valve.
  - The check valve sits nearest the process.
  - The block valve sits at the header end.
- **Why:** The block valve isolates the connection. The check valve is the first barrier against backflow when the process pressure rises above the utility pressure.
- **Applies when:** A line starts at `utility:` and ends on process equipment or a process line.
- **Exceptions:** Instrument air connected to instruments only.
- **Check:** auto.

### UTL-02 Double block and bleed, or a blind, where backflow would be hazardous
- **Rule:** When the process side is hazardous, or the process can be at a higher pressure than the utility, a check valve is not enough. Check valves leak, especially check valves that rarely operate. Add one of these:
  - a second block valve with a bleed between the two (DBB, ISO-03)
  - a spectacle blind or removable spool, used when the connection is only needed occasionally

  The process side is hazardous when its fluid is in the profile's `dbb_hazards`, or when its class is at or above `dbb_min_class`.
- **Why:** If one check valve fails, the whole utility network is contaminated. With DBB, a leak is visible at the bleed and drains away before it reaches the header.
- **Applies when:** UTL-01 applies, and the process side is hazardous.
- **Exceptions:** None.
- **Check:** auto.
- **Policy:** `dbb_hazards`, `dbb_min_class`.

### UTL-03 Intermittent utilities use hose connections, not hard piping
- **Rule:**
  - Use a utility station or a hose connection where a utility is needed only occasionally, such as purge, steam-out or wash-down. The connection is a valve, a capped hose connector and, where required, a check valve.
  - Do not hard-pipe a utility that is used only now and then.
- **Why:** A hard-piped connection is always available to fail. A hose that is disconnected between uses is a positive break.
- **Check:** review.
