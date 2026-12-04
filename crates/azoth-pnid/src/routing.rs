//! Where a pipe runs: orthogonal, around equipment, off another pipe.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/routing.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! One router serves every output, because the route goes into the DEXPI
//! `CenterLine`: a route that wandered would make every re-export differ for
//! no reason. Three rules, in cost order: never cross equipment, never run
//! collinear on another pipe, then prefer few bends and short. The plain
//! L-route is the first candidate, so a clean drawing routes as it always
//! did.

/// A point in sheet coordinates, millimetres.
pub type Point = (f64, f64);

/// How far outside a box a detour passes.
pub const CLEARANCE: f64 = 6.0;
/// Parallel lanes to try when a route would land on another pipe.
pub const LANES: [f64; 6] = [7.5, -7.5, 15.0, -15.0, 22.5, -22.5];
/// A line that runs along an edge is a graze, and on the sheet it touches.
pub const GRAZE: f64 = 2.5;
/// Segments shorter than this are stubs; overlapping stubs are branches.
pub const STUB: f64 = 12.0;
/// How far a pipe leaves its nozzle before it may turn.
pub const NOZZLE_STUB: f64 = 7.5;

/// An obstacle outweighs any amount of overlap, and an overlap any bend.
pub const HIT_OBSTACLE: f64 = 10_000.0;
pub const PER_MM_OVERLAP: f64 = 20.0;
pub const PER_BEND: f64 = 60.0;
pub const PER_MM_LENGTH: f64 = 0.05;

