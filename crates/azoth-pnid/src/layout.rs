//! Jumps, labels and the scene the renderers share.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/layout.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! Millimetres, Y up. The placement is deterministic: items are considered in
//! drawing order, and each label becomes an obstacle for the next.

use std::collections::BTreeMap;

use crate::marks::nozzle_symbol;
use crate::model::{Item, Pipe, PnidDocument};
use crate::projection::{PlacedPrimitive, Point, TextAnchor};
use crate::symbol::{self, SymbolKind, SymbolSpec};

/// mm; ISO 10628 leaves the jump size open.
pub const JUMP_RADIUS: f64 = 1.6;
/// Keep a jump this far from a bend or an end.
pub const JUMP_CLEAR: f64 = 3.0;
/// A label wants this much air around it. `layout.py` assigns 1.6 after the
/// first definition; the later value is the one both label passes read.
pub const LABEL_GAP: f64 = 1.6;
/// Line-number text height, mm.
pub const LABEL_SIZE: f64 = 2.6;
/// Clear of the pipe a line number belongs to.
const LINE_GAP: f64 = 1.6;
/// Where along a run to try, as a fraction.
const ALONG: [f64; 5] = [0.5, 0.35, 0.65, 0.22, 0.78];

type PointPair = (f64, f64);
type Segment = (PointPair, PointPair);
type Rect = (f64, f64, f64, f64);

/// Where a label goes (`layout.py::LabelSpot`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelSpot {
    pub x: f64,
    pub y: f64,
    pub anchor: TextAnchor,
}

impl LabelSpot {
    fn middle(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            anchor: TextAnchor::Middle,
        }
    }
}

/// Every place two pipes cross, and which of them hops.
#[derive(Debug, Clone, PartialEq)]
pub struct Crossing {
    pub a: String,
    pub b: String,
    pub point: PointPair,
    pub jumper: Option<String>,
}

fn intersect(a1: PointPair, a2: PointPair, b1: PointPair, b2: PointPair) -> Option<PointPair> {
    let (x1, y1) = a1;
    let (x2, y2) = a2;
    let (x3, y3) = b1;
    let (x4, y4) = b2;
    let den = (x2 - x1) * (y4 - y3) - (y2 - y1) * (x4 - x3);
    if den.abs() < 1e-9 {
        return None;
    }
    let t = ((x3 - x1) * (y4 - y3) - (y3 - y1) * (x4 - x3)) / den;
    let u = ((x3 - x1) * (y2 - y1) - (y3 - y1) * (x2 - x1)) / den;
    if !(0.0 < t && t < 1.0 && 0.0 < u && u < 1.0) {
        return None;
    }
    Some((x1 + t * (x2 - x1), y1 + t * (y2 - y1)))
}

fn horizontal(a: PointPair, b: PointPair) -> bool {
    (a.1 - b.1).abs() < (a.0 - b.0).abs()
}

fn far_enough(p: PointPair, a: PointPair, b: PointPair) -> bool {
    distance(p, a) > JUMP_CLEAR + JUMP_RADIUS && distance(p, b) > JUMP_CLEAR + JUMP_RADIUS
}

fn distance(a: PointPair, b: PointPair) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// `layout.py::_crossings`.
#[must_use]
pub fn crossings(drawing: &PnidDocument) -> Vec<Crossing> {
    let routes = drawing.routes();
    let pipes: Vec<&Pipe> = drawing.pipes.iter().collect();
    let mut out = Vec::new();
    for (i, pa) in pipes.iter().enumerate() {
        for pb in pipes.iter().skip(i + 1) {
            let (Some(run_a), Some(run_b)) = (routes.get(&pa.id), routes.get(&pb.id)) else {
                continue;
            };
            for segments_a in run_a.windows(2) {
                for segments_b in run_b.windows(2) {
                    let a = (segments_a[0], segments_a[1]);
                    let b = (segments_b[0], segments_b[1]);
                    let Some(point) = intersect(a.0, a.1, b.0, b.1) else {
                        continue;
                    };
                    let a_h = horizontal(a.0, a.1);
                    let b_h = horizontal(b.0, b.1);
                    let mut jumper = None;
                    if a_h != b_h {
                        let first = if a_h { (&pa.id, a) } else { (&pb.id, b) };
                        let second = if a_h { (&pb.id, b) } else { (&pa.id, a) };
                        for (pid, segment) in [first, second] {
                            if far_enough(point, segment.0, segment.1) {
                                jumper = Some(pid.clone());
                                break;
                            }
                        }
                    }
                    out.push(Crossing {
                        a: pa.id.clone(),
                        b: pb.id.clone(),
                        point,
                        jumper,
                    });
                }
            }
        }
    }
    out
}

