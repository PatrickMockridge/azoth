# Relief case closure

Drive every relief case to a disposition — sized, not required, or carried open with a
device and its economics. USE WHEN: a FEED study has a relief and flare study, a governing
case has no orifice, or a report claims a complete train while a relief case is open.

This is a `hybrid` skill: it composes the ported relief-load, PSV, flare and depressurization
calculations and records the disposition.

## When to Use

Use this skill when the relief register is assembled and before the safety case and the
economics are written. A governing relief case with no device is not a note; it is an open
item.

## Inputs

- The relief case register: case, node, cause, protected item, phase, flow, conditions.
- The relief-load and PSV calculations, with their warnings.
- The flare and depressurization results, where they apply.
- The device route: PSV, rupture disc, knockout drum, vendor device or none.
- The cost and schedule of the device, or the basis for carrying it open.

## Outputs

- A disposition per case: `sized`, `not required` or `carried open`.
- For a sized case, the orifice/area, the device and its calculation record.
- For a carried case, the missing device, the route that would close it, its cost range and
  its effect on the headline.
- A risk register row for every open or carried case, with its coverage and gate.
- The statement in the safety case: the governing case, its state and its residual risk.

## How a calculation runs

The relief calculations are the ported ids:

```bash
python -m azoth.harness run process.blocked_outlet_relief --inputs-json '{...}'
python -m azoth.harness run process.psv_sizing --inputs-json '{...}'
python -m azoth.harness run process.fire_case_relief --inputs-json '{...}'
```

A two-phase case needs a two-phase method. The API 520 gas equation does not apply to a
two-phase stream; a returned isentropic exponent that is not physical is a finding, not an
input.

## Python usage pattern

None beyond saving the run records. The cases are the records; the register is the
disposition.

## The keycard

The keycard belongs to the property calculations that set the relief fluid.

## Validation checklist

- [ ] Every relief case has a disposition; none is blank.
- [ ] A sized case names its orifice, device and calculation record.
- [ ] A `not required` case states why and cites the guideword or calculation.
- [ ] A carried case names the missing device, the closing route and the cost basis.
- [ ] A two-phase case uses a two-phase method; the gas-only equation is refused.
- [ ] The governing case is identified and its state is stated in the safety case.
- [ ] Every open or carried case is in the risk register with `gates_headline` as applicable.
- [ ] The relief study revision matches the report and the drawing register.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| "V-302 carried open with no orifice" in the headline | The case was never dispositioned | Size it or register it with its device and cost |
| A gas orifice on a two-phase stream | The wrong method was applied | Use a two-phase method or carry the case open |
| A safety case that calls the train complete | The governing case was not read | State the case and its residual |
| A relief case with no cost | The consequence was assumed away | Quantify the device or carry it with a contingency |
| A carried case that does not block the headline | The gate was not set | Set `gates_headline` and its coverage |

## Limitations

This skill does not design a flare system, a knockout drum or a rupture disc; it records the
disposition and the route. It cannot close a case the study has not sized; it can only carry
it honestly.

## Related Azoth functionality

`azoth-relief-load-screening`, `azoth-psv-orifice-screening` and
`azoth-depressurization-screening` provide the calculations; `azoth-risk-adjusted-economics`
carries the open case into the cost.

## References

- API 520, *Sizing, Selection, and Installation of Pressure-Relieving Devices*.
- API 521, *Pressure-relieving and Depressuring Systems*.
- ISO 4126, *Safety devices for protection against excessive pressure*.
