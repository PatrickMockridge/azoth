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
use crate::model::{Bubble, Item, Note, Pipe, PnidDocument, Trip};
use crate::projection::{PlacedPrimitive, Point, TextAnchor};
use crate::routing::{self, Obstacle};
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

/// The instrument bubble is a 10 mm circle (`layout.py::BUBBLE_R`).
pub const BUBBLE_R: f64 = 5.0;
/// Half the interlock diamond's diagonal.
pub const INTERLOCK_R: f64 = 6.5;
/// The voting box below its function.
pub const VOTE_GAP: f64 = 3.0;
/// The voting box height.
pub const VOTE_H: f64 = 6.0;
/// The electrical-action box height.
pub const TRIP_H: f64 = 6.0;
/// The diaphragm circle.
pub const ACTUATOR_R: f64 = 4.5;
/// The signal-line grid.
const LINE_GRID: f64 = 2.5;
/// Where a control valve's own bubble goes when it is free.
pub const VALVE_BUBBLE_AT: (f64, f64) = (18.0, 16.0);
const VALVE_BUBBLE_TRIES: [(f64, f64); 11] = [
    (18.0, 16.0),
    (-18.0, 16.0),
    (18.0, 21.0),
    (18.0, -16.0),
    (-18.0, -16.0),
    (28.0, 16.0),
    (-28.0, 16.0),
    (0.0, 28.0),
    (18.0, 28.0),
    (-18.0, 28.0),
    (0.0, -18.0),
];
const SHIFTS: [f64; 9] = [0.0, 5.0, -5.0, 10.0, -10.0, 15.0, -15.0, 20.0, -20.0];
const PARALLEL_GAP: f64 = 8.0;

/// A line between an instrument bubble and the plant (`layout.py::SignalLine`).
#[derive(Debug, Clone, PartialEq)]
pub struct SignalLine {
    pub kind: &'static str,
    pub bubble: String,
    pub other: String,
    pub points: Vec<PointPair>,
    pub link: Option<String>,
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

/// `layout.py::function_box`.
#[must_use]
pub fn function_box(bubble: &Bubble) -> Rect {
    let radius = if bubble.interlock() {
        INTERLOCK_R
    } else {
        BUBBLE_R
    };
    (
        bubble.x - radius,
        bubble.y - radius,
        bubble.x + radius,
        bubble.y + radius,
    )
}

/// Which side of its function a vote is drawn on.
#[must_use]
pub fn vote_side(drawing: &PnidDocument, bubble: &Bubble) -> &'static str {
    let mut ys = Vec::new();
    for signal in &drawing.signals {
        if signal.target != bubble.id {
            continue;
        }
        if let Some(source) = drawing.bubble(&signal.source) {
            ys.push(source.y);
        } else if let Some(item) = drawing.get(&signal.source) {
            ys.push(item.y);
        } else if let Some(trip) = drawing.trips.iter().find(|trip| trip.id == signal.source) {
            ys.push(trip.y);
        }
    }
    if !ys.is_empty() && ys.iter().sum::<f64>() / ys.len() as f64 > bubble.y {
        "above"
    } else {
        "below"
    }
}

/// The box a vote is drawn in, between its function and its inputs.
#[must_use]
pub fn voting_box(bubble: &Bubble, drawing: Option<&PnidDocument>) -> Option<Rect> {
    let voting = bubble.voting.as_deref()?;
    let width = 16.0_f64.max(text_width(voting, 2.6) + 4.0);
    let (_, y0, _, y1) = function_box(bubble);
    if drawing.is_some_and(|drawing| vote_side(drawing, bubble) == "above") {
        Some((
            bubble.x - width / 2.0,
            y1 + VOTE_GAP,
            bubble.x + width / 2.0,
            y1 + VOTE_GAP + VOTE_H,
        ))
    } else {
        Some((
            bubble.x - width / 2.0,
            y0 - VOTE_GAP - VOTE_H,
            bubble.x + width / 2.0,
            y0 - VOTE_GAP,
        ))
    }
}

