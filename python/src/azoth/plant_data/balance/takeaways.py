"""Key takeaways and follow-up actions, in plain language, from a finished result.

Built only from results.toml by fixed rules, so the same results always give the
same bullets. The report puts them at the top, and Claude copies them unchanged
into its answer. Strings use Markdown emphasis (**bold**).
"""

from __future__ import annotations

import pandas as pd

MAX_ACTIONS = 8


# -- formatting ------------------------------------------------------------------


def _day(t) -> str:
    t = pd.Timestamp(t)
    return f"{t:%b} {t.day}"


def _span(a, b) -> str:
    a, b = pd.Timestamp(a), pd.Timestamp(b)
    if a.normalize() == b.normalize():
        return _day(a)
    if (a.year, a.month) == (b.year, b.month):
        return f"{_day(a)}–{b.day}"
    return f"{_day(a)} – {_day(b)}"


def _num(x: float) -> str:
    x = abs(x)
    if x >= 10:
        return f"{x:,.0f}"
    if x >= 1:
        return f"{x:.1f}"
    return f"{x:.2g}"


def _size(inc, word: str = "") -> str:
    """'203 kg/h low (2.4 % of its reading)': the size, an optional word after it, then the share."""
    m, u = inc["magnitude"] or 0.0, inc["magnitude_units"]
    text = f"{abs(m) * 100:.2f} wt%" if u == "mass fraction" else f"{_num(m)} {u}".strip()
    if word:
        text += f" {word}"
    pct = inc.get("size_pct")
    if pct is not None and pct >= 0.1:
        text += (
            f" ({pct:.1f} % of {'inflow' if inc.get('size_pct_of') == 'inflow' else 'its reading'})"
        )
    return text


def _when(inc) -> str:
    w = _span(inc["onset_estimate"] or inc["start"], inc["end"])
    return w + (", still going at the end of the data" if inc["ongoing_at_end_of_data"] else "")


def _since(inc) -> str:
    return _span(inc["onset_estimate"] or inc["start"], inc["end"])


def _label(label: str, inc) -> str:
    return (
        f"**{label}, still happening at the end of the data:**"
        if inc["ongoing_at_end_of_data"]
        else f"**{label}:**"
    )


def _instrument(inc) -> str:
    tag = inc["tags"][0] if inc["tags"] else "an instrument"
    on = f" on {inc['stream']}" if inc.get("stream") else ""
    return {
        "meter_bias": f"flowmeter {tag}{on}",
        "density_meter_bias": f"density meter {tag}{on}",
        "density_relation_error": f"the density used for {inc.get('stream') or 'a stream'}",
        "analyzer_bias": f"analyzer {tag}{on}",
    }.get(inc["kind"], tag)


def _equipment(inc) -> str:
    return ", ".join(inc.get("equipment") or []) or (inc.get("envelope") or "the unit")


def _loss_where(inc) -> str:
    """Where the loss is: the vessel the balance points at, else the envelope's equipment."""
    label = inc.get("hypothesis") or ""
    _, sep, where = label.rpartition(" from ")
    if sep and where and where != inc.get("envelope"):
        return where
    if label.rpartition(" at ")[1]:
        return label.rpartition(" at ")[2]
    return _equipment(inc)


def _utility(inc) -> str:
    desc = inc.get("utility_tag_descriptions") or {}
    return ", ".join(
        f"{t} ({desc[t]})" if desc.get(t) else t for t in inc.get("utility_tags_moved") or []
    )


def _loss_what(inc) -> str:
    what = (inc.get("hypothesis") or "material").replace("unmetered loss of ", "")
    env = inc.get("envelope")
    if env and what.endswith(f"from {env}") and inc.get("equipment"):
        what = what[: -len(env)] + _equipment(inc)
    return what


def _balance_name(constraint: str, single_envelope: bool) -> str:
    _env, _, name = constraint.partition(": ")
    return name if (single_envelope and name) else constraint


# -- the takeaways ----------------------------------------------------------------


