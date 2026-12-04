//! A native ASCII DXF writer for the P&ID.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/dxf.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! R2000 (`AC1015`) keeps `LWPOLYLINE`, lineweights and `\U+XXXX` text
//! escapes. Coordinates are millimetres, Y up, 1:1: the sheet is not flipped.
//! Handles and timestamps are fixed, so the same view writes the same bytes.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::marks::{is_process, nozzle_symbol};
use crate::projection::{DrawingView, PlacedPrimitive, TextAnchor};
use crate::symbol::{self, SymbolPrimitive};

/// The application id carrying DEXPI identity on an entity.
pub const APPID: &str = "OPENPNID";

/// layer -> (ACI colour, default lineweight in 1/100 mm)
pub const LAYERS: &[(&str, i64, i64)] = &[
    ("PID-EQUIPMENT", 7, 35),
    ("PID-NOZZLE", 7, 25),
    ("PID-PIPING", 7, 50),
    ("PID-UTILITY", 5, 35),
    ("PID-VALVE", 7, 25),
    ("PID-INSTRUMENT", 3, 20),
    ("PID-MEASURING", 3, 18),
    ("PID-SIGNAL", 3, 18),
    ("PID-TEXT", 7, 18),
    ("PID-TITLE", 7, 35),
    ("PID-DATA", 8, 18),
];

const KIND_LAYER: &[(&str, &str)] = &[
    ("equipment", "PID-EQUIPMENT"),
    ("piping_component", "PID-VALVE"),
    ("off_page", "PID-PIPING"),
    ("actuator", "PID-INSTRUMENT"),
    ("annotation", "PID-TEXT"),
];

/// One DXF entity, as the semantic record the tests compare.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct DxfEntity {
    #[serde(rename = "type")]
    pub kind: String,
    pub layer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insert: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xscale: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yscale: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub halign: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valign: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xdata: Option<Vec<(i32, String)>>,
}

/// One layer in the output.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DxfLayer {
    pub name: String,
    pub color: i64,
    pub linetype: String,
    pub lineweight: i64,
}

/// One BLOCK: a symbol's geometry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DxfBlock {
    pub name: String,
    pub entities: Vec<DxfEntity>,
}

/// What an export wrote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DxfExport {
    pub dxf: String,
    pub entities: usize,
    pub blocks: usize,
}

/// Write the sheet as DXF text and report its size.
#[must_use]
pub fn export(view: &DrawingView) -> DxfExport {
    let drawing = records(view);
    DxfExport {
        dxf: write(&drawing),
        entities: drawing.entities.len(),
        blocks: drawing.blocks.len(),
    }
}

/// The whole CAD file, before it is spelt out as group codes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DxfDrawing {
    pub header: BTreeMap<String, String>,
    pub layers: Vec<DxfLayer>,
    pub blocks: Vec<DxfBlock>,
    pub entities: Vec<DxfEntity>,
}

fn align(anchor: TextAnchor) -> (i64, i64) {
    match anchor {
        TextAnchor::Start => (0, 0),
        TextAnchor::Middle => (1, 2),
        TextAnchor::End => (2, 0),
    }
}

fn layer_of(kind: &str) -> &str {
    KIND_LAYER
        .iter()
        .find(|(key, _)| *key == kind)
        .map_or("PID-EQUIPMENT", |(_, layer)| *layer)
}

fn text(
    layer: &str,
    value: &str,
    at: [f64; 2],
    height: f64,
    anchor: TextAnchor,
    xdata: Option<Vec<(i32, String)>>,
) -> DxfEntity {
    let (halign, valign) = align(anchor);
    DxfEntity {
        kind: "TEXT".to_string(),
        layer: layer.to_string(),
        insert: Some(at),
        rotation: Some(0.0),
        text: Some(value.to_string()),
        height: Some(height),
        halign: Some(halign),
        valign: Some(valign),
        xdata,
        ..DxfEntity::default()
    }
}

