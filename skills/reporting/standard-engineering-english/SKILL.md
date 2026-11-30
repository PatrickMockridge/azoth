# Standard engineering english

Apply a concise controlled-language house style inspired by ASD-STE100 to final engineering documents and generated summaries. USE WHEN: the final reporting step produces procedures, equipment descriptions, technical requirements, warnings, cautions, checklists, method summaries, or other text that readers must interpret consistently, or when the user requests standard_engineering_english. Do not claim ASD-STE100 compliance.

This is an `advisory` skill: it produces no azoth number. It controls the language of a
document whose numbers already have an evidence row.

## When to Use

Use this skill for procedures, equipment descriptions, technical requirements, warnings,
cautions, notes, checklists and method summaries: text a reader must apply the same way
twice. Use [`azoth-prose-english`](../prose-english/SKILL.md) for interpretation and
discussion.

## Inputs

- The text to write or review.
- The reader's task and the action the text must produce.
- The hazard, consequence and required action for every warning or caution.
- The controlled vocabulary the document already uses.

## Outputs

- One instruction or one description per sentence, in the imperative or simple present.
- A condition before the action it governs.
- One term for one item, used without variation.
- Warnings and cautions that state the hazard, the consequence and the action.
- Notes that add information without changing an instruction.

## How a calculation runs

No azoth calculation runs. This is an advisory language method. It does not compute,
convert or round a number.

## Python usage pattern

None. The method produces controlled text, not a calculation.

## The keycard

Not applicable.

## Validation checklist

- [ ] Each sentence carries one instruction or one description.
- [ ] Instructions use the imperative; descriptions use the simple present.
- [ ] The condition comes before the action.
- [ ] A term is defined once and used unchanged; no synonym drift.
- [ ] No noun cluster longer than three words.
- [ ] A warning states the hazard, the consequence and the required action.
- [ ] "Shall", "should" and "may" are used with one meaning each, or replaced.
- [ ] The document does not claim ASD-STE100 compliance.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| "The valve should be closed by the operator" | Passive instruction | "The operator closes the valve." |
| The same part is a "vessel", a "drum" and a "separator" | Synonym drift | Choose the document's term and use it |
| A warning names the hazard but not the consequence | The draft stopped at the label | State what happens and what to do |
| A condition follows its action | The sentence was written in speech order | Put the condition first |
| "May" means both permission and possibility | One word, two jobs | Replace one of the meanings |
| The document claims ASD-STE100 compliance | The house style was mistaken for the standard | Say "inspired by" and do not certify |

## Limitations

This house style is inspired by ASD-STE100; it is not a compliance audit. It cannot make
an ambiguous procedure safe, and it does not replace a hazard review.

## Related Azoth functionality

[`azoth-prose-english`](../prose-english/SKILL.md) for interpretation and
[`azoth-final-report-writing-style`](../final-report-writing-style/SKILL.md) for document
assembly.

## References

- ASD-STE100, *Simplified Technical English*, specification.
- IEC 82079-1, *Preparation of information for use (instructions for use) of products*.
