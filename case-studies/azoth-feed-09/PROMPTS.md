# AZ-FEED-09 — the prompts

One DeepSeek Harness session (the `azoth` DSH app) ran the FEED, the independent HAZOP and a
close-out round: 11 assistant messages, 127 tool calls and 15 agent sessions over about 55
minutes. The exact model id is not recorded in the transcript. The prompts below are verbatim;
the session transcript itself is not committed.

## FEED prompt

```text
You are the lead process engineer for the conceptual/FEED study of a 100 MW blue hydrogen
project in this repository. Work only from the repository and the installed azoth package.

READ FIRST
- notebooks/09-blue-hydrogen-design-basis.ipynb — the frozen design basis. Read the
  markdown and every committed output.
- case-studies/azoth-feed-08/README.md and case-studies/azoth-feed-08/hazop/basis.md — the
  format and depth precedent.

DESIGN BASIS (do not silently change)
- 100 MW natural gas LHV total: 75 MW reformer feed, 25 MW net fuel/utility after PSA
  tail-gas credit.
- NG: 94.0 CH4 / 4.0 C2H6 / 0.8 C3H8 / 0.2 n-C4H10 / 0.6 CO2 / 0.4 N2 mol%; LHV 48.6 MJ/kg;
  56 kg CO2/GJ LHV.
- SMR at 850 C, 25 bara, steam-to-carbon 3.0; HTS 350 C, LTS 200 C; amine on shifted syngas
  and on reformer flue gas; PSA at 30 barg, 90% recovery; polishing to 99.97 mol% H2
  (ISO 14687:2019 Grade D).
- 2.0 t/h H2 at 70 barg, 40 C, battery limit.
- 90% overall CO2 capture target: 20.1 t/h total, 18.1 t/h captured, 2.0 t/h emitted; 9.1 t
  captured/t H2, 1.0 t emitted/t H2. The notebook models the syngas and flue streams; the
  tail-gas/flue capture split is a FEED decision.
- CO2 product 110 barg, 20 C, dense phase, <50 ppmv H2O, <0.5% non-condensables.
- Site: onshore coastal north-east Scotland (St Fergus / Peterhead area), CO2 pipeline to a
  Scottish North Sea storage site; NORSOK/ISO/EN where equal or better plus UK HSE/PSR and
  COMAH; ambient -15 to 30 C, cooling water 5-15 C, 50 Hz.
- Screen ATR + ASU as the alternative in a short section; keep SMR as the base case unless a
  calculation shows it cannot meet the basis.

DELIVERABLES in case-studies/azoth-feed-09/
1. README.md: headline results, prompts, reproduce commands, limitations.
2. hazop/basis.md: design intent; battery limits; key equipment table with tags, duty,
   pressure/temperature, materials; relief and safety case; materials; operating envelope;
   exactly the 10 numbered HAZOP nodes below; guidewords; requested worksheet output.
3. model/: committed Python scripts and JSON results for heat and material balance,
   equipment sizing, H2 and CO2 compression, CO2 conditioning, relief screening,
   dispersion/jet-fire screening, and cost screening.
4. data/: calculation workbook (.xlsx) with one sheet per discipline and a calculations sheet.
5. drawings/: BFD and PFD; DEXPI XML/PDF if the toolchain is available; utility summary.
6. report/: engineering report (PDF/DOCX) covering basis, process description, equipment,
   materials, relief, cost, schedule, risks, open items.
7. assumptions.md and verification.md: assumption register and calculation verification log.

HAZOP BASIS TO FREEZE FOR THE INDEPENDENT TEAM
Nodes:
1. NG reception, metering, compression and desulfurization
2. SMR feed preheat, steam mixing and reformer tubes
3. SMR fuel gas, burners, flue-gas duct and stack
4. HTS/LTS WGS and process-gas cooling/condensate
5. Amine CO2 capture — shifted syngas
6. Amine CO2 capture — reformer flue gas
7. PSA purification, tail-gas recycle and H2 product compression to 70 barg
8. CO2 compression, dehydration and 110 barg dense-phase export
9. Steam/BFW, cooling water and utility interconnections
10. Relief, flare, blowdown and emergency depressurization

Guidewords: NO/NOT, MORE, LESS, REVERSE, AS WELL AS, PART OF, OTHER THAN (startup, shutdown,
maintenance, utility failure, instrument failure). Use only where meaningful.

CALCULATION RULE
- Every azoth number must carry calc_id, verification, skipped_checks, warnings, inputs with
  units, and the script/command that produced it. Use result.provenance.
- Do not invent library results. If azoth has no model, write ASSUMPTION or VENDOR DATA;
  never fabricate a calc_id.
- Use process.gibbs_reactor for SMR/WGS equilibrium; eos.gerg2008_h2_phase,
  eos.gerg2008_eos_phase, eos.gerg2008_ps_flash, eos.gerg2008_ph_flash and
  eos.leachman_eos_phase for H2; eos.co2_phase and eos.co2_srk_density for CO2;
  process.compressor/process.cooler for machines; process.blocked_outlet_relief,
  process.fire_case_relief, process.gas_dispersion, process.jet_fire,
  process.cost_estimation where they apply.
- Label every generic consequence result as screening. Generic dispersion and jet-fire models
  do not represent buoyant, invisible H2 flames; the compressor uses a cubic EOS; there is no
  embrittlement, permeation, explosion or amine/PSA rate model.

ASSUMPTIONS
- Carry forward the notebook's assumption IDs. Add new assumptions with an ID, owner and
  effect on the headline numbers. Flag any assumption that could move 2.0 t/h, 90% capture,
  70 barg H2 or 110 barg CO2.

SAFETY
- Prepare the relief and safety case: blocked outlet, fire case, PSA fast cycles, CO2
  dense-phase relief, amine solvent degradation, H2 embrittlement/permeation, and H2
  accumulation/invisible flame.
- Do not run the HAZOP. Freeze hazop/basis.md and the 10-node list for an independent team.

QUALITY
- Scripts run from the case-study directory in the repository venv.
- Commit scripts, results, drawings, reports and workbook.
- Do not modify the notebook.

When complete, report the headline H2/CO2/energy balance, the open assumptions, and the
three findings that most affect feasibility. End by stating that the package is ready for
the independent HAZOP.
```

