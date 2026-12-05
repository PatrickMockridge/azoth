//! The document as the canvas draws it: absolute, Y up, millimetres.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/svg.py` (`_g`, `_hit`, `_symbol`) and
//! `openpnid/model.py::Item.xy` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! **The projection is the one geometry.** The canvas draws these primitives
//! and hit-tests the same rectangles and port points; the UI never transforms
//! a symbol twice. The document stays in the editable frame (symbol-local
//! geometry plus placement), and this is the resolved reading of it.

use serde::Serialize;

use crate::marks::nozzle_symbol;
use crate::model::{Item, OffPageRef, PnidDocument, TitleBlock};
use crate::symbol::{self, Fill, Side};

/// A point in sheet coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    #[must_use]
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// An axis-aligned rectangle in sheet coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rect {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// Which end of a text baseline the insertion point is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAnchor {
    Start,
    #[default]
    Middle,
    End,
}

/// One placed primitive: the symbol's geometry after mirror, rotation and
/// translation.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlacedPrimitive {
    Polyline {
        points: Vec<Point>,
        width: f64,
        fill: Option<Fill>,
    },
    Circle {
        center: Point,
        radius: f64,
        width: f64,
        fill: Option<Fill>,
    },
    Arc {
        center: Point,
        radius: f64,
        start: f64,
        end: f64,
        width: f64,
    },
    Text {
        at: Point,
        text: String,
        height: f64,
        rotation: f64,
        #[serde(default)]
        anchor: TextAnchor,
        #[serde(default)]
        bold: bool,
    },
}

/// One nozzle, where it actually is on the sheet.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PortView {
    pub name: String,
    pub side: Side,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub nozzle_id: String,
    pub nozzle_class: Option<String>,
    pub sub_tag: Option<String>,
}

/// One item, resolved for drawing and hit-testing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemView {
    pub id: String,
    pub dexpi_class: String,
    pub kind: &'static str,
    pub tag: Option<String>,
    pub attrs: std::collections::BTreeMap<String, String>,
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
    pub mirrored: bool,
    /// The symbol's transformed geometry box.
    pub bbox: Rect,
    /// The click target: the symbol's extent, never smaller than 8 mm,
    /// transformed with the item (`svg.py::_hit`).
    pub hit: Rect,
    pub ports: Vec<PortView>,
    pub primitives: Vec<PlacedPrimitive>,
    pub off_page: Option<OffPageRef>,
}

/// One pipe's routed centre line and the primitives that draw it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PipeView {
    pub id: String,
    pub from_item: String,
    pub from_port: String,
    pub to_item: String,
    pub to_port: String,
    pub line_number: Option<String>,
    pub fluid_code: Option<String>,
    pub dn: Option<String>,
    pub route: Vec<Point>,
    pub jumps: Vec<Point>,
    pub primitives: Vec<PlacedPrimitive>,
    pub pinned: bool,
}

/// A label the layout engine placed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LabelView {
    pub at: Point,
    pub text: String,
    pub size: f64,
    pub anchor: TextAnchor,
    pub owner: String,
    pub kind: &'static str,
}

/// A flow arrow, insulation band or slope mark on a pipe.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MarkView {
    pub kind: &'static str,
    pub symbol: &'static str,
    pub pipe: String,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub primary: bool,
    pub primitives: Vec<PlacedPrimitive>,
}

/// One ISA balloon, placed and drawn.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BubbleView {
    pub id: String,
    pub tag: String,
    pub first: String,
    pub succ: String,
    pub kind: String,
    pub location: String,
    pub voting: Option<String>,
    pub sil: Option<String>,
    pub attached_to: Option<String>,
    pub attached_port: Option<String>,
    pub signal_to: Option<String>,
    pub x: f64,
    pub y: f64,
    pub bounds: Rect,
    pub vote_box: Option<Rect>,
    pub vote_stem: Option<[Point; 2]>,
    pub primitives: Vec<PlacedPrimitive>,
}

/// The bubble a control valve carries.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValveBubbleView {
    pub valve: String,
    pub x: f64,
    pub y: f64,
    pub letters: String,
    pub number: String,
    pub primitives: Vec<PlacedPrimitive>,
}

