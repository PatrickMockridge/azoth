# Risk-adjusted economics

Carry the open risks into the economics and make the headline conditional when a gating risk
has no coverage. USE WHEN: a FEED economics is assembled, a HAZOP or open item has a cost
impact, or a report states an NPV while materials, relief or line sizing are still open.

This is a `hybrid` skill: it consumes the risk register, the cost calculations and the
banded economics.

## When to Use

Use this skill between the risk register and the economic headline. It is the rule that
stops a positive NPV being stated beside an unclosed safety or design risk.

## Inputs

- The risk register: every high open HAZOP row, and every open item for materials, relief,
  line sizing and the basis.
- Each row's coverage: `estimate-band`, `contingency` or `none`.
- Each row's cost and schedule range, with its basis and source kind.
- The banded economics: CAPEX, OPEX, levelised and NPV with low and high.
- The decision the economics supports.

## Outputs

- The contingency: quantified, with its low and high, added once.
- The carried list: risks covered by the estimate band or a contingency, with their residual.
- The blocking list: risks with coverage `none` that affect a headline.
- A headline gate: `clear` or `blocked`.
- A conditional statement in the report when the gate is blocked.

## How a calculation runs

No new calculation. The register supplies coverage and ranges; the economics tool applies
them:

```bash
python -m azoth.feed risk --worksheet hazop/worksheet.json \
  --open-items risks/open_items.toml --out risks/risk_register.toml
python -m azoth.feed economics --basis economics/basis.toml \
  --risks risks/risk_register.toml --out economics/economics.toml
```

A contingency is probability times the midpoint of its cost range; its low and high are
probability times the range ends. An estimate-band risk adds zero: the AACE band already
contains it.

## Python usage pattern

```python
result = compute(basis, risks)
if result["headline_gate"]["status"] != "clear":
    ...  # the report must state the condition, not the number alone
```

## The keycard

The keycard belongs to the cost calculations the economics cites.

## Validation checklist

- [ ] Every high open HAZOP row is in the register.
- [ ] Every materials, relief and line-sizing open item is in the register.
- [ ] Each row has a coverage and, for a contingency, a cost range with a basis.
- [ ] A risk with coverage `none` that affects a headline blocks the gate.
- [ ] The contingency is added once and is not a repeat of the class band.
- [ ] The report states the blocking ids and the condition.
- [ ] No unqualified positive NPV is stated while the gate is blocked.
- [ ] The register revision matches the report.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| "NPV is positive, but materials are open" | The risk register was not read | Block the headline or close the material item |
| A contingency line that sums everything | Coverage was not distinguished | Estimate-band risks add zero |
| A risk with a USD figure and no basis | The cost was invented | Require a calculation, vendor or stated judgment basis |
| The register has 59 blocking rows | Every HAZOP row was made a headline risk | Only a risk that moves a headline and has no coverage blocks |
| An open safety case with a positive economics | The gate was bypassed | The gate is the answer; state the condition |

## Limitations

It cannot price a risk the study did not quantify, and it cannot substitute for a LOPA or a
QRA. It does not add a probability distribution; the contingency is a stated allowance, not
a confidence interval.

## Related Azoth functionality

`azoth-feed-risk-register` builds the register; `azoth-economic-uncertainty` bands the
economics; `azoth-relief-case-closure` and `azoth-materials-selection-screening` supply the
rows.

## References

- ISO 31000, *Risk management — Guidelines*.
- AACE International Recommended Practice 18R-97, *Cost Estimate Classification System*.