fn polyline(layer: &str, points: Vec<[f64; 2]>, xdata: Option<Vec<(i32, String)>>) -> DxfEntity {
    DxfEntity {
        kind: "LWPOLYLINE".to_string(),
        layer: layer.to_string(),
        points: Some(points),
        closed: Some(false),
        xdata,
        ..DxfEntity::default()
    }
}

fn insert(
    layer: &str,
    name: &str,
    at: [f64; 2],
    rotation: f64,
    mirrored: bool,
    xdata: Option<Vec<(i32, String)>>,
) -> DxfEntity {
    DxfEntity {
        kind: "INSERT".to_string(),
        layer: layer.to_string(),
        name: Some(name.to_string()),
        insert: Some(at),
        rotation: Some(rotation),
        xscale: Some(if mirrored { -1.0 } else { 1.0 }),
        yscale: Some(1.0),
        xdata,
        ..DxfEntity::default()
    }
}

fn primitive_entity(primitive: &PlacedPrimitive, layer: &str) -> Option<DxfEntity> {
    Some(match primitive {
        PlacedPrimitive::Polyline { points, .. } => polyline(
            layer,
            points.iter().map(|point| [point.x, point.y]).collect(),
            None,
        ),
        PlacedPrimitive::Circle { center, radius, .. } => DxfEntity {
            kind: "CIRCLE".to_string(),
            layer: layer.to_string(),
            center: Some([center.x, center.y]),
            radius: Some(*radius),
            ..DxfEntity::default()
        },
        PlacedPrimitive::Arc {
            center,
            radius,
            start,
            end,
            ..
        } => DxfEntity {
            kind: "ARC".to_string(),
            layer: layer.to_string(),
            center: Some([center.x, center.y]),
            radius: Some(*radius),
            start: Some(*start),
            end: Some(*end),
            ..DxfEntity::default()
        },
        PlacedPrimitive::Text {
            at,
            text: value,
            height,
            rotation,
            anchor,
            ..
        } => {
            if *rotation == 0.0 {
                text(layer, value, [at.x, at.y], *height, *anchor, None)
            } else {
                let mut entity = text(layer, value, [at.x, at.y], *height, *anchor, None);
                entity.rotation = Some(*rotation);
                entity
            }
        }
    })
}

fn block_entity(primitive: &SymbolPrimitive) -> DxfEntity {
    match primitive {
        SymbolPrimitive::Polyline { points, .. } => DxfEntity {
            kind: "LWPOLYLINE".to_string(),
            layer: "0".to_string(),
            points: Some(points.iter().map(|&(x, y)| [x, y]).collect()),
            closed: Some(false),
            ..DxfEntity::default()
        },
        SymbolPrimitive::Circle { center, radius, .. } => DxfEntity {
            kind: "CIRCLE".to_string(),
            layer: "0".to_string(),
            center: Some([center.0, center.1]),
            radius: Some(*radius),
            ..DxfEntity::default()
        },
        SymbolPrimitive::Arc {
            center,
            radius,
            start,
            end,
            ..
        } => DxfEntity {
            kind: "ARC".to_string(),
            layer: "0".to_string(),
            center: Some([center.0, center.1]),
            radius: Some(*radius),
            start: Some(*start),
            end: Some(*end),
            ..DxfEntity::default()
        },
        SymbolPrimitive::Text {
            at,
            text: value,
            height,
        } => text("0", value, [at.0, at.1], *height, TextAnchor::Middle, None),
    }
}

fn identity(item: &crate::projection::ItemView) -> Vec<(i32, String)> {
    let mut rows = vec![
        (1000, format!("DexpiClass={}", item.dexpi_class)),
        (1000, format!("ID={}", item.id)),
    ];
    if let Some(tag) = &item.tag {
        rows.push((1000, format!("Tag={tag}")));
    }
    if let Some(spec) = symbol::get(&item.dexpi_class) {
        if let Some(uri) = spec.rdl {
            rows.push((1000, format!("ComponentClassURI={uri}")));
        }
        if let Some(iso) = spec.iso_symbol {
            rows.push((1000, format!("SymbolRegistrationNumber={iso}")));
        }
    }
    rows
}