/// The short stroke between a vote and its function.
#[must_use]
pub fn vote_stem(bubble: &Bubble, vote: Rect) -> (PointPair, PointPair) {
    let (_, fy0, _, fy1) = function_box(bubble);
    if vote.1 > bubble.y {
        ((bubble.x, vote.1), (bubble.x, fy1))
    } else {
        ((bubble.x, vote.3), (bubble.x, fy0))
    }
}

/// The box a trip is written in.
#[must_use]
pub fn trip_box(trip: &Trip) -> Rect {
    let width = text_width(&trip.text, 2.6) + 4.0;
    (
        trip.x - width / 2.0,
        trip.y - TRIP_H / 2.0,
        trip.x + width / 2.0,
        trip.y + TRIP_H / 2.0,
    )
}

/// The loop number written in the bottom half: `FC-201` -> `201`.
#[must_use]
pub fn bubble_number(tag: &str) -> String {
    let trimmed = tag.trim_start_matches(|ch: char| ch.is_ascii_alphabetic());
    let trimmed = trimmed.strip_prefix('-').unwrap_or(trimmed);
    if trimmed.is_empty() {
        tag.to_string()
    } else {
        trimmed.to_string()
    }
}

/// `FCV` for `FV-101`, `TCV` for `TV-201`, `CV` when the tag says nothing.
#[must_use]
pub fn valve_letters(tag: &str) -> String {
    let first = tag
        .trim_start()
        .chars()
        .next()
        .filter(char::is_ascii_alphabetic)
        .map(|ch| ch.to_ascii_uppercase())
        .map_or_else(String::new, |ch| ch.to_string());
    format!("{first}CV")
}

/// Globe valves with an actuator: the control valves.
#[must_use]
pub fn control_valves(drawing: &PnidDocument) -> Vec<&Item> {
    let driven: std::collections::BTreeSet<&str> = drawing
        .actuations
        .iter()
        .map(|actuation| actuation.valve.as_str())
        .collect();
    drawing
        .items
        .iter()
        .filter(|item| item.dexpi_class == "GlobeValve" && driven.contains(item.id.as_str()))
        .collect()
}

