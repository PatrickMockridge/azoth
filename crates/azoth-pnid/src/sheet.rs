//! The sheet: ISO 5457 frame and ISO 7200 title block.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/sheet.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! Millimetres, Y up. The frame primitives are added with the renderer; this
//! module holds the sizes, margins and boxes every renderer has to agree on.

use crate::model::TitleBlock;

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
}
