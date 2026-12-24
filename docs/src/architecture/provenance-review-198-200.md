# Provenance review: PRs #198–#200

An adversarial review of the P&ID design, P&ID set and plant-data work merged in
`#198` (`0c0301594`), `#199` (`f22d9e24e`) and `#200` (`0d41bba5`): whether every
engineering number on those surfaces follows a declared path and carries provenance,
and whether the additions opened a parallel path around azoth's specification and port
law.

The review treats documentation and tests as claims to falsify. The findings below are
the claims that did not hold, the fixes applied, and the decisions recorded.

## What is not a port

These methods are **application extensions**, not NeqSim ports and not registered azoth
calculations. They are not declared in `specs/` or `agents/index.toml`, and they must not
be presented as ported azoth results:

- historian mass-balance reconciliation, global/measurement/GLR tests, change detection and
  hypothesis comparison (`azoth.plant_data.balance`);
- boiler direct efficiency, matched-load baseline and loss screens
  (`azoth.plant_data.boiler`);
- synthetic historian generation (`azoth.plant_data.boiler.simulation`), which is test
  data and keeps truth in a separate directory;
- P&ID design rules, elaboration, seeding and visual review
  (`azoth.pnid.design`), which are advisory authoring tools and do not size equipment.

Their result records now carry a `provenance` block with
`kind = "application-extension"`, the extension status, the method references, the
registered calculations used and their limits.

## Extension register

| Extension | Scope | Decision |
|---|---|---|
| `azoth.plant_data.balance` | weighted least-squares reconciliation, statistical tests, change detection and hypothesis comparison | accepted as an explicit application extension in this review; not a port and not a registered calculation |
| `azoth.plant_data.boiler` | direct efficiency, matched-load baseline and loss screens | accepted as an explicit application extension in this review; not a port and not a registered calculation |
| `azoth.plant_data.boiler.simulation` | seeded synthetic historian and separate truth | test-data generator only; never an audit input |
| `azoth.pnid.design` | design rulebook, elaboration, seeding and visual review | advisory authoring only; does not size equipment or issue design values |

The acceptance is for these methods as application extensions with the recorded
references and limits. It does not create a calculation id, a spec or a NeqSim source,
and it does not make a result a ported azoth calculation. The machine-readable register
for extensions, including the closure and reactive-electrolyte records, is
[the explicit extension register](./extensions.md).

## Findings

| ID | Severity | Finding | Evidence | Disposition |
|---|---|---|---|---|
| F1 | High | Mass-balance reconciliation and detection are a Python-only numeric engine with no registered spec, no Rust mirror and no method provenance in its result. The skill called it "azoth's own implementation". | `python/src/azoth/plant_data/balance/reconcile.py`, `engine.py`, `diagnose.py`, `result.py`; `skills/plant-data/mass-balance/SKILL.md` | Classified as an application extension in `plant_data/provenance.py`; `results.toml` now carries the extension record; skill corrected. Accepted as an explicit application extension in this review; remains not a port. |
| F2 | High | Boiler efficiency, baseline and loss screens are likewise a Python-only numeric method with no registered spec and no method provenance in the run record. The skill called it "azoth's own ported analysis". | `python/src/azoth/plant_data/boiler/analysis.py`, `cli.py`; `skills/plant-data/boiler-audit/SKILL.md` | Classified as an application extension; `run_record.toml` carries the record; skill corrected. Accepted as an explicit application extension in this review; remains not a port. |
| F3 | High | Boiler property helpers bypassed the registered-result boundary with their own physical constants, saturation-temperature root find, phase-boundary clamps and bilinear interpolation between IF97 grid calls. | `boiler/steam.py` (`PSI_TO_PA`, `BTU_PER_LB_PER_KJ_KG`, `MOLAR_MASS`, `_sat_temperature`, branch offsets); `boiler/analysis.py::_prop_via_grid`, rounded blowdown pressure | Unit conversions now use `azoth.core.units`; every state is evaluated at the exact pressure/temperature through `eos.water_phase` rather than a grid interpolation; `eos.iapws_saturation_pressure` is named as the forward registered calculation being inverted; branch offsets and limits are stated in provenance. |
| F4 | High | Density relations silently supplied defaults and clamped out-of-range inputs: `linear_wT` defaulted `a=1000`, `c=0`, `Tref=20`; `poly_wT` defaulted `Tref=20`; the table and water interpolation clamped instead of refusing. | `balance/properties.py` | Parameters are required explicitly; water temperature outside 0–150 degC and table inputs outside their axes are refused; the water table names `eos.water_phase` and the IF97 constants it uses; tests cover each refusal. |
| F5 | Medium | `azoth.plant/1` bridge actions returned summaries without the extension provenance, and the planning guard only auto-checked `azoth_calc` and `azoth_intake` results. | `python/src/azoth/plant_data/bridge.py` actions `run`, `boiler`; `agents/deepseek/plugin/guard.js` | `run` and `boiler` envelopes now carry the record; the planning guard now watches `azoth_plant` and `azoth_pid`, surfaces `APPLICATION_EXTENSION` and `DESIGN_CHECK_ERRORS` notices, and lets an `any_warning` assumption be falsified by extension provenance. Tests cover both signals. |
| F6 | Medium | Seeding a design from a flowsheet filled line size/service/class/fluid with profile defaults and marked lines derived, while the line lists omitted status and origin; placeholders could read as authored data. | `pnid/design/seed.py` (`size=1.0`, `service=self.service`, `spec=self.spec`, `fluid="PROCESS"`), `lists.py` | Seeded lines now carry a placeholder note; equipment, line and valve lists carry `status` and `origin`; projection already carried `AzothStatus`/`AzothOrigin`. The values remain explicit placeholders in a held, derived model, not confirmed engineering data. |
| F7 | Medium | Module docstrings pointed at `references/methods.md`, `input_contract.md`, `output_format.md` and `ontology.md` that are not in the tree; the method sources were therefore unavailable where the code cites them. | `balance/reconcile.py`, `model.py`, `result.py`, `kg.py`; `kg/models.py` | Docstrings now point at the provenance record and the architecture page; method references are in `plant_data/provenance.py`. |
| F8 | Low | Vendored manifests prove hashes and licences, not the engineering source of every numeric value in an example or profile. | `databank/pidgen/manifest.toml`, `databank/plantdata/manifest.toml`; profile `isa-ansi-d.toml` declares generic placeholder services/classes | Recorded as advisory/vendored data; the profile declares its placeholders and the design skill says the output is not for construction. No change to the rulebook values. |
| F9 | Low | Synthetic boiler truth is generated beside the audit input. | `boiler/simulation.py`, `python/tests/plant_data/test_boiler.py` | Verified: truth is written under `truth/`, is never an audit input, and the existing test asserts separation. No defect. |

## Enforcement

`tools/check_plantdata_provenance.py` is run by `spec-validate` and by the scoped commit
lane. It refuses private reference/kernel imports inside `azoth.plant_data`, checks that
the provenance records name calculations with real specs, requires the result and bridge
carriers, and rejects the removed parallel property helpers.

The changed behavior is also held by tests in `python/tests/plant_data/` (provenance on
results and run records, density refusal tests, property smoke tests),
`python/tests/pnid_design/test_seed.py` (seeded placeholder notes) and
`agents/deepseek/plugin/test/guard.test.mjs` (plant extension and design-check signals).

*Enforcement: check — `tools/check_plantdata_provenance.py` holds the plant-data provenance records and removed parallel paths; `python/tests/plant_data/test_balance.py`, `test_boiler.py` and `python/tests/pnid_design/test_seed.py` hold the carried provenance and placeholder marking.*
