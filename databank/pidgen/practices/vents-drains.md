# Vents and drains (VD)

Every system must be:
- filled, which needs a way to let the air out
- emptied, which needs a way to let the liquid out
- tested, which needs both for the hydrotest
- made safe before it is opened, which means depressurized, drained and purged

Vents and drains are how that happens. They are also small openings in the system that someone can leave open, so on hazardous service each needs a second barrier.

### VD-01 Every vessel-type item has a vent and a drain
- **Rule:**
  - Every vessel, column, reactor, drum, tank and exchanger shell has a vent nozzle at its highest point and a drain nozzle at its lowest point, each fitted with a valve.
  - The drain goes to the closed drain system where the service is hazardous (VD-04).
  - A nozzle may carry both a vent and a drain only when it is the vessel's single top and bottom connection.
- **Why:** You cannot hydrotest, drain, steam out or purge a vessel that has no top and bottom openings. Doing it through a process nozzle means breaking a process line.
- **Applies when:** The equipment is a vessel, column, reactor, drum, tank or exchanger.
- **Exceptions:** Equipment that vents and drains through a connected line that cannot be isolated from it; record this as a basis.
- **Check:** auto.

### VD-02 High-point vents and low-point drains on lines
- **Rule:** Lines get a vent at each high point and a drain at each low point. The common practice is a general note, "HPV and LPD per piping spec", plus explicit vents and drains where the location matters, such as around control valves, pumps and long pockets.
- **Why:** Hydrotest needs the air out. Maintenance needs the liquid out.
- **Check:** review. Line elevations are not in the model.

### VD-03 A second barrier on vents and drains in hazardous service
- **Rule:** In flammable, toxic or corrosive service, each vent or drain valve is closed off with a plug, cap or blind flange, or it is piped to a closed system. Never leave it as an open valve.
- **Why:**
  - The valve is one barrier, and it gets knocked open, vibrates loose or passes when it fails.
  - The plug turns an operating error into a non-event.
  - Opening it is also a deliberate step that makes the operator check the line-up.
- **Applies when:** A valve with role `vent` or `drain` is in hazardous service.
- **Exceptions:** None.
- **Check:** auto.
- **See:** ASME B31.3 (good practice; owner specifications usually require it).

### VD-04 Drains go to the right drain system
- **Rule:**
  - **Hydrocarbon, toxic and corrosive liquids:** drain to a closed drain system, such as a drain drum or sump, never to an open sewer.
  - **Water, cooling water and condensate:** may drain to an open hub or funnel, which is drawn on the P&ID.
- **Why:** Open drains release vapours into the area where people work, and can carry flammables into the sewer, where they can ignite.
- **Check:** review.
