//! The P&ID as DEXPI 2.0.1 XML.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/dexpi_xml_write.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! The document is DEXPI-semantic already: every item carries its class and
//! every pipe a segment. This module writes that model as the Plant and
//! Diagram packages, using `azoth_dexpi::writer` for the XML syntax so escaping
//! and indentation stay one decision. Attributes with no DEXPI home are named
//! in the report rather than lost quietly.

use std::collections::{BTreeMap, BTreeSet};

use azoth_dexpi::model::{
    Child, ComponentChild, Components, Data, DataValue, Document, Import, Model, Object, References,
};
use serde::Serialize;

use crate::error::PnidError;
use crate::model::{Item, Pipe, PnidDocument};
use crate::symbol::{self, SymbolKind, SymbolPrimitive};

const CORE: &str = "https://data.dexpi.org/models/2.0.1/Core.xml";
const PLANT: &str = "https://data.dexpi.org/models/2.0.1/Plant.xml";

/// What an export wrote and what it could not carry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DexpiExport {
    pub xml: String,
    pub written: usize,
    pub dropped: Vec<String>,
    pub stand_ins: Vec<String>,
}

/// Write the P&ID as DEXPI 2.0.1 XML.
///
/// # Errors
/// A non-finite quantity, which the writer refuses, or a writer failure.
pub fn export(document: &PnidDocument) -> Result<DexpiExport, PnidError> {
    let mut ids = Ids::default();
    let mut item_ids = BTreeMap::new();
    let mut port_ids = BTreeMap::new();
    let mut nozzle_ids = BTreeMap::new();
    for item in &document.items {
        item_ids.insert(item.id.clone(), ids.make(&item.id));
        for port in &item.ports {
            port_ids.insert((item.id.clone(), port.name.clone()), ids.make(&port.name));
            nozzle_ids.insert(
                (item.id.clone(), port.name.clone()),
                ids.make(&port.nozzle_id),
            );
        }
    }
    let mut dropped = Vec::new();
    for item in &document.items {
        for (key, value) in &item.attrs {
            if key != "Ident" && !value.trim().is_empty() {
                dropped.push(format!("{}:{}", item.id, key));
            }
        }
    }
    let mut connection_ids = BTreeMap::new();
    for pipe in &document.pipes {
        connection_ids.insert(
            pipe.id.clone(),
            ids.make(&format!("{}_connection", pipe.id)),
        );
    }
    let model = build(
        document,
        &mut ids,
        &item_ids,
        &port_ids,
        &nozzle_ids,
        &connection_ids,
    )?;
    let xml = azoth_dexpi::writer::write(&model)?;
    Ok(DexpiExport {
        written: count_objects(&model.model.children),
        xml,
        dropped,
        stand_ins: Vec::new(),
    })
}

fn build(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    connection_ids: &BTreeMap<String, String>,
) -> Result<Document, PnidError> {
    let plant_model_id = ids.make("PlantModel");
    let plant = plant_model(
        document,
        ids,
        item_ids,
        port_ids,
        nozzle_ids,
        connection_ids,
        &plant_model_id,
    );
    let (diagram, shapes) = diagram(
        document,
        ids,
        item_ids,
        port_ids,
        connection_ids,
        &plant_model_id,
    );
    let catalogue = shape_catalogue(shapes);
    let engineering = Object {
        id: None,
        name: None,
        ty: "Core/EngineeringModel".to_string(),
        children: vec![
            components("ConceptualModel", vec![plant]),
            components("Diagram", vec![diagram]),
            data(
                "ExportDateTime",
                DataValue::DateTime("1970-01-01T00:00:00".to_string()),
            ),
            data(
                "OriginatingSystemName",
                DataValue::String("azoth".to_string()),
            ),
            data(
                "OriginatingSystemVendorName",
                DataValue::String("azoth".to_string()),
            ),
            data(
                "OriginatingSystemVersion",
                DataValue::String(env!("CARGO_PKG_VERSION").to_string()),
            ),
            components("ShapeCatalogues", vec![catalogue]),
        ],
    };
    Ok(Document {
        model: Model {
            name: "azoth".to_string(),
            uri: "https://azoth.invalid/pnid".to_string(),
            imports: vec![
                Import {
                    prefix: "Core".to_string(),
                    source: CORE.to_string(),
                },
                Import {
                    prefix: "Plant".to_string(),
                    source: PLANT.to_string(),
                },
            ],
            children: vec![Child::Object(engineering)],
        },
    })
}