/// An axis-aligned box a pipe must not cross, and who owns it.
#[derive(Debug, Clone, PartialEq)]
pub struct Obstacle {
    pub owner: String,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Obstacle {
    /// Whether the segment grazes the box, with one grid step of tolerance.
    #[must_use]
    pub fn hit_by(&self, a: Point, b: Point) -> bool {
        let x0 = self.x0 - GRAZE;
        let y0 = self.y0 - GRAZE;
        let x1 = self.x1 + GRAZE;
        let y1 = self.y1 + GRAZE;
        if (a.1 - b.1).abs() < 1e-6 {
            return y0 < a.1 && a.1 < y1 && a.0.max(b.0) > x0 && a.0.min(b.0) < x1;
        }
        if (a.0 - b.0).abs() < 1e-6 {
            return x0 < a.0 && a.0 < x1 && a.1.max(b.1) > y0 && a.1.min(b.1) < y1;
        }
        false
    }

    /// Whether the segment goes *inside* the box, not just along it.
    #[must_use]
    pub fn entered_by(&self, a: Point, b: Point) -> bool {
        let e = 0.3;
        let x0 = self.x0 + e;
        let y0 = self.y0 + e;
        let x1 = self.x1 - e;
        let y1 = self.y1 - e;
        if (a.1 - b.1).abs() < 1e-6 {
            return y0 < a.1 && a.1 < y1 && a.0.max(b.0) > x0 && a.0.min(b.0) < x1;
        }
        if (a.0 - b.0).abs() < 1e-6 {
            return x0 < a.0 && a.0 < x1 && a.1.max(b.1) > y0 && a.1.min(b.1) < y1;
        }
        false
    }

    /// How far from `p`, heading `u`, until the outline is behind us.
    #[must_use]
    pub fn exit_along(&self, p: Point, u: (i32, i32)) -> f64 {
        if u.0 > 0 {
            return (self.x1 - p.0).max(0.0);
        }
        if u.0 < 0 {
            return (p.0 - self.x0).max(0.0);
        }
        if u.1 > 0 {
            return (self.y1 - p.1).max(0.0);
        }
        (p.1 - self.y0).max(0.0)
    }
}

/// Whether a route crosses the inside of an item it is connected to.
///
/// `ends` says which end of the route (0 or -1) sits on this item and which
/// way its nozzle faces; the run straight out of a nozzle does not count.
#[must_use]
pub fn through_own(
    points: &[Point],
    obstacle: &Obstacle,
    ends: &[(isize, Option<(i32, i32)>)],
) -> bool {
    let segments: Vec<(Point, Point)> = points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    for (index, (a, b)) in segments.iter().enumerate() {
        let mut own_stub = false;
        for (idx, u) in ends {
            let Some(u) = u else { continue };
            let (p, q) = if *idx == 0 && index == 0 {
                (*a, *b)
            } else if *idx == -1 && index == segments.len() - 1 {
                (*b, *a)
            } else {
                continue;
            };
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            if dx * f64::from(u.0) + dy * f64::from(u.1) > 0.0
                && (dx * f64::from(u.1) - dy * f64::from(u.0)).abs() < 1e-6
            {
                own_stub = true;
            }
        }
        if !own_stub && obstacle.entered_by(*a, *b) {
            return true;
        }
    }
    false
}

fn overlap(a: Point, b: Point, c: Point, e: Point) -> f64 {
    let horizontal = (a.1 - b.1).abs() < 1e-6;
    if horizontal != ((c.1 - e.1).abs() < 1e-6) {
        return 0.0;
    }
    let k = if horizontal {
        if (a.1 - c.1).abs() > 1e-6 {
            return 0.0;
        }
        0
    } else {
        if (a.0 - c.0).abs() > 1e-6 {
            return 0.0;
        }
        1
    };
    let (lo1, hi1) = ordered(a, b, k);
    let (lo2, hi2) = ordered(c, e, k);
    (hi1.min(hi2) - lo1.max(lo2)).max(0.0)
}

fn ordered(a: Point, b: Point, axis: usize) -> (f64, f64) {
    let values = if axis == 0 { [a.0, b.0] } else { [a.1, b.1] };
    (values[0].min(values[1]), values[0].max(values[1]))
}

fn segments(points: &[Point]) -> Vec<(Point, Point)> {
    points
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .filter(|(a, b)| (a.0 - b.0).abs() > 1e-9 || (a.1 - b.1).abs() > 1e-9)
        .collect()
}

fn candidates(start: Point, end: Point) -> Vec<Vec<Point>> {
    let ((x1, y1), (x2, y2)) = (start, end);
    if (x1 - x2).abs() < 0.8 || (y1 - y2).abs() < 0.8 {
        let mut out = vec![vec![start, end]];
        for lane in LANES {
            if (y1 - y2).abs() < 0.8 {
                out.push(vec![start, (x1, y1 + lane), (x2, y2 + lane), end]);
            } else {
                out.push(vec![start, (x1 + lane, y1), (x2 + lane, y2), end]);
            }
        }
        return out;
    }
    let mut out = vec![vec![start, (x2, y1), end], vec![start, (x1, y2), end]];
    let (mx, my) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
    let mut lanes = vec![0.0];
    lanes.extend_from_slice(&LANES);
    for lane in lanes {
        out.push(vec![start, (mx + lane, y1), (mx + lane, y2), end]);
        out.push(vec![start, (x1, my + lane), (x2, my + lane), end]);
    }
    out
}

fn nearby(start: Point, end: Point, obstacles: &[Obstacle]) -> Vec<Obstacle> {
    let (x0, x1) = (start.0.min(end.0), start.0.max(end.0));
    let (y0, y1) = (start.1.min(end.1), start.1.max(end.1));
    let pad = LANES.iter().copied().fold(f64::NEG_INFINITY, f64::max) + CLEARANCE;
    obstacles
        .iter()
        .filter(|o| o.x1 >= x0 - pad && o.x0 <= x1 + pad && o.y1 >= y0 - pad && o.y0 <= y1 + pad)
        .cloned()
        .collect()
}

fn detours(start: Point, end: Point, obstacles: &[Obstacle]) -> Vec<Vec<Point>> {
    let ((x1, y1), (x2, y2)) = (start, end);
    let mut out = Vec::new();
    for box_ in obstacles {
        for x in [box_.x0 - CLEARANCE, box_.x1 + CLEARANCE] {
            out.push(vec![start, (x, y1), (x, y2), end]);
        }
        for y in [box_.y0 - CLEARANCE, box_.y1 + CLEARANCE] {
            out.push(vec![start, (x1, y), (x2, y), end]);
        }
    }
    out
}

fn score(points: &[Point], obstacles: &[Obstacle], taken: &[(Point, Point)]) -> f64 {
    let segs = segments(points);
    let mut score = PER_BEND * segs.len().saturating_sub(1) as f64;
    for (a, b) in &segs {
        score += PER_MM_LENGTH * ((a.0 - b.0).abs() + (a.1 - b.1).abs());
        for box_ in obstacles {
            if box_.hit_by(*a, *b) {
                score += HIT_OBSTACLE;
            }
        }
        if (a.0 - b.0).abs() + (a.1 - b.1).abs() < STUB {
            continue;
        }
        for (c, e) in taken {
            score += PER_MM_OVERLAP * overlap(*a, *b, *c, *e);
        }
    }
    score
}

fn penalty(points: &[Point], obstacles: &[Obstacle], taken: &[(Point, Point)]) -> f64 {
    let mut total = 0.0;
    for (a, b) in segments(points) {
        for box_ in obstacles {
            if box_.hit_by(a, b) {
                total += HIT_OBSTACLE;
            }
        }
        if (a.0 - b.0).abs() + (a.1 - b.1).abs() < STUB {
            continue;
        }
        for (c, e) in taken {
            total += PER_MM_OVERLAP * overlap(a, b, *c, *e);
        }
    }
    total
}

/// The best orthogonal path from start to end, deterministically.
#[must_use]
pub fn route(
    start: Point,
    end: Point,
    obstacles: &[Obstacle],
    taken: &[(Point, Point)],
) -> Vec<Point> {
    let near = nearby(start, end, obstacles);
    let plain = tidy(&candidates(start, end)[0]);
    if penalty(&plain, &near, taken) == 0.0 {
        return plain;
    }
    let mut best: Option<(Vec<Point>, f64)> = None;
    for mut points in candidates(start, end)
        .into_iter()
        .chain(detours(start, end, &near))
    {
        points = tidy(&points);
        let value = score(&points, &near, taken);
        if best
            .as_ref()
            .is_none_or(|(_, best_score)| value < best_score - 1e-9)
        {
            best = Some((points, value));
        }
    }
    best.map_or(plain, |(points, _)| points)
}

/// Keep a hand-placed route's shape while pinning it back to its nozzles.
#[must_use]
pub fn reattach(points: &[Point], start: Point, end: Point) -> Vec<Point> {
    if points.is_empty() {
        return vec![start, end];
    }
    let mut out = points.to_vec();
    let last = out.len() - 1;
    out[0] = start;
    out[last] = end;
    if out.len() >= 2 {
        let (a, b) = (out[0], out[1]);
        if (a.0 - b.0).abs() > 1e-6 && (a.1 - b.1).abs() > 1e-6 {
            out.insert(1, (a.0, b.1));
        }
        let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
        if (a.0 - b.0).abs() > 1e-6 && (a.1 - b.1).abs() > 1e-6 {
            let at = out.len() - 1;
            out.insert(at, (b.0, a.1));
        }
    }
    tidy(&out)
}

/// Drop zero-length steps and merge runs that carry straight on.
#[must_use]
pub fn tidy(points: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for point in points {
        if out
            .last()
            .is_some_and(|last| (last.0 - point.0).abs() < 1e-9 && (last.1 - point.1).abs() < 1e-9)
        {
            continue;
        }
        out.push(*point);
    }
    let mut index = 1;
    while index < out.len().saturating_sub(1) {
        let a = out[index - 1];
        let b = out[index];
        let c = out[index + 1];
        let straight = ((a.1 - b.1).abs() < 1e-9 && (b.1 - c.1).abs() < 1e-9)
            || ((a.0 - b.0).abs() < 1e-9 && (b.0 - c.0).abs() < 1e-9);
        if straight {
            out.remove(index);
        } else {
            index += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clean_l_route_is_the_plain_one() {
        assert_eq!(
            route((0.0, 0.0), (30.0, 20.0), &[], &[]),
            vec![(0.0, 0.0), (30.0, 0.0), (30.0, 20.0)]
        );
    }

    #[test]
    fn a_box_in_the_way_moves_the_route_clear() {
        let obstacle = Obstacle {
            owner: "T-1".to_string(),
            x0: 10.0,
            y0: -10.0,
            x1: 20.0,
            y1: 10.0,
        };
        let points = route((0.0, 0.0), (30.0, 0.0), &[obstacle], &[]);
        assert!(points.iter().any(|point| point.1.abs() > 10.0));
    }
}
