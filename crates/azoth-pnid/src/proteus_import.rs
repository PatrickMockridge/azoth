//! Read a Proteus / DEXPI 1.x PlantModel into the editable P&ID document.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/importer.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`, for the constructs the
//! OpenPnID writer emits: equipment and nozzles, piping systems and segments,
//! in-line components, actuating systems, instrumentation functions, signal
//! lines, trips and notes. A construct this reader does not know is reported,
//! never guessed at.

use std::collections::BTreeMap;

use azoth_dexpi::reader::{RawElement, parse_tree};
use serde::Serialize;

use crate::error::PnidError;
use crate::model::{
    Actuation, Bubble, ConnectOptions, Item, Note, OffPageRef, Pipe, PnidDocument, Port, Signal,
    TitleBlock, Trip,
};
use crate::symbol::{self, Side, SymbolKind, SymbolSpec};

/// What came through, and what did not.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct ProteusImportReport {
    pub source: String,
    pub format: String,
    pub originating_system: String,
    pub schema_version: String,
    pub units: String,
    pub scale_to_mm: f64,
    pub items: usize,
    pub logical: usize,
    pub pipes: usize,
    pub connections: usize,
    pub nozzles: usize,
    pub bubbles: usize,
    pub notes: usize,
    pub attrs: usize,
    pub persistent_ids: usize,
    pub skipped: Vec<String>,
}

impl ProteusImportReport {
    fn skip(&mut self, what: String) {
        if !self.skipped.contains(&what) {
            self.skipped.push(what);
        }
    }
}

fn value_of(element: &RawElement) -> Option<String> {
    element
        .attribute("Value")
        .or_else(|| element.attribute("Identifier"))
}

fn generic(element: &RawElement, set: &str, name: &str) -> Option<String> {
    element
        .children_named("GenericAttributes")
        .filter(|group| group.attribute("Set").as_deref() == Some(set))
        .flat_map(RawElement::elements)
        .find(|attribute| attribute.attribute("Name").as_deref() == Some(name))
        .and_then(value_of)
        .filter(|value| !value.is_empty())
}

fn any_generic(element: &RawElement, name: &str) -> Option<String> {
    element
        .children_named("GenericAttributes")
        .flat_map(RawElement::elements)
        .find(|attribute| attribute.attribute("Name").as_deref() == Some(name))
        .and_then(value_of)
        .filter(|value| !value.is_empty())
}

fn dexp(element: &RawElement, name: &str) -> Option<String> {
    generic(element, "DexpiAttributes", name)
}

fn position(element: &RawElement) -> Option<(f64, f64)> {
    let location = element.child("Position")?.child("Location")?;
    Some((
        location.attribute("X")?.parse().ok()?,
        location.attribute("Y")?.parse().ok()?,
    ))
}

fn class_of(element: &RawElement) -> String {
    element
        .attribute("ComponentClass")
        .unwrap_or_else(|| element.name.clone())
}

fn tag_of(element: &RawElement) -> Option<String> {
    dexp(element, "TagNameAssignmentClass").or_else(|| {
        element
            .child("Label")
            .and_then(|label| label.child("Text"))
            .and_then(|text| text.attribute("String"))
    })
}

fn label_text(element: &RawElement) -> Option<String> {
    element
        .child("Label")
        .and_then(|label| label.child("Text"))
        .and_then(|text| text.attribute("String"))
}

fn persistent(element: &RawElement) -> (Option<String>, Option<String>) {
    let Some(id) = element.child("PersistentID") else {
        return (None, None);
    };
    (id.attribute("Identifier"), id.attribute("Context"))
}

const TAG_ATTRIBUTES: &[&str] = &["TagNameAssignmentClass"];