/// Where each control valve's own bubble goes.
#[must_use]
pub fn valve_bubble_spots(drawing: &PnidDocument) -> BTreeMap<String, PointPair> {
    let mut obstacles: Vec<Rect> = Vec::new();
    for item in &drawing.items {
        let Some(spec) = symbol::get(&item.dexpi_class) else {
            continue;
        };
        if item.dexpi_class == "PipeTee" {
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
    obstacles.extend(drawing.bubbles.iter().map(|bubble| {
        (
            bubble.x - BUBBLE_R,
            bubble.y - BUBBLE_R,
            bubble.x + BUBBLE_R,
            bubble.y + BUBBLE_R,
        )
    }));
    let routes = drawing.routes();
    let segments: Vec<Segment> = routes
        .values()
        .flat_map(|points| points.windows(2).map(|pair| (pair[0], pair[1])))
        .collect();
    let mut spots = BTreeMap::new();
    for item in control_valves(drawing) {
        let mut best: Option<(f64, PointPair)> = None;
        for (dx, dy) in VALVE_BUBBLE_TRIES {
            let x = item.x + dx;
            let y = item.y + dy;
            let rect = (x - BUBBLE_R, y - BUBBLE_R, x + BUBBLE_R, y + BUBBLE_R);
            let mut score = 0.0;
            score += 1000.0 * obstacles.iter().filter(|&&o| overlap(rect, o)).count() as f64;
            score += 60.0
                * segments
                    .iter()
                    .filter(|&&(a, b)| segment_in_box(a, b, rect))
                    .count() as f64;
            if best.is_none_or(|(value, _)| score < value) {
                best = Some((score, (x, y)));
            }
            if score == 0.0 {
                break;
            }
        }
        let (_, point) = best.expect("eleven places to try");
        spots.insert(item.id.clone(), point);
        obstacles.push((
            point.0 - BUBBLE_R,
            point.1 - BUBBLE_R,
            point.0 + BUBBLE_R,
            point.1 + BUBBLE_R,
        ));
    }
    spots
}

/// The bubble each control valve carries: `(x, y, letters, number, valve)`.
#[must_use]
pub fn valve_bubbles(drawing: &PnidDocument) -> Vec<(f64, f64, String, String, String)> {
    let spots = valve_bubble_spots(drawing);
    control_valves(drawing)
        .into_iter()
        .map(|item| {
            let (x, y) = spots[&item.id];
            (
                x,
                y,
                valve_letters(item.tag.as_deref().unwrap_or("")),
                bubble_number(item.tag.as_deref().unwrap_or("")),
                item.id.clone(),
            )
        })
        .collect()
}

/// The bubble a control valve carries with it.
#[must_use]
pub fn own_bubble_boxes(drawing: &PnidDocument) -> Vec<(String, Rect)> {
    valve_bubble_spots(drawing)
        .into_iter()
        .map(|(valve, (x, y))| {
            (
                valve,
                (x - BUBBLE_R, y - BUBBLE_R, x + BUBBLE_R, y + BUBBLE_R),
            )
        })
        .collect()
}

/// A note's lines as `(text, x, baseline y)`.
#[must_use]
pub fn note_rows(note: &Note, lang: crate::wording::Lang) -> Vec<(String, f64, f64)> {
    let step = note.size * Note::LINE_SPACING;
    note.lines(lang)
        .into_iter()
        .enumerate()
        .map(|(index, row)| (row, note.x, note.y - index as f64 * step))
        .collect()
}

/// What a note covers.
#[must_use]
pub fn note_box(note: &Note) -> Rect {
    let rows = note_rows(note, crate::wording::Lang::Zh);
    let width = rows
        .iter()
        .map(|(text, _, _)| text_width(text, note.size))
        .fold(0.0, f64::max);
    let bottom = rows.last().map_or(note.y, |(_, _, y)| *y);
    (
        note.x,
        bottom - note.size * 0.3,
        note.x + width,
        note.y + note.size,
    )
}

fn sides(rect: Rect, toward: PointPair) -> Vec<(PointPair, PointPair)> {
    let (x0, y0, x1, y1) = rect;
    let (bx, by) = toward;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let ax = if x0 <= bx && bx <= x1 { bx } else { cx };
    let ay = if y0 <= by && by <= y1 { by } else { cy };
    vec![
        ((ax, y1), (0.0, 1.0)),
        ((ax, y0), (0.0, -1.0)),
        ((x0, ay), (-1.0, 0.0)),
        ((x1, ay), (1.0, 0.0)),
    ]
}

fn snap_grid(lo: f64, hi: f64) -> f64 {
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    let middle = (lo + hi) / 2.0;
    let grid = (middle / LINE_GRID).round() * LINE_GRID;
    if lo + 0.5 < grid && grid < hi - 0.5 {
        grid
    } else {
        middle
    }
}

fn square_paths(p0: PointPair, d0: PointPair, p1: PointPair, d1: PointPair) -> Vec<Vec<PointPair>> {
    let toward = |from: PointPair, to: PointPair, direction: PointPair| {
        (to.0 - from.0) * direction.0 + (to.1 - from.1) * direction.1 > 1e-9
    };
    let v0 = d0.0 == 0.0;
    let v1 = d1.0 == 0.0;
    let mut out = Vec::new();
    if v0 && v1 {
        if (p0.0 - p1.0).abs() < 1e-9 {
            if toward(p0, p1, d0) && d1 == (0.0, -d0.1) {
                out.push(vec![p0, p1]);
            }
            return out;
        }
        let (lo, hi) = if d0.1 < 0.0 {
            (p1.1, p0.1)
        } else {
            (p0.1, p1.1)
        };
        if d1.1 == d0.1 || !(lo < hi) {
            return out;
        }
        let middle = snap_grid(lo, hi);
        for shift in SHIFTS {
            let ym = middle + shift;
            if toward(p0, (0.0, ym), d0) && toward(p1, (0.0, ym), d1) {
                out.push(vec![p0, (p0.0, ym), (p1.0, ym), p1]);
            }
        }
        return out;
    }
    if !v0 && !v1 {
        if (p0.1 - p1.1).abs() < 1e-9 {
            if toward(p0, p1, d0) && d1 == (-d0.0, 0.0) {
                out.push(vec![p0, p1]);
            }
            return out;
        }
        let (lo, hi) = if d0.0 < 0.0 {
            (p1.0, p0.0)
        } else {
            (p0.0, p1.0)
        };
        if d1.0 == d0.0 || !(lo < hi) {
            return out;
        }
        let middle = snap_grid(lo, hi);
        for shift in SHIFTS {
            let xm = middle + shift;
            if toward(p0, (xm, 0.0), d0) && toward(p1, (xm, 0.0), d1) {
                out.push(vec![p0, (xm, p0.1), (xm, p1.1), p1]);
            }
        }
        return out;
    }
    let corner = if v0 { (p0.0, p1.1) } else { (p1.0, p0.1) };
    if toward(p0, corner, d0) && toward(p1, corner, d1) {
        out.push(vec![p0, corner, p1]);
    }
    out
}

fn alongside(a: PointPair, b: PointPair, c: PointPair, e: PointPair) -> bool {
    if (a.1 - b.1).abs() < 1e-9 && (c.1 - e.1).abs() < 1e-9 {
        return (a.1 - c.1).abs() < PARALLEL_GAP
            && a.0.max(b.0).min(c.0.max(e.0)) - a.0.min(b.0).max(c.0.min(e.0)) > 1e-9;
    }
    if (a.0 - b.0).abs() < 1e-9 && (c.0 - e.0).abs() < 1e-9 {
        return (a.0 - c.0).abs() < PARALLEL_GAP
            && a.1.max(b.1).min(c.1.max(e.1)) - a.1.min(b.1).max(c.1.min(e.1)) > 1e-9;
    }
    false
}

fn clear(points: &[PointPair], obstacles: &[Obstacle], taken: &[Segment]) -> bool {
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if obstacles.iter().any(|obstacle| obstacle.hit_by(a, b)) {
            return false;
        }
        if taken.iter().any(|&(c, e)| alongside(a, b, c, e)) {
            return false;
        }
    }
    true
}

fn off_pipe(tap: PointPair, bubble: &Bubble) -> Vec<PointPair> {
    let (tx, ty) = tap;
    if (tx - bubble.x).abs() <= BUBBLE_R * 0.5 {
        return vec![
            (bubble.x, ty),
            (
                bubble.x,
                if ty < bubble.y {
                    bubble.y - BUBBLE_R
                } else {
                    bubble.y + BUBBLE_R
                },
            ),
        ];
    }
    let side = if tx < bubble.x {
        bubble.x - BUBBLE_R
    } else {
        bubble.x + BUBBLE_R
    };
    if (ty - bubble.y).abs() < 1e-6 {
        return vec![(tx, ty), (side, bubble.y)];
    }
    vec![(tx, ty), (tx, bubble.y), (side, bubble.y)]
}

fn length(points: &[PointPair]) -> f64 {
    points
        .windows(2)
        .map(|pair| (pair[0].0 - pair[1].0).abs() + (pair[0].1 - pair[1].1).abs())
        .sum()
}

/// Instrument lines, square to the sheet (`layout.py::signal_lines`).
#[must_use]
pub fn signal_lines(drawing: &PnidDocument) -> Vec<SignalLine> {
    let mut boxes: BTreeMap<String, Rect> = drawing
        .obstacles()
        .into_iter()
        .map(|obstacle| {
            (
                obstacle.owner,
                (obstacle.x0, obstacle.y0, obstacle.x1, obstacle.y1),
            )
        })
        .collect();
    for actuation in &drawing.actuations {
        if let Some(item) = drawing.get(&actuation.actuator) {
            boxes.insert(
                actuation.actuator.clone(),
                (
                    item.x - ACTUATOR_R,
                    item.y - ACTUATOR_R,
                    item.x + ACTUATOR_R,
                    item.y + ACTUATOR_R,
                ),
            );
        }
    }
    let actuator_of: BTreeMap<&str, &str> = drawing
        .actuations
        .iter()
        .map(|actuation| (actuation.valve.as_str(), actuation.actuator.as_str()))
        .collect();
    let mut at: BTreeMap<String, PointPair> = drawing
        .items
        .iter()
        .map(|item| (item.id.clone(), (item.x, item.y)))
        .collect();
    at.extend(
        drawing
            .bubbles
            .iter()
            .map(|bubble| (bubble.id.clone(), (bubble.x, bubble.y))),
    );
    let mut tapped: BTreeMap<String, PointPair> = BTreeMap::new();
    for bubble in &drawing.bubbles {
        let Some(attached) = &bubble.attached_to else {
            continue;
        };
        if let Some(pipe) = drawing.pipes.iter().find(|pipe| pipe.id == *attached) {
            let tap = bubble.tap.map_or_else(
                || drawing.point_on(pipe, bubble.x, bubble.y),
                |tap| (tap[0], tap[1]),
            );
            tapped.insert(bubble.id.clone(), tap);
            at.insert(pipe.id.clone(), tap);
        } else if let Some(port_name) = &bubble.attached_port {
            if let Some(item) = drawing.get(attached) {
                if let Some(port) = item.port(port_name) {
                    tapped.insert(bubble.id.clone(), item.xy(port));
                }
            }
        }
    }

    let mut obstacles = drawing.obstacles();
    obstacles.extend(
        own_bubble_boxes(drawing)
            .into_iter()
            .map(|(owner, box_)| Obstacle {
                owner: format!("fcv:{owner}"),
                x0: box_.0,
                y0: box_.1,
                x1: box_.2,
                y1: box_.3,
            }),
    );
    let routes = drawing.routes();
    let mut taken: Vec<Segment> = routes
        .values()
        .flat_map(|points| points.windows(2).map(|pair| (pair[0], pair[1])))
        .collect();

    let mut out = Vec::new();
    for bubble in &drawing.bubbles {
        let ports = [
            ((bubble.x, bubble.y - BUBBLE_R), (0.0, -1.0)),
            ((bubble.x, bubble.y + BUBBLE_R), (0.0, 1.0)),
            ((bubble.x - BUBBLE_R, bubble.y), (-1.0, 0.0)),
            ((bubble.x + BUBBLE_R, bubble.y), (1.0, 0.0)),
        ];
        for (other, kind) in [
            (bubble.attached_to.as_deref(), "measuring"),
            (bubble.signal_to.as_deref(), "signal"),
        ] {
            let Some(other) = other else {
                continue;
            };
            if !at.contains_key(other) {
                continue;
            }
            let target = if kind == "signal" {
                actuator_of.get(other).copied().unwrap_or(other)
            } else {
                other
            };
            if kind == "measuring" {
                if let Some(tap) = tapped.get(&bubble.id) {
                    out.push(SignalLine {
                        kind,
                        bubble: bubble.id.clone(),
                        other: other.to_string(),
                        points: off_pipe(*tap, bubble),
                        link: None,
                    });
                    continue;
                }
            }
            let Some(target_box) = boxes.get(target).copied() else {
                let a = at[other];
                let z = (bubble.x, bubble.y);
                out.push(SignalLine {
                    kind,
                    bubble: bubble.id.clone(),
                    other: other.to_string(),
                    points: if kind == "signal" {
                        vec![z, a]
                    } else {
                        vec![a, z]
                    },
                    link: None,
                });
                continue;
            };
            let own = [bubble.id.as_str(), target, other];
            let here: Vec<Obstacle> = obstacles
                .iter()
                .filter(|obstacle| !own.contains(&obstacle.owner.as_str()))
                .cloned()
                .collect();
            let tx = (target_box.0 + target_box.2) / 2.0;
            let ty = (target_box.1 + target_box.3) / 2.0;
            let mut facing: Vec<(PointPair, PointPair)> = ports
                .iter()
                .copied()
                .filter(|(point, direction)| {
                    (tx - point.0) * direction.0 + (ty - point.1) * direction.1 >= 0.0
                })
                .collect();
            if facing.is_empty() {
                facing = ports.to_vec();
            }
            let mut best: Option<((usize, f64), Vec<PointPair>)> = None;
            for (bp, bd) in &facing {
                for (ap, ad) in sides(target_box, (bubble.x, bubble.y)) {
                    let tries = if kind == "signal" {
                        square_paths(*bp, *bd, ap, ad)
                    } else {
                        square_paths(ap, ad, *bp, *bd)
                    };
                    for points in tries {
                        if !clear(&points, &here, &taken) {
                            continue;
                        }
                        let score = (points.len(), length(&points));
                        if best.as_ref().is_none_or(|(old, _)| score < *old) {
                            best = Some((score, points));
                        }
                        break;
                    }
                }
            }
            let points = if let Some((_, points)) = best {
                points
            } else {
                let mut toward: Vec<(PointPair, PointPair)> =
                    sides(target_box, (bubble.x, bubble.y))
                        .into_iter()
                        .filter(|(point, direction)| {
                            (bubble.x - point.0) * direction.0 + (bubble.y - point.1) * direction.1
                                >= 0.0
                        })
                        .collect();
                if toward.is_empty() {
                    toward = sides(target_box, (bubble.x, bubble.y));
                }
                let (bp, bd) = facing[0];
                let (ap, ad) = toward[0];
                let middle = routing::route(
                    (bp.0 + 3.0 * bd.0, bp.1 + 3.0 * bd.1),
                    (ap.0 + 3.0 * ad.0, ap.1 + 3.0 * ad.1),
                    &here,
                    &taken,
                );
                let mut points = vec![bp];
                if kind == "signal" {
                    points.extend(middle);
                    points.push(ap);
                } else {
                    let mut reversed = middle;
                    reversed.reverse();
                    points.extend(reversed);
                    points.push(ap);
                }
                points
            };
            taken.extend(points.windows(2).map(|pair| (pair[0], pair[1])));
            out.push(SignalLine {
                kind,
                bubble: bubble.id.clone(),
                other: other.to_string(),
                points,
                link: (kind == "signal").then(|| format!("drive:{}", bubble.id)),
            });
        }
    }
    out.extend(link_lines(
        drawing,
        &boxes,
        &actuator_of,
        &obstacles,
        &mut taken,
    ));
    out
}

fn link_lines(
    drawing: &PnidDocument,
    boxes: &BTreeMap<String, Rect>,
    actuator_of: &BTreeMap<&str, &str>,
    obstacles: &[Obstacle],
    taken: &mut Vec<Segment>,
) -> Vec<SignalLine> {
    let bubbles: BTreeMap<&str, &Bubble> = drawing
        .bubbles
        .iter()
        .map(|bubble| (bubble.id.as_str(), bubble))
        .collect();
    let trips: BTreeMap<&str, &Trip> = drawing
        .trips
        .iter()
        .map(|trip| (trip.id.as_str(), trip))
        .collect();
    let box_of = |reference: &str| -> Option<Rect> {
        if let Some(bubble) = bubbles.get(reference) {
            return Some(function_box(bubble));
        }
        if let Some(trip) = trips.get(reference) {
            return Some(trip_box(trip));
        }
        boxes
            .get(actuator_of.get(reference).copied().unwrap_or(reference))
            .copied()
    };
    let mut into: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for signal in &drawing.signals {
        into.entry(signal.target.as_str())
            .or_default()
            .push(signal.id.as_str());
    }
    let mut out = Vec::new();
    for signal in &drawing.signals {
        let (Some(a), Some(z)) = (box_of(&signal.source), box_of(&signal.target)) else {
            continue;
        };
        let (ax, ay) = ((a.0 + a.2) / 2.0, (a.1 + a.3) / 2.0);
        let (mut zx, mut zy) = ((z.0 + z.2) / 2.0, (z.1 + z.3) / 2.0);
        let vote = bubbles
            .get(signal.target.as_str())
            .and_then(|bubble| voting_box(bubble, Some(drawing)));
        let above = vote.is_some_and(|vote| {
            vote.1
                > bubbles
                    .get(signal.target.as_str())
                    .map_or(0.0, |bubble| bubble.y)
        });
        if let Some(vote) = vote {
            zx = (vote.0 + vote.2) / 2.0;
            zy = if above { vote.3 + 5.0 } else { vote.1 - 5.0 };
        }
        let mut starts: Vec<(PointPair, PointPair)> = sides(a, (zx, zy))
            .into_iter()
            .filter(|(point, direction)| {
                (zx - point.0) * direction.0 + (zy - point.1) * direction.1 >= 0.0
            })
            .collect();
        if starts.is_empty() {
            starts = sides(a, (zx, zy));
        }
        let ends: Vec<(PointPair, PointPair)> = if let Some(vote) = vote {
            let ins = into
                .get(signal.target.as_str())
                .cloned()
                .unwrap_or_default();
            let step = (vote.2 - vote.0) / (ins.len() as f64 + 1.0);
            let Some(index) = ins.iter().position(|id| *id == signal.id) else {
                continue;
            };
            vec![(
                (
                    vote.0 + step * (index as f64 + 1.0),
                    if above { vote.3 } else { vote.1 },
                ),
                if above { (0.0, 1.0) } else { (0.0, -1.0) },
            )]
        } else {
            sides(z, (ax, ay))
        };
        let own = [
            signal.source.as_str(),
            signal.target.as_str(),
            actuator_of
                .get(signal.target.as_str())
                .copied()
                .unwrap_or(signal.target.as_str()),
        ];
        let vote_owner = format!("vote:{}", signal.target);
        let here: Vec<Obstacle> = obstacles
            .iter()
            .filter(|obstacle| {
                !own.contains(&obstacle.owner.as_str()) && obstacle.owner != vote_owner
            })
            .cloned()
            .collect();
        let mut best: Option<((usize, f64), Vec<PointPair>)> = None;
        for (bp, bd) in &starts {
            for (ep, ed) in &ends {
                for points in square_paths(*bp, *bd, *ep, *ed) {
                    if !clear(&points, &here, taken) {
                        continue;
                    }
                    let score = (points.len(), length(&points));
                    if best.as_ref().is_none_or(|(old, _)| score < *old) {
                        best = Some((score, points));
                    }
                    break;
                }
            }
        }
        let points = if let Some((_, points)) = best {
            points
        } else {
            let (bp, bd) = starts[0];
            let (ep, ed) = ends[0];
            let middle = routing::route(
                (bp.0 + 3.0 * bd.0, bp.1 + 3.0 * bd.1),
                (ep.0 + 3.0 * ed.0, ep.1 + 3.0 * ed.1),
                &here,
                taken,
            );
            let mut points = vec![bp];
            points.extend(middle);
            points.push(ep);
            points
        };
        taken.extend(points.windows(2).map(|pair| (pair[0], pair[1])));
        out.push(SignalLine {
            kind: "signal",
            bubble: signal.source.clone(),
            other: signal.target.clone(),
            points,
            link: Some(signal.id.clone()),
        });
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
    obstacles.extend(drawing.notes.iter().map(note_box));
    let mut pipes: Vec<Segment> = Vec::new();
    for points in routes.values() {
        pipes.extend(points.windows(2).map(|pair| (pair[0], pair[1])));
    }
    for signal in signal_lines(drawing) {
        pipes.extend(signal.points.windows(2).map(|pair| (pair[0], pair[1])));
    }
    obstacles.extend(drawing.bubbles.iter().map(|bubble| {
        (
            bubble.x - BUBBLE_R,
            bubble.y - BUBBLE_R,
            bubble.x + BUBBLE_R,
            bubble.y + BUBBLE_R,
        )
    }));
    obstacles.extend(own_bubble_boxes(drawing).into_iter().map(|(_, box_)| box_));
    let marked: std::collections::BTreeSet<&str> = control_valves(drawing)
        .into_iter()
        .map(|item| item.id.as_str())
        .collect();
    let silent: std::collections::BTreeSet<&str> = drawing
        .actuations
        .iter()
        .filter(|actuation| marked.contains(actuation.valve.as_str()))
        .map(|actuation| actuation.actuator.as_str())
        .collect();

    let mut spots = BTreeMap::new();
    for item in &drawing.items {
        let Some(spec) = specs.get(item.id.as_str()).copied() else {
            continue;
        };
        let Some(tag) = item.tag.as_deref() else {
            continue;
        };
        if spec.kind == SymbolKind::Annotation
            || tag.is_empty()
            || silent.contains(item.id.as_str())
        {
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
    out.extend(drawing.bubbles.iter().map(|bubble| {
        (
            bubble.x - 6.0,
            bubble.y - 6.0,
            bubble.x + 6.0,
            bubble.y + 6.0,
        )
    }));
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
