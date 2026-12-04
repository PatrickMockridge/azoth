//! The vendored OpenPnID symbol schema.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/shapes.py`, `openpnid/catalog.py` and
//! `openpnid/symbols/*.json` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! The symbol files are millimetres, 1:1, Y up, origin at the insertion point.
//! The three geometry primitives and the text mark are the whole vocabulary;
//! the generated table in `symbols_gen.rs` is the same data, compiled so the
//! browser carries no filesystem and no second parser.

use serde::{Deserialize, Serialize};

/// What a symbol represents, which decides the palette section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Equipment,
    PipingComponent,
    OffPage,
    Actuator,
    Annotation,
}

impl SymbolKind {
    /// The `_groups.json` section key.
    #[must_use]
    pub const fn section(self) -> &'static str {
        match self {
            Self::Equipment => "equipment",
            Self::PipingComponent => "piping_component",
            Self::OffPage => "off_page",
            Self::Actuator => "actuator",
            Self::Annotation => "annotation",
        }
    }
}

/// Which way a nozzle faces before rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    West,
    East,
    North,
    South,
}

impl Side {
    /// The side's angle in the Y-up frame, from `shapes.py::SIDE_ANGLE`.
    #[must_use]
    pub const fn angle(self) -> f64 {
        match self {
            Self::East => 0.0,
            Self::North => 90.0,
            Self::West => 180.0,
            Self::South => 270.0,
        }
    }

    /// A left-right mirror swaps west and east; north and south do not move.
    #[must_use]
    pub const fn mirrored(self) -> Self {
        match self {
            Self::West => Self::East,
            Self::East => Self::West,
            Self::North => Self::North,
            Self::South => Self::South,
        }
    }
}

/// How a closed primitive is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    /// A white fill masks a line that crosses the symbol.
    White,
    /// A solid dot.
    Stroke,
}

/// One nozzle on a symbol, in the symbol's own frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PortSpec {
    pub name: &'static str,
    pub side: Side,
    pub dx: f64,
    pub dy: f64,
    pub nozzle_class: Option<&'static str>,
}

/// One drawing primitive. `kind` is the serde tag the wire reads.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SymbolPrimitive {
    Polyline {
        points: &'static [(f64, f64)],
        width: f64,
        fill: Option<Fill>,
    },
    Circle {
        center: (f64, f64),
        radius: f64,
        width: f64,
        fill: Option<Fill>,
    },
    Arc {
        center: (f64, f64),
        radius: f64,
        start: f64,
        end: f64,
        width: f64,
    },
    Text {
        at: (f64, f64),
        text: &'static str,
        height: f64,
    },
}

/// One vendored symbol, as the generated table carries it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SymbolSpec {
    pub key: &'static str,
    pub shape: Option<&'static str>,
    pub element: &'static str,
    pub dexpi_class: Option<&'static str>,
    pub kind: SymbolKind,
    pub rdl: Option<&'static str>,
    pub iso_symbol: Option<&'static str>,
    /// The letters `tags.family` gives this class, captured from OpenPnID at
    /// the pin; `None` for an annotation with no DEXPI class.
    pub tag_letter: Option<&'static str>,
    /// The vendored Chinese label; kept unmodified.
    pub label: &'static str,
    /// A Latin palette name derived from the DEXPI class, not a translation.
    pub label_en: &'static str,
    pub role: &'static str,
    pub scale: f64,
    pub datasheet: &'static [&'static str],
    pub ports: &'static [PortSpec],
    pub geometry: &'static [SymbolPrimitive],
    pub piped: bool,
    pub label_above: bool,
    /// DEXPI lineage: `Plant/Piping.OperatedValve`; an actuator can drive it.
    pub operated: bool,
    /// DEXPI lineage: `Plant/Instrumentation.SensingLocation`.
    pub sensing_location: bool,
}

/// One palette section from `_groups.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Section {
    pub key: &'static str,
    pub label: &'static str,
}

/// The DEXPI parent group of one symbol, from `_groups.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SymbolGroup {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
}

/// A symbol's geometry box, in the symbol's own frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Bounds {
    #[must_use]
    pub fn width(self) -> f64 {
        self.max_x - self.min_x
    }

    #[must_use]
    pub fn height(self) -> f64 {
        self.max_y - self.min_y
    }
}