/// Where each pipe hops over another, keyed by pipe id.
#[must_use]
pub fn jump_points(drawing: &PnidDocument) -> BTreeMap<String, Vec<PointPair>> {
    let mut out: BTreeMap<String, Vec<PointPair>> = drawing
        .pipes
        .iter()
        .map(|pipe| (pipe.id.clone(), Vec::new()))
        .collect();
    for crossing in crossings(drawing) {
        if let Some(jumper) = crossing.jumper {
            out.entry(jumper).or_default().push(crossing.point);
        }
    }
    out
}

/// Crossings drawn as a plain cross because neither line can hop there.
#[must_use]
pub fn unbridged_crossings(drawing: &PnidDocument) -> Vec<(String, String, PointPair)> {
    crossings(drawing)
        .into_iter()
        .filter(|crossing| crossing.jumper.is_none())
        .map(|crossing| (crossing.a, crossing.b, crossing.point))
        .collect()
}

fn on_segment(p: PointPair, a: PointPair, b: PointPair) -> bool {
    (distance(a, p) + distance(p, b) - distance(a, b)).abs() < 0.05
}

/// The run as polylines and arcs, with a half-circle at every jump.
#[must_use]
pub fn pipe_primitives(points: &[PointPair], jumps: &[PointPair]) -> Vec<PlacedPrimitive> {
    if jumps.is_empty() {
        return vec![PlacedPrimitive::Polyline {
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            width: 0.5,
            fill: None,
        }];
    }
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let is_horizontal = horizontal(a, b);
        let mut on: Vec<PointPair> = jumps
            .iter()
            .copied()
            .filter(|&jump| on_segment(jump, a, b))
            .collect();
        on.sort_by(|left, right| {
            distance(a, *left)
                .partial_cmp(&distance(a, *right))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut cursor = a;
        for jump in on {
            let sign = if (if is_horizontal { b.0 - a.0 } else { b.1 - a.1 }) > 0.0 {
                1.0
            } else {
                -1.0
            };
            let (start, end, start_angle, end_angle) = if is_horizontal {
                (
                    (jump.0 - sign * JUMP_RADIUS, jump.1),
                    (jump.0 + sign * JUMP_RADIUS, jump.1),
                    0.0,
                    180.0,
                )
            } else {
                (
                    (jump.0, jump.1 - sign * JUMP_RADIUS),
                    (jump.0, jump.1 + sign * JUMP_RADIUS),
                    270.0,
                    90.0,
                )
            };
            out.push(PlacedPrimitive::Polyline {
                points: vec![Point::new(cursor.0, cursor.1), Point::new(start.0, start.1)],
                width: 0.5,
                fill: None,
            });
            out.push(PlacedPrimitive::Arc {
                center: Point::new(jump.0, jump.1),
                radius: JUMP_RADIUS,
                start: start_angle,
                end: end_angle,
                width: 0.5,
            });
            cursor = end;
        }
        out.push(PlacedPrimitive::Polyline {
            points: vec![Point::new(cursor.0, cursor.1), Point::new(b.0, b.1)],
            width: 0.5,
            fill: None,
        });
    }
    out.retain(|primitive| match primitive {
        PlacedPrimitive::Arc { .. } => true,
        PlacedPrimitive::Polyline { points, .. } => {
            points.len() > 1
                && distance((points[0].x, points[0].y), (points[1].x, points[1].y)) > 1e-6
        }
        _ => true,
    });
    out
}

fn boxed(x: f64, y: f64, w: f64, h: f64) -> Rect {
    (x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0)
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// About how wide a line prints: a CJK character is square, Latin 0.6 of its
/// height.
#[must_use]
pub fn text_width(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|ch| {
            if ch as u32 >= 0x2E80 {
                size
            } else {
                size * 0.6
            }
        })
        .sum()
}

/// A symbol's box as placed: turned and mirrored with it.
#[must_use]
pub fn turned_bbox(spec: &SymbolSpec, item: &Item) -> Rect {
    let bbox = spec.bbox();
    let corners = [
        (bbox.min_x, bbox.min_y),
        (bbox.max_x, bbox.min_y),
        (bbox.max_x, bbox.max_y),
        (bbox.min_x, bbox.max_y),
    ];
    let placed: Vec<PointPair> = corners
        .iter()
        .map(|&(x, y)| symbol::place_point(x, y, item.rotation, item.mirrored))
        .collect();
    (
        placed.iter().map(|p| p.0).fold(f64::INFINITY, f64::min),
        placed.iter().map(|p| p.1).fold(f64::INFINITY, f64::min),
        placed.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max),
        placed.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max),
    )
}