## Independent HAZOP prompt

```text
You are the independent HAZOP team for the blue hydrogen FEED study in
case-studies/azoth-feed-09/. You are independent of the design team. Do not edit the
design; record actions only. Use the repository's four-role pipeline: chair, process
engineer, safety engineer, scribe. The chair creates one task per node x guideword; the
scribe renders the worksheet.

READ
- case-studies/azoth-feed-09/hazop/basis.md (frozen design intent, battery limits,
  equipment, relief/safety case, materials, operating envelope, nodes, guidewords).
- case-studies/azoth-feed-09/report/ and data/ for numbers;
  notebooks/09-blue-hydrogen-design-basis.ipynb for the basis.
- case-studies/azoth-feed-08/hazop/worksheet.json and hazop/basis.md for the output shape.

NODES (exactly these 10)
1. NG reception, metering, compression and desulfurization
2. SMR feed preheat, steam mixing and reformer tubes
3. SMR fuel gas, burners, flue-gas duct and stack
4. HTS/LTS WGS and process-gas cooling/condensate
5. Amine CO2 capture — shifted syngas
6. Amine CO2 capture — reformer flue gas
7. PSA purification, tail-gas recycle and H2 product compression to 70 barg
8. CO2 compression, dehydration and 110 barg dense-phase export
9. Steam/BFW, cooling water and utility interconnections
10. Relief, flare, blowdown and emergency depressurization

GUIDEWORDS
NO/NOT, MORE (flow, pressure, temperature, level, composition), LESS, REVERSE, AS WELL AS
(contaminants, water, other phase, utility), PART OF, OTHER THAN (startup, shutdown,
maintenance, utility failure, instrument failure). Use only where meaningful.

FOCUS
- H2: 4-75 vol% flammability, 0.017 mJ MIE, 585 C autoignition, invisible flame,
  buoyancy/accumulation, embrittlement/permeation, negative Joule-Thomson coefficient at
  ambient, PSA fast pressure cycles, 70 barg export.
- CO2: 110 barg dense phase, water/hydrate/corrosion, supercritical/dense-phase relief, dry
  ice on letdown, non-condensables.
- Amine: solvent degradation, foaming, corrosion, O2/NOx in flue gas, reboiler duty and
  steam loss.
- SMR: tube overheating, carbon formation, steam loss, fuel/air imbalance, flame impingement,
  flue-gas path.

OUTPUT
- hazop/worksheet.json: one row per deviation with node, guideword, deviation, cause,
  consequence, existing safeguard, severity S1-S4, likelihood L1-L4, risk (low/medium/high),
  action, owner, status.
- hazop/report.md: method, team, nodes, top findings, actions that invalidate the basis, and
  a close-out table.
- Flag any finding that invalidates 90% capture, 2.0 t/h H2, 70 barg H2, 110 barg CO2, or the
  relief case.

RULES
- Use only numbers in the FEED package or azoth results with a calc_id. Do not invent library
  results; if a number is missing, write an action to calculate it.
- Treat generic dispersion/jet-fire results as screening, not design-grade for H2.
- Do not edit the FEED design. Actions only.
```