/// Rotate about the origin, counter-clockwise, in the Y-up frame.
#[must_use]
pub fn rotate_point(x: f64, y: f64, degrees: f64) -> (f64, f64) {
    if degrees == 0.0 {
        return (x, y);
    }
    let radians = degrees.to_radians();
    let (sin, cos) = radians.sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

/// Symbol coordinates to placed coordinates: mirror first, then rotate.
///
/// The order is fixed here because mirror-then-rotate and rotate-then-mirror
/// differ for every angle but 0 and 180, and the renderer and the exporter
/// must agree exactly.
#[must_use]
pub fn place_point(x: f64, y: f64, degrees: f64, mirrored: bool) -> (f64, f64) {
    let x = if mirrored { -x } else { x };
    rotate_point(x, y, degrees)
}

/// Python's `%` for a positive modulus: the result never carries a sign.
fn positive_mod(value: f64, modulus: f64) -> f64 {
    let remainder = value % modulus;
    if remainder < 0.0 {
        remainder + modulus
    } else {
        remainder
    }
}

/// Endpoints of an arc plus every axis the counter-clockwise sweep crosses.
#[must_use]
pub fn arc_extremes(center: (f64, f64), radius: f64, start: f64, end: f64) -> Vec<(f64, f64)> {
    let point = |angle: f64| {
        let radians = angle.to_radians();
        (
            center.0 + radius * radians.cos(),
            center.1 + radius * radians.sin(),
        )
    };
    let mut points = vec![point(start), point(end)];
    let span = {
        let difference = positive_mod(end - start, 360.0);
        if difference == 0.0 { 360.0 } else { difference }
    };
    for axis in [0.0, 90.0, 180.0, 270.0] {
        if positive_mod(axis - start, 360.0) <= span {
            points.push(point(axis));
        }
    }
    points
}

impl SymbolSpec {
    /// The symbol's own geometry box, after `scale`.
    ///
    /// A geometry-less symbol (a pipe tee) falls back to its nozzle offsets,
    /// exactly like `shapes.py::Symbol.bbox`.
    #[must_use]
    pub fn bbox(&self) -> Bounds {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for primitive in self.geometry {
            match primitive {
                SymbolPrimitive::Polyline { points, .. } => {
                    for (x, y) in *points {
                        xs.push(*x);
                        ys.push(*y);
                    }
                }
                SymbolPrimitive::Text { at, text, height } => {
                    let half = height * 0.6 * (text.chars().count().max(1) as f64) / 2.0;
                    xs.push(at.0 - half);
                    xs.push(at.0 + half);
                    ys.push(at.1 - height / 2.0);
                    ys.push(at.1 + height / 2.0);
                }
                SymbolPrimitive::Circle { center, radius, .. } => {
                    xs.push(center.0 - radius);
                    xs.push(center.0 + radius);
                    ys.push(center.1 - radius);
                    ys.push(center.1 + radius);
                }
                SymbolPrimitive::Arc {
                    center,
                    radius,
                    start,
                    end,
                    ..
                } => {
                    for (x, y) in arc_extremes(*center, *radius, *start, *end) {
                        xs.push(x);
                        ys.push(y);
                    }
                }
            }
        }
        if xs.is_empty() {
            for port in self.ports {
                xs.push(port.dx);
                ys.push(port.dy);
            }
        }
        if xs.is_empty() {
            return Bounds {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 0.0,
                max_y: 0.0,
            };
        }
        let scale = self.scale;
        let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min) * scale;
        let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min) * scale;
        let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) * scale;
        let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) * scale;
        Bounds {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    #[must_use]
    pub fn width(&self) -> f64 {
        self.bbox().width()
    }

    #[must_use]
    pub fn height(&self) -> f64 {
        self.bbox().height()
    }

    /// One nozzle by name.
    #[must_use]
    pub fn port(&self, name: &str) -> Option<&'static PortSpec> {
        self.ports.iter().find(|port| port.name == name)
    }

    /// Whether the palette may place it; annotations are drawn decoration.
    #[must_use]
    pub fn is_placeable(&self) -> bool {
        self.dexpi_class.is_some() && self.kind != SymbolKind::Annotation
    }
}

/// Every symbol, sorted by key.
#[must_use]
pub fn catalogue() -> &'static [SymbolSpec] {
    crate::symbols_gen::SYMBOLS
}

/// One symbol by key.
#[must_use]
pub fn get(key: &str) -> Option<&'static SymbolSpec> {
    catalogue().iter().find(|symbol| symbol.key == key)
}

/// The placeable symbols.
pub fn placeable() -> impl Iterator<Item = &'static SymbolSpec> {
    catalogue().iter().filter(|symbol| symbol.is_placeable())
}

/// One palette section by key.
#[must_use]
pub fn section(key: &str) -> Option<&'static Section> {
    crate::symbols_gen::SECTIONS
        .iter()
        .find(|section| section.key == key)
}

/// The DEXPI parent group of one symbol.
#[must_use]
pub fn group(key: &str) -> Option<&'static SymbolGroup> {
    crate::symbols_gen::GROUPS
        .iter()
        .find(|entry| entry.key == key)
}