/// One instrument line: measuring, signal or link.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SignalView {
    pub kind: String,
    pub bubble: String,
    pub other: String,
    pub points: Vec<Point>,
    pub link: Option<String>,
    pub primitives: Vec<PlacedPrimitive>,
}

/// One electrical action.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TripView {
    pub id: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub bounds: Rect,
    pub primitives: Vec<PlacedPrimitive>,
}

/// One note and where it prints.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NoteView {
    pub id: String,
    pub text: String,
    pub number: Option<String>,
    pub size: f64,
    pub about: Vec<String>,
    pub x: f64,
    pub y: f64,
    pub bounds: Rect,
    pub primitives: Vec<PlacedPrimitive>,
}

/// The whole sheet as the canvas reads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrawingView {
    pub id: String,
    pub width: f64,
    pub height: f64,
    pub title_block: TitleBlock,
    pub frame: Vec<PlacedPrimitive>,
    pub items: Vec<ItemView>,
    pub pipes: Vec<PipeView>,
    pub labels: Vec<LabelView>,
    pub marks: Vec<MarkView>,
    pub bubbles: Vec<BubbleView>,
    pub valve_bubbles: Vec<ValveBubbleView>,
    pub signals: Vec<SignalView>,
    pub trips: Vec<TripView>,
    pub notes: Vec<NoteView>,
}

fn transform(item: &Item, x: f64, y: f64) -> Point {
    let (dx, dy) = symbol::place_point(x, y, item.rotation, item.mirrored);
    Point::new(item.x + dx, item.y + dy)
}

fn place_geometry(
    spec: &symbol::SymbolSpec,
    x0: f64,
    y0: f64,
    rotation: f64,
    mirrored: bool,
) -> Vec<PlacedPrimitive> {
    let at = |x: f64, y: f64| {
        let (dx, dy) = symbol::place_point(x, y, rotation, mirrored);
        Point::new(x0 + dx, y0 + dy)
    };
    let mut out = Vec::with_capacity(spec.geometry.len());
    for primitive in spec.geometry {
        out.push(match primitive {
            symbol::SymbolPrimitive::Polyline {
                points,
                width,
                fill,
            } => PlacedPrimitive::Polyline {
                points: points.iter().map(|&(x, y)| at(x, y)).collect(),
                width: *width,
                fill: *fill,
            },
            symbol::SymbolPrimitive::Circle {
                center,
                radius,
                width,
                fill,
            } => PlacedPrimitive::Circle {
                center: at(center.0, center.1),
                radius: *radius,
                width: *width,
                fill: *fill,
            },
            symbol::SymbolPrimitive::Arc {
                center,
                radius,
                start,
                end,
                width,
            } => {
                let (mut start, mut end) = (*start, *end);
                if mirrored {
                    let mirrored_start = 180.0 - end;
                    let mirrored_end = 180.0 - start;
                    start = mirrored_start;
                    end = mirrored_end;
                }
                start += rotation;
                end += rotation;
                PlacedPrimitive::Arc {
                    center: at(center.0, center.1),
                    radius: *radius,
                    start,
                    end,
                    width: *width,
                }
            }
            symbol::SymbolPrimitive::Text {
                at: text_at,
                text,
                height,
            } => PlacedPrimitive::Text {
                at: at(text_at.0, text_at.1),
                text: (*text).to_string(),
                height: *height,
                rotation,
                anchor: TextAnchor::Middle,
                bold: false,
            },
        });
    }
    out
}

fn transformed_box(spec: &symbol::SymbolSpec, item: &Item, minimum: f64) -> Rect {
    let bbox = spec.bbox();
    let width = (bbox.max_x - bbox.min_x).max(minimum);
    let height = (bbox.max_y - bbox.min_y).max(minimum);
    let cx = (bbox.min_x + bbox.max_x) / 2.0;
    let cy = (bbox.min_y + bbox.max_y) / 2.0;
    let corners = [
        (cx - width / 2.0, cy - height / 2.0),
        (cx + width / 2.0, cy - height / 2.0),
        (cx - width / 2.0, cy + height / 2.0),
        (cx + width / 2.0, cy + height / 2.0),
    ];
    let points: Vec<Point> = corners
        .iter()
        .map(|(x, y)| transform(item, *x, *y))
        .collect();
    Rect {
        min_x: points.iter().map(|p| p.x).fold(f64::INFINITY, f64::min),
        min_y: points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min),
        max_x: points.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max),
        max_y: points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max),
    }
}