fn attributes(element: &RawElement) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for group in element.children_named("GenericAttributes") {
        for attribute in group.elements() {
            let Some(name) = attribute.attribute("Name") else {
                continue;
            };
            if TAG_ATTRIBUTES.contains(&name.as_str()) {
                continue;
            }
            if let Some(value) = value_of(&attribute).filter(|value| !value.is_empty()) {
                out.insert(name, value);
            }
        }
    }
    out
}

fn symbol_for(class: &str) -> Option<&'static SymbolSpec> {
    symbol::catalogue()
        .iter()
        .find(|spec| spec.dexpi_class == Some(class) || spec.key == class)
}

fn nozzle_class(class: &str) -> Option<String> {
    match class {
        "AccessNozzle" | "InstrumentNozzle" => Some(class.to_string()),
        _ => None,
    }
}

fn make_item(
    element: &RawElement,
    tag: Option<String>,
    ports: Vec<Port>,
    off_page: Option<OffPageRef>,
    report: &mut ProteusImportReport,
) -> Option<Item> {
    let class = class_of(element);
    let Some(spec) = symbol_for(&class) else {
        report.skip(format!("{class} has no symbol"));
        return None;
    };
    let Some(id) = element.attribute("ID") else {
        return None;
    };
    let Some((x, y)) = position(element) else {
        report.skip(format!("{id} has no position"));
        return None;
    };
    let (persistent_id, persistent_context) = persistent(element);
    if persistent_id.is_some() {
        report.persistent_ids += 1;
    }
    report.items += 1;
    if spec.kind == SymbolKind::Equipment {
        report.nozzles += ports.len();
    }
    Some(Item {
        id,
        dexpi_class: spec.dexpi_class.unwrap_or(class.as_str()).to_string(),
        kind: spec.kind,
        x,
        y,
        tag,
        ports,
        attrs: attributes(element),
        rotation: 0.0,
        mirrored: false,
        off_page,
        persistent_id,
        persistent_context,
        chambers: BTreeMap::new(),
    })
}

fn ports_from_connection_points(element: &RawElement, origin: (f64, f64)) -> Vec<Port> {
    let Some(points) = element.child("ConnectionPoints") else {
        return Vec::new();
    };
    points
        .children_named("Node")
        .map(|node| {
            let name = node.attribute("ID").unwrap_or_default();
            let (dx, dy) = position(node)
                .map(|(x, y)| (x - origin.0, y - origin.1))
                .unwrap_or((0.0, 0.0));
            Port {
                name: name.clone(),
                side: Side::East,
                dx,
                dy,
                nozzle_id: name,
                chamber_id: None,
                sub_tag: None,
                nozzle_class: None,
                attrs: BTreeMap::new(),
                node_attrs: BTreeMap::new(),
            }
        })
        .collect()
}

fn nozzles(element: &RawElement, origin: (f64, f64)) -> Vec<Port> {
    element
        .children_named("Nozzle")
        .filter_map(|nozzle| {
            let id = nozzle.attribute("ID")?;
            let (x, y) = position(nozzle)?;
            let class = class_of(nozzle);
            Some(Port {
                name: id.clone(),
                side: Side::East,
                dx: x - origin.0,
                dy: y - origin.1,
                nozzle_id: id,
                chamber_id: None,
                sub_tag: dexp(nozzle, "SubTagNameAssignmentClass").or_else(|| label_text(nozzle)),
                nozzle_class: nozzle_class(&class),
                attrs: BTreeMap::new(),
                node_attrs: BTreeMap::new(),
            })
        })
        .collect()
}

fn connection(element: &RawElement) -> Option<(String, u64, String, u64)> {
    let connection = element.child("Connection")?;
    Some((
        connection.attribute("FromID")?,
        connection.attribute("FromNode")?.parse().ok()?,
        connection.attribute("ToID")?,
        connection.attribute("ToNode")?.parse().ok()?,
    ))
}

