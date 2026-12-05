//! The sheet: ISO 5457 frame and ISO 7200 title block.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/sheet.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! Millimetres, Y up. The primitives are the same three shapes the symbol
//! library uses, so the canvas, print view and DXF share one description.

use crate::model::TitleBlock;
use crate::projection::{PlacedPrimitive, Point, TextAnchor};
use crate::wording::{Lang, caption, say};

/// Trimmed sheet sizes, landscape, in millimetres (`sheet.py::SIZES`).
pub const SIZES: &[(&str, f64, f64)] = &[
    ("A0", 1189.0, 841.0),
    ("A1", 841.0, 594.0),
    ("A2", 594.0, 420.0),
    ("A3", 420.0, 297.0),
    ("A4", 297.0, 210.0),
];

/// Left edge, for binding (ISO 5457).
pub const FILING_MARGIN: f64 = 20.0;
/// The other three edges.
pub const EDGE_MARGIN: f64 = 10.0;
/// Width of the zone-label band inside the frame.
pub const ZONE_BAND: f64 = 5.0;
/// Nominal zone pitch.
pub const ZONE_TARGET: f64 = 50.0;
/// Title block width.
pub const TB_W: f64 = 180.0;
/// Title block height.
pub const TB_H: f64 = 56.0;

fn line(points: Vec<(f64, f64)>, width: f64) -> PlacedPrimitive {
    PlacedPrimitive::Polyline {
        points: points.into_iter().map(|(x, y)| Point::new(x, y)).collect(),
        width,
        fill: None,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64, width: f64) -> PlacedPrimitive {
    line(
        vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)],
        width,
    )
}

fn text(x: f64, y: f64, value: &str, size: f64, anchor: TextAnchor, bold: bool) -> PlacedPrimitive {
    PlacedPrimitive::Text {
        at: Point::new(x, y),
        text: value.to_string(),
        height: size,
        rotation: 0.0,
        anchor,
        bold,
    }
}

/// The ISO name of this sheet, or the empty string for a non-standard size.
#[must_use]
pub fn size_of(width: f64, height: f64) -> &'static str {
    for (name, w, h) in SIZES {
        if (w - width).abs() < 1.0 && (h - height).abs() < 1.0 {
            return name;
        }
    }
    ""
}

/// `x, y, w, h` of the drawing frame: the area the P&ID may occupy.
#[must_use]
pub fn inner_frame(width: f64, height: f64) -> (f64, f64, f64, f64) {
    (
        FILING_MARGIN,
        EDGE_MARGIN,
        width - FILING_MARGIN - EDGE_MARGIN,
        height - 2.0 * EDGE_MARGIN,
    )
}

/// `x, y, w, h` of the title block with its revision table on top.
#[must_use]
pub fn title_block_box(width: f64, height: f64, title: &TitleBlock) -> (f64, f64, f64, f64) {
    let (x, y, w, _) = inner_frame(width, height);
    let revisions = title.revisions.iter().rev().take(5).count();
    (
        x + w - ZONE_BAND - TB_W,
        y + ZONE_BAND,
        TB_W,
        TB_H + if revisions == 0 {
            0.0
        } else {
            6.0 * (revisions as f64 + 1.0)
        },
    )
}

/// `sheet.py::_zones`: ISO 5457 zone grid, numbers left to right and letters
/// top to bottom.
#[must_use]
pub fn zones(x: f64, y: f64, w: f64, h: f64) -> Vec<PlacedPrimitive> {
    let cols = (w / ZONE_TARGET).round_ties_even().max(2.0) as i64;
    let rows = (h / ZONE_TARGET).round_ties_even().max(2.0) as i64;
    let cw = w / cols as f64;
    let ch = h / rows as f64;
    let mut out = Vec::new();
    for i in 0..cols {
        let cx = x + (i as f64 + 0.5) * cw;
        for ty in [y + ZONE_BAND / 2.0, y + h - ZONE_BAND / 2.0] {
            out.push(text(
                cx,
                ty - 0.9,
                &(i + 1).to_string(),
                2.5,
                TextAnchor::Middle,
                false,
            ));
        }
        if i > 0 {
            let xx = x + i as f64 * cw;
            out.push(line(vec![(xx, y), (xx, y + ZONE_BAND)], 0.25));
            out.push(line(vec![(xx, y + h - ZONE_BAND), (xx, y + h)], 0.25));
        }
    }
    for j in 0..rows {
        let cy = y + h - (j as f64 + 0.5) * ch;
        let letter = char::from(b'A' + u8::try_from(j).expect("a zone row holds a letter"));
        let value = letter.to_string();
        out.push(text(
            x + ZONE_BAND / 2.0,
            cy - 0.9,
            &value,
            2.5,
            TextAnchor::Middle,
            false,
        ));
        out.push(text(
            x + w - ZONE_BAND / 2.0,
            cy - 0.9,
            &value,
            2.5,
            TextAnchor::Middle,
            false,
        ));
        if j > 0 {
            let yy = y + h - j as f64 * ch;
            out.push(line(vec![(x, yy), (x + ZONE_BAND, yy)], 0.25));
            out.push(line(vec![(x + w - ZONE_BAND, yy), (x + w, yy)], 0.25));
        }
    }
    out.push(line(
        vec![
            (x + ZONE_BAND, y + ZONE_BAND),
            (x + w - ZONE_BAND, y + ZONE_BAND),
            (x + w - ZONE_BAND, y + h - ZONE_BAND),
            (x + ZONE_BAND, y + h - ZONE_BAND),
            (x + ZONE_BAND, y + ZONE_BAND),
        ],
        0.25,
    ));
    out
}

