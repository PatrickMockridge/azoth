//! The sheet as SVG: the projection's primitives, written once and to scale.
//!
//! The canvas draws [`DrawingView`]; this writer draws the same primitives to a standalone
//! document. It adds no geometry and no symbols: the frame, title block, items, pipes,
//! labels, marks, bubbles, signals, trips and notes all come from the projection. The
//! sheet is y-up in millimetres and SVG is y-down, so every point is flipped once here.

use std::fmt::Write as _;

use crate::projection::{DrawingView, PlacedPrimitive, Point, TextAnchor};
use crate::symbol::Fill;

const STROKE: &str = "#000000";
const WHITE: &str = "#ffffff";

/// The sheet as a complete SVG document.
#[must_use]
pub fn svg(view: &DrawingView) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" \
viewBox=\"0 0 {w} {h}\" version=\"1.1\">",
        w = number(view.width),
        h = number(view.height),
    );
    let _ = writeln!(
        out,
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{WHITE}\"/>",
        number(view.width),
        number(view.height),
    );
    for primitive in &view.frame {
        write_primitive(&mut out, primitive, view.height);
    }
    for item in &view.items {
        for primitive in &item.primitives {
            write_primitive(&mut out, primitive, view.height);
        }
    }
    for pipe in &view.pipes {
        for primitive in &pipe.primitives {
            write_primitive(&mut out, primitive, view.height);
        }
    }
    for mark in &view.marks {
        for primitive in &mark.primitives {
            write_primitive(&mut out, primitive, view.height);
        }
    }
    for bubble in &view.bubbles {
        for primitive in &bubble.primitives {
            write_primitive(&mut out, primitive, view.height);
        }
        if let Some(stem) = &bubble.vote_stem {
            let [a, b] = stem;
            write_line(&mut out, a, b, 0.25, view.height);
        }
    }
    for bubble in &view.valve_bubbles {
        for primitive in &bubble.primitives {
            write_primitive(&mut out, primitive, view.height);
        }
    }
    for signal in &view.signals {
        for primitive in &signal.primitives {
            write_primitive(&mut out, primitive, view.height);
        }
    }
    for trip in &view.trips {
        for primitive in &trip.primitives {
            write_primitive(&mut out, primitive, view.height);
        }
    }
    for label in &view.labels {
        write_text(
            &mut out,
            label.at,
            &label.text,
            label.size,
            0.0,
            label.anchor,
            false,
            view.height,
        );
    }
    for note in &view.notes {
        for primitive in &note.primitives {
            write_primitive(&mut out, primitive, view.height);
        }
    }
    out.push_str("</svg>\n");
    out
}

fn write_primitive(out: &mut String, primitive: &PlacedPrimitive, height: f64) {
    match primitive {
        PlacedPrimitive::Polyline {
            points,
            width,
            fill,
        } => {
            let mut text = String::new();
            for (index, point) in points.iter().enumerate() {
                if index > 0 {
                    text.push(' ');
                }
                let _ = write!(text, "{},{}", number(point.x), number(height - point.y));
            }
            let fill = match fill {
                Some(Fill::White) => WHITE,
                Some(Fill::Stroke) => STROKE,
                None => "none",
            };
            let _ = writeln!(
                out,
                "<polyline points=\"{text}\" fill=\"{fill}\" stroke=\"{STROKE}\" \
stroke-width=\"{}\" stroke-linecap=\"butt\" stroke-linejoin=\"miter\"/>",
                width.max(0.01),
            );
        }
        PlacedPrimitive::Circle {
            center,
            radius,
            width,
            fill,
        } => {
            let fill = match fill {
                Some(Fill::White) => WHITE,
                Some(Fill::Stroke) => STROKE,
                None => "none",
            };
            let _ = writeln!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{fill}\" stroke=\"{STROKE}\" \
stroke-width=\"{}\"/>",
                number(center.x),
                number(height - center.y),
                number(*radius),
                width.max(0.01),
            );
        }
        PlacedPrimitive::Arc {
            center,
            radius,
            start,
            end,
            width,
        } => {
            let points = arc_points(*center, *radius, *start, *end, height);
            let mut text = String::new();
            for (index, point) in points.iter().enumerate() {
                if index > 0 {
                    text.push(' ');
                }
                let _ = write!(text, "{},{}", number(point.0), number(point.1));
            }
            let _ = writeln!(
                out,
                "<polyline points=\"{text}\" fill=\"none\" stroke=\"{STROKE}\" \
stroke-width=\"{}\" stroke-linecap=\"butt\" stroke-linejoin=\"round\"/>",
                width.max(0.01),
            );
        }
        PlacedPrimitive::Text {
            at,
            text,
            height: size,
            rotation,
            anchor,
            bold,
        } => write_text(out, *at, text, *size, *rotation, *anchor, *bold, height),
    }
}

fn write_line(out: &mut String, a: &Point, b: &Point, width: f64, height: f64) {
    let _ = writeln!(
        out,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{STROKE}\" \
stroke-width=\"{}\"/>",
        number(a.x),
        number(height - a.y),
        number(b.x),
        number(height - b.y),
        width,
    );
}

#[allow(clippy::too_many_arguments)]
fn write_text(
    out: &mut String,
    at: Point,
    text: &str,
    size: f64,
    rotation: f64,
    anchor: TextAnchor,
    bold: bool,
    height: f64,
) {
    let anchor = match anchor {
        TextAnchor::Start => "start",
        TextAnchor::Middle => "middle",
        TextAnchor::End => "end",
    };
    let weight = if bold { " bold" } else { "" };
    let x = number(at.x);
    let y = number(height - at.y);
    let transform = if rotation.abs() > f64::EPSILON {
        format!(" transform=\"rotate({} {} {})\"", number(-rotation), x, y)
    } else {
        String::new()
    };
    let _ = writeln!(
        out,
        "<text x=\"{x}\" y=\"{y}\" font-family=\"sans-serif\" font-size=\"{}\" \
font-weight=\"{weight}\" text-anchor=\"{anchor}\"{transform} fill=\"{STROKE}\">{}</text>",
        size.max(0.1),
        escape(text),
    );
}

fn arc_points(center: Point, radius: f64, start: f64, end: f64, height: f64) -> Vec<(f64, f64)> {
    let span = {
        let difference = (end - start).rem_euclid(360.0);
        if difference.abs() < f64::EPSILON {
            360.0
        } else {
            difference
        }
    };
    let steps = ((span / 5.0).ceil() as usize).max(2);
    let mut points = Vec::with_capacity(steps + 1);
    for index in 0..=steps {
        let angle = (start + span * index as f64 / steps as f64).to_radians();
        points.push((
            center.x + radius * angle.cos(),
            height - (center.y + radius * angle.sin()),
        ));
    }
    points
}

fn number(value: f64) -> String {
    let mut text = format!("{value:.3}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text == "-0" {
        text = "0".to_string();
    }
    text
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}