fn plant_model(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    connection_ids: &BTreeMap<String, String>,
    plant_model_id: &str,
) -> Object {
    let mut lines: BTreeMap<String, Vec<&Pipe>> = BTreeMap::new();
    for pipe in &document.pipes {
        let key = pipe
            .line_number
            .clone()
            .or_else(|| pipe.line.clone())
            .unwrap_or_else(|| pipe.id.clone());
        lines.entry(key).or_default().push(pipe);
    }
    let systems: Vec<Object> = lines
        .into_iter()
        .map(|(line, pipes)| {
            line_system(
                document,
                ids,
                item_ids,
                port_ids,
                connection_ids,
                &line,
                &pipes,
            )
        })
        .collect();
    let tagged: Vec<Object> = document
        .items
        .iter()
        .filter(|item| item.kind == SymbolKind::Equipment)
        .map(|item| equipment(item, item_ids, port_ids, nozzle_ids))
        .collect();
    Object {
        id: Some(plant_model_id.to_string()),
        name: None,
        ty: "Plant/PlantModel".to_string(),
        children: vec![
            components("PipingNetworkSystems", systems),
            components("TaggedPlantItems", tagged),
        ],
    }
}

fn line_system(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    connection_ids: &BTreeMap<String, String>,
    line: &str,
    pipes: &[&Pipe],
) -> Object {
    let first = pipes.first().expect("a line has a segment");
    let mut children = Vec::new();
    if let Some(number) = &first.line_number {
        children.push(data("LineNumber", DataValue::String(number.clone())));
    }
    children.extend(line_fields(first));
    let segments: Vec<Object> = pipes
        .iter()
        .map(|pipe| segment(document, ids, item_ids, port_ids, connection_ids, pipe))
        .collect();
    children.push(components("Segments", segments));
    Object {
        id: Some(ids.make(line)),
        name: None,
        ty: "Plant/Piping.PipingNetworkSystem".to_string(),
        children,
    }
}

fn line_fields(pipe: &Pipe) -> Vec<Child> {
    let mut children = Vec::new();
    if let Some(value) = &pipe.fluid_code {
        children.push(data("FluidCode", DataValue::String(value.clone())));
    }
    if let Some(value) = &pipe.piping_class {
        children.push(data("PipingClassCode", DataValue::String(value.clone())));
    }
    if let Some(value) = &pipe.dn {
        children.push(data(
            "NominalDiameterNumericalValueRepresentation",
            DataValue::String(value.clone()),
        ));
    }
    children
}

fn segment(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    connection_ids: &BTreeMap<String, String>,
    pipe: &Pipe,
) -> Object {
    let id = ids.make(&pipe.id);
    let connection_id = connection_ids.get(&pipe.id).cloned().unwrap_or_default();
    let inline = document
        .get(&pipe.to_item)
        .filter(|item| item.kind == SymbolKind::PipingComponent && item.dexpi_class != "PipeTee");
    let mut children = line_fields(pipe);
    if let Some(item) = inline {
        children.push(components(
            "Items",
            vec![inline_item(item, item_ids, port_ids)],
        ));
    }
    let source_item = item_ids.get(&pipe.from_item).cloned().unwrap_or_default();
    let source_node = node_id(port_ids, &pipe.from_item, &pipe.from_port);
    let target_item = item_ids.get(&pipe.to_item).cloned().unwrap_or_default();
    let target_node = node_id(port_ids, &pipe.to_item, &pipe.to_port);
    let connection = Object {
        id: Some(connection_id),
        name: None,
        ty: "Plant/Piping.Pipe".to_string(),
        children: vec![
            references("SourceItem", std::slice::from_ref(&source_item)),
            references("SourceNode", std::slice::from_ref(&source_node)),
            references("TargetItem", std::slice::from_ref(&target_item)),
            references("TargetNode", std::slice::from_ref(&target_node)),
        ],
    };
    children.push(components("Connections", vec![connection]));
    children.push(references("SourceItem", std::slice::from_ref(&source_item)));
    children.push(references("SourceNode", std::slice::from_ref(&source_node)));
    children.push(references("TargetItem", std::slice::from_ref(&target_item)));
    if inline.is_none() {
        children.push(references("TargetNode", std::slice::from_ref(&target_node)));
    }
    Object {
        id: Some(id),
        name: None,
        ty: "Plant/Piping.PipingNetworkSegment".to_string(),
        children,
    }
}