/// Build the CAD records from the projected sheet.
#[must_use]
pub fn records(view: &DrawingView) -> DxfDrawing {
    let mut entities = Vec::new();
    for primitive in &view.frame {
        if let Some(entity) = primitive_entity(primitive, "PID-TITLE") {
            entities.push(entity);
        }
    }

    let pipes: BTreeMap<&str, &crate::projection::PipeView> = view
        .pipes
        .iter()
        .map(|pipe| (pipe.id.as_str(), pipe))
        .collect();
    for pipe in &view.pipes {
        let layer = if is_process(pipe.fluid_code.as_deref()) {
            "PID-PIPING"
        } else {
            "PID-UTILITY"
        };
        let mut first = true;
        for primitive in &pipe.primitives {
            let mut entity =
                primitive_entity(primitive, layer).unwrap_or_else(|| DxfEntity::default());
            if first {
                first = false;
                entity.xdata = Some(vec![
                    (1000, format!("ID={}", pipe.id)),
                    (
                        1000,
                        format!(
                            "LineNumber={}",
                            pipe.line_number.clone().unwrap_or_default()
                        ),
                    ),
                    (
                        1000,
                        format!("FluidCode={}", pipe.fluid_code.clone().unwrap_or_default()),
                    ),
                    (
                        1000,
                        format!("NominalDiameter={}", pipe.dn.as_deref().unwrap_or_default()),
                    ),
                ]);
            }
            entities.push(entity);
        }
    }
    for mark in &view.marks {
        let layer = pipes.get(mark.pipe.as_str()).map_or("PID-PIPING", |pipe| {
            if is_process(pipe.fluid_code.as_deref()) {
                "PID-PIPING"
            } else {
                "PID-UTILITY"
            }
        });
        if let Some(spec) = symbol::get(mark.symbol) {
            if let Some(shape) = spec.shape {
                entities.push(insert(
                    layer,
                    shape,
                    [mark.x, mark.y],
                    mark.angle,
                    false,
                    Some(vec![
                        (1000, format!("DexpiClass={}", mark_class(mark.kind))),
                        (1000, format!("ID={}-{}", mark.pipe, mark.kind)),
                        (1000, format!("OnPipe={}", mark.pipe)),
                    ]),
                ));
            }
        }
    }
    for item in &view.items {
        if let Some(spec) = symbol::get(&item.dexpi_class) {
            if let Some(shape) = spec.shape {
                if !spec.geometry.is_empty() {
                    entities.push(insert(
                        layer_of(item.kind),
                        shape,
                        [item.x, item.y],
                        item.rotation,
                        item.mirrored,
                        Some(identity(item)),
                    ));
                }
            }
        }
        if item.kind == "equipment" {
            for port in &item.ports {
                if let Some(nozzle) = symbol::get(nozzle_symbol(port.nozzle_class.as_deref())) {
                    if let Some(shape) = nozzle.shape {
                        entities.push(insert(
                            "PID-NOZZLE",
                            shape,
                            [port.x, port.y],
                            port.angle,
                            false,
                            Some(vec![
                                (
                                    1000,
                                    format!(
                                        "DexpiClass={}",
                                        port.nozzle_class.as_deref().unwrap_or("Nozzle")
                                    ),
                                ),
                                (1000, format!("ID={}", port.nozzle_id)),
                                (
                                    1000,
                                    format!("Tag={}", port.sub_tag.clone().unwrap_or_default()),
                                ),
                                (1000, format!("OnEquipment={}", item.id)),
                                (1000, format!("Port={}", port.name)),
                            ]),
                        ));
                    }
                }
            }
        }
    }
    for label in &view.labels {
        entities.push(text(
            "PID-TEXT",
            &label.text,
            [label.at.x, label.at.y],
            label.size,
            label.anchor,
            None,
        ));
    }
    for bubble in &view.bubbles {
        if let Some(spec) = symbol::get(bubble_symbol(&bubble.kind, &bubble.location)) {
            if let Some(shape) = spec.shape {
                entities.push(insert(
                    "PID-INSTRUMENT",
                    shape,
                    [bubble.x, bubble.y],
                    -0.0,
                    false,
                    Some(vec![
                        (
                            1000,
                            format!(
                                "DexpiClass={}",
                                if bubble.kind == "interlock" {
                                    "ProcessSafetyFunction"
                                } else {
                                    "ProcessInstrumentationFunction"
                                }
                            ),
                        ),
                        (1000, format!("ID={}", bubble.id)),
                        (1000, format!("Tag={}", bubble.tag)),
                        (
                            1000,
                            format!("Function={}", format!("{}{}", bubble.first, bubble.succ)),
                        ),
                        (1000, format!("Location={}", bubble.location)),
                    ]),
                ));
            }
        }
        if bubble.kind == "interlock" {
            entities.push(text(
                "PID-INSTRUMENT",
                &bubble.tag,
                [bubble.x, bubble.y],
                if bubble.tag.chars().count() <= 4 {
                    2.8
                } else {
                    2.3
                },
                TextAnchor::Middle,
                None,
            ));
        } else {
            let letters = format!("{}{}", bubble.first, bubble.succ);
            entities.push(text(
                "PID-INSTRUMENT",
                &letters,
                [bubble.x, bubble.y + 1.8],
                if letters.chars().count() <= 3 {
                    2.8
                } else {
                    2.3
                },
                TextAnchor::Middle,
                None,
            ));
            entities.push(text(
                "PID-INSTRUMENT",
                &crate::layout::bubble_number(&bubble.tag),
                [bubble.x, bubble.y - 2.0],
                2.8,
                TextAnchor::Middle,
                None,
            ));
        }
        if let (Some(vote), Some(stem)) = (bubble.vote_box, bubble.vote_stem) {
            let mut box_ = polyline(
                "PID-INSTRUMENT",
                vec![
                    [vote.min_x, vote.min_y],
                    [vote.max_x, vote.min_y],
                    [vote.max_x, vote.max_y],
                    [vote.min_x, vote.max_y],
                ],
                None,
            );
            box_.closed = Some(true);
            entities.push(box_);
            entities.push(polyline(
                "PID-INSTRUMENT",
                vec![[stem[0].x, stem[0].y], [stem[1].x, stem[1].y]],
                None,
            ));
            if let Some(voting) = &bubble.voting {
                entities.push(text(
                    "PID-INSTRUMENT",
                    voting,
                    [
                        (vote.min_x + vote.max_x) / 2.0,
                        (vote.min_y + vote.max_y) / 2.0,
                    ],
                    2.6,
                    TextAnchor::Middle,
                    None,
                ));
            }
        }
    }
    for valve in &view.valve_bubbles {
        if let Some(spec) = symbol::get("instrumentation_bubble_shape_field") {
            if let Some(shape) = spec.shape {
                entities.push(insert(
                    "PID-INSTRUMENT",
                    shape,
                    [valve.x, valve.y],
                    0.0,
                    false,
                    Some(vec![
                        (1000, "DexpiClass=GlobeValve".to_string()),
                        (1000, format!("ID={}", valve.valve)),
                        (1000, "Role=ControlValveMark".to_string()),
                    ]),
                ));
            }
        }
        entities.push(text(
            "PID-INSTRUMENT",
            &valve.letters,
            [valve.x, valve.y + 1.8],
            2.3,
            TextAnchor::Middle,
            None,
        ));
        entities.push(text(
            "PID-INSTRUMENT",
            &valve.number,
            [valve.x, valve.y - 2.0],
            2.8,
            TextAnchor::Middle,
            None,
        ));
    }
    for signal in &view.signals {
        entities.push(polyline(
            if signal.kind == "measuring" {
                "PID-MEASURING"
            } else {
                "PID-SIGNAL"
            },
            signal
                .points
                .iter()
                .map(|point| [point.x, point.y])
                .collect(),
            Some(vec![
                (1000, "DexpiClass=InformationFlow".to_string()),
                (1000, format!("ID={}-{}", signal.bubble, signal.kind)),
                (
                    1000,
                    format!(
                        "ComponentClass={}",
                        if signal.kind == "measuring" {
                            "MeasuringLineFunction"
                        } else {
                            "SignalConveyingFunction"
                        }
                    ),
                ),
                (1000, format!("From={}", signal.other)),
                (1000, format!("To={}", signal.bubble)),
            ]),
        ));
    }
    for trip in &view.trips {
        let mut box_ = polyline(
            "PID-INSTRUMENT",
            vec![
                [trip.bounds.min_x, trip.bounds.min_y],
                [trip.bounds.max_x, trip.bounds.min_y],
                [trip.bounds.max_x, trip.bounds.max_y],
                [trip.bounds.min_x, trip.bounds.max_y],
            ],
            Some(vec![
                (1000, "DexpiClass=ActuatingElectricalFunction".to_string()),
                (1000, format!("ID={}", trip.id)),
            ]),
        );
        box_.closed = Some(true);
        entities.push(box_);
        entities.push(text(
            "PID-INSTRUMENT",
            &trip.text,
            [trip.x, trip.y],
            2.6,
            TextAnchor::Middle,
            None,
        ));
    }
    for note in &view.notes {
        for primitive in &note.primitives {
            if let PlacedPrimitive::Text {
                at,
                text: value,
                height,
                ..
            } = primitive
            {
                entities.push(text(
                    "PID-TEXT",
                    value,
                    [at.x, at.y],
                    *height,
                    TextAnchor::Start,
                    Some(vec![
                        (1000, "DexpiClass=Note".to_string()),
                        (1000, format!("ID={}", note.id)),
                    ]),
                ));
            }
        }
    }

    let mut blocks = Vec::new();
    let mut made = BTreeSet::new();
    for spec in symbol::catalogue() {
        if spec.geometry.is_empty() {
            continue;
        }
        let Some(shape) = spec.shape else {
            continue;
        };
        if !made.insert(shape) {
            continue;
        }
        blocks.push(DxfBlock {
            name: shape.to_string(),
            entities: spec.geometry.iter().map(block_entity).collect(),
        });
    }
    blocks.sort_by(|left, right| left.name.cmp(&right.name));

    let mut layers = vec![
        DxfLayer {
            name: "0".to_string(),
            color: 7,
            linetype: "CONTINUOUS".to_string(),
            lineweight: -3,
        },
        DxfLayer {
            name: "Defpoints".to_string(),
            color: 7,
            linetype: "CONTINUOUS".to_string(),
            lineweight: -3,
        },
    ];
    layers.extend(LAYERS.iter().map(|(name, color, lineweight)| DxfLayer {
        name: (*name).to_string(),
        color: *color,
        linetype: "CONTINUOUS".to_string(),
        lineweight: *lineweight,
    }));

    DxfDrawing {
        header: BTreeMap::from([
            ("$ACADVER".to_string(), "AC1015".to_string()),
            ("$INSUNITS".to_string(), "4".to_string()),
            ("$MEASUREMENT".to_string(), "1".to_string()),
            ("$DWGCODEPAGE".to_string(), "ANSI_1252".to_string()),
        ]),
        layers,
        blocks,
        entities,
    }
}

