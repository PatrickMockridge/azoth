//! The headless SVG writer against the projection.

use azoth_pnid::model::{ConnectOptions, PnidDocument};
use azoth_pnid::{projection, svg};

fn sheet() -> PnidDocument {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
    document.title_block.title = "Pump & tank".to_string();
    let pump = document
        .place("CentrifugalPump", 70.0, 170.0, Some("P-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let tank = document
        .place("Tank", 260.0, 170.0, Some("T-101"), 0.0)
        .unwrap()
        .id
        .clone();
    document
        .connect(
            &pump,
            "discharge",
            &tank,
            "in",
            &ConnectOptions {
                line_number: Some("L-101".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
    document
}

#[test]
fn the_sheet_is_a_complete_scaled_svg() {
    let document = sheet();
    let view = projection::project(&document);
    let text = svg::svg(&view);
    assert!(text.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(text.trim_end().ends_with("</svg>"));
    assert!(text.contains("width=\"420mm\""));
    assert!(text.contains("height=\"297mm\""));
    assert!(text.contains("P-101"));
    assert!(text.contains("L-101"));
    assert!(text.contains("<polyline"));
    assert!(text.contains("Pump &amp; tank"), "text must be escaped");
}

#[test]
fn the_frame_and_items_are_rendered_once() {
    let document = sheet();
    let view = projection::project(&document);
    let text = svg::svg(&view);
    assert_eq!(text.matches("<svg").count(), 1);
    assert_eq!(text.matches("</svg>").count(), 1);
    assert!(!view.frame.is_empty(), "the frame has primitives");
    assert!(view.items.iter().all(|item| !item.primitives.is_empty()));
}
