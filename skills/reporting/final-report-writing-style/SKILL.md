# Final report writing style

Assemble and review a final engineering report, summary or decision record, selecting prose_english or standard_engineering_english for each part. USE WHEN: a report, summary, decision record or engineering package is being drafted or reviewed, or the user explicitly requests either writing style for a generated document. Do not activate during analysis, working notes, ordinary chat, code generation, or source extraction.

This is an `advisory` skill: it produces no azoth number. It assembles and reviews a
document whose numbers come from the calculations that produced them and their provenance
blocks.

## When to Use

Use this skill when the reporting step is ready to compose or review final narrative
content, when a first draft must be checked against its evidence, or when the user requests
`prose_english` or `standard_engineering_english` for a generated document. Use it for the
whole document, not for analysis notes or working drafts.

## Inputs

- The question the report answers and the decision it supports.
- The evidence index: one row per claim, with the calculation or source, value, units and
  the artefact that holds it.
- The limits, assumptions, warnings, unverified results and any dispensation the case
  carries.
- The audience, the document type and any house template.
- The draft, when one exists.

## Outputs

- A document with the answer first: question, answer, evidence, limits, decision record.
- A declared prose style for each part: `prose_english` for interpretation, controlled
  language for procedures, requirements, warnings and checklists.
- Tables with a header, units and a source; figures with a caption that states what they
  show and their units.
- A review record: the expert findings received, which were applied, and which were
  rejected with a reason.

## How a calculation runs

No azoth calculation runs. This is an advisory method for assembling and reviewing prose.
Every number in the report is copied from a calculation result or a cited source together
with its units and provenance; the method never derives one.

## Python usage pattern

None. The deliverable is a document. A table may be rendered from an existing result with
`DataFrame.to_markdown`, but the report method performs no calculation and creates no
number of its own.

## The keycard

Not applicable. The keycard and its provenance belong to the calculations the report cites,
not to the report itself.

## Validation checklist

- [ ] The executive summary answers the question in its first paragraph.
- [ ] Every number has an evidence row: value, units, source or calculation, provenance.
- [ ] Every limit, assumption, warning, unverified result and dispensation is carried into
      the report; none is dropped between the evidence and the prose.
- [ ] One prose style is used for each part; the styles are declared, not mixed silently.
- [ ] Every table has a header, units and a source.
- [ ] Every figure has a caption that states what it shows, its units and its source.
- [ ] The title, date, revision, author, `prepared_by` and `checked_by` blocks are present
      and consistent.
- [ ] The review record lists the expert findings applied and the findings rejected with a
      reason.
- [ ] The report carries no diary: no revision narrative, no working notes, no "I".
- [ ] Every headline number names its final artefact and revision; a superseded value is a
      defect even when it was traceable when written.
- [ ] The report carries a Risk and assurance table: the scope-risk scores, the band, the
      planner assistant's stages, verdicts and every blocking finding's disposition.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| The answer appears on page four | The draft follows the order of the work, not the order of the decision | Move the answer and its basis to the executive summary |
| A number in the prose has no row in the evidence index | The number was typed, rounded or remembered | Trace it to an evidence row or remove it |
| The limitations section is shorter than the results | The draft was written from the conclusion backwards | Carry every limit the evidence states |
| Two prose styles in one section | The draft mixed interpretation and procedure | Declare the style per part and rewrite the other part |
| A figure caption repeats the title | The caption says what the section is, not what the figure shows | State the quantity, units, source and comparison |
| A rejected finding is silently dropped | The author disagreed without recording it | Record the finding and the reason in the review record |

## Limitations

This is an editorial method. It cannot verify a calculation, a unit conversion or a
provenance claim; the reviewer does that. It cannot make a weak evidence base into a
strong one, and it does not replace a second signature.

## Related Azoth functionality

[`azoth-prose-english`](../prose-english/SKILL.md) for interpretive prose and
[`azoth-standard-engineering-english`](../standard-engineering-english/SKILL.md) for
controlled language. The reviewer verifies claims independently; this skill assembles the
document around claims that already passed.

## References

- Plain English Campaign, *How to write in plain English*.
- Gopen, G. D. and Swan, J. A., "The Science of Scientific Writing", *American Scientist*,
  1990.
- ASD-STE100, *Simplified Technical English*, specification (definition only).
- IEC 82079-1, *Preparation of information for use (instructions for use) of products*.