fn bubble_symbol(kind: &str, location: &str) -> &'static str {
    if kind == "interlock" {
        "instrumentation_interlock_shape"
    } else if location == crate::model::CENTRAL {
        "instrumentation_bubble_shape_central"
    } else {
        "instrumentation_bubble_shape_field"
    }
}

fn mark_class(kind: &str) -> &'static str {
    match kind {
        "flow" => "PipeFlowArrow",
        "insulation" => "InsulationSymbol",
        _ => "PipeSlopeSymbol",
    }
}

fn escape_text(value: &str) -> String {
    let mut out = String::new();
    for character in value.chars() {
        if character.is_ascii() {
            out.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\U+{unit:04X}"));
            }
        }
    }
    out
}

fn pair(out: &mut String, code: i32, value: &str) {
    out.push_str(&format!("{code}\n{value}\n"));
}

fn write_entity(out: &mut String, entity: &DxfEntity, handle: &mut u64) {
    pair(out, 0, &entity.kind);
    pair(out, 5, &format!("{handle:X}"));
    *handle += 1;
    pair(out, 8, &entity.layer);
    if let Some(points) = &entity.points {
        pair(out, 90, &points.len().to_string());
        for point in points {
            pair(out, 10, &point[0].to_string());
            pair(out, 20, &point[1].to_string());
        }
    }
    if let Some(center) = &entity.center {
        pair(out, 10, &center[0].to_string());
        pair(out, 20, &center[1].to_string());
    }
    if let Some(radius) = entity.radius {
        pair(out, 40, &radius.to_string());
    }
    if let Some(start) = entity.start {
        pair(out, 50, &start.to_string());
    }
    if let Some(end) = entity.end {
        pair(out, 51, &end.to_string());
    }
    if let Some(insert) = &entity.insert {
        pair(out, 10, &insert[0].to_string());
        pair(out, 20, &insert[1].to_string());
        pair(out, 30, "0.0");
    }
    if let Some(name) = &entity.name {
        pair(out, 2, name);
    }
    if let Some(rotation) = entity.rotation {
        pair(out, 50, &rotation.to_string());
    }
    if let Some(xscale) = entity.xscale {
        pair(out, 41, &xscale.to_string());
    }
    if let Some(yscale) = entity.yscale {
        pair(out, 42, &yscale.to_string());
    }
    if let Some(height) = entity.height {
        pair(out, 40, &height.to_string());
    }
    if let Some(value) = &entity.text {
        pair(out, 1, &escape_text(value));
    }
    if let Some(halign) = entity.halign {
        pair(out, 72, &halign.to_string());
    }
    if let Some(valign) = entity.valign {
        pair(out, 73, &valign.to_string());
    }
    if let Some(rows) = &entity.xdata {
        pair(out, 1001, APPID);
        for (code, value) in rows {
            pair(out, *code, &escape_text(value));
        }
    }
}

