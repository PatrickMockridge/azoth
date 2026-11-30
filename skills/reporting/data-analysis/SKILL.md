# Data analysis

Build and review the data handling behind a table, dataframe, statistic or notebook: the source contract, joins, aggregation, uncertainty and reproducibility. USE WHEN: a deliverable contains a data table, dataframe, join, aggregation, regression, statistic, uncertainty or Jupyter notebook, or a reported number must be reproduced from source data. Do not activate for a single scalar calculation whose inputs are already explicit in the evidence.

This is an `advisory` skill: it produces no azoth number. It reviews and writes the data
code that turns sources into the table the report carries; every reported number still
comes from its own calculation or source and provenance.

## When to Use

Use this skill when a deliverable carries a table or notebook, when a reported value
depends on rows of data, when a join or aggregation produced a total, or when a notebook
must be reproducible. Do not use it to replace a physics calculation or to review the
physics a table reports.

## Inputs

- The source files and their schema: column names, dtypes, units, row count and key.
- The question the table answers and the rows the report uses.
- The join keys and the expected cardinality (one-to-one, many-to-one, many-to-many).
- The random seed, the ordering rule and the environment.
- The notebook or script that produces the table.

## Outputs

- A data contract: every column with its dtype, unit, source and missing-value count.
- A processing log: filters, joins, aggregations and row counts before and after each.
- A result table that states n, dispersion and an interval where the question needs one.
- A notebook that executes top to bottom with no error output and a committed figure.

## How a calculation runs

No azoth calculation runs. This is an advisory review and authoring method for data code.
It does not derive a thermodynamic or equipment result; it checks that the table which
carries such results is built from the declared source without a silent change of rows,
units or ordering.

## Python usage pattern

`numpy` and `pandas` are guaranteed by the `notebook` extra. Read with explicit dtypes;
join with a declared cardinality and reconcile the row count; sort explicitly before any
operation whose result depends on order; seed every random draw.

```python
import numpy as np
import pandas as pd

source = pd.read_csv(path, dtype={"well": "string", "rate": "float64", "date": "string"})
source["date"] = pd.to_datetime(source["date"], utc=True)

joined = source.merge(
    reference[["well", "area"]],
    on="well",
    how="left",
    validate="many_to_one",
    indicator=True,
)
assert set(joined["_merge"]) == {"both"}, joined["_merge"].value_counts()
assert len(joined) == len(source), (len(joined), len(source))

ordered = joined.sort_values(["date", "well"], kind="stable")
monthly = ordered.groupby("well", observed=True)["rate"].sum()

rng = np.random.default_rng(20261130)
```

`polars`, `scipy`, `statsmodels`, `seaborn` and `plotly` are optional. Import them behind
a check and fall back rather than failing the deliverable:

```python
try:
    import polars as pl
except ImportError:  # the notebook extra does not ship polars
    pl = None
```

## The keycard

Not applicable. The keycard and provenance belong to the calculation that produced a
reported value, not to the code that tabulates it.

## Validation checklist

- [ ] Every column has a declared dtype and unit; no `object` dtype hides mixed content.
- [ ] Missing values are counted and either handled by a stated rule or reported.
- [ ] Duplicate keys are counted; a join states its cardinality with `validate=`.
- [ ] Row counts reconcile before and after every join, filter and aggregation.
- [ ] Sorting is explicit before rank, cumulative, diff or first/last.
- [ ] Units are converted once, at the boundary, and the column name says which unit.
- [ ] Randomness uses `np.random.default_rng(seed)`; the seed is in the notebook.
- [ ] A statistic states n, dispersion and an interval, and the test matches the design.
- [ ] The notebook executes top to bottom, has no error output, at least one figure,
      no more than 30 cells and no more than 2 MiB, and passes
      `tools/check_notebooks.py`.
- [ ] No hidden state, no network read and no dependence on cell execution order.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A total grows after a join | A one-to-many join duplicated rows | Declare `validate="many_to_one"` and reconcile the count |
| A rank changes between runs | The sort was unstable or absent | Sort by an explicit key with `kind="stable"` |
| A rate is 1000× too large | The unit was converted twice or the column was already SI | Convert once at the boundary and name the unit |
| The headline changes on re-execution | A random draw was unseeded or a cell held state | Seed the generator and restart the kernel |
| A mean is reported without n or spread | The review stopped at the point estimate | State n, dispersion and an interval |
| A notebook passes locally but not in CI | The kernel state was not top-to-bottom | Restart and run all before committing |

## Limitations

This is an advisory method. It cannot certify a statistical model, establish causation or
replace the reviewer who verifies the claimed values. It cannot supply a library the
environment does not install; optional libraries are fallbacks, not requirements.

## Related Azoth functionality

[`azoth-data-visualisation`](../data-visualisation/SKILL.md) for the figures built from the
table, [`azoth-final-report-writing-style`](../final-report-writing-style/SKILL.md) for the
document that carries it, and `azoth-uncertainty-quantification` where the reported
uncertainty is itself the calculation.

## References

- pandas documentation, *10 minutes to pandas* and the `merge` validation rules.
- Polars documentation, *Getting started*.
- Wickham, H., "Tidy Data", *Journal of Statistical Software*, 2014.
- Hyndman, R. J. and Athanasopoulos, G., *Forecasting: Principles and Practice*.
- National Institute of Standards and Technology, *Engineering Statistics Handbook*.
