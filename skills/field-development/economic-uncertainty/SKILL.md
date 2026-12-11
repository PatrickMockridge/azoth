# Economic uncertainty

Band CAPEX, OPEX, levelised cost and NPV with the AACE class estimate and the study's
sensitivities, and carry the open-risk gate. USE WHEN: a FEED or concept study states an
economic result, a class-4 estimate is quoted, or a decision needs a range rather than a
point.

This is a `hybrid` skill: it consumes the ported cost and economics calculations and the
delivery tool's band arithmetic.

## When to Use

Use this skill after the cost estimate and the production basis are fixed and before the
economic headline is written. It is the economics counterpart of `result-uncertainty`.

## Inputs

- The central CAPEX and OPEX, with the calculation or estimate that produced them.
- The estimate class (AACE 1–5) and its method.
- The annual production and its stated band.
- The discount rate, project life and any price and price band.
- The risk register, with each row's coverage and cost range.

## Outputs

- `economics/economics.toml`: each metric with central, low, high, unit and basis.
- The class-accuracy block, naming the fractions and that they are not a confidence interval.
- The risk block: quantified contingency, its low/high, and the carried and blocking rows.
- The headline gate: `clear` or `blocked`, with the blocking ids.
- A levelised cost with coherent low and high corners.

## How a calculation runs

The central cost comes from the ported cost ids; the band comes from the class table; the
economics is rerun at the edges:

```bash
python -m azoth.feed economics --basis economics/basis.toml \
  --risks risks/risk_register.toml --out economics/economics.toml
```

The tool applies the class fractions to the capital estimate, the stated OPEX band to OPEX
and the production band to throughput, then forms the coherent corners. It does not apply
the class fraction to the result directly.

## Python usage pattern

```python
from azoth.feed.economics import compute

result = compute(basis, risks)
assert result["headline_gate"]["status"] == "clear"
```

## The keycard

The keycard belongs to the cost and production calculations. The economics tool reads their
results; it does not re-price them.

## Validation checklist

- [ ] CAPEX, OPEX, levelised and NPV each carry central, low, high and unit.
- [ ] The class is stated and its fraction is the ported one.
- [ ] The band is labeled an estimate accuracy, not a probability.
- [ ] OPEX has its own stated band, not the CAPEX class.
- [ ] The low and high levelised values use coherent corners.
- [ ] The contingency is added once; an estimate-band risk adds zero.
- [ ] A risk with coverage `none` that affects a headline blocks the gate.
- [ ] Every number in the report traces to this artefact.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A point NPV at class 4 | The band was not run | Rerun at the low and high edges |
| OPEX banded with the CAPEX class | The classes were conflated | State an OPEX band separately |
| A contingency that repeats the estimate band | Coverage was not distinguished | Mark `estimate-band`, `contingency` or `none` |
| An NPV range from independent extremes | Corners were mixed | Use the coherent corners |
| A positive NPV with a blocked gate | The gate was not read | Make the statement conditional or close the risk |

## Limitations

This is not a probabilistic valuation and not a bankable economic model. It does not add a
tax model, a production profile, an escalation curve or a financing structure; those need
the richer cash-flow engine, which is a separate port. It does not price a risk the register
did not quantify.

## Related Azoth functionality

`azoth-capex-opex-screening` produces the central cost; `azoth-asset-value-npv-screening`
and `azoth-economy-basis-screening` set the basis; `azoth-risk-adjusted-economics` owns the
gate; `azoth-result-uncertainty` is the reporting rule.

## References

- AACE International Recommended Practice 18R-97, *Cost Estimate Classification System*.
- Turton et al., *Analysis, Synthesis and Design of Chemical Processes*.