def _closure_bullets(r) -> tuple[list[str], list[tuple]]:
    bullets, actions = [], []
    single = len(r["envelopes"]) <= 1
    real = [c for c in r["baseline_closure"] if c.get("inflow")]
    props = [c for c in r["baseline_closure"] if not c.get("inflow")]
    good = [c for c in real if c.get("within_stated_accuracy")]
    bad = [c for c in real if c.get("within_stated_accuracy") is False]
    vol = ""
    for v in r["volume_vs_mass"]:
        vg, mg = v.get("volume_gap_pct"), v.get("mass_gap_pct")
        if vg is not None and mg is not None and abs(vg) >= 1 and abs(vg - mg) >= 1:
            vol = (
                f" Added up as volumes, the same meters miss by {abs(vg):.1f} %: that comes from the volume "
                "basis, not from a loss."
            )
    if real and not bad:
        parts = [
            f"{_balance_name(c['constraint'], single)} closes within {abs(c['baseline_closure_pct']):.2f} %"
            for c in good
            if c.get("baseline_closure_pct") is not None
        ]
        bullets.append(
            "**In normal operation the plant balances:** "
            + " and ".join(parts)
            + " of inflow, inside what the meter accuracies allow."
            + vol
        )
    for c in bad:
        name = _balance_name(c["constraint"], single)
        allowed = (
            200.0 * c["stated_uncertainty_1sigma"] / c["inflow"]
            if c.get("stated_uncertainty_1sigma")
            else None
        )
        bullets.append(
            f"**In normal operation, the {name} balance does not close:** it misses by "
            f"{abs(c['baseline_closure_pct']):.2f} % of inflow"
            + (f", more than the {allowed:.2f} % the meter accuracies allow" if allowed else "")
            + ". Something is off even when the plant runs normally."
            + vol
        )
        actions.append(
            (
                2,
                f"closure:{name}",
                f"Find the standing error in the {name} balance: start with the "
                "meters that the reconciliation table adjusts most, and any unmetered stream.",
            )
        )
    if good and bad:
        bullets.append(
            "The other balances close within the meter accuracies: "
            + ", ".join(_balance_name(c["constraint"], single) for c in good)
            + "."
        )
    for c in props:
        if c.get("within_stated_accuracy") is False:
            bullets.append(
                f"**{c['constraint']}:** in normal operation the two disagree by "
                f"{_num(c['baseline_mean'])} {c['units']}, more than their accuracies allow."
            )
            actions.append(
                (
                    3,
                    f"prop:{c['constraint']}",
                    f"Check {c['constraint']}: compare the density meter "
                    "with a lab sample, and the relation's temperature and composition inputs.",
                )
            )
    return bullets, actions


def _incident_bullet(inc) -> str:
    when = _since(inc)
    if inc["category"] == "Unresolved":
        return (
            f"{_label('More than one possible cause', inc)} {inc['verdict']}, {when}. The data cannot tell "
            "them apart; the field checks in the actions decide it."
        )
    if inc["kind"] == "unmetered_loss":
        text = f"{_label('Real loss of material', inc)} about {_size(inc)} of {_loss_what(inc)}, {when}."
        if inc.get("utility_tags_moved"):
            text += (
                f" {_utility(inc)} moved sharply at the same time, so the material was probably getting "
                "into that utility stream."
            )
        else:
            text += " No instrument saw where it went: a drain, vent, seal, sample point or spill."
        return text
    direction = "high" if (inc["magnitude"] or 0) > 0 else "low"
    return f"{_label('Instrument error', inc)} {_instrument(inc)} read {_size(inc, direction)}, {when}."


def _incident_action(inc) -> tuple:
    when = _when(inc)
    ongoing = inc["ongoing_at_end_of_data"]
    if inc["category"] == "Unresolved":
        return (
            0 if ongoing else 3,
            inc["id"],
            f"Decide what happened {when}: " + " ".join(inc["checks"]),
        )
    if inc["kind"] == "unmetered_loss":
        pri = 0 if ongoing else 1 if inc["severity"] == "strong" else 2
        moved = inc.get("utility_tags_moved") or []
        if moved:
            text = (
                f"Look for a leak from {_loss_where(inc)} into the utility stream where {_utility(inc)} "
                "moved: trend it and take a sample of that stream."
            )
        else:
            text = (
                f"Walk down {_loss_where(inc)} for passing drains, vents, sample points, seals and "
                "relief valves."
            )
        return (pri, inc["id"], text + f" *(loss, {when})*")
    tag = inc["tags"][0] if inc["tags"] else inc["id"]
    if ongoing:
        return (
            0,
            f"tag:{tag}",
            inc["checks"][0] + " *(still reading wrong at the end of the data)*",
        )
    return (
        4,
        f"tag:{tag}",
        f"Confirm {tag} was checked or recalibrated after its error ({when}). "
        "If not, check it against a reference.",
    )