fn nozzle_boxes(drawing: &PnidDocument) -> Vec<Rect> {
    let mut out = Vec::new();
    for item in &drawing.items {
        if item.kind != SymbolKind::Equipment {
            continue;
        }
        for port in &item.ports {
            let Some(nozzle) = symbol::get(nozzle_symbol(port.nozzle_class.as_deref())) else {
                continue;
            };
            let bbox = nozzle.bbox();
            let (px, py) = item.xy(port);
            let angle = item.port_angle(port);
            let corners = [
                (bbox.min_x, bbox.min_y),
                (bbox.max_x, bbox.min_y),
                (bbox.max_x, bbox.max_y),
                (bbox.min_x, bbox.max_y),
            ];
            let placed: Vec<PointPair> = corners
                .iter()
                .map(|&(x, y)| {
                    let (rx, ry) = symbol::rotate_point(x, y, angle);
                    (px + rx, py + ry)
                })
                .collect();
            out.push((
                placed.iter().map(|p| p.0).fold(f64::INFINITY, f64::min),
                placed.iter().map(|p| p.1).fold(f64::INFINITY, f64::min),
                placed.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max),
                placed.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max),
            ));
        }
    }
    out
}

fn segment_in_box(a: PointPair, b: PointPair, rect: Rect) -> bool {
    if (a.1 - b.1).abs() < 1e-6 {
        return rect.1 < a.1 && a.1 < rect.3 && a.0.max(b.0) > rect.0 && a.0.min(b.0) < rect.2;
    }
    if (a.0 - b.0).abs() < 1e-6 {
        return rect.0 < a.0 && a.0 < rect.2 && a.1.max(b.1) > rect.1 && a.1.min(b.1) < rect.3;
    }
    false
}

fn cuts(p: PointPair, q: PointPair, a: PointPair, b: PointPair, near: f64) -> bool {
    let (px, py) = p;
    let (qx, qy) = q;
    let is_horizontal = (a.1 - b.1).abs() < 1e-6;
    if !is_horizontal && (a.0 - b.0).abs() > 1e-6 {
        return false;
    }
    let (lo, hi) = if is_horizontal {
        (a.0.min(b.0), a.0.max(b.0))
    } else {
        (a.1.min(b.1), a.1.max(b.1))
    };
    let (at, start, end) = if is_horizontal {
        (a.1, py, qy)
    } else {
        (a.0, px, qx)
    };
    if (start - at) * (end - at) >= 0.0 {
        return false;
    }
    let t = (at - start) / (end - start);
    let along = if is_horizontal {
        px + t * (qx - px)
    } else {
        py + t * (qy - py)
    };
    if !(lo < along && along < hi) {
        return false;
    }
    (t * (qx - px)).hypot(t * (qy - py)) > near
}

fn through(p: PointPair, q: PointPair, rect: Rect) -> bool {
    let (x0, y0, x1, y1) = rect;
    if x0 <= p.0 && p.0 <= x1 && y0 <= p.1 && p.1 <= y1 {
        return false;
    }
    let mut lo: f64 = 0.0;
    let mut hi: f64 = 1.0;
    for (start, delta, a, b) in [(p.0, q.0 - p.0, x0, x1), (p.1, q.1 - p.1, y0, y1)] {
        if delta.abs() < 1e-9 {
            if !(a < start && start < b) {
                return false;
            }
            continue;
        }
        let (t0, t1) = ((a - start) / delta, (b - start) / delta);
        lo = lo.max(t0.min(t1));
        hi = hi.min(t0.max(t1));
    }
    lo < hi
}

