//! The compiled table is the captured OpenPnID catalogue, field by field.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use azoth_pnid::{
    GROUPS, SECTIONS, SymbolKind, SymbolPrimitive, SymbolSpec, catalogue, get, placeable, section,
};
use serde_json::Value;

fn capture() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/symbols.json");
    serde_json::from_str(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
    )
    .expect("the capture is JSON")
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1e-9
}

fn number(row: &Value) -> f64 {
    row.as_f64().expect("a number")
}

fn same_optional(actual: Option<&str>, expected: &Value) -> bool {
    match expected {
        Value::Null => actual.is_none(),
        Value::String(text) => actual == Some(text.as_str()),
        _ => false,
    }
}

fn kind_name(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Equipment => "equipment",
        SymbolKind::PipingComponent => "piping_component",
        SymbolKind::OffPage => "off_page",
        SymbolKind::Actuator => "actuator",
        SymbolKind::Annotation => "annotation",
    }
}

fn assert_geometry(symbol: &SymbolSpec, rows: &[Value]) {
    assert_eq!(
        symbol.geometry.len(),
        rows.len(),
        "{}: geometry count",
        symbol.key
    );
    for (primitive, expected) in symbol.geometry.iter().zip(rows) {
        match primitive {
            SymbolPrimitive::Polyline {
                points,
                width,
                fill,
            } => {
                assert_eq!(expected["type"], "polyline", "{}", symbol.key);
                let expected_points = expected["points"].as_array().expect("points");
                assert_eq!(points.len(), expected_points.len(), "{}", symbol.key);
                for ((x, y), point) in points.iter().zip(expected_points) {
                    assert!(close(*x, number(&point[0])), "{}: point x", symbol.key);
                    assert!(close(*y, number(&point[1])), "{}: point y", symbol.key);
                }
                assert!(close(*width, number(&expected["width"])), "{}", symbol.key);
                let fill_name = match fill {
                    None => Value::Null,
                    Some(azoth_pnid::Fill::White) => Value::String("white".into()),
                    Some(azoth_pnid::Fill::Stroke) => Value::String("stroke".into()),
                };
                assert_eq!(
                    expected.get("fill").cloned().unwrap_or(Value::Null),
                    fill_name
                );
            }
            SymbolPrimitive::Circle {
                center,
                radius,
                width,
                fill,
            } => {
                assert_eq!(expected["type"], "circle", "{}", symbol.key);
                assert!(close(center.0, number(&expected["center"][0])));
                assert!(close(center.1, number(&expected["center"][1])));
                assert!(close(*radius, number(&expected["radius"])));
                assert!(close(*width, number(&expected["width"])));
                let fill_name = match fill {
                    None => Value::Null,
                    Some(azoth_pnid::Fill::White) => Value::String("white".into()),
                    Some(azoth_pnid::Fill::Stroke) => Value::String("stroke".into()),
                };
                assert_eq!(
                    expected.get("fill").cloned().unwrap_or(Value::Null),
                    fill_name
                );
            }
            SymbolPrimitive::Arc {
                center,
                radius,
                start,
                end,
                width,
            } => {
                assert_eq!(expected["type"], "arc", "{}", symbol.key);
                assert!(close(center.0, number(&expected["center"][0])));
                assert!(close(center.1, number(&expected["center"][1])));
                assert!(close(*radius, number(&expected["radius"])));
                assert!(close(*start, number(&expected["start"])));
                assert!(close(*end, number(&expected["end"])));
                assert!(close(*width, number(&expected["width"])));
            }
            SymbolPrimitive::Text { at, text, height } => {
                assert_eq!(expected["type"], "text", "{}", symbol.key);
                assert!(close(at.0, number(&expected["at"][0])));
                assert!(close(at.1, number(&expected["at"][1])));
                assert_eq!(*text, expected["text"].as_str().expect("text"));
                assert!(close(*height, number(&expected["height"])));
            }
        }
    }
}

#[test]
fn the_table_is_the_captured_catalogue() {
    let capture = capture();
    assert_eq!(capture["count"].as_u64(), Some(143));
    let rows = capture["symbols"].as_array().expect("symbols");
    assert_eq!(rows.len(), catalogue().len());

    let mut annotations = 0;
    for row in rows {
        let key = row["key"].as_str().expect("key");
        let symbol = get(key).unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(
            kind_name(symbol.kind),
            row["kind"].as_str().unwrap(),
            "{key}"
        );
        assert!(same_optional(symbol.shape, &row["shape"]), "{key}: shape");
        assert_eq!(symbol.element, row["element"].as_str().unwrap(), "{key}");
        assert!(
            same_optional(symbol.dexpi_class, &row["dexpi_class"]),
            "{key}: class"
        );
        assert!(same_optional(symbol.rdl, &row["rdl"]), "{key}: rdl");
        assert!(
            same_optional(symbol.iso_symbol, &row["iso_symbol"]),
            "{key}: iso"
        );
        assert!(
            same_optional(symbol.tag_letter, &row["tag_letter"]),
            "{key}: tag letter"
        );
        assert_eq!(symbol.label, row["label"].as_str().unwrap(), "{key}");
        assert_eq!(symbol.role, row["role"].as_str().unwrap(), "{key}");
        assert!(close(symbol.scale, number(&row["scale"])), "{key}: scale");
        assert_eq!(
            symbol.datasheet,
            row["datasheet"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| item.as_str().unwrap())
                .collect::<Vec<_>>()
                .as_slice(),
            "{key}: datasheet"
        );

        let ports = row["ports"].as_array().expect("ports");
        assert_eq!(symbol.ports.len(), ports.len(), "{key}: ports");
        for (port, expected) in symbol.ports.iter().zip(ports) {
            assert_eq!(port.name, expected["name"].as_str().unwrap());
            assert_eq!(
                serde_json::to_value(port.side).unwrap(),
                expected["side"],
                "{key}: {} side",
                port.name
            );
            assert!(close(port.dx, number(&expected["dx"])));
            assert!(close(port.dy, number(&expected["dy"])));
            assert!(same_optional(port.nozzle_class, &expected["nozzle_class"]));
        }

        assert_geometry(symbol, row["geometry"].as_array().expect("geometry"));

        let bbox = row["bbox"].as_array().expect("bbox");
        let actual = symbol.bbox();
        assert!(close(actual.min_x, number(&bbox[0])), "{key}: bbox min x");
        assert!(close(actual.min_y, number(&bbox[1])), "{key}: bbox min y");
        assert!(close(actual.max_x, number(&bbox[2])), "{key}: bbox max x");
        assert!(close(actual.max_y, number(&bbox[3])), "{key}: bbox max y");
        assert!(close(symbol.width(), number(&row["width"])), "{key}: width");
        assert!(
            close(symbol.height(), number(&row["height"])),
            "{key}: height"
        );

        annotations += usize::from(symbol.kind == SymbolKind::Annotation);
        assert!(
            row["todo"].as_array().is_some_and(|items| items.is_empty()),
            "{key}: draft"
        );
    }
    assert_eq!(annotations, 10);
    assert_eq!(placeable().count(), 133);
    assert_eq!(catalogue().len(), 143);
}

#[test]
fn the_palette_sections_and_groups_are_the_captured_ones() {
    assert_eq!(SECTIONS.len(), 6);
    assert_eq!(GROUPS.len(), 132);
    assert!(section("equipment").is_some());
    assert!(section("piping_component").is_some());
    assert!(azoth_pnid::group("CentrifugalPump").is_some());
    assert!(section("no_such_section").is_none());
    assert!(get("NoSuchSymbol").is_none());
}
