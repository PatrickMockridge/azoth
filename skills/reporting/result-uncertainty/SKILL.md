# Result uncertainty

Present every conceptual- and FEED-stage result with the range and basis it actually has.
USE WHEN: a report, table or decision record states a headline number at concept, study,
screening or FEED stage, especially a cost, NPV, levelised cost or equipment duty.

This is a `hybrid` skill: it consumes azoth cost and calculation results and the study's
sensitivity. The AACE band is the one `azoth-process`'s cost basis carries.

## When to Use

Use this skill when a number is about to become a headline. At FEED, a point value for a
capacity, cost or price is a statement the study cannot support; the range is the result.

## Inputs

- The result and its verification rung.
- The class of the estimate, where the number is a cost.
- The sensitivity the study ran: one-at-a-time, a scenario band, or a stated vendor range.
- The inputs that move the result and their plausible ranges.
- The decision the number is used for.

## Outputs

- A headline table: quantity, central value, low, high, unit, basis, artefact.
- A sensitivity table or tornado for the inputs that move it.
- A statement of what is not known and what would narrow it.
- A conditional statement where an open risk or an unquantified input blocks the headline.

## How a calculation runs

No new calculation runs. The range comes from one of three sources, named beside the number:

- a **cost estimate class**, whose fractions the cost basis carries (AACE class 4 is
  -30 %/+50 %), applied to the estimate and propagated by rerunning the economics;
- a **model or screening band**, stated by the calculation or its spec;
- a **sensitivity**, where the study reran the calculation at the low and high inputs.

One-at-a-time sensitivity on the inputs that move the result is the minimum. A Monte Carlo
is not required and no probability distribution is claimed.

## Python usage pattern

```python
from azoth.feed.economics import compute

result = compute(basis, risks)
print(result["capex"]["low"], result["capex"]["high"], result["headline_gate"])
```

The economics tool applies the class band and the coherent corners; this skill is the
reporting rule around it.

## The keycard

The keycard belongs to the calculations that produced the central value; the range does not
override it.

## Validation checklist

- [ ] Every conceptual or FEED headline has a low, a high and a basis.
- [ ] The basis is named: AACE class, model band or sensitivity.
- [ ] The class band is applied to the cost estimate and propagated by rerunning, never
      scaled onto the result directly.
- [ ] The low and high are coherent corners, not independent extremes added together.
- [ ] The sensitivity names the inputs and the range over which each was moved.
- [ ] An open risk that affects the headline leaves the number conditional.
- [ ] The table carries units and the artefact that holds the values.
- [ ] A screening rung is labelled; a point value is not presented as design.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| "CAPEX 384.8 MUSD, ±30 %" | The band was narrated, not computed | Rerun at the edges and show the three values |
| An NPV range made by adding CAPEX, price and production extremes | Independent extremes were combined | Use coherent low and high corners |
| A point duty with a footnote | The sensitivity was never run | Run the case at the low and high inputs |
| A Monte Carlo P10/P50/P90 with no basis | A distribution was assumed | State the band you actually have |
| A cost band applied to NPV | The class applies to the estimate | Band the estimate, then rerun the NPV |

## Limitations

A range is not a probability. A class band is an estimate accuracy, not a confidence
interval. A range cannot rescue an input the study never sourced; it can only show the
decision is open.

## Related Azoth functionality

`azoth-economic-uncertainty` produces the banded economics; `azoth-risk-adjusted-economics`
adds the open-risk gate; `azoth-final-report-writing-style` carries the table into the
report.

## References

- AACE International Recommended Practice 18R-97, *Cost Estimate Classification System*.
- ISO/IEC Guide 98-3, *Uncertainty of measurement* (definition only).