fn project_item(item: &Item) -> Option<ItemView> {
    let spec = symbol::get(&item.dexpi_class)?;
    let mut primitives = place_geometry(spec, item.x, item.y, item.rotation, item.mirrored);
    if item.kind == symbol::SymbolKind::Equipment {
        for port in &item.ports {
            if let Some(nozzle) = symbol::get(nozzle_symbol(port.nozzle_class.as_deref())) {
                let (x, y) = item.xy(port);
                primitives.extend(place_geometry(nozzle, x, y, item.port_angle(port), false));
            }
        }
    }
    Some(ItemView {
        id: item.id.clone(),
        dexpi_class: item.dexpi_class.clone(),
        kind: item.kind.section(),
        tag: item.tag.clone(),
        attrs: item.attrs.clone(),
        x: item.x,
        y: item.y,
        rotation: item.rotation,
        mirrored: item.mirrored,
        bbox: transformed_box(spec, item, 0.0),
        hit: transformed_box(spec, item, 8.0),
        ports: item
            .ports
            .iter()
            .map(|port| {
                let (x, y) = item.xy(port);
                PortView {
                    name: port.name.clone(),
                    side: port.side,
                    x,
                    y,
                    angle: item.port_angle(port),
                    nozzle_id: port.nozzle_id.clone(),
                    nozzle_class: port.nozzle_class.clone(),
                    sub_tag: port.sub_tag.clone(),
                }
            })
            .collect(),
        primitives,
        off_page: item.off_page.clone(),
    })
}

fn outline(rect: Rect, width: f64) -> PlacedPrimitive {
    PlacedPrimitive::Polyline {
        points: vec![
            Point::new(rect.min_x, rect.min_y),
            Point::new(rect.max_x, rect.min_y),
            Point::new(rect.max_x, rect.max_y),
            Point::new(rect.min_x, rect.max_y),
            Point::new(rect.min_x, rect.min_y),
        ],
        width,
        fill: None,
    }
}

fn placed_text(x: f64, y: f64, text: &str, size: f64, anchor: TextAnchor) -> PlacedPrimitive {
    PlacedPrimitive::Text {
        at: Point::new(x, y),
        text: text.to_string(),
        height: size,
        rotation: 0.0,
        anchor,
        bold: false,
    }
}

fn rect_of((x0, y0, x1, y1): (f64, f64, f64, f64)) -> Rect {
    Rect {
        min_x: x0,
        min_y: y0,
        max_x: x1,
        max_y: y1,
    }
}