def build(r: dict) -> tuple[list[str], list[str]]:
    """(takeaways, actions) for a result dict in the results.toml format."""
    takeaways, actions = _closure_bullets(r)

    incs = r["incidents"]
    order = {"Material loss": 0, "Unresolved": 1, "Instrument error": 2}
    ranked = sorted(
        incs,
        key=lambda i: (
            not i["ongoing_at_end_of_data"],
            order.get(i["category"], 3),
            i["onset_estimate"] or i["start"],
        ),
    )
    for inc in ranked:
        takeaways.append(_incident_bullet(inc))
        actions.append(_incident_action(inc))
    if not incs:
        q = r["data_quality"]
        takeaways.append(
            f"**No incidents:** the balances stayed normal from {_day(q['start'])} to "
            f"{_day(q['end'])}."
        )

    d = r["drift"]
    # A change still present at the end of the data also tilts the drift fit. When the
    # drift's best explanation has the same signature as such an incident, it is the
    # same change: report it once, as the incident.
    same = set()
    for inc in incs:
        if inc["ongoing_at_end_of_data"]:
            same |= {
                inc["hypothesis"],
                inc["best_by_balance"],
                *inc["indistinguishable_by_balance"],
                *inc["alternatives"],
            }
    best = (d.get("ranking") or [{}])[0].get("hypothesis")
    if d.get("significant") and d.get("finding") and best not in same:
        f = d["finding"]
        if f.startswith("Real loss"):
            # a slowly growing loss is not a calibration matter
            takeaways.append(
                f"**Slow, growing loss:** {f}. Treat it like a loss, not a calibration item."
            )
            f = ""
        else:
            rest = (
                f.split(": ", 1)[1]
                if f.startswith(("Analyzer error", "Meter error")) and ": " in f
                else f
            )
            takeaways.append(
                f"**Slow drift:** {rest}. Normal between calibrations, but worth checking first at "
                "the next calibration round."
            )
        drift_f = next((x for x in r["findings"] if x["kind"] == "calibration_drift"), None)
        tag = drift_f["tags"][0] if f and drift_f and drift_f["tags"] else None
        if tag:
            direction = "high" if " high " in f"{f} " else "low"
            key = f"tag:{tag}"
            prior = next((a for a in actions if a[1] == key), None)
            if prior:
                actions.remove(prior)
                inc = next(i for i in incs if i["tags"] and i["tags"][0] == tag)
                actions.append(
                    (
                        min(prior[0], 3),
                        key,
                        f"Recalibrate {tag}: it is drifting {direction} and also "
                        f"had a step error ({_when(inc)}).",
                    )
                )
            else:
                actions.append(
                    (
                        5,
                        key,
                        f"Recalibrate {tag} at the next calibration round: it is drifting "
                        f"{direction}.",
                    )
                )

    for rec in r["reconciliation_baseline"]:
        adj = rec.get("mean_normalised_adjustment")
        if adj is not None and abs(adj) >= 2 and rec.get("measured") is not None:
            actions.append(
                (
                    5,
                    f"recon:{rec['variable']}",
                    f"Check {rec['description']}: in normal operation "
                    f"it disagrees with the other meters by {abs(adj):.1f} standard deviations.",
                )
            )

    q = r["data_quality"]
    data_notes = []
    for tag, stretches in (q.get("frozen_stretches") or {}).items():
        data_notes.append(
            f"{tag} did not change for 6 h or more ({len(stretches)} time"
            f"{'s' if len(stretches) > 1 else ''}): check the transmitter is not freezing"
        )
    for tag, frac in (q.get("bad_fraction") or {}).items():
        if frac >= 0.05:
            data_notes.append(f"{tag} had {frac * 100:.0f} % bad-quality samples")
    if data_notes:
        takeaways.append("**Data:** " + "; ".join(data_notes) + ".")

    seen, out = set(), []
    for _pri, key, text in sorted(actions, key=lambda a: a[0]):
        if key in seen:
            continue
        seen.add(key)
        out.append(text)
    if len(out) > MAX_ACTIONS:
        extra = len(out) - MAX_ACTIONS
        out = [
            *out[:MAX_ACTIONS],
            f"{extra} more lower-priority check{'s' if extra > 1 else ''} in the incident "
            "details below.",
        ]
    if not out:
        out = ["No follow-up needed from this balance."]
    return takeaways, out
