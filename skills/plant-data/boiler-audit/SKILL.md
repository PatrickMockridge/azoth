# Boiler energy-efficiency audit

Audit a boiler historian export against a reviewed TOML configuration: direct efficiency,
signed fuel gap, loss mechanisms, interval evidence, annual scenario and a manager report.
USE WHEN: a boiler or boiler-plus-economizer historian export must be checked for excess
fuel, excess air, poor economizer recovery, condensate or blowdown loss, or meter bias.

This is an application extension, not a NeqSim port or a registered azoth calculation:
the efficiency, baseline and loss-screen methods are adapted from
ScottDuncanAI/Boiler-Energy-Efficiency-Audit (MIT, pinned in
`databank/plantdata/manifest.toml`). Steam and water states use the registered
`eos.water_phase` and `eos.iapws_saturation_pressure` (IAPWS-IF97), and every run record
carries an `application-extension` provenance block. It does not replace a combustion
test, a meter calibration or an engineer's review.

## When to Use

Use this skill when daily or interval boiler data must be evaluated for energy
efficiency and recoverable losses, or a synthetic teaching case must be generated and
audited. The method separates excess air, economizer degradation, condensate return loss,
blowdown, normal load changes and gas-meter bias.

## Inputs

- A historian export CSV/XLSX/parquet in wide or long form with timestamps and the tags
  the audit needs (steam, feedwater, fuel, gas analysis, stack/economizer temperatures,
  condensate/makeup, blowdown, ambient).
- A reviewed TOML configuration: `hhv_btu_scf`, `price_per_mmbtu`, `co2_kg_per_mmbtu`,
  `currency`, `annual_hours`, optional `tag_map`, `input_timezone`, `baseline_utc`,
  `grid_minutes`, quality mapping, and optional `pid_review` for capital items.
- A P&ID review (`pid_review`) if capital improvements should be ranked against what the
  drawings already show.

## Outputs

- `boiler_audit.html`: the report (headline observed gap and annual scenario, issues to
  act on, evidence, meter warnings, capital improvements, appendix).
- `findings.csv`: quantified, lead, normal and excluded findings with evidence and actions.
- `interval_results.csv`: interval values, expected fuel, efficiency, inclusion reasons
  and evidence columns.
- `run_record.toml`: canonical run record (inputs, configuration, capital review and
  summary) with the input checksum.

## How a calculation runs

The audit commands are:

```bash
python -m azoth.plant_data boiler historian.csv --config audit_config.toml --out audit-out
python -m azoth.plant_data.boiler simulate --out sim --seed 7 --days 90
python -m azoth.plant_data.boiler audit sim/historian.csv \
  --config sim/audit_config.toml --out audit-out
```

The audit reads the configuration and historian export, checks quality and timestamp
gaps, derives steam and feedwater enthalpies from azoth water properties, computes direct
efficiency on the gross and net-delivery boundaries, learns load-dependent normal
references from the healthy baseline, and tests for excess air, economizer recovery loss,
condensate loss, blowdown and meter bias. A gas-meter bias or bad-quality interval is
excluded from savings; normal load changes never claim savings. In the DeepSeek Harness
app the same operation is `azoth_plant` action `boiler`.

Keep the config and run record TOML. CSV and HTML are derived outputs. The synthetic
`simulate` command uses the pinned HistorianSim measurement primitives and writes separate
truth files; truth is never an audit input.

## Python usage pattern

```python
from pathlib import Path
from azoth.plant_data.boiler.analysis import analyze
from azoth.plant_data.boiler.cli import _config, read_input
from azoth.plant_data.boiler.report import write_outputs
import tomllib

config = tomllib.loads(Path("audit_config.toml").read_text(encoding="utf-8"))
data = read_input(Path("historian.csv"), config)
intervals, findings, summary = analyze(data, config)
```

For the full record, prefer the CLI or bridge action; it writes the run record, CSV and
HTML together.

## The keycard

Not applicable. The audit uses azoth IF97 water/steam properties internally; it does not
run a user-keyed thermodynamic calculation.

## Validation checklist

- [ ] Config declares the fuel HHV, gas standard basis, price, currency, CO2 factor and
      comparable annual hours, or the report says annualization is not estimated.
- [ ] Timestamp basis and timezone are explicit; bad-quality samples are not filled.
- [ ] The baseline period is normal operation and the model covers the audit period.
- [ ] Excess air, economizer, condensate, blowdown, normal-load and meter-bias findings
      match the evidence columns; unsupported intervals are not valued.
- [ ] A meter-bias finding is excluded from savings and shown separately for verification.
- [ ] Findings carry the site tag names from `tag_map` where configured.
- [ ] `run_record.toml` records the checksum and configuration; the HTML states the
      boundary and steam basis.
- [ ] The report is a screening/audit finding to confirm in the field, not a guarantee.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| The audit refuses the timestamp | Naive timestamps without a timezone | Set `input_timezone` or export offset-qualified timestamps |
| A meter bias inflates savings | Primary and check gas meters disagree | Keep the bias excluded; investigate the meter before claiming savings |
| Annual numbers are missing | Price, HHV, CO2 factor or `annual_hours` not configured | Supply reviewed assumptions; the report says when annualization is not estimated |
| A normal load drop is called a loss | The load is outside the supported range | Leave unsupported load excluded; do not fill or value it |
| Capital items appear with no drawings reviewed | No `pid_review` supplied | State that no P&IDs were reviewed or supply the review |
| Parquet input is unavailable | pyarrow is optional | Export CSV or install `azoth-engine[plant-data]` |

## Limitations

The audit relies on the measured tags, stated fuel basis and normal baseline; it cannot
prove a mechanical cause or quantify a repair. Steam enthalpy assumes dry saturated steam
unless configured otherwise; carryover biases the direct efficiency. The synthetic
simulation is a teaching/reference fixture, not plant data. Datasets and reference
projects consulted for benchmarking are not vendored.

## Related Azoth functionality

`azoth-mass-balance` reconciles mass and energy around process equipment.
`azoth-pid-generation` supplies a P&ID for the boiler/economizer/deaerator review.
The plant-data package uses azoth IF97 water properties for steam and liquid enthalpies
and azoth's unit registry for conversions.

## References

- Boiler-Energy-Efficiency-Audit (MIT, commit
  `0cac2dd61e70dacca4fd2052359e265ef4816f4d`), the source of the audit method and report,
  adapted into `azoth.plant_data.boiler` with TOML config and run record.
- HistorianSim (MIT, commit `14e616c382a9db8026cbb4ab86bdd803d56ca72e`), vendored in
  `azoth.plant_data.boiler._historiansim` for the synthetic historian export.
- HistorianRCA (CC BY 4.0) and public chemical-manufacturing datasets were reviewed as
  method references only; their datasets are not vendored.