fn label_box(spot: LabelSpot, text: &str, size: f64) -> Rect {
    let width = text.chars().count() as f64 * size * 0.60;
    let (x0, x1) = match spot.anchor {
        TextAnchor::Start => (spot.x, spot.x + width),
        TextAnchor::End => (spot.x - width, spot.x),
        TextAnchor::Middle => (spot.x - width / 2.0, spot.x + width / 2.0),
    };
    (x0, spot.y - size / 2.0, x1, spot.y + size / 2.0)
}

fn candidates(segment: Segment) -> Vec<LabelSpot> {
    let ((ax, ay), (bx, by)) = segment;
    let vertical = (ax - bx).abs() < 1e-6;
    let mut out = Vec::new();
    for fraction in ALONG {
        let px = ax + (bx - ax) * fraction;
        let py = ay + (by - ay) * fraction;
        if vertical {
            out.push(LabelSpot {
                x: px + LINE_GAP,
                y: py,
                anchor: TextAnchor::Start,
            });
            out.push(LabelSpot {
                x: px - LINE_GAP,
                y: py,
                anchor: TextAnchor::End,
            });
        } else {
            out.push(LabelSpot::middle(px, py + LINE_GAP));
            out.push(LabelSpot::middle(px, py - LINE_GAP - LABEL_SIZE));
        }
    }
    out
}

/// The longest straight of a run and which way it runs.
#[must_use]
pub fn longest_run(points: &[PointPair]) -> (f64, Option<Segment>) {
    let mut best = -1.0;
    let mut segment = None;
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let length = (a.0 - b.0).abs() + (a.1 - b.1).abs();
        if length > best {
            best = length;
            segment = Some((a, b));
        }
    }
    (best, segment)
}

