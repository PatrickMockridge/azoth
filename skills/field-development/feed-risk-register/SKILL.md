# FEED risk register

Join the HAZOP worksheet, the open items and the design changes into one register with an
owner, a coverage and a headline gate. USE WHEN: a HAZOP has finished, a FEED package is
being assembled, or an open item must be carried into the economics.

This is a `hybrid` skill: it reads the HAZOP and calculation records and writes the register
the economics consumes.

## When to Use

Use this skill after the HAZOP and before the economics. It is the single place an open risk
is stated, owned and either covered or made blocking.

## Inputs

- The HAZOP worksheet: nodes, rows, risk, status, action and owner.
- The open items the study carries: materials, relief, line sizing, the basis.
- The design changes a HAZOP action produced, with their cost and schedule.
- The calculation records behind a cost or schedule impact.

## Outputs

- `risks/risk_register.toml`, one row per risk, with source, status, owner, consequence,
  affected metrics, probability, coverage, cost and schedule range, basis, gate and closure.
- A summary: totals, open, carried, closed and blocking.
- The validation findings: an open row with no disposition, a contingency without a cost
  basis, a closed row without evidence.

## How a calculation runs

The register is built, not typed:

```bash
python -m azoth.feed risk --worksheet hazop/worksheet.json \
  --open-items risks/open_items.toml --out risks/risk_register.toml
```

The builder seeds every high or medium open HAZOP row that has no authored item, with
`coverage = none` and `disposition_needed = true`. The study then authors coverage:
`estimate-band` if the class band covers it, `contingency` with a quantified range if a
stated allowance is added, or `none` only when the headline must be blocked.

## Python usage pattern

```python
from azoth.feed.risk import build, validate

register = build(worksheet, open_items)
assert not validate(register)
```

## The keycard

Not applicable. The register cites the calculations that price a risk.

## Validation checklist

- [ ] Every high open HAZOP row is in the register.
- [ ] Every open item the study declares is in the register.
- [ ] A row's cost range has a basis and a source kind (calc, vendor or judgment).
- [ ] Coverage is `estimate-band`, `contingency` or `none`; no row is blank.
- [ ] A contingency has a probability and a cost range.
- [ ] A closed row has closure evidence.
- [ ] A row that affects a headline and has no coverage gates the headline.
- [ ] The register revision matches the report and the package manifest.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| 59 blocking rows | Every HAZOP row was made a headline risk | Only a risk that moves a headline and has no coverage blocks |
| An open item not in the register | It lived only in the closeout prose | Add the row and its coverage |
| A contingency with no range | The cost was a feeling | Add a basis or leave it unquantified and conditional |
| A carried risk with no residual | Coverage was assumed | State the band or the contingency and what remains |
| A contradiction between the HAZOP and the closeout | Two records of one case | One row, one status; the other is superseded |

## Limitations

The register is not a LOPA, a QRA or a safety case. It records coverage and a cost basis; it
cannot prove a safeguard or a frequency.

## Related Azoth functionality

`azoth-relief-case-closure` and `azoth-materials-selection-screening` supply rows;
`azoth-risk-adjusted-economics` consumes the register; the package validator checks it.

## References

- ISO 31000, *Risk management — Guidelines*.
- NORSOK Z-013, *Risk and emergency preparedness assessment*.
- The HAZOP worksheet as the source of the nodes and rows.