fn inline_item(
    item: &Item,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
) -> Object {
    let id = item_ids.get(&item.id).cloned().unwrap_or_default();
    let mut children = Vec::new();
    if let Some(tag) = &item.tag {
        children.push(data(
            "PipingComponentNumber",
            DataValue::String(tag.clone()),
        ));
    }
    let nodes: Vec<Object> = item
        .ports
        .iter()
        .map(|port| Object {
            id: port_ids.get(&(item.id.clone(), port.name.clone())).cloned(),
            name: None,
            ty: "Plant/Piping.PipingNode".to_string(),
            children: Vec::new(),
        })
        .collect();
    children.push(components("Nodes", nodes));
    Object {
        id: Some(id),
        name: None,
        ty: format!("Plant/Piping.{}", item.dexpi_class),
        children,
    }
}

fn equipment(
    item: &Item,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
) -> Object {
    let id = item_ids.get(&item.id).cloned().unwrap_or_default();
    let mut children = Vec::new();
    if let Some(tag) = &item.tag {
        children.push(data("TagName", DataValue::String(tag.clone())));
    }
    let nozzles: Vec<Object> = item
        .ports
        .iter()
        .map(|port| {
            let nozzle_id = nozzle_ids
                .get(&(item.id.clone(), port.name.clone()))
                .cloned();
            let node = port_ids.get(&(item.id.clone(), port.name.clone())).cloned();
            Object {
                id: nozzle_id,
                name: None,
                ty: format!(
                    "Plant/ProcessEquipment.{}",
                    port.nozzle_class.as_deref().unwrap_or("ProcessNozzle")
                ),
                children: vec![
                    data(
                        "SubTagName",
                        DataValue::String(
                            port.sub_tag.clone().unwrap_or_else(|| port.name.clone()),
                        ),
                    ),
                    components(
                        "Nodes",
                        vec![Object {
                            id: node,
                            name: None,
                            ty: "Plant/Piping.PipingNode".to_string(),
                            children: Vec::new(),
                        }],
                    ),
                ],
            }
        })
        .collect();
    children.push(components("Nozzles", nozzles));
    Object {
        id: Some(id),
        name: None,
        ty: format!("Plant/ProcessEquipment.{}", item.dexpi_class),
        children,
    }
}