fn bubble_view(document: &PnidDocument, bubble: &crate::model::Bubble) -> BubbleView {
    let mut primitives = symbol::get(bubble.symbol())
        .map(|spec| place_geometry(spec, bubble.x, bubble.y, 0.0, false))
        .unwrap_or_default();
    if bubble.interlock() {
        let size = if bubble.tag.chars().count() <= 4 {
            2.8
        } else {
            2.3
        };
        primitives.push(placed_text(
            bubble.x,
            bubble.y + 1.0,
            &bubble.tag,
            size,
            TextAnchor::Middle,
        ));
    } else {
        let letters = bubble.letters();
        let size = if letters.chars().count() <= 3 {
            2.8
        } else {
            2.3
        };
        primitives.push(placed_text(
            bubble.x,
            bubble.y + 1.8,
            &letters,
            size,
            TextAnchor::Middle,
        ));
        primitives.push(placed_text(
            bubble.x,
            bubble.y - 2.0,
            &crate::layout::bubble_number(&bubble.tag),
            2.8,
            TextAnchor::Middle,
        ));
    }
    let vote = crate::layout::voting_box(bubble, Some(document));
    let vote_stem = vote.map(|vote| {
        let (a, z) = crate::layout::vote_stem(bubble, vote);
        [Point::new(a.0, a.1), Point::new(z.0, z.1)]
    });
    if let Some(vote) = vote {
        if let Some([a, z]) = vote_stem {
            primitives.push(PlacedPrimitive::Polyline {
                points: vec![a, z],
                width: 0.25,
                fill: None,
            });
        }
        primitives.push(outline(rect_of(vote), 0.25));
        if let Some(voting) = &bubble.voting {
            primitives.push(placed_text(
                (vote.0 + vote.2) / 2.0,
                (vote.1 + vote.3) / 2.0,
                voting,
                2.6,
                TextAnchor::Middle,
            ));
        }
    }
    BubbleView {
        id: bubble.id.clone(),
        tag: bubble.tag.clone(),
        first: bubble.first.clone(),
        succ: bubble.succ.clone(),
        kind: bubble.kind.clone(),
        location: bubble.location.clone(),
        voting: bubble.voting.clone(),
        sil: bubble.sil.clone(),
        attached_to: bubble.attached_to.clone(),
        attached_port: bubble.attached_port.clone(),
        signal_to: bubble.signal_to.clone(),
        x: bubble.x,
        y: bubble.y,
        bounds: rect_of(crate::layout::function_box(bubble)),
        vote_box: vote.map(rect_of),
        vote_stem,
        primitives,
    }
}

fn valve_bubble_view(x: f64, y: f64, letters: &str, number: &str, valve: &str) -> ValveBubbleView {
    let mut primitives = symbol::get("instrumentation_bubble_shape_field")
        .map(|spec| place_geometry(spec, x, y, 0.0, false))
        .unwrap_or_default();
    let mut chars = letters.chars();
    let first = chars.next().map_or_else(String::new, |ch| ch.to_string());
    let rest: String = chars.collect();
    let size = if letters.chars().count() <= 3 {
        2.8
    } else {
        2.3
    };
    primitives.push(placed_text(
        x,
        y + 1.8,
        &format!("{first}{rest}"),
        size,
        TextAnchor::Middle,
    ));
    primitives.push(placed_text(x, y - 2.0, number, 2.8, TextAnchor::Middle));
    ValveBubbleView {
        valve: valve.to_string(),
        x,
        y,
        letters: letters.to_string(),
        number: number.to_string(),
        primitives,
    }
}