/// `layout.py::label_spots`: where each item's tag goes.
#[must_use]
pub fn label_spots(drawing: &PnidDocument) -> BTreeMap<String, LabelSpot> {
    let routes = drawing.routes();
    let mut obstacles = Vec::new();
    let mut specs: BTreeMap<&str, &SymbolSpec> = BTreeMap::new();
    for item in &drawing.items {
        let Some(spec) = symbol::get(&item.dexpi_class) else {
            continue;
        };
        specs.insert(&item.id, spec);
        if item.dexpi_class == "PipeTee" {
            obstacles.push((item.x - 1.0, item.y - 1.0, item.x + 1.0, item.y + 1.0));
            continue;
        }
        let (min_x, min_y, max_x, max_y) = turned_bbox(spec, item);
        obstacles.push((
            item.x + min_x,
            item.y + min_y,
            item.x + max_x,
            item.y + max_y,
        ));
    }
    let symbols = obstacles.clone();
    obstacles.extend(nozzle_boxes(drawing));
    let mut pipes: Vec<Segment> = Vec::new();
    for points in routes.values() {
        pipes.extend(points.windows(2).map(|pair| (pair[0], pair[1])));
    }

    let mut spots = BTreeMap::new();
    for item in &drawing.items {
        let Some(spec) = specs.get(item.id.as_str()).copied() else {
            continue;
        };
        let Some(tag) = item.tag.as_deref() else {
            continue;
        };
        if spec.kind == SymbolKind::Annotation || tag.is_empty() {
            continue;
        }
        let size = if spec.kind == SymbolKind::Equipment {
            3.4
        } else {
            2.8
        };
        let width =
            (tag.chars().count() as f64 * size * 0.62).max(text_width(tag, size)) + LABEL_GAP;
        let height = size + LABEL_GAP;
        let (min_x, min_y, max_x, max_y) = turned_bbox(spec, item);
        let aside = (width / 2.0).max(max_x).max(-min_x) + 2.0;
        let reach = max_x.max(-min_x).max(max_y).max(-min_y) + 0.5;
        let below = spec.kind == SymbolKind::Equipment && !spec.label_above;
        let first = if below {
            (item.x, item.y + (min_y - height / 2.0 - 1.5))
        } else {
            (item.x, item.y + (max_y + height / 2.0 + 1.0))
        };
        let second = if below {
            (item.x, item.y + (max_y + height / 2.0 + 1.0))
        } else {
            (item.x, item.y + (min_y - height / 2.0 - 1.5))
        };
        let mut choices = vec![
            (first, TextAnchor::Middle),
            (second, TextAnchor::Middle),
            (
                (item.x + max_x + width / 2.0 + 1.5, item.y),
                TextAnchor::Middle,
            ),
            (
                (item.x + min_x - width / 2.0 - 1.5, item.y),
                TextAnchor::Middle,
            ),
            ((item.x + aside, first.1), TextAnchor::Middle),
            ((item.x - aside, first.1), TextAnchor::Middle),
            ((item.x + aside, second.1), TextAnchor::Middle),
            ((item.x - aside, second.1), TextAnchor::Middle),
        ];
        for step in 1..=2 {
            for row in [first, second] {
                let offset = if row.1 > item.y {
                    step as f64 * height
                } else {
                    -(step as f64) * height
                };
                choices.push(((item.x, row.1 + offset), TextAnchor::Middle));
            }
        }
        for step in [2.5, 5.0, 7.5, 10.0, 12.5, 15.0, 20.0, 25.0] {
            for (side, _extent) in [(-1.0, -min_x), (1.0, max_x)] {
                choices.push((
                    (item.x + side * (reach + width / 2.0 + 1.5 + step), item.y),
                    TextAnchor::Middle,
                ));
            }
        }
        let mut chosen = choices[0];
        let mut best: Option<f64> = None;
        for (at, anchor) in choices {
            let rect = boxed(at.0, at.1, width, height);
            let mut score = 0.0;
            score += 1000.0 * obstacles.iter().filter(|&&o| overlap(rect, o)).count() as f64;
            score += 60.0
                * pipes
                    .iter()
                    .filter(|&&(a, b)| segment_in_box(a, b, rect))
                    .count() as f64;
            score += 60.0
                * pipes
                    .iter()
                    .filter(|&&(a, b)| cuts((item.x, item.y), at, a, b, reach))
                    .count() as f64;
            score += 200.0
                * symbols
                    .iter()
                    .filter(|&&o| through((item.x, item.y), at, o))
                    .count() as f64;
            if best.is_none_or(|value| score < value) {
                chosen = (at, anchor);
                best = Some(score);
            }
            if score == 0.0 {
                break;
            }
        }
        let spot = LabelSpot {
            x: chosen.0.0,
            y: chosen.0.1,
            anchor: chosen.1,
        };
        spots.insert(item.id.clone(), spot);
        obstacles.push(boxed(spot.x, spot.y, width, height));
    }
    spots
}

/// `layout.py::pipe_label_text`: fluid-line-DN, without repeating a fluid
/// prefix the line number already carries.
#[must_use]
pub fn pipe_label_text(pipe: &Pipe) -> String {
    let line = pipe.line_number.clone().unwrap_or_default();
    let fluid = pipe.fluid_code.clone().unwrap_or_default();
    let mut bits: Vec<String> = Vec::new();
    if !(fluid.is_empty() || line.starts_with(&fluid)) {
        bits.push(fluid);
    }
    bits.push(line);
    if let Some(dn) = pipe.dn.as_deref().filter(|value| !value.is_empty()) {
        bits.push(format!("DN{dn}"));
    }
    bits.retain(|bit| !bit.is_empty());
    bits.join("-")
}

fn obstacle_boxes(drawing: &PnidDocument) -> Vec<Rect> {
    let mut out = Vec::new();
    for item in &drawing.items {
        let Some(spec) = symbol::get(&item.dexpi_class) else {
            continue;
        };
        let bbox = spec.bbox();
        out.push((
            item.x + bbox.min_x,
            item.y + bbox.min_y,
            item.x + bbox.max_x,
            item.y + bbox.max_y,
        ));
    }
    let tags = label_spots(drawing);
    for item in &drawing.items {
        let Some(spot) = tags.get(&item.id) else {
            continue;
        };
        let Some(tag) = item.tag.as_deref().filter(|value| !value.is_empty()) else {
            continue;
        };
        let Some(spec) = symbol::get(&item.dexpi_class) else {
            continue;
        };
        let size = if spec.kind == SymbolKind::Equipment {
            3.4
        } else {
            2.8
        };
        out.push(boxed(
            spot.x,
            spot.y,
            tag.chars().count() as f64 * size * 0.62,
            size,
        ));
    }
    out.extend(nozzle_boxes(drawing));
    out
}

