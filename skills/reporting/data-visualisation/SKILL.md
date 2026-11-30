# Data visualisation

Choose, build and review charts that state a quantitative relationship honestly and survive the medium they are read in. USE WHEN: a deliverable contains a chart, figure, plot, dashboard or plotting script, or a Jupyter notebook that produces an image. Do not activate for a flowsheet drawing, a P&ID, a process diagram or a DEXPI exchange; those are drawings, not data visuals.

This is an `advisory` skill: it produces no azoth number. It turns a table that already has
an evidence row into a figure, and reviews a figure that another agent built.

## When to Use

Use this skill for every chart in a report or notebook, for a figure script, and for the
review of a rendered figure. Use it when a chart's axes, scale, palette or caption could
mislead. Do not use it for engineering drawings or for a diagram of a process.

## Inputs

- The question the chart answers and the relationship it must show.
- The data table, with units for every column.
- The audience and the medium: screen, print, slide, notebook.
- The house palette and the caption or alt text.

## Outputs

- A chart whose type matches the relationship and whose axes carry quantity and unit.
- A plotting script or notebook cell that reproduces the figure from the table.
- PNG and SVG exports of the same figure.
- A caption that states what the figure shows, its units and its source; alt text for the
  screen.

## How a calculation runs

No azoth calculation runs. This is an advisory authoring and review method for figures. It
does not compute the data it plots; the table must already carry an evidence row.

## Python usage pattern

`matplotlib` is guaranteed. The house style is the one in
`notebooks/05-data-science.ipynb`:

```python
import matplotlib.pyplot as plt

PALETTE = ["#2a78d6", "#eb6834", "#1baf7a", "#eda100"]
INK, MUTED, GRID = "#0b0b0b", "#52514e", "#d9d8d4"
plt.rcParams.update(
    {
        "figure.facecolor": "#fcfcfb",
        "axes.facecolor": "#fcfcfb",
        "axes.edgecolor": MUTED,
        "axes.labelcolor": INK,
        "text.color": INK,
        "xtick.color": MUTED,
        "ytick.color": MUTED,
        "axes.grid": True,
        "grid.color": GRID,
        "grid.alpha": 0.6,
        "axes.spines.top": False,
        "axes.spines.right": False,
        "lines.linewidth": 2.0,
        "font.size": 9,
        "figure.figsize": (6.4, 3.4),
    }
)

fig, ax = plt.subplots()
ax.plot(x, y, color=PALETTE[0])
ax.set_xlabel("velocity, m/s")
ax.set_ylabel("pressure drop over 100 m, kPa")
fig.savefig("report/figures/dp.svg")
fig.savefig("report/figures/dp.png", dpi=200)
plt.close(fig)
```

`seaborn` and `plotly` are optional. Import them behind a check and fall back to
matplotlib; the notebook extra does not ship them.

## The keycard

Not applicable.

## Validation checklist

- [ ] The chart type matches the relationship: comparison, distribution, trend,
      correlation, part-to-whole or deviation.
- [ ] Both axes are labelled with the quantity and its unit.
- [ ] Bar charts start at zero; a truncated axis has a stated reason.
- [ ] A log scale is labelled as log and does not silently drop zero or negative values.
- [ ] No dual axis unless the relationship between the two series is stated.
- [ ] Colour is not the only encoding; thresholded or labelled series remain readable in
      greyscale and for colour-blind readers.
- [ ] Every series is named; the legend does not cover data.
- [ ] Contrast is adequate against the `#fcfcfb` face.
- [ ] The figure is exported as both PNG and SVG, and is readable at the house size.
- [ ] The caption states what the figure shows, its units and its source.
- [ ] The rendered output was inspected; the review does not rely on the code alone.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A pie chart compares six categories | Part-to-whole chosen for a comparison | Use a sorted bar chart |
| Two series share a colour | The palette was cycled without naming | Assign one palette entry per series and label it |
| A log axis has ticks at 0 | The data were transformed without a guard | Drop or annotate the non-positive rows |
| The right axis implies causation | A dual axis was used to force a correlation | Use two aligned panels or state the relationship |
| A bar chart starts at 90 % | The axis was trimmed to exaggerate | Start at zero or state the truncation |
| A 3-D chart hides the ordering | Depth was used as decoration | Use a 2-D chart |
| The caption says "Figure 3: results" | The caption repeats the label | State the quantity, units and comparison |
| Only a PNG exists | The export step was an afterthought | Save SVG as well |

## Limitations

This is an advisory method, not a formal WCAG audit. A raster figure may need a human eye;
the review should say which artefact was inspected. It cannot correct the data; a chart of
a wrong table is still wrong.

## Related Azoth functionality

[`azoth-data-analysis`](../data-analysis/SKILL.md) for the table the figure is built from
and [`azoth-final-report-writing-style`](../final-report-writing-style/SKILL.md) for the
document that carries it.

## References

- Cairo, A., *The Truthful Art: Data, Charts, and Maps for Communication*, 2016.
- Tufte, E. R., *The Visual Display of Quantitative Information*, 2nd edition, 2001.
- Matplotlib documentation, *Customizing Matplotlib with style sheets and rcParams*.
- W3C, *Web Content Accessibility Guidelines 2.2*, contrast minimum.
- ColorBrewer, *Colorblind-safe palettes*.