/// Spell the records out as R2000 ASCII DXF.
#[must_use]
pub fn write(drawing: &DxfDrawing) -> String {
    let mut out = String::new();
    let mut handle = 0x100u64;
    pair(&mut out, 0, "SECTION");
    pair(&mut out, 2, "HEADER");
    for (name, value) in &drawing.header {
        pair(&mut out, 9, name);
        pair(&mut out, 1, value);
    }
    pair(&mut out, 0, "ENDSEC");

    pair(&mut out, 0, "SECTION");
    pair(&mut out, 2, "TABLES");
    pair(&mut out, 0, "TABLE");
    pair(&mut out, 2, "LAYER");
    pair(&mut out, 70, &drawing.layers.len().to_string());
    for layer in &drawing.layers {
        pair(&mut out, 0, "LAYER");
        pair(&mut out, 2, &layer.name);
        pair(&mut out, 70, "0");
        pair(&mut out, 62, &layer.color.to_string());
        pair(&mut out, 6, &layer.linetype);
        pair(&mut out, 370, &layer.lineweight.to_string());
    }
    pair(&mut out, 0, "ENDTAB");
    pair(&mut out, 0, "ENDSEC");

    pair(&mut out, 0, "SECTION");
    pair(&mut out, 2, "BLOCKS");
    for block in &drawing.blocks {
        pair(&mut out, 0, "BLOCK");
        pair(&mut out, 8, "0");
        pair(&mut out, 2, &block.name);
        pair(&mut out, 70, "0");
        pair(&mut out, 10, "0.0");
        pair(&mut out, 20, "0.0");
        pair(&mut out, 30, "0.0");
        for entity in &block.entities {
            write_entity(&mut out, entity, &mut handle);
        }
        pair(&mut out, 0, "ENDBLK");
    }
    pair(&mut out, 0, "ENDSEC");

    pair(&mut out, 0, "SECTION");
    pair(&mut out, 2, "ENTITIES");
    for entity in &drawing.entities {
        write_entity(&mut out, entity, &mut handle);
    }
    pair(&mut out, 0, "ENDSEC");
    pair(&mut out, 0, "EOF");
    out
}
