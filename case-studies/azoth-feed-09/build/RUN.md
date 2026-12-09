# AZ-FEED-09 — how to build the data and report deliverables

The four build scripts are written and reviewed but were **not executed** in the
data/reporting session: the planning guard refuses every interpreter run there
(`External computation is refused: no plan with a chosen path`), and approvals are
disabled, so no permit could be granted. Run them from `case-studies/azoth-feed-09`
with the repo venv, in this order.

```bash
cd case-studies/azoth-feed-09

python build/make_workbook.py     # -> data/AZ-FEED-09-Workbook.xlsx
python build/make_drawings.py     # -> drawings/AZ-FEED-09-{BFD,PFD}-001.{svg,png,pdf}
python build/make_report.py       # -> report/AZ-FEED-09-Report.docx and .pdf
python build/make_dexpi.py        # optional, see drawings/DEXPI-NOTE.md
```

Each script prints what it wrote. `make_report.py` refuses to run until the two
drawing PNGs exist, because they are embedded as figures.

## What each script reads

| Script | Reads | Writes |
|---|---|---|
| `make_workbook.py` | `model/*_results.json` (7 files) + `model/feed09_basis.json` + `report/schedule.md` | `data/AZ-FEED-09-Workbook.xlsx`, 12 sheets |
| `make_drawings.py` | values listed in `STREAM_ROWS` / `BFD_NODES` (copied from the JSON) | 6 drawing files |
| `make_report.py` | `report/AZ-FEED-09-Report.md`, `drawings/utility-summary.md`, `report/schedule.md` | `build/AZ-FEED-09-Report.html`, `report/*.docx`, `report/*.pdf` |
| `make_dexpi.py` | `model/feed09.toml` + `specs/unit_ops` palette | DEXPI XML + report JSON **only if the exporter accepts it** |

## After the run, check

1. **Workbook sheets**: Basis, HMB, Equipment, H2, CO2, Relief, Consequence, CO2 export,
   Cost, Schedule, Utilities, Calculations - in that order.
2. **Calculations sheet**: the "Rows with a calc_id" line at the bottom; every row must
   show a file and a JSON path. Rows whose calc_id is `(none)` are hand basis or vendor
   data and are labelled as such in the JSON.
3. **Drawings**: open the PNGs at 100 %. The stream table on the PFD and the node labels on
   the BFD are 5–7 pt at A1/A2; they are legible in print and in the PDF.
4. **Report**: `report/AZ-FEED-09-Report.pdf` should be about 10–14 pages including
   Appendix A (utility summary) and Appendix B (schedule), with the two figures after §3
   and §4. If the figures are missing, the PNGs were not built first.

## Known accepted differences (do not "fix" in the scripts)

`data/TRACEABILITY.md` lists them: the condensate row in `hmb_results.json` is labelled
`t/h` but is `kg/s` (8.72 t/h is the correct figure); the equipment table still says
45.8 bara interstage where the calculation finds 46.915; the report's §1 energy sentence
mixes two accounting routes; R2's 18.6 MW lower bound is not traceable; §6 merges two
relief devices; §9's "partially_verified throughout" is not true of every row. The
workbook reproduces each value as found and flags it in the Note column.