/// Resolve the document into the canvas's absolute drawing.
#[must_use]
pub fn project(document: &PnidDocument) -> DrawingView {
    let routes = document.routes();
    let lettered = crate::layout::lettered_pipes(document);
    let spots = crate::layout::label_spots(document);
    let jumps = crate::layout::jump_points(document);
    let mut labels = Vec::new();
    for item in &document.items {
        let (Some(spot), Some(tag)) = (spots.get(&item.id), item.tag.as_deref()) else {
            continue;
        };
        if tag.is_empty() {
            continue;
        }
        let size = symbol::get(&item.dexpi_class).map_or(2.8, |spec| {
            if spec.kind == symbol::SymbolKind::Equipment {
                3.4
            } else {
                2.8
            }
        });
        labels.push(LabelView {
            at: Point::new(spot.x, spot.y),
            text: tag.to_string(),
            size,
            anchor: spot.anchor,
            owner: item.id.clone(),
            kind: "item",
        });
    }
    for pipe in &document.pipes {
        let Some(spot) = lettered.get(&pipe.id) else {
            continue;
        };
        labels.push(LabelView {
            at: Point::new(spot.x, spot.y),
            text: crate::layout::pipe_label_text(pipe),
            size: crate::layout::LABEL_SIZE,
            anchor: spot.anchor,
            owner: pipe.id.clone(),
            kind: "line",
        });
    }
    let marks = crate::marks::pipe_marks(document, &lettered)
        .into_iter()
        .flat_map(|(pipe, marks)| marks.into_iter().map(move |mark| (pipe.clone(), mark)))
        .map(|(pipe, mark)| {
            let primitives = symbol::get(mark.symbol)
                .map(|spec| place_geometry(spec, mark.x, mark.y, mark.angle, false))
                .unwrap_or_default();
            MarkView {
                kind: mark.kind,
                symbol: mark.symbol,
                pipe,
                x: mark.x,
                y: mark.y,
                angle: mark.angle,
                primary: mark.primary,
                primitives,
            }
        })
        .collect();
    let bubbles = document
        .bubbles
        .iter()
        .map(|bubble| bubble_view(document, bubble))
        .collect();
    let valve_bubbles = crate::layout::valve_bubbles(document)
        .into_iter()
        .map(|(x, y, letters, number, valve)| valve_bubble_view(x, y, &letters, &number, &valve))
        .collect();
    let signals = crate::layout::signal_lines(document)
        .into_iter()
        .map(|line| {
            let points: Vec<Point> = line.points.iter().map(|&(x, y)| Point::new(x, y)).collect();
            SignalView {
                kind: line.kind.to_string(),
                bubble: line.bubble,
                other: line.other,
                points: points.clone(),
                link: line.link,
                primitives: vec![PlacedPrimitive::Polyline {
                    points,
                    width: 0.3,
                    fill: None,
                }],
            }
        })
        .collect();
    let trips = document
        .trips
        .iter()
        .map(|trip| {
            let box_ = crate::layout::trip_box(trip);
            TripView {
                id: trip.id.clone(),
                text: trip.text.clone(),
                x: trip.x,
                y: trip.y,
                bounds: rect_of(box_),
                primitives: vec![
                    outline(rect_of(box_), 0.25),
                    placed_text(
                        (box_.0 + box_.2) / 2.0,
                        (box_.1 + box_.3) / 2.0,
                        &trip.text,
                        2.6,
                        TextAnchor::Middle,
                    ),
                ],
            }
        })
        .collect();
    let notes = document
        .notes
        .iter()
        .map(|note| {
            let rows = crate::layout::note_rows(note, crate::wording::Lang::Zh);
            let primitives = rows
                .iter()
                .map(|(text, x, y)| placed_text(*x, *y, text, note.size, TextAnchor::Start))
                .collect();
            NoteView {
                id: note.id.clone(),
                text: note.text.clone(),
                number: note.number.clone(),
                size: note.size,
                about: note.about.clone(),
                x: note.x,
                y: note.y,
                bounds: rect_of(crate::layout::note_box(note)),
                primitives,
            }
        })
        .collect();
    DrawingView {
        id: document.id.clone(),
        width: document.width,
        height: document.height,
        title_block: document.title_block.clone(),
        frame: crate::sheet::primitives(
            document.width,
            document.height,
            &document.title_block,
            crate::wording::Lang::Zh,
        ),
        items: document.items.iter().filter_map(project_item).collect(),
        pipes: document
            .pipes
            .iter()
            .map(|pipe| {
                let route: Vec<(f64, f64)> = routes
                    .get(&pipe.id)
                    .map(|points| points.iter().map(|point| (point.0, point.1)).collect())
                    .unwrap_or_default();
                let pipe_jumps = jumps.get(&pipe.id).cloned().unwrap_or_default();
                PipeView {
                    id: pipe.id.clone(),
                    from_item: pipe.from_item.clone(),
                    from_port: pipe.from_port.clone(),
                    to_item: pipe.to_item.clone(),
                    to_port: pipe.to_port.clone(),
                    line_number: pipe.line_number.clone(),
                    fluid_code: pipe.fluid_code.clone(),
                    dn: pipe.dn.clone(),
                    route: route.iter().map(|&(x, y)| Point::new(x, y)).collect(),
                    jumps: pipe_jumps.iter().map(|&(x, y)| Point::new(x, y)).collect(),
                    primitives: crate::layout::pipe_primitives(&route, &pipe_jumps),
                    pinned: pipe.route_points.is_some(),
                }
            })
            .collect(),
        labels,
        marks,
        bubbles,
        valve_bubbles,
        signals,
        trips,
        notes,
    }
}
