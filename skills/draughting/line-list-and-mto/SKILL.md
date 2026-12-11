# Line list and material take-off

Derive the line list and the equipment/material take-off from the process model, and
reconcile them with the drawing. USE WHEN: a FEED package needs a line list, an MTO, or the
drawing's lines and tags must reconcile with the model that sized them.

This is an `advisory` skill: it assembles lists from values other artefacts produced. It
does not size a line or price a material.

## When to Use

Use this skill after the process and equipment calculations and after the first drawing:
the line list is the bridge between the model, the P&ID and the cost estimate.

## Inputs

- The flowsheet connections and their `line` numbers, and the drawing's pipes.
- The equipment sizing results and the unit operations' tags.
- The material take-off from the cost estimate (`process.process_cost_estimate` publishes <!-- azoth-id-ok: the cost id is the source of the MTO, not a number this skill computes -->
  one; the skill reads it) and the material factors.
- The pipe specification, if the study has one; otherwise its absence is an open item.

## Outputs

- A line list: line number, from/to, fluid, phase, design pressure and temperature, size,
  material, insulation and the calculation that set each value.
- An equipment list: tag, class, service, size, weight and the calculation that sized it.
- A reconciliation: every model line and tag is on the drawing, or its absence is an open
  item; every drawing line is in the model.
- The MTO rows carried into the cost estimate, with their source.

## How a calculation runs

No sizing calculation runs here. The lists are joins over the model and the results:

```bash
azoth pnid reconcile --input drawings/sheet.pnid.toml --flowsheet model/feed.toml --json
azoth harness run <cost-id> --inputs-json '{...}'
```

A line with no size is `size not selected`; a material with no class is `material not
selected`. Neither is blank, and neither is guessed.

## Python usage pattern

None beyond reading the JSON the calculation wrote. The package validator checks that every
line in the register is reconciled.

## The keycard

The keycard belongs to the property calculations that set fluid and material data; the line
list cites their records.

## Validation checklist

- [ ] Every line has a number, endpoints, fluid and phase.
- [ ] Every line's size and material either has a calculation or is marked not selected.
- [ ] Every equipment tag is in the model and on the drawing.
- [ ] The reconciliation is clean, or every difference is an open item.
- [ ] The MTO rows trace to the cost estimate and their material factors.
- [ ] A line with a two-phase service carries the phase warning from its calculation.
- [ ] The line list revision matches the drawing and the report.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A line list with no sizes | The sizes were not calculated | Mark them not selected and open the item |
| A material column filled with "CS" | The class was assumed | Cite the material selection or leave it open |
| The drawing and the line list disagree | Two sources were maintained | Reconcile through the model and fix one side |
| An MTO that does not sum to the cost | The cost estimate used a different basis | Cite the cost id and the basis beside the MTO |

## Limitations

This is a join and a reconciliation. It cannot size a line, select a material or price an
item; those are the calculations and the material-selection skill.

## Related Azoth functionality

`azoth-pfd-and-pid-authoring` produces the drawing; `azoth-drawing-check` checks it;
`azoth-capex-opex-screening` consumes the MTO; the package manifest lists the line list.

## References

- ISO 10628-2, *Graphical symbols for chemical process diagrams*.
- ASME B31.3, *Process Piping*.
- AACE International Recommended Practice 18R-97, *Cost Estimate Classification System*.