/// `sheet.py::_centring_marks`.
#[must_use]
pub fn centring_marks(width: f64, height: f64) -> Vec<PlacedPrimitive> {
    vec![
        line(vec![(width / 2.0, 0.0), (width / 2.0, EDGE_MARGIN)], 0.5),
        line(
            vec![(width / 2.0, height), (width / 2.0, height - EDGE_MARGIN)],
            0.5,
        ),
        line(
            vec![(0.0, height / 2.0), (FILING_MARGIN, height / 2.0)],
            0.5,
        ),
        line(
            vec![(width, height / 2.0), (width - EDGE_MARGIN, height / 2.0)],
            0.5,
        ),
    ]
}

#[allow(clippy::too_many_arguments)]
fn cell(
    out: &mut Vec<PlacedPrimitive>,
    cx: f64,
    cy: f64,
    cw: f64,
    ch: f64,
    label: &str,
    value: &str,
    vsize: f64,
    vbold: bool,
    lang: Lang,
) {
    out.push(rect(cx, cy, cw, ch, 0.25));
    out.push(text(
        cx + 1.5,
        cy + ch - 3.4,
        &caption(label, lang),
        2.1,
        TextAnchor::Start,
        false,
    ));
    let shown = if value.is_empty() { "—" } else { value };
    out.push(text(
        cx + 1.5,
        cy + 1.6,
        shown,
        vsize,
        TextAnchor::Start,
        vbold,
    ));
}

/// `sheet.py::_title_block`: 180 × 56 mm, bottom-right of the frame.
#[must_use]
pub fn title_block(
    x: f64,
    y: f64,
    title: &TitleBlock,
    size_name: &str,
    lang: Lang,
) -> Vec<PlacedPrimitive> {
    let mut out = vec![rect(x, y, TB_W, TB_H, 0.5)];
    let col = TB_W / 4.0;
    for (i, (label, value)) in [
        ("设计", title.designer.as_str()),
        ("校核", title.checker.as_str()),
        ("审核", title.reviewer.as_str()),
        ("批准", title.approver.as_str()),
    ]
    .into_iter()
    .enumerate()
    {
        cell(
            &mut out,
            x + i as f64 * col,
            y,
            col,
            9.0,
            label,
            value,
            2.6,
            false,
            lang,
        );
    }
    for (i, (label, value)) in [
        ("版次", title.revision.as_str()),
        ("日期", title.date.as_str()),
        ("比例", title.scale.as_str()),
        ("张次", title.sheet.as_str()),
    ]
    .into_iter()
    .enumerate()
    {
        cell(
            &mut out,
            x + i as f64 * col,
            y + 9.0,
            col,
            9.0,
            label,
            value,
            2.6,
            false,
            lang,
        );
    }
    cell(
        &mut out,
        x,
        y + 18.0,
        TB_W - 80.0,
        11.0,
        "装置/单元",
        &title.plant,
        2.8,
        false,
        lang,
    );
    cell(
        &mut out,
        x + TB_W - 80.0,
        y + 18.0,
        80.0,
        11.0,
        "图号",
        &title.drawing_no,
        3.6,
        true,
        lang,
    );
    let shown_title = if title.title == TitleBlock::default().title {
        say(&title.title, lang)
    } else {
        title.title.clone()
    };
    cell(
        &mut out,
        x,
        y + 29.0,
        TB_W,
        11.0,
        "图名",
        &shown_title,
        3.4,
        true,
        lang,
    );
    cell(
        &mut out,
        x,
        y + 40.0,
        TB_W - 100.0,
        16.0,
        "项目",
        &title.project,
        3.0,
        false,
        lang,
    );
    cell(
        &mut out,
        x + TB_W - 100.0,
        y + 40.0,
        40.0,
        16.0,
        "项目号",
        &title.project_no,
        3.0,
        false,
        lang,
    );
    cell(
        &mut out,
        x + TB_W - 60.0,
        y + 40.0,
        60.0,
        16.0,
        "业主",
        &title.owner,
        3.4,
        true,
        lang,
    );
    let label = if size_name.is_empty() {
        "DEXPI native".to_string()
    } else {
        format!("DEXPI native   {size_name}")
    };
    out.push(text(
        x + TB_W - 1.5,
        y + 41.6,
        &label,
        1.8,
        TextAnchor::End,
        false,
    ));
    out
}