fn diagram(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    connection_ids: &BTreeMap<String, String>,
    plant_model_id: &str,
) -> (Object, Vec<(&'static str, String, String)>) {
    let mut used: Vec<&'static str> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut shape_ids: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut shape_rows = Vec::new();
    for item in &document.items {
        let Some(spec) = symbol::get(&item.dexpi_class) else {
            continue;
        };
        if seen.insert(spec.key) {
            used.push(spec.key);
            let id = ids.make(spec.key);
            shape_ids.insert(spec.key, id.clone());
            shape_rows.push((
                spec.key,
                id,
                spec.iso_symbol.unwrap_or(spec.key).to_string(),
            ));
        }
    }
    let groups: Vec<Object> = document
        .items
        .iter()
        .map(|item| item_group(document, ids, item, item_ids, port_ids, &shape_ids))
        .chain(
            document
                .pipes
                .iter()
                .map(|pipe| pipe_group(document, port_ids, connection_ids, pipe)),
        )
        .collect();
    let diagram = Object {
        id: None,
        name: None,
        ty: "Core/Diagram.Diagram".to_string(),
        children: vec![
            data("Name", DataValue::String(document.id.clone())),
            data("MinX", DataValue::Double(0.0)),
            data("MinY", DataValue::Double(0.0)),
            data("MaxX", DataValue::Double(document.width)),
            data("MaxY", DataValue::Double(document.height)),
            data("BackgroundColor", color_rgb(255, 255, 255)),
            references("Represents", &[plant_model_id.to_string()]),
            components("Groups", groups),
        ],
    };
    let _ = used;
    (diagram, shape_rows)
}

fn item_group(
    document: &PnidDocument,
    ids: &mut Ids,
    item: &Item,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    shape_ids: &BTreeMap<&'static str, String>,
) -> Object {
    let Some(spec) = symbol::get(&item.dexpi_class) else {
        return Object {
            id: None,
            name: None,
            ty: "Core/Diagram.RepresentationGroup".to_string(),
            children: Vec::new(),
        };
    };
    let item_id = item_ids.get(&item.id).cloned().unwrap_or_default();
    let shape = shape_ids.get(spec.key).cloned().unwrap_or_default();
    let mut elements = vec![Child::Object(Object {
        id: None,
        name: None,
        ty: "Core/Diagram.ShapeUsage".to_string(),
        children: vec![
            data("IsMirrored", DataValue::Boolean(item.mirrored)),
            data("Position", point(item.x, document.height - item.y)),
            data(
                "Rotation",
                DataValue::Double((-item.rotation).rem_euclid(360.0)),
            ),
            data("ScaleX", DataValue::Double(1.0)),
            data("ScaleY", DataValue::Double(1.0)),
            references("Shape", &[shape]),
        ],
    })];
    if let Some(tag) = &item.tag {
        let offset = if item.kind == SymbolKind::Equipment {
            14.0
        } else {
            8.7
        };
        let label_type = if item.kind == SymbolKind::Equipment {
            "Plant/Diagram.EquipmentTagNameLabel"
        } else if item.kind == SymbolKind::PipingComponent {
            "Plant/Diagram.ValveLabel"
        } else {
            "Plant/Diagram.EquipmentTagNameLabel"
        };
        elements.push(Child::Object(Object {
            id: None,
            name: None,
            ty: label_type.to_string(),
            children: vec![components(
                "Elements",
                vec![Object {
                    id: None,
                    name: None,
                    ty: "Core/Diagram.Text".to_string(),
                    children: vec![
                        data(
                            "Alignment",
                            DataValue::Reference(
                                "Core/Diagram.TextAlignment.CenterCenter".to_string(),
                            ),
                        ),
                        data("Color", color()),
                        data("Font", DataValue::String("Arial".to_string())),
                        data(
                            "Position",
                            point(item.x, document.height - (item.y - offset)),
                        ),
                        data("Rotation", DataValue::Double(0.0)),
                        data("Size", DataValue::Double(3.0)),
                        data("Text", DataValue::String(tag.clone())),
                    ],
                }],
            )],
        }));
    }
    let node_positions: Vec<Object> = item
        .ports
        .iter()
        .filter_map(|port| {
            let node = port_ids
                .get(&(item.id.clone(), port.name.clone()))
                .cloned()?;
            Some(Object {
                id: Some(ids.make(&format!("Position_{node}"))),
                name: None,
                ty: "Plant/Diagram.PipingNodePosition".to_string(),
                children: vec![
                    references("Node", &[node]),
                    data(
                        "Position",
                        point(
                            item.x + port_position(item, port).0,
                            document.height - (item.y + port_position(item, port).1),
                        ),
                    ),
                ],
            })
        })
        .collect();
    Object {
        id: Some(ids.make(&format!("Group_{item_id}"))),
        name: None,
        ty: "Core/Diagram.RepresentationGroup".to_string(),
        children: vec![
            references("Represents", &[item_id]),
            components(
                "Groups",
                vec![Object {
                    id: None,
                    name: None,
                    ty: "Core/Diagram.Static".to_string(),
                    children: vec![Child::Components(Components {
                        property: "Elements".to_string(),
                        children: elements
                            .into_iter()
                            .filter_map(|child| match child {
                                Child::Object(object) => Some(ComponentChild::Object(object)),
                                _ => None,
                            })
                            .collect(),
                    })],
                }],
            ),
            components("NodePositions", node_positions),
        ],
    }
}

fn port_position(item: &Item, port: &crate::model::Port) -> (f64, f64) {
    crate::symbol::place_point(port.dx, port.dy, item.rotation, item.mirrored)
}

fn pipe_group(
    document: &PnidDocument,
    port_ids: &BTreeMap<(String, String), String>,
    connection_ids: &BTreeMap<String, String>,
    pipe: &Pipe,
) -> Object {
    let node = |item: &str, port: &str| {
        port_ids
            .get(&(item.to_string(), port.to_string()))
            .cloned()
            .unwrap_or_default()
    };
    let source = node(&pipe.from_item, &pipe.from_port);
    let target = node(&pipe.to_item, &pipe.to_port);
    let route = document.route(pipe);
    let inner: Vec<DataValue> = route
        .get(1..route.len().saturating_sub(1))
        .unwrap_or_default()
        .iter()
        .map(|p| point(p.0, document.height - p.1))
        .collect();
    let mut children = Vec::new();
    if !inner.is_empty() {
        children.push(Child::Data(Data {
            property: "InnerPoints".to_string(),
            values: inner,
        }));
    }
    children.push(references("Source", &[format!("Position_{source}")]));
    children.push(references("Target", &[format!("Position_{target}")]));
    children.push(data("Stroke", stroke(0.5)));
    let line = Object {
        id: None,
        name: None,
        ty: "Core/Diagram.ConnectorLine".to_string(),
        children,
    };
    Object {
        id: None,
        name: None,
        ty: "Core/Diagram.RepresentationGroup".to_string(),
        children: vec![
            references(
                "Represents",
                &[connection_ids.get(&pipe.id).cloned().unwrap_or_default()],
            ),
            components(
                "Groups",
                vec![Object {
                    id: None,
                    name: None,
                    ty: "Core/Diagram.Static".to_string(),
                    children: vec![components("Elements", vec![line])],
                }],
            ),
        ],
    }
}

fn shape_catalogue(shapes: Vec<(&'static str, String, String)>) -> Object {
    let objects: Vec<Object> = shapes
        .into_iter()
        .map(|(key, id, number)| {
            let spec = symbol::get(key).expect("a used symbol");
            let primitives: Vec<Object> = spec.geometry.iter().map(primitive).collect();
            Object {
                id: Some(id),
                name: None,
                ty: "Core/Diagram.Shape".to_string(),
                children: vec![
                    data(
                        "Name",
                        DataValue::String(spec.shape.unwrap_or(key).to_string()),
                    ),
                    data("SymbolRegistrationNumber", DataValue::String(number)),
                    components("Primitives", primitives),
                ],
            }
        })
        .collect();
    Object {
        id: None,
        name: None,
        ty: "Core/Diagram.ShapeCatalogue".to_string(),
        children: vec![
            data("Name", DataValue::String("azoth".to_string())),
            components("Shapes", objects),
        ],
    }
}

fn primitive(primitive: &SymbolPrimitive) -> Object {
    match primitive {
        SymbolPrimitive::Polyline { points, width, .. } => Object {
            id: None,
            name: None,
            ty: "Core/Diagram.PolyLine".to_string(),
            children: vec![
                Child::Data(Data {
                    property: "Points".to_string(),
                    values: points.iter().map(|(x, y)| point(*x, *y)).collect(),
                }),
                data("Stroke", stroke(*width)),
            ],
        },
        SymbolPrimitive::Circle {
            center,
            radius,
            width,
            ..
        } => Object {
            id: None,
            name: None,
            ty: "Core/Diagram.Ellipse".to_string(),
            children: vec![
                data("Center", point(center.0, center.1)),
                data(
                    "FillStyle",
                    DataValue::Reference("Core/Diagram.FillStyle.Transparent".to_string()),
                ),
                data("HorizontalSemiAxis", DataValue::Double(*radius)),
                data("VerticalSemiAxis", DataValue::Double(*radius)),
                data("Rotation", DataValue::Double(0.0)),
                data("Stroke", stroke(*width)),
            ],
        },
        SymbolPrimitive::Arc {
            center,
            radius,
            start,
            end,
            width,
        } => Object {
            id: None,
            name: None,
            ty: "Core/Diagram.EllipseArc".to_string(),
            children: vec![
                data("Center", point(center.0, center.1)),
                data("StartAngle", DataValue::Double(*start)),
                data("EndAngle", DataValue::Double(*end)),
                data("HorizontalSemiAxis", DataValue::Double(*radius)),
                data("VerticalSemiAxis", DataValue::Double(*radius)),
                data("Rotation", DataValue::Double(0.0)),
                data("Stroke", stroke(*width)),
            ],
        },
        SymbolPrimitive::Text { at, text, height } => Object {
            id: None,
            name: None,
            ty: "Core/Diagram.Text".to_string(),
            children: vec![
                data(
                    "Alignment",
                    DataValue::Reference("Core/Diagram.TextAlignment.CenterCenter".to_string()),
                ),
                data("Color", color()),
                data("Font", DataValue::String("Arial".to_string())),
                data("Position", point(at.0, at.1)),
                data("Rotation", DataValue::Double(0.0)),
                data("Size", DataValue::Double(*height)),
                data("Text", DataValue::String((*text).to_string())),
            ],
        },
    }
}

fn node_id(port_ids: &BTreeMap<(String, String), String>, item: &str, port: &str) -> String {
    port_ids
        .get(&(item.to_string(), port.to_string()))
        .cloned()
        .unwrap_or_default()
}

fn point(x: f64, y: f64) -> DataValue {
    DataValue::Aggregated {
        ty: "Core/Diagram.Point".to_string(),
        data: vec![
            Data {
                property: "X".to_string(),
                values: vec![DataValue::Double(x)],
            },
            Data {
                property: "Y".to_string(),
                values: vec![DataValue::Double(y)],
            },
        ],
    }
}

fn color() -> DataValue {
    color_rgb(0, 0, 0)
}

fn color_rgb(red: i64, green: i64, blue: i64) -> DataValue {
    DataValue::Aggregated {
        ty: "Core/Diagram.Color".to_string(),
        data: vec![
            Data {
                property: "R".to_string(),
                values: vec![DataValue::Integer(red)],
            },
            Data {
                property: "G".to_string(),
                values: vec![DataValue::Integer(green)],
            },
            Data {
                property: "B".to_string(),
                values: vec![DataValue::Integer(blue)],
            },
        ],
    }
}

fn stroke(width: f64) -> DataValue {
    DataValue::Aggregated {
        ty: "Core/Diagram.Stroke".to_string(),
        data: vec![
            Data {
                property: "Color".to_string(),
                values: vec![color()],
            },
            Data {
                property: "DashStyle".to_string(),
                values: vec![DataValue::Reference(
                    "Core/Diagram.DashStyle.Solid".to_string(),
                )],
            },
            Data {
                property: "Width".to_string(),
                values: vec![DataValue::Double(width)],
            },
        ],
    }
}

fn data(property: &str, value: DataValue) -> Child {
    Child::Data(Data {
        property: property.to_string(),
        values: vec![value],
    })
}

fn components(property: &str, objects: Vec<Object>) -> Child {
    Child::Components(Components {
        property: property.to_string(),
        children: objects.into_iter().map(ComponentChild::Object).collect(),
    })
}

fn references(property: &str, objects: &[String]) -> Child {
    Child::References(References {
        property: property.to_string(),
        objects: objects.iter().map(|id| format!("#{id}")).collect(),
    })
}

fn count_objects(children: &[Child]) -> usize {
    children
        .iter()
        .map(|child| match child {
            Child::Object(object) => 1 + count_objects(&object.children),
            Child::Components(components) => components
                .children
                .iter()
                .map(|child| match child {
                    ComponentChild::Object(object) => 1 + count_objects(&object.children),
                    ComponentChild::Reference { .. } => 0,
                })
                .sum(),
            Child::Data(_) | Child::References(_) => 0,
        })
        .sum()
}

#[derive(Default)]
struct Ids {
    used: BTreeSet<String>,
}

impl Ids {
    fn make(&mut self, base: &str) -> String {
        let base = ident(base);
        let mut candidate = base.clone();
        let mut number = 2;
        while !self.used.insert(candidate.clone()) {
            candidate = format!("{base}_{number}");
            number += 1;
        }
        candidate
    }
}

fn ident(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            out.push(character);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("Object");
    }
    if out
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_digit())
    {
        out.insert(0, '_');
    }
    out
}
