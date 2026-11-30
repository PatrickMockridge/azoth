# Prose english

Write direct, concrete, intellectually honest prose for final engineering reports and generated summaries while avoiding canned AI formatting. USE WHEN: the final reporting step needs an executive summary, discussion, conclusion, decision rationale, root-cause narrative, or other interpretive prose, or when the user requests prose_english. Do not activate during analysis, ordinary chat, code generation, or working notes.

This is an `advisory` skill: it produces no azoth number. It writes and reviews
interpretive prose around numbers that already have an evidence row.

## When to Use

Use this skill for an executive summary, a discussion, a conclusion, a decision rationale,
a root-cause narrative, or any interpretive passage in a final document. Do not use it for
procedures, requirements, warnings or checklists: those use
[`azoth-standard-engineering-english`](../standard-engineering-english/SKILL.md).

## Inputs

- The evidence index and the decision the prose supports.
- The audience and what they must do after reading.
- The limits, assumptions and unverified results that must travel with the prose.
- The draft, when one exists.

## Outputs

- Direct prose that states the answer first and then its basis.
- Concrete nouns, active verbs and one idea per paragraph.
- Numbers with units and a source; no number without an evidence row.
- A limitation or uncertainty sentence wherever the evidence carries one.

## How a calculation runs

No azoth calculation runs. This is an advisory writing method. It arranges claims that
already exist; it does not compute, round or reconcile one.

## Python usage pattern

None. The method produces prose, not a calculation.

## The keycard

Not applicable.

## Validation checklist

- [ ] The first paragraph states the answer or the decision.
- [ ] Every number carries units and an evidence row.
- [ ] Every paragraph has one idea; the topic sentence is the first sentence.
- [ ] Nouns are concrete and verbs are active; nominalisations are unpacked.
- [ ] The same thing has the same name throughout.
- [ ] Confidence matches the evidence; "verified", "screening" and "unverified" are not
      interchangeable.
- [ ] No canned phrasing: "it is important to note", "in today's fast-paced", "delve",
      "leverage" as filler, "robust" without a measure, "as an AI".
- [ ] No diary: no account of how the draft was produced.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A paragraph opens with "It is important to note that" | Throat-clearing | Delete the phrase and start with the fact |
| The conclusion hedges every claim equally | The evidence has different strengths | State each claim at the strength its evidence supports |
| The same object has three names | Synonym cycling | Choose one term and use it everywhere |
| A number appears without a unit | The prose was written from memory | Copy the value and unit from the evidence row |
| "Robust" or "significant" has no measure | The adjective stands in for a test | Name the measure, the test or the interval |
| The section narrates the revision | The draft was written as a log | State the current position only |

## Limitations

Prose quality is a judgement, not a proof. This skill cannot verify a claim or repair a
missing evidence row; the reviewer and the evidence index do that.

## Related Azoth functionality

[`azoth-final-report-writing-style`](../final-report-writing-style/SKILL.md) for document
assembly and [`azoth-standard-engineering-english`](../standard-engineering-english/SKILL.md)
for controlled language. The reviewer verifies the claims the prose carries.

## References

- Orwell, G., "Politics and the English Language", 1946.
- Gopen, G. D. and Swan, J. A., "The Science of Scientific Writing", *American Scientist*,
  1990.
- Plain English Campaign, *How to write in plain English*.