/// One label per line number, on its longest run.
#[must_use]
pub fn lettered_pipes(drawing: &PnidDocument) -> BTreeMap<String, LabelSpot> {
    let routes = drawing.routes();
    let mut chosen: BTreeMap<String, (f64, String, Segment)> = BTreeMap::new();
    for pipe in &drawing.pipes {
        let Some(points) = routes.get(&pipe.id) else {
            continue;
        };
        let (length, segment) = longest_run(points);
        let Some(segment) = segment else {
            continue;
        };
        if length < 18.0 {
            continue;
        }
        let key = pipe.line_number.clone().unwrap_or_else(|| pipe.id.clone());
        let replace = chosen
            .get(&key)
            .is_none_or(|(old_length, _, _)| length > *old_length);
        if replace {
            chosen.insert(key, (length, pipe.id.clone(), segment));
        }
    }
    let obstacles = obstacle_boxes(drawing);
    let mut crossings = Vec::new();
    for pipe in &drawing.pipes {
        if let Some(points) = routes.get(&pipe.id) {
            for pair in points.windows(2) {
                crossings.push((pipe.id.clone(), pair[0], pair[1]));
            }
        }
    }
    let mut entries: Vec<(f64, String, Segment)> = chosen.into_values().collect();
    entries.sort_by(|left, right| left.1.cmp(&right.1));
    let mut out = BTreeMap::new();
    let mut taken: Vec<Rect> = Vec::new();
    for (_, pipe_id, segment) in entries {
        let Some(pipe) = drawing.pipes.iter().find(|pipe| pipe.id == pipe_id) else {
            continue;
        };
        let text = pipe_label_text(pipe);
        let mut best = None;
        let mut best_score: Option<f64> = None;
        for spot in candidates(segment) {
            let rect = label_box(spot, &text, LABEL_SIZE);
            let mut score = 0.0;
            score += 1000.0 * obstacles.iter().filter(|&&o| overlap(rect, o)).count() as f64;
            score += 400.0 * taken.iter().filter(|&&o| overlap(rect, o)).count() as f64;
            score += 60.0
                * crossings
                    .iter()
                    .filter(|(qid, a, b)| qid != &pipe_id && segment_in_box(*a, *b, rect))
                    .count() as f64;
            if best_score.is_none_or(|value| score < value) {
                best = Some(spot);
                best_score = Some(score);
            }
            if score == 0.0 {
                break;
            }
        }
        if let Some(spot) = best {
            out.insert(pipe_id, spot);
            taken.push(label_box(spot, &text, LABEL_SIZE));
        }
    }
    out
}

/// The pipe ids `lettered_pipes` chose, for callers that only need membership.
#[must_use]
pub fn lettered_ids(drawing: &PnidDocument) -> std::collections::BTreeSet<String> {
    lettered_pipes(drawing).into_keys().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_number_keeps_its_fluid_once() {
        let pipe = Pipe {
            id: "p".to_string(),
            from_item: "a".to_string(),
            from_port: "out".to_string(),
            to_item: "b".to_string(),
            to_port: "in".to_string(),
            line_number: Some("L-101".to_string()),
            fluid_code: Some("P".to_string()),
            dn: Some("50".to_string()),
            piping_class: None,
            insulation: None,
            slope: None,
            material: None,
            design_p: None,
            design_t: None,
            line: None,
            inferred_end: None,
            attrs: BTreeMap::new(),
            route_points: None,
            route_anchor: None,
        };
        assert_eq!(pipe_label_text(&pipe), "P-L-101-DN50");
    }

    #[test]
    fn a_short_run_gets_no_label() {
        let (length, segment) = longest_run(&[(0.0, 0.0), (10.0, 0.0)]);
        assert_eq!(length, 10.0);
        assert_eq!(segment, Some(((0.0, 0.0), (10.0, 0.0))));
    }
}
