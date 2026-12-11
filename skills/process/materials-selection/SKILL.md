# Materials selection

Screen a process service against the material rules that govern it: hydrogen embrittlement,
sour service, low-temperature service and corrosion allowance. USE WHEN: a FEED study needs a
material class, a hydrogen or H2S service is present, or a report claims an NPV while the
materials are not selected.

This is an `advisory` skill: it applies rules and records an assessment; it does not produce
an allowable stress or a design value. A material not selected is an open item.

## When to Use

Use this skill before the line list and the cost estimate, and before any economics that
assumes a material. A hydrogen, H2S, CO2 or low-temperature service is the trigger.

## Inputs

- The service: fluid, hydrogen partial pressure, H2S partial pressure, CO2, temperature,
  pressure and any cycling.
- The candidate material classes and the standard editions in force.
- The line list and equipment list, with their design conditions.
- The material cost factors the cost estimate carries.

## Outputs

- A material selection table: service, line or equipment, material class, hardness limit,
  design factor or derating, basis and status.
- The flags: hydrogen service (ASME B31.12), sour service (ISO 15156), low-temperature
  impact test, corrosion allowance.
- Open items: a service with no selected class, a class needing a vendor qualification, a
  hardness limit with no test.
- Register rows for the open items, with their effect on CAPEX and schedule.

## How a calculation runs

No azoth calculation runs; the rules are the calculation's basis. Cite the clause:

- **Hydrogen service**: ASME B31.12 material and hardness rules; the design factor and the
  material group follow the hydrogen partial pressure and the steel.
- **Sour service**: ISO 15156/NACE MR0175 regions and the material limits; no H2S means the
  standard is not triggered, and that is stated, not assumed.
- **Low temperature**: the impact-test requirement at the minimum design metal temperature.
- **Corrosion**: the corrosion allowance and the material factor from the cost basis.

## Python usage pattern

None. The assessment is a rule application with cited clauses; the material factor is read
from the cost calculation.

## The keycard

Not applicable. The keycard holds property data, not material selection.

## Validation checklist

- [ ] The service is stated: H2, H2S, CO2, temperature and pressure.
- [ ] The applicable standard and edition are named for each mechanism.
- [ ] A material class is selected for every wetted line and item, or the gap is open.
- [ ] The hardness limit and the test requirement are stated where the standard sets them.
- [ ] No H2S means ISO 15156 is stated as not triggered, not silently skipped.
- [ ] A CO2 or dense-phase service has its corrosion and materials basis.
- [ ] The cost effect is in the register, with a basis.
- [ ] A rule assessment is labelled as an assessment, not a design calculation.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| "Materials assessed" in the assumptions | No class was selected | Select a class or open the item |
| Hydrogen service with carbon steel and no hardness limit | B31.12 was not applied | Apply the material and hardness rules |
| ISO 15156 applied where there is no H2S | The trigger was assumed | State that the standard is not triggered |
| A material factor used as the selection basis | The cost factor is not a material rule | Select by the standard, price with the factor |
| A positive NPV with no material class | The economics assumed a material | Add the register row and block or carry it |

## Limitations

This is a screening assessment, not a qualified material selection or a fitness-for-service
study. It cannot substitute for a vendor qualification, a hardness test or a corrosion study.

## Related Azoth functionality

`azoth-line-list-and-mto` carries the class into the list; `azoth-risk-adjusted-economics`
carries the open item into the cost. The material factor is in the cost calculation.

## References

- ASME B31.12, *Hydrogen Piping and Pipelines*.
- ISO 15156 / NACE MR0175, *Materials for use in H2S-containing environments*.
- ASME B31.3, *Process Piping*, Chapter III.
- API 941, *Steels for Hydrogen Service at Elevated Temperatures and Pressures*.