## Close-out prompt

```text
Close out the AZ-FEED-09 blue hydrogen package. Work only in case-studies/azoth-feed-09/ and
do not modify notebooks/09-blue-hydrogen-design-basis.ipynb.

The package is not final. Fix these findings:
1. The Rev A headline documents contradict the Rev B model results. README.md,
   report/AZ-FEED-09-Report.md and the PDF/DOCX/HTML built from them say 339.3 MUSD capex,
   48 weeks/20 activities, a 27.1 MW reformer and 37.0 MW fired duty. The Rev B JSONs say
   360.86 MUSD, 53 weeks/31 activities and 52.98 MW fired duty, and the "closes with heat
   integration" reading is withdrawn.
2. The frozen 100 MW basis does not close: integrated demand 56.46 MW against 48.29 MW gross,
   margin -8.18 MW at 3.0 GJ/t amine duty.
3. The transcript records no clean re-run: five of seven model scripts failed, were repaired
   on disk, and were never re-run end to end.
4. hazop/basis.md and data/TRACEABILITY.md still say Rev A in their headers.
5. hazop/worksheet.json has no literal per-row basis field.
6. The V-302 blocked-outlet relief case (6.68 kg/s two-phase) has no PSV orifice and the
   API 520 gas equation does not apply.

Do the following:
A. Re-run every model script from the case-study directory in the repository venv, in this
   order: model/process_hmb.py, model/process_equipment.py, model/core_h2.py,
   model/safety_relief.py, model/safety_consequence.py, model/pvt_co2_export.py,
   model/field_cost.py. Fix every failure. Write model/*.json from the runs. Record the
   command, exit code and a JSON diff summary in verification.md (close V-01).
B. Resolve the basis self-consistently. Hold the product and capture: 2.0 t/h H2 and 90%
   overall capture. Solve for the total natural gas at which integrated demand equals the
   gross budget, using the same 3.0 GJ/t amine duty and the model scripts; the session's
   108.2 MW is a first estimate, not a fixed answer. Re-run the HMB, equipment, field and pvt
   models at the converged gas rate and propagate CO2 produced/captured/emitted, amine duty,
   compression, capex/opex and levelised cost. Record the 100 MW concept basis and this
   correction explicitly in assumptions.md and the README. If a defensible closure at
   2.0 t/h + 90% cannot be reached, say so and present the 100 MW / ~1.82 t/h alternative
   instead of forcing a number.
C. Rewrite README.md and report/AZ-FEED-09-Report.md to Rev B: headline table (H2, capture,
   CO2 produced/captured/emitted, total NG, fired duty, energy margin, capex, opex, levelised
   cost), the "How this was produced" prompts, the deliverables table, the engineering
   content, the reproduce commands and the limitations. Remove every withdrawn Rev A number
   (339.3 MUSD, 48 weeks, 27.1 MW, 37.0 MW, "closes with heat integration").
D. Rebuild report/AZ-FEED-09-Report.docx, the PDF, the HTML, data/AZ-FEED-09-Workbook.xlsx
   and the drawings from the corrected sources with build/make_report.py,
   build/make_workbook.py and build/make_drawings.py. Verify the rebuilt files contain no
   Rev A numbers.
E. Normalize every "Rev A" header to Rev B (hazop/basis.md, data/TRACEABILITY.md and any
   other).
F. Add a literal "basis" field to every row of hazop/worksheet.json: the azoth calc_id and
   result, or the standard/procedure. Keep all 59 rows, the 10 nodes and every finding
   unchanged.
G. Close the relief item: if a defensible two-phase PSV sizing method with provenance is
   available, size V-302 and record it; otherwise state explicitly in hazop/report.md and
   verification.md that the two-phase blocked-outlet case is carried as an open action with
   no orifice, and why the API 520 gas equation does not apply.
H. Note that the HAZOP ran on the 100 MW basis: record that the revised gas rate requires
   re-examination of the affected nodes and actions; do not rerun the HAZOP.
I. Final consistency sweep: grep for the stale numbers and for "Rev A"; cross-check every
   headline number in README and the report against the JSONs; write CLOSEOUT.md with what
   changed, the final headline numbers and every open item carried.
J. Do not commit. Report the final headline numbers, the files changed and the open items.
```