/// `sheet.py::_revision_table`: last five rows, newest at the bottom.
#[must_use]
pub fn revision_table(x: f64, y: f64, title: &TitleBlock, lang: Lang) -> Vec<PlacedPrimitive> {
    if title.revisions.is_empty() {
        return Vec::new();
    }
    let start = title.revisions.len().saturating_sub(5);
    let rows = &title.revisions[start..];
    let rh = 6.0;
    let widths = [18.0, 28.0, 104.0, 30.0];
    let mut out = vec![rect(x, y, TB_W, rh * (rows.len() as f64 + 1.0), 0.35)];
    let mut values: Vec<[String; 4]> = Vec::with_capacity(rows.len() + 1);
    values.push([
        say("版次", lang),
        say("日期", lang),
        say("说明", lang),
        say("签字", lang),
    ]);
    for row in rows.iter().rev() {
        values.push([
            row.get("rev").cloned().unwrap_or_default(),
            row.get("date").cloned().unwrap_or_default(),
            row.get("note").cloned().unwrap_or_default(),
            row.get("by").cloned().unwrap_or_default(),
        ]);
    }
    for (r, row) in values.iter().enumerate() {
        let ry = y + rh * (rows.len() - r) as f64;
        let mut cx = x;
        for (width, value) in widths.iter().zip(row) {
            out.push(rect(cx, ry, *width, rh, 0.25));
            out.push(text(
                cx + 1.5,
                ry + 1.8,
                value,
                2.3,
                TextAnchor::Start,
                r == 0,
            ));
            cx += width;
        }
    }
    out
}

/// `sheet.py::primitives`: the whole sheet in model coordinates.
#[must_use]
pub fn primitives(width: f64, height: f64, title: &TitleBlock, lang: Lang) -> Vec<PlacedPrimitive> {
    let size_name = size_of(width, height);
    let (x, y, w, h) = inner_frame(width, height);
    let mut out = vec![rect(0.5, 0.5, width - 1.0, height - 1.0, 0.25)];
    out.extend(centring_marks(width, height));
    out.push(rect(x, y, w, h, 0.7));
    out.extend(zones(x, y, w, h));
    let tbx = x + w - ZONE_BAND - TB_W;
    let tby = y + ZONE_BAND;
    out.extend(title_block(tbx, tby, title, size_name, lang));
    out.extend(revision_table(tbx, tby + TB_H, title, lang));
    out
}

/// `sheet.py::zone_of`: which grid zone a point falls in, e.g. `F5`.
#[must_use]
pub fn zone_of(x: f64, y: f64, width: f64, height: f64) -> String {
    let (fx, fy, fw, fh) = inner_frame(width, height);
    let cols = (fw / ZONE_TARGET).round_ties_even().max(2.0) as i64;
    let rows = (fh / ZONE_TARGET).round_ties_even().max(2.0) as i64;
    let col = ((x - fx) / (fw / cols as f64)).trunc() as i64 + 1;
    let row = ((fy + fh - y) / (fh / rows as f64)).trunc() as i64;
    let col = col.clamp(1, cols);
    let row = row.clamp(0, rows - 1);
    format!(
        "{}{}",
        char::from(b'A' + u8::try_from(row).expect("a zone row holds a letter")),
        col
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_a3_frame_is_the_documented_rectangle() {
        assert_eq!(size_of(420.0, 297.0), "A3");
        assert_eq!(inner_frame(420.0, 297.0), (20.0, 10.0, 390.0, 277.0));
    }

    #[test]
    fn a_title_block_with_revisions_grows_upward() {
        let mut title = TitleBlock {
            drawing_no: "PID-001".to_string(),
            ..TitleBlock::default()
        };
        assert_eq!(title_block_box(420.0, 297.0, &title).3, TB_H);
        title.revisions.push(Default::default());
        assert_eq!(title_block_box(420.0, 297.0, &title).3, TB_H + 12.0);
    }

    #[test]
    fn a_zone_is_a_letter_and_a_number() {
        assert_eq!(zone_of(0.0, 0.0, 420.0, 297.0), "F1");
        assert_eq!(zone_of(420.0, 297.0, 420.0, 297.0), "A8");
        assert_eq!(zone_of(210.0, 148.5, 420.0, 297.0), "D4");
    }

    #[test]
    fn the_sheet_has_its_frame_and_title_block() {
        let title = TitleBlock {
            drawing_no: "PID-001".to_string(),
            ..TitleBlock::default()
        };
        let prims = primitives(420.0, 297.0, &title, Lang::Zh);
        assert!(prims.len() > 100);
        assert!(
            prims
                .iter()
                .any(|p| matches!(p, PlacedPrimitive::Text { .. }))
        );
    }
}
