# Mass balance and reconciliation

Reconcile a plant historian against a process topology: draft a balance model, close the
balances, detect meter bias and real losses, and write a report with actions.
USE WHEN: historian data must be reconciled around equipment or plant envelopes, a meter
bias or unmetered loss must be distinguished, or a mass balance report is needed.

This is an application extension, not a NeqSim port or a registered azoth calculation:
the statistical reconciliation and detection methods are adapted from
ScottDuncanAI/mass-balance-skill (MIT, pinned in `databank/plantdata/manifest.toml`) and
cite Crowe (1986), Narasimhan and Jordache (2000) and Narasimhan and Mah (1987). Unit
conversion uses azoth's unit registry and the pure-water density table is derived from
the registered `eos.water_phase`; every `results.toml` carries an `application-extension`
provenance block. It is not a substitute for field confirmation or a calibrated
flow-meter audit.

## When to Use

Use this skill when a historian export and a process topology exist and the question is
where mass does not close, which meter disagrees with the others, or what a loss costs.
For a plant with P&IDs, build `graph.toml` with `azoth-pid-to-knowledge-graph` first; for
a simple plant a hand-written `topology.toml` is enough.

## Inputs

- A knowledge graph (`graph.toml` or a directory containing it) or a `topology.toml`.
- A tag dictionary CSV/XLSX (tag, description, units, and optional range/role columns).
- A historian export CSV/XLSX/parquet in long or wide form, with a timestamp column and
  optional quality column.
- A drafted `model.toml` completed by an engineer: stream meters and accuracies, density
  relations or readings, composition, inventories, envelopes and a normal-operation
  baseline. Every `TODO` must be resolved before a run.

## Outputs

- `model.toml`: the canonical reviewed balance model.
- `results.toml`: the canonical result (summary, incidents, findings, closure, reconciled
  baseline, data quality, drift, actions, takeaways, engineer notes).
- `supporting_files/`: `README.txt`, `results.xlsx`, hourly CSVs, daily stream flows and
  chart PNGs when matplotlib is installed.
- `mass_balance_report.html` and `supporting_files/mass_balance_report.md`.

## How a calculation runs

The mass-balance commands are:

```bash
python -m azoth.plant_data doctor
python -m azoth.plant_data streams --kg kg/graph.toml
python -m azoth.plant_data draft --kg kg/graph.toml --tags tags.csv \
  --data historian.csv --out model.toml
python -m azoth.plant_data check --model model.toml
python -m azoth.plant_data run --model model.toml --out results
python -m azoth.plant_data note --results results "Confirm the planned rate change."
```

Complete the drafted model from the process description before `check`: fill meter types
and accuracies, density correlations or readings, analyzer accuracies, inventory geometry
and density, envelope membership and the baseline period. `run` solves a weighted least
squares reconciliation with stated meter accuracies as weights, checks closure against the
accuracy, tests each balance for a change, and compares hypotheses (meter biases, density
or analyzer errors, unmetered loss) by generalized likelihood ratio. In the DeepSeek
Harness app the same operations are `azoth_plant` actions `streams`, `draft`, `check`,
`run` and `note`.

Keep canonical data TOML. CSV, XLSX, charts and HTML are derived and can be regenerated;
edit `model.toml` or add an engineer note, not `results.toml`.

## Python usage pattern

```python
from azoth.plant_data.balance.kg import load_graph, extract_streams
from azoth.plant_data.balance.model import load_model, check_model
from azoth.plant_data.balance.pipeline import run
from azoth.plant_data.balance.report import write_report

model = load_model("model.toml")
result = run(model, "results", base_dir=".", model_path="model.toml")
write_report(result, "results")
```

## The keycard

Not applicable. The balance runs on historian data and the reviewed model; it does not
call a thermodynamic flash.

## Validation checklist

- [ ] `doctor` reports the required packages; `pyarrow` is optional for parquet.
- [ ] `draft` was reviewed; every `TODO` is replaced with an engineer-confirmed value.
- [ ] `check` passes before `run`; data tags match the historian columns.
- [ ] Baseline is a known normal-operation period; utility streams are confirmed.
- [ ] Results report the closure against stated accuracy and list incidents with
      alternatives and field checks; no finding is presented as a proven cause.
- [ ] A clean run has no incident and still has takeaways and actions.
- [ ] `results.toml` passes the schema check; report files are under the output folder.
- [ ] Engineer notes are added with `note`, not by editing results by hand.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| `run` refuses with TODO problems | The drafted model has unanswered items | Fill geometry, density, accuracies, envelopes and baseline; re-run `check` |
| A low-quality historian stretch is filled | Bad quality samples must break interpolation | Export bad samples as null or with quality flags; do not treat them as data |
| A volume balance fails while mass closes | Densities and temperatures differ between streams | Use a mass basis; supply a density relation where volume meters are used |
| A meter error is reported where a leak exists | The balances alone cannot always separate them | Read the alternatives and valve/utility evidence; confirm in the field |
| Charts or workbook are missing | Optional matplotlib or openpyxl is absent | Install `azoth-engine[plant-data]`; the notes state what was skipped |
| JSON is used for arbitrary intermediate files | The canonical format is TOML | Keep model and results in TOML; CSV/XLSX/HTML are derived |

## Limitations

Findings are statistical signatures in plant data, not proven causes. Hypotheses with the
same balance signature cannot be separated by the balance alone. Results depend on the
baseline being normal operation and on the stated meter accuracies. The tool does not
calibrate meters, validate laboratory analyses or replace a field walk-down. It expects a
process topology; a missing stream or instrument must be added to the graph or model.

## Related Azoth functionality

`azoth-pid-to-knowledge-graph` supplies the process graph and instrument signals.
`azoth-boiler-audit` applies an energy balance to boiler historian data. The plant-data
package converts units through azoth's unit registry and uses azoth's IF97 water-phase
properties for water density.

## References

- mass-balance-skill (MIT, commit `29a028839d5ce588ba3a2fe249166fa16769bf98`), the source
  of the reconciliation and diagnostic method, adapted into
  `azoth.plant_data.balance` with TOML canonical data.
- The synthetic test plant (`python/tests/plant_data/_mass_synth.py`) is a test fixture,
  not plant data.