fn route(element: &RawElement) -> Option<Vec<[f64; 2]>> {
    let line = element.child("CenterLine")?;
    let points: Vec<[f64; 2]> = line
        .children_named("Coordinate")
        .filter_map(|coordinate| {
            Some([
                coordinate.attribute("X")?.parse().ok()?,
                coordinate.attribute("Y")?.parse().ok()?,
            ])
        })
        .collect();
    (!points.is_empty()).then_some(points)
}

/// Read the XML into a document and a report.
///
/// # Errors
/// XML that does not parse, or a root that is not a PlantModel.
pub fn import(xml: &str) -> Result<(PnidDocument, ProteusImportReport), PnidError> {
    let root = parse_tree(xml).map_err(|error| PnidError::ProteusImport(format!("{error:?}")))?;
    if root.name != "PlantModel" {
        return Err(PnidError::ProteusImport(format!(
            "the root is <{}>, not <PlantModel>",
            root.name
        )));
    }
    let mut report = ProteusImportReport {
        source: "proteus".to_string(),
        format: "Proteus".to_string(),
        originating_system: root
            .child("PlantInformation")
            .and_then(|info| info.attribute("OriginatingSystem"))
            .unwrap_or_default(),
        schema_version: root
            .child("PlantInformation")
            .and_then(|info| info.attribute("SchemaVersion"))
            .unwrap_or_default(),
        units: root
            .child("PlantInformation")
            .and_then(|info| info.attribute("Units"))
            .unwrap_or_default(),
        scale_to_mm: 1.0,
        ..ProteusImportReport::default()
    };
    let mut document = PnidDocument::blank();
    document.items.clear();
    document.pipes.clear();
    document.bubbles.clear();
    document.signals.clear();
    document.trips.clear();
    document.notes.clear();

    let drawing = root.child("Drawing");
    let extent = drawing
        .and_then(|drawing| drawing.child("Extent"))
        .or_else(|| root.child("Extent"));
    if let Some(extent) = extent {
        if let Some(max) = extent.child("Max") {
            document.width = max
                .attribute("X")
                .and_then(|v| v.parse().ok())
                .unwrap_or(420.0);
            document.height = max
                .attribute("Y")
                .and_then(|v| v.parse().ok())
                .unwrap_or(297.0);
        }
    }
    if let Some(drawing) = drawing {
        if let Some(name) = drawing.attribute("Name").filter(|name| !name.is_empty()) {
            document.id = name.clone();
            document.title_block.drawing_no = name;
        }
        if let Some(title) = drawing.attribute("Title") {
            document.title_block.title = title;
        }
        if let Some(revision) = drawing.attribute("Revision") {
            document.title_block.revision = revision;
        }
    } else {
        document.title_block = TitleBlock {
            drawing_no: document.id.clone(),
            ..TitleBlock::default()
        };
    }

    let mut nozzle_owner: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut segment_ids: BTreeMap<String, String> = BTreeMap::new();

    for equipment in root.children_named("Equipment") {
        let Some(id) = equipment.attribute("ID") else {
            continue;
        };
        let (x, y) = position(equipment).unwrap_or((0.0, 0.0));
        let ports = nozzles(equipment, (x, y));
        for port in &ports {
            nozzle_owner.insert(port.nozzle_id.clone(), (id.clone(), port.name.clone()));
        }
        if let Some(item) = make_item(equipment, tag_of(equipment), ports, None, &mut report) {
            document.items.push(item);
        }
    }

    for system in root.children_named("PipingNetworkSystem") {
        let system_line = any_generic(system, "LineNumber");
        let system_fluid = any_generic(system, "FluidCode");
        let system_class = any_generic(system, "PipingClassCode");
        let system_dn = any_generic(system, "NominalDiameterRepresentation");
        for segment in system.children_named("PipingNetworkSegment") {
            let segment_id = segment.attribute("ID").unwrap_or_default();
            for element in segment.elements() {
                if element.name != "PipingComponent" && element.name != "PipeOffPageConnector" {
                    continue;
                }
                let (x, y) = position(element).unwrap_or((0.0, 0.0));
                let ports = ports_from_connection_points(element, (x, y));
                let tag = if element.name == "PipingComponent" {
                    tag_of(element)
                } else {
                    None
                };
                if let Some(item) = make_item(element, tag, ports, None, &mut report) {
                    document.items.push(item);
                }
            }
            let Some((from_id, from_node, to_id, to_node)) = connection(segment) else {
                report.skip(format!("{segment_id} has no Connection"));
                continue;
            };
            report.connections += 1;
            let pipe_id = format!("PNS-{}", document.pipes.len() + 1);
            segment_ids.insert(segment_id.clone(), pipe_id.clone());
            let (from_item, from_port) = resolve_end(&document, &nozzle_owner, &from_id, from_node)
                .unwrap_or_else(|| {
                    report.skip(format!("{segment_id} cannot resolve {from_id}"));
                    (from_id.clone(), String::new())
                });
            let (to_item, to_port) = resolve_end(&document, &nozzle_owner, &to_id, to_node)
                .unwrap_or_else(|| {
                    report.skip(format!("{segment_id} cannot resolve {to_id}"));
                    (to_id.clone(), String::new())
                });
            document.pipes.push(Pipe {
                id: pipe_id,
                from_item,
                from_port,
                to_item,
                to_port,
                line_number: system_line.clone(),
                fluid_code: dexp(segment, "FluidCodeAssignmentClass")
                    .or_else(|| system_fluid.clone()),
                dn: dexp(
                    segment,
                    "NominalDiameterNumericalValueRepresentationAssignmentClass",
                )
                .or_else(|| system_dn.clone()),
                piping_class: dexp(segment, "PipingClassCodeAssignmentClass")
                    .or_else(|| system_class.clone()),
                insulation: dexp(segment, "InsulationTypeAssignmentClass"),
                slope: None,
                material: None,
                design_p: None,
                design_t: None,
                line: system_line.clone(),
                inferred_end: None,
                attrs: attributes(segment)
                    .into_iter()
                    .filter(|(key, _)| {
                        ![
                            "FluidCodeAssignmentClass",
                            "NominalDiameterNumericalValueRepresentationAssignmentClass",
                            "PipingClassCodeAssignmentClass",
                            "InsulationTypeAssignmentClass",
                        ]
                        .contains(&key.as_str())
                    })
                    .collect(),
                route_points: route(segment),
                route_anchor: None,
            });
        }
        let _ = system_line;
    }

    // Actuating systems: the controlled actuator and the valve it drives.
    for system in root.children_named("ActuatingSystem") {
        let mut actuator = None;
        let mut valve = None;
        for component in system.children_named("ActuatingSystemComponent") {
            if class_of(component) == "ControlledActuator" {
                if let Some(item) =
                    make_item(component, tag_of(component), Vec::new(), None, &mut report)
                {
                    actuator = Some(item.id.clone());
                    document.items.push(item);
                }
            } else if class_of(component) == "OperatedValveReference" {
                valve = component
                    .child("Association")
                    .and_then(|association| association.attribute("ItemID"));
            }
        }
        if let (Some(actuator), Some(valve)) = (actuator, valve) {
            document.actuations.push(Actuation { actuator, valve });
        }
    }

    // Instrumentation functions, their sensing and driving lines, trips and
    // signal connectors.
    for function in root
        .children_named("ProcessInstrumentationFunction")
        .chain(root.children_named("ProcessSafetyFunction"))
    {
        let id = function.attribute("ID").unwrap_or_default();
        let Some((x, y)) = position(function) else {
            report.skip(format!("{id} has no position"));
            continue;
        };
        let tag = dexp(
            function,
            "ProcessInstrumentationFunctionNumberAssignmentClass",
        )
        .unwrap_or_else(|| id.clone());
        let first = dexp(
            function,
            "ProcessInstrumentationFunctionCategoryAssignmentClass",
        )
        .unwrap_or_default();
        let succ =
            dexp(function, "ProcessInstrumentationFunctionsAssignmentClass").unwrap_or_default();
        let modifier = dexp(
            function,
            "ProcessInstrumentationFunctionModifierAssignmentClass",
        );
        let location = dexp(function, "LocationSpecialization").unwrap_or_else(|| "Field".into());
        let kind = if class_of(function) == "ProcessSafetyFunction" {
            crate::model::INTERLOCK
        } else {
            "instrument"
        };
        let mut attached_to = None;
        let mut attached_port = None;
        if let Some(sensor) = function.child("ProcessSignalGeneratingFunction") {
            if let Some(where_) = sensor
                .children_named("Association")
                .find(|association| {
                    association.attribute("Type").as_deref() == Some("is located in")
                })
                .and_then(|association| association.attribute("ItemID"))
            {
                if let Some(pipe) = segment_ids.get(&where_) {
                    attached_to = Some(pipe.clone());
                } else if let Some((item, port)) = nozzle_owner.get(&where_) {
                    attached_to = Some(item.clone());
                    attached_port = Some(port.clone());
                } else {
                    attached_to = Some(where_);
                }
            }
        }
        let signal_to = function
            .children_named("InformationFlow")
            .filter(|flow| {
                class_of(flow) == "SignalLineFunction"
                    && !flow
                        .attribute("ID")
                        .unwrap_or_default()
                        .contains("-Signal-")
            })
            .find_map(|flow| {
                let connection = flow.child("Connection")?;
                (connection.attribute("FromID").as_deref() == Some(id.as_str()))
                    .then(|| connection.attribute("ToID"))
                    .flatten()
            });
        document.bubbles.push(Bubble {
            id: id.clone(),
            tag,
            first,
            succ,
            x,
            y,
            attached_to,
            signal_to,
            loop_id: Some(
                id.rsplit_once('-')
                    .map_or_else(|| id.clone(), |(_, n)| n.to_string()),
            ),
            modifier,
            attached_port,
            tap: None,
            location,
            sensor_tag: dexp(
                function
                    .child("ProcessSignalGeneratingFunction")
                    .unwrap_or(function),
                "ProcessSignalGeneratingFunctionNumberAssignmentClass",
            ),
            actuator_tag: function
                .child("ActuatingFunction")
                .and_then(|actuating| dexp(actuating, "ActuatingFunctionNumberAssignmentClass")),
            kind: kind.to_string(),
            voting: None,
            sil: None,
            persistent_id: persistent(function).0,
            persistent_context: persistent(function).1,
            attrs: BTreeMap::new(),
        });
        report.bubbles += 1;

        for flow in function.children_named("InformationFlow") {
            if class_of(flow) != "SignalLineFunction" {
                continue;
            }
            let flow_id = flow.attribute("ID").unwrap_or_default();
            if !flow_id.contains("-Signal-") {
                continue;
            }
            let source = flow
                .children_named("Association")
                .find(|association| {
                    association.attribute("Type").as_deref() == Some("has logical start")
                })
                .and_then(|association| association.attribute("ItemID"));
            let target = flow
                .children_named("Association")
                .find(|association| {
                    association.attribute("Type").as_deref() == Some("has logical end")
                })
                .and_then(|association| association.attribute("ItemID"));
            if let (Some(source), Some(target)) = (source, target) {
                document.signals.push(Signal {
                    id: flow_id,
                    source,
                    target,
                    persistent_id: persistent(flow).0,
                    persistent_context: persistent(flow).1,
                });
            }
        }

        for action in function.children_named("ActuatingElectricalFunction") {
            let Some(id) = action.attribute("ID") else {
                continue;
            };
            let Some((x, y)) = position(action) else {
                continue;
            };
            document.trips.push(Trip {
                id,
                text: dexp(action, "ActuatingElectricalFunctionNumberAssignmentClass")
                    .unwrap_or_default(),
                x,
                y,
                persistent_id: persistent(action).0,
                persistent_context: persistent(action).1,
            });
        }

        for connector in function.children_named("SignalOffPageConnector") {
            let (x, y) = match position(connector) {
                Some(position) => position,
                None => continue,
            };
            if connector.attribute("ID").is_none() {
                continue;
            }
            let number = dexp(connector, "SignalOffPageConnectorNumberAssignmentClass")
                .or_else(|| dexp(connector, "SignalConnectorNumberAssignmentClass"));
            let reference = connector.child("SignalOffPageConnectorReference");
            let off_page = Some(OffPageRef {
                number,
                ref_drawing: reference.and_then(|reference| {
                    dexp(reference, "ReferencedDrawingNumberAssignmentClass")
                }),
                ref_connector: reference.and_then(|reference| {
                    dexp(reference, "ReferencedConnectorNumberAssignmentClass")
                }),
                ref_item: None,
                linked_persistent: None,
            });
            let _ = (x, y);
            if let Some(item) = make_item(connector, None, Vec::new(), off_page, &mut report) {
                document.items.push(item);
            }
        }
    }

    // Notes are drawing labels with NoteText.
    if let Some(drawing) = drawing {
        for label in drawing.children_named("Label") {
            if class_of(label) != "NoteTextLabel" {
                continue;
            }
            let Some((x, y)) = position(label).or_else(|| label.child("Text").and_then(position))
            else {
                continue;
            };
            let text = dexp(label, "NoteText").unwrap_or_default();
            let number = dexp(label, "LocalNoteIdentifier");
            let size = label
                .child("Text")
                .and_then(|text| text.attribute("Height"))
                .and_then(|height| height.parse().ok())
                .unwrap_or(3.0);
            let about: Vec<String> = label
                .children_named("Association")
                .filter(|association| association.attribute("Type").as_deref() == Some("is about"))
                .filter_map(|association| association.attribute("ItemID"))
                .map(|target| segment_ids.get(&target).cloned().unwrap_or(target))
                .collect();
            document.notes.push(Note {
                id: label.attribute("ID").unwrap_or_default(),
                text,
                x,
                y,
                number,
                size,
                about,
                persistent_id: persistent(label).0,
                persistent_context: persistent(label).1,
            });
            report.notes += 1;
        }
    }

    report.pipes = document.pipes.len();
    report.attrs = document
        .items
        .iter()
        .map(|item| item.attrs.len())
        .chain(document.pipes.iter().map(|pipe| pipe.attrs.len()))
        .sum();
    report.scale_to_mm = match report.units.as_str() {
        "m" => 1000.0,
        "cm" => 10.0,
        "in" | "inch" => 25.4,
        _ => 1.0,
    };
    Ok((document, report))
}

fn resolve_end(
    document: &PnidDocument,
    nozzle_owner: &BTreeMap<String, (String, String)>,
    id: &str,
    node: u64,
) -> Option<(String, String)> {
    if let Some((item, port)) = nozzle_owner.get(id) {
        return Some((item.clone(), port.clone()));
    }
    let item = document.items.iter().find(|item| item.id == id)?;
    let port = item
        .ports
        .iter()
        .skip(1)
        .nth(node.saturating_sub(1) as usize)?;
    Some((item.id.clone(), port.name.clone()))
}

/// The connect options an imported segment carries, for callers that rebuild a
/// line through `connect`.
#[must_use]
pub fn options_for(pipe: &Pipe) -> ConnectOptions {
    ConnectOptions {
        line_number: pipe.line_number.clone(),
        fluid_code: pipe.fluid_code.clone(),
        dn: pipe.dn.clone(),
        piping_class: pipe.piping_class.clone(),
        insulation: pipe.insulation.clone(),
        slope: pipe.slope.clone(),
        follow_flow: false,
    }
}
