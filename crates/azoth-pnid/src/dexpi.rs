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
            if key != "Ident" && key != "FailPosition" && !value.trim().is_empty() {
                dropped.push(format!("{}:{}", item.id, key));
            }
        }
        if let Some(off_page) = &item.off_page {
            if off_page.ref_item.is_some() {
                dropped.push(format!("{}:off-page object reference", item.id));
            }
            if off_page.linked_persistent.is_some() {
                dropped.push(format!("{}:off-page linked identity", item.id));
            }
        }
    }
    let mut connection_ids = BTreeMap::new();
    let mut pipe_ids = BTreeMap::new();
    for pipe in &document.pipes {
        pipe_ids.insert(pipe.id.clone(), ids.make(&pipe.id));
        connection_ids.insert(
            pipe.id.clone(),
            ids.make(&format!("{}_connection", pipe.id)),
        );
    }
    let plant_ids = PlantIds::new(document, &mut ids);
    let model = build(
        document,
        &mut ids,
        &item_ids,
        &port_ids,
        &nozzle_ids,
        &pipe_ids,
        &connection_ids,
        &plant_ids,
        &mut dropped,
    )?;
    let xml = azoth_dexpi::writer::write(&model)?;
    Ok(DexpiExport {
        written: count_objects(&model.model.children),
        xml,
        dropped,
        stand_ins: Vec::new(),
    })
}

#[allow(clippy::too_many_arguments)]
fn build(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    pipe_ids: &BTreeMap<String, String>,
    connection_ids: &BTreeMap<String, String>,
    plant_ids: &PlantIds,
    dropped: &mut Vec<String>,
) -> Result<Document, PnidError> {
    let plant_model_id = ids.make("PlantModel");
    let plant = plant_model(
        document,
        ids,
        item_ids,
        port_ids,
        nozzle_ids,
        pipe_ids,
        connection_ids,
        plant_ids,
        &plant_model_id,
        dropped,
    );
    let (diagram, shapes) = diagram(
        document,
        ids,
        item_ids,
        port_ids,
        pipe_ids,
        connection_ids,
        plant_ids,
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

#[allow(clippy::too_many_arguments)]
fn plant_model(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    pipe_ids: &BTreeMap<String, String>,
    connection_ids: &BTreeMap<String, String>,
    plant_ids: &PlantIds,
    plant_model_id: &str,
    dropped: &mut Vec<String>,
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
                nozzle_ids,
                pipe_ids,
                connection_ids,
                &line,
                &pipes,
                dropped,
            )
        })
        .collect();
    let tagged: Vec<Object> = document
        .items
        .iter()
        .filter(|item| item.kind == SymbolKind::Equipment)
        .map(|item| equipment(item, item_ids, port_ids, nozzle_ids))
        .collect();
    let mut children = vec![
        components("PipingNetworkSystems", systems),
        components("TaggedPlantItems", tagged),
    ];
    let actuators = actuators(document, ids, item_ids, plant_ids);
    if !actuators.is_empty() {
        children.push(components("ActuatingSystems", actuators));
    }
    let instruments = instruments(
        document, ids, item_ids, pipe_ids, nozzle_ids, plant_ids, dropped,
    );
    if !instruments.is_empty() {
        children.push(components("ProcessInstrumentationFunctions", instruments));
    }
    let loops = loops(document, plant_ids);
    if !loops.is_empty() {
        children.push(components("InstrumentationLoopFunctions", loops));
    }
    let notes = notes(document, plant_ids);
    if !notes.is_empty() {
        children.push(components("Notes", notes));
    }
    Object {
        id: Some(plant_model_id.to_string()),
        name: None,
        ty: "Plant/PlantModel".to_string(),
        children,
    }
}

#[derive(Default)]
struct PlantIds {
    pif: BTreeMap<String, String>,
    sensor: BTreeMap<String, String>,
    line_measuring: BTreeMap<String, String>,
    actuating: BTreeMap<String, String>,
    line_signal: BTreeMap<String, String>,
    system: BTreeMap<String, String>,
    trip: BTreeMap<String, String>,
    connector: BTreeMap<String, String>,
    line_link: BTreeMap<String, String>,
    actuating_link: BTreeMap<String, String>,
    note: BTreeMap<String, String>,
    loops: BTreeMap<String, String>,
}

impl PlantIds {
    fn new(document: &PnidDocument, ids: &mut Ids) -> Self {
        let mut out = Self::default();
        for bubble in &document.bubbles {
            out.pif.insert(
                bubble.id.clone(),
                ids.make(&format!("bubble_{}", bubble.id)),
            );
            if bubble.attached_to.is_some() {
                out.sensor.insert(
                    bubble.id.clone(),
                    ids.make(&format!("sensor_{}", bubble.id)),
                );
                out.line_measuring.insert(
                    bubble.id.clone(),
                    ids.make(&format!("line_measuring_{}", bubble.id)),
                );
            }
            if bubble.signal_to.is_some() {
                out.actuating.insert(
                    bubble.id.clone(),
                    ids.make(&format!("actuating_{}", bubble.id)),
                );
                out.line_signal.insert(
                    bubble.id.clone(),
                    ids.make(&format!("line_signal_{}", bubble.id)),
                );
            }
        }
        for item in &document.items {
            if item.kind == SymbolKind::Actuator {
                out.system
                    .insert(item.id.clone(), ids.make(&format!("system_{}", item.id)));
            }
            if item.dexpi_class == "FlowInSignalOffPageConnector"
                || item.dexpi_class == "FlowOutSignalOffPageConnector"
            {
                out.connector
                    .insert(item.id.clone(), ids.make(&format!("connector_{}", item.id)));
            }
        }
        for trip in &document.trips {
            out.trip
                .insert(trip.id.clone(), ids.make(&format!("trip_{}", trip.id)));
        }
        for signal in &document.signals {
            out.line_link.insert(
                signal.id.clone(),
                ids.make(&format!("line_link_{}", signal.id)),
            );
            if document
                .actuations
                .iter()
                .any(|actuation| actuation.valve == signal.target)
            {
                out.actuating_link.insert(
                    signal.id.clone(),
                    ids.make(&format!("actuating_link_{}", signal.id)),
                );
            }
        }
        for note in &document.notes {
            out.note
                .insert(note.id.clone(), ids.make(&format!("note_{}", note.id)));
        }
        for bubble in &document.bubbles {
            if let Some(loop_id) = &bubble.loop_id {
                out.loops
                    .entry(loop_id.clone())
                    .or_insert_with(|| ids.make(&format!("loop_{loop_id}")));
            }
        }
        out
    }
}

fn actuator_of(document: &PnidDocument, valve: &str) -> Option<String> {
    document
        .actuations
        .iter()
        .find(|actuation| actuation.valve == valve)
        .map(|actuation| actuation.actuator.clone())
}

fn sensing_ref(
    document: &PnidDocument,
    bubble: &crate::model::Bubble,
    item_ids: &BTreeMap<String, String>,
    pipe_ids: &BTreeMap<String, String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    dropped: &mut Vec<String>,
) -> Option<String> {
    let attached = bubble.attached_to.as_ref()?;
    if let Some(id) = pipe_ids.get(attached) {
        return Some(id.clone());
    }
    let item = document.get(attached)?;
    if item.kind == SymbolKind::Equipment {
        if let Some(port) = &bubble.attached_port {
            return nozzle_ids.get(&(item.id.clone(), port.clone())).cloned();
        }
        dropped.push(format!("{}.sensing (no nozzle and no Mount)", bubble.tag));
        return None;
    }
    let spec = symbol::get(&item.dexpi_class)?;
    if spec.sensing_location {
        item_ids.get(&item.id).cloned()
    } else {
        dropped.push(format!(
            "{}.sensing ({} is not a DEXPI sensing location)",
            bubble.tag, item.dexpi_class
        ));
        None
    }
}

fn actuators(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    plant_ids: &PlantIds,
) -> Vec<Object> {
    let valve_of: BTreeMap<&str, &str> = document
        .actuations
        .iter()
        .map(|actuation| (actuation.actuator.as_str(), actuation.valve.as_str()))
        .collect();
    document
        .items
        .iter()
        .filter(|item| item.kind == SymbolKind::Actuator)
        .map(|item| {
            let mut children = Vec::new();
            if let Some(tag) = &item.tag {
                children.push(data(
                    "ActuatingSystemNumber",
                    DataValue::String(tag.clone()),
                ));
            }
            children.push(components(
                "ControlledActuator",
                vec![Object {
                    id: item_ids.get(&item.id).cloned(),
                    name: None,
                    ty: "Plant/Instrumentation.ControlledActuator".to_string(),
                    children: Vec::new(),
                }],
            ));
            if let Some(valve) = valve_of.get(item.id.as_str()) {
                let valve_id = item_ids.get(*valve).cloned().unwrap_or_default();
                children.push(components(
                    "OperatedValveReference",
                    vec![Object {
                        id: Some(ids.make(&format!("valve_ref_{}", item.id))),
                        name: None,
                        ty: "Plant/Instrumentation.OperatedValveReference".to_string(),
                        children: vec![references("Valve", std::slice::from_ref(&valve_id))],
                    }],
                ));
            }
            Object {
                id: plant_ids.system.get(&item.id).cloned(),
                name: None,
                ty: "Plant/Instrumentation.ActuatingSystem".to_string(),
                children,
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn instruments(
    document: &PnidDocument,
    _ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    pipe_ids: &BTreeMap<String, String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    plant_ids: &PlantIds,
    dropped: &mut Vec<String>,
) -> Vec<Object> {
    let pif = |id: &str| plant_ids.pif.get(id).cloned().unwrap_or_default();
    let bubble_ids: BTreeSet<&str> = document
        .bubbles
        .iter()
        .map(|bubble| bubble.id.as_str())
        .collect();
    let trip_ids: BTreeMap<&str, &crate::model::Trip> = document
        .trips
        .iter()
        .map(|trip| (trip.id.as_str(), trip))
        .collect();
    let mut connectors_home: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut trip_home: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add_connector = |home: &str, item: &str| {
        let list = connectors_home.entry(home.to_string()).or_default();
        if !list.iter().any(|id| id == item) {
            list.push(item.to_string());
        }
    };
    for bubble in &document.bubbles {
        for item in [bubble.attached_to.as_deref(), bubble.signal_to.as_deref()]
            .into_iter()
            .flatten()
        {
            if document.items.iter().any(|item_row| {
                item_row.id == item
                    && (item_row.dexpi_class == "FlowInSignalOffPageConnector"
                        || item_row.dexpi_class == "FlowOutSignalOffPageConnector")
            }) {
                add_connector(&bubble.id, item);
            }
        }
    }
    let mut lines_home: BTreeMap<String, Vec<Object>> = BTreeMap::new();
    let mut actuating_home: BTreeMap<String, Vec<Object>> = BTreeMap::new();
    for bubble in &document.bubbles {
        if let Some(where_) = if bubble.attached_to.is_some() {
            sensing_ref(document, bubble, item_ids, pipe_ids, nozzle_ids, dropped)
        } else {
            None
        } {
            let sensor_id = plant_ids
                .sensor
                .get(&bubble.id)
                .cloned()
                .unwrap_or_default();
            let line_id = plant_ids
                .line_measuring
                .get(&bubble.id)
                .cloned()
                .unwrap_or_default();
            let sensor = Object {
                id: Some(sensor_id.clone()),
                name: None,
                ty: "Plant/Instrumentation.ProcessSignalGeneratingFunction".to_string(),
                children: bubble
                    .sensor_tag
                    .as_ref()
                    .map(|tag| {
                        vec![data(
                            "ProcessSignalGeneratingFunctionNumber",
                            DataValue::String(tag.clone()),
                        )]
                    })
                    .unwrap_or_default()
                    .into_iter()
                    .chain([references("SensingLocation", std::slice::from_ref(&where_))])
                    .collect(),
            };
            lines_home
                .entry(bubble.id.clone())
                .or_default()
                .push(Object {
                    id: Some(line_id),
                    name: None,
                    ty: "Plant/Instrumentation.MeasuringLineFunction".to_string(),
                    children: vec![
                        references("Source", std::slice::from_ref(&sensor_id)),
                        references("Target", std::slice::from_ref(&pif(&bubble.id))),
                    ],
                });
            // The sensor is a component of the function, not a sibling.
            lines_home
                .entry(format!("sensor:{}", bubble.id))
                .or_default()
                .push(sensor);
        }
        if let Some(valve) = &bubble.signal_to {
            if let Some(actuator) = actuator_of(document, valve) {
                if let Some(system) = plant_ids.system.get(&actuator) {
                    let actuating_id = plant_ids
                        .actuating
                        .get(&bubble.id)
                        .cloned()
                        .unwrap_or_default();
                    actuating_home
                        .entry(bubble.id.clone())
                        .or_default()
                        .push(Object {
                            id: Some(actuating_id.clone()),
                            name: None,
                            ty: "Plant/Instrumentation.ActuatingFunction".to_string(),
                            children: bubble
                                .actuator_tag
                                .as_ref()
                                .map(|tag| {
                                    vec![data(
                                        "ActuatingFunctionNumber",
                                        DataValue::String(tag.clone()),
                                    )]
                                })
                                .unwrap_or_default()
                                .into_iter()
                                .chain([references("Systems", std::slice::from_ref(system))])
                                .collect(),
                        });
                    lines_home
                        .entry(bubble.id.clone())
                        .or_default()
                        .push(Object {
                            id: plant_ids.line_signal.get(&bubble.id).cloned(),
                            name: None,
                            ty: "Plant/Instrumentation.SignalLineFunction".to_string(),
                            children: vec![
                                references("Source", std::slice::from_ref(&pif(&bubble.id))),
                                references("Target", std::slice::from_ref(&actuating_id)),
                            ],
                        });
                }
            }
        }
    }

    for signal in &document.signals {
        let home = if bubble_ids.contains(signal.source.as_str()) {
            signal.source.clone()
        } else if bubble_ids.contains(signal.target.as_str()) {
            signal.target.clone()
        } else {
            dropped.push(format!(
                "signal {} -> {} has no instrument",
                signal.source, signal.target
            ));
            continue;
        };
        let source = if bubble_ids.contains(signal.source.as_str()) {
            pif(&signal.source)
        } else if let Some(id) = plant_ids.connector.get(&signal.source) {
            add_connector(&home, &signal.source);
            id.clone()
        } else {
            dropped.push(format!("signal source {} is not written", signal.source));
            continue;
        };
        let target = if bubble_ids.contains(signal.target.as_str()) {
            pif(&signal.target)
        } else if let Some(trip) = trip_ids.get(signal.target.as_str()) {
            let list = trip_home.entry(home.clone()).or_default();
            if !list.iter().any(|id| id == &trip.id) {
                list.push(trip.id.clone());
            }
            plant_ids.trip.get(&trip.id).cloned().unwrap_or_default()
        } else if let Some(id) = plant_ids.connector.get(&signal.target) {
            add_connector(&home, &signal.target);
            id.clone()
        } else if let Some(actuator) = actuator_of(document, &signal.target) {
            if let Some(system) = plant_ids.system.get(&actuator) {
                let actuating_id = plant_ids
                    .actuating_link
                    .get(&signal.id)
                    .cloned()
                    .unwrap_or_default();
                actuating_home
                    .entry(home.clone())
                    .or_default()
                    .push(Object {
                        id: Some(actuating_id.clone()),
                        name: None,
                        ty: "Plant/Instrumentation.ActuatingFunction".to_string(),
                        children: vec![references("Systems", std::slice::from_ref(system))],
                    });
                actuating_id
            } else {
                dropped.push(format!("signal target {} has no system", signal.target));
                continue;
            }
        } else {
            dropped.push(format!("signal target {} is not written", signal.target));
            continue;
        };
        lines_home.entry(home).or_default().push(Object {
            id: plant_ids.line_link.get(&signal.id).cloned(),
            name: None,
            ty: "Plant/Instrumentation.SignalLineFunction".to_string(),
            children: vec![
                references("Source", std::slice::from_ref(&source)),
                references("Target", std::slice::from_ref(&target)),
            ],
        });
    }

    document
        .bubbles
        .iter()
        .map(|bubble| {
            let mut children = Vec::new();
            let mut value = |name: &str, text: Option<&String>| {
                if let Some(text) = text.filter(|text| !text.is_empty()) {
                    children.push(data(name, DataValue::String(text.clone())));
                }
            };
            value("VotingSystemRepresentation", bubble.voting.as_ref());
            value("SafetyRelevanceClass", bubble.sil.as_ref());
            value(
                "ProcessInstrumentationFunctionCategory",
                Some(&bubble.first),
            );
            value("ProcessInstrumentationFunctionNumber", Some(&bubble.tag));
            value(
                "ProcessInstrumentationFunctionModifier",
                bubble.modifier.as_ref(),
            );
            value("ProcessInstrumentationFunctions", Some(&bubble.succ));
            children.push(data(
                "Location",
                DataValue::Reference(format!(
                    "Plant/Enumerations.LocationClassification.{}",
                    if bubble.location == crate::model::CENTRAL {
                        "CentralLocation"
                    } else {
                        "Field"
                    }
                )),
            ));
            if let Some(sensor) = lines_home.remove(&format!("sensor:{}", bubble.id)) {
                children.push(components("ProcessSignalGeneratingFunctions", sensor));
            }
            if let Some(lines) = lines_home.remove(&bubble.id) {
                children.push(components("SignalConveyingFunctions", lines));
            }
            if let Some(actuating) = actuating_home.remove(&bubble.id) {
                children.push(components("ActuatingFunctions", actuating));
            }
            if let Some(items) = connectors_home.remove(&bubble.id) {
                let objects = items
                    .into_iter()
                    .filter_map(|item_id| {
                        let item = document.get(&item_id)?;
                        let number = item
                            .off_page
                            .as_ref()
                            .and_then(|reference| reference.number.clone())
                            .or_else(|| item.tag.clone());
                        Some(Object {
                            id: plant_ids.connector.get(&item_id).cloned(),
                            name: None,
                            ty: format!("Plant/Instrumentation.{}", item.dexpi_class),
                            children: number
                                .map(|number| {
                                    vec![data("SignalConnectorNumber", DataValue::String(number))]
                                })
                                .unwrap_or_default(),
                        })
                    })
                    .collect();
                children.push(components("SignalConnectors", objects));
            }
            if let Some(trips) = trip_home.remove(&bubble.id) {
                let objects = trips
                    .into_iter()
                    .filter_map(|trip_id| {
                        let trip = trip_ids.get(trip_id.as_str())?;
                        Some(Object {
                            id: plant_ids.trip.get(&trip_id).cloned(),
                            name: None,
                            ty: "Plant/Instrumentation.ActuatingElectricalFunction".to_string(),
                            children: vec![data(
                                "ActuatingElectricalFunctionNumber",
                                DataValue::String(trip.text.clone()),
                            )],
                        })
                    })
                    .collect();
                children.push(components("ActuatingElectricalFunctions", objects));
            }
            Object {
                id: plant_ids.pif.get(&bubble.id).cloned(),
                name: None,
                ty: if bubble.interlock() {
                    "Plant/Instrumentation.ProcessSafetyFunction".to_string()
                } else {
                    "Plant/Instrumentation.ProcessInstrumentationFunction".to_string()
                },
                children,
            }
        })
        .collect()
}

fn loops(document: &PnidDocument, plant_ids: &PlantIds) -> Vec<Object> {
    let mut members: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for bubble in &document.bubbles {
        if let Some(loop_id) = &bubble.loop_id {
            members
                .entry(loop_id.as_str())
                .or_default()
                .push(plant_ids.pif.get(&bubble.id).cloned().unwrap_or_default());
        }
    }
    members
        .into_iter()
        .map(|(number, objects)| Object {
            id: plant_ids.loops.get(number).cloned(),
            name: None,
            ty: "Plant/Instrumentation.InstrumentationLoopFunction".to_string(),
            children: vec![
                data(
                    "InstrumentationLoopFunctionNumber",
                    DataValue::String(number.to_string()),
                ),
                references("ProcessInstrumentationFunctions", &objects),
            ],
        })
        .collect()
}

fn notes(document: &PnidDocument, plant_ids: &PlantIds) -> Vec<Object> {
    document
        .notes
        .iter()
        .map(|note| {
            let mut children = Vec::new();
            if let Some(number) = &note.number {
                children.push(data(
                    "LocalNoteIdentifier",
                    DataValue::String(number.clone()),
                ));
            }
            children.push(data(
                "NoteText",
                DataValue::Aggregated {
                    ty: "Core/DataTypes.MultiLanguageString".to_string(),
                    data: vec![Data {
                        property: "SingleLanguageStrings".to_string(),
                        values: vec![DataValue::Aggregated {
                            ty: "Core/DataTypes.SingleLanguageString".to_string(),
                            data: vec![
                                Data {
                                    property: "Language".to_string(),
                                    values: vec![DataValue::String("zh".to_string())],
                                },
                                Data {
                                    property: "Value".to_string(),
                                    values: vec![DataValue::String(note.text.clone())],
                                },
                            ],
                        }],
                    }],
                },
            ));
            Object {
                id: plant_ids.note.get(&note.id).cloned(),
                name: None,
                ty: "Core/Note".to_string(),
                children,
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn line_system(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    pipe_ids: &BTreeMap<String, String>,
    connection_ids: &BTreeMap<String, String>,
    line: &str,
    pipes: &[&Pipe],
    dropped: &mut Vec<String>,
) -> Object {
    let first = pipes.first().expect("a line has a segment");
    let mut children = Vec::new();
    if let Some(number) = &first.line_number {
        children.push(data("LineNumber", DataValue::String(number.clone())));
    }
    children.extend(line_fields(first, false, dropped));
    let segments: Vec<Object> = pipes
        .iter()
        .map(|pipe| {
            segment(
                document,
                item_ids,
                port_ids,
                nozzle_ids,
                pipe_ids,
                connection_ids,
                pipe,
                dropped,
            )
        })
        .collect();
    children.push(components("Segments", segments));
    Object {
        id: Some(ids.make(line)),
        name: None,
        ty: "Plant/Piping.PipingNetworkSystem".to_string(),
        children,
    }
}

fn line_fields(pipe: &Pipe, segment: bool, dropped: &mut Vec<String>) -> Vec<Child> {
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
    if !segment {
        return children;
    }
    let label = pipe.line_number.as_deref().unwrap_or(&pipe.id);
    if let Some(value) = pipe
        .insulation
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        children.push(data("InsulationType", DataValue::String(value.to_string())));
    }
    if let Some(value) = pipe
        .slope
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        match slope_percent(value) {
            Some((percent, rest)) => {
                children.push(Child::Data(Data {
                    property: "Inclination".to_string(),
                    values: vec![DataValue::Aggregated {
                        ty: "Core/PhysicalQuantities.PhysicalQuantity".to_string(),
                        data: vec![
                            Data {
                                property: "Unit".to_string(),
                                values: vec![DataValue::Reference(
                                    "Core/PhysicalQuantities.RatioUnit.Percent".to_string(),
                                )],
                            },
                            Data {
                                property: "Value".to_string(),
                                values: vec![DataValue::Double(percent)],
                            },
                        ],
                    }],
                }));
                if !rest.is_empty() {
                    dropped.push(format!("{label}.slope note (`{rest}` has no DEXPI home)"));
                }
            }
            None => dropped.push(format!(
                "{label}.slope (`{value}` is not 1:100 or a percent)"
            )),
        }
    }
    for (key, value) in [
        ("material", &pipe.material),
        ("design_p", &pipe.design_p),
        ("design_t", &pipe.design_t),
    ] {
        if let Some(value) = value.as_deref().filter(|value| !value.trim().is_empty()) {
            dropped.push(format!("{label}.{key} (`{value}` has no segment home)"));
        }
    }
    children
}

#[allow(clippy::too_many_arguments)]
fn segment(
    document: &PnidDocument,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    pipe_ids: &BTreeMap<String, String>,
    connection_ids: &BTreeMap<String, String>,
    pipe: &Pipe,
    dropped: &mut Vec<String>,
) -> Object {
    let id = pipe_ids.get(&pipe.id).cloned().unwrap_or_default();
    let connection_id = connection_ids.get(&pipe.id).cloned().unwrap_or_default();
    let inline_from = document
        .get(&pipe.from_item)
        .filter(|item| item.kind == SymbolKind::OffPage);
    let inline_to = document.get(&pipe.to_item).filter(|item| {
        item.kind == SymbolKind::OffPage
            || (item.kind == SymbolKind::PipingComponent && item.dexpi_class != "PipeTee")
    });
    let mut inline_items = Vec::new();
    if let Some(item) = inline_from {
        inline_items.push(inline_item(item, item_ids, port_ids));
    }
    if let Some(item) = inline_to {
        inline_items.push(inline_item(item, item_ids, port_ids));
    }
    let mut children = line_fields(pipe, true, dropped);
    if !inline_items.is_empty() {
        children.push(components("Items", inline_items));
    }
    let inline = inline_to.is_some();
    let source_item = endpoint_item(
        document,
        item_ids,
        nozzle_ids,
        &pipe.from_item,
        &pipe.from_port,
    );
    let source_node = node_id(port_ids, &pipe.from_item, &pipe.from_port);
    let target_item = endpoint_item(document, item_ids, nozzle_ids, &pipe.to_item, &pipe.to_port);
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
    if !inline {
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
        let property = if item.kind == SymbolKind::OffPage {
            "PipeConnectorNumber"
        } else {
            "PipingComponentNumber"
        };
        children.push(data(property, DataValue::String(tag.clone())));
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

#[allow(clippy::too_many_arguments)]
fn diagram(
    document: &PnidDocument,
    ids: &mut Ids,
    item_ids: &BTreeMap<String, String>,
    port_ids: &BTreeMap<(String, String), String>,
    pipe_ids: &BTreeMap<String, String>,
    connection_ids: &BTreeMap<String, String>,
    plant_ids: &PlantIds,
    plant_model_id: &str,
) -> (Object, Vec<(&'static str, String, String)>) {
    let mut used: Vec<&'static str> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut shape_ids: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut shape_rows = Vec::new();
    for item in &document.items {
        if item.dexpi_class == "PipeTee" {
            continue;
        }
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
    for bubble in &document.bubbles {
        let key = bubble.symbol();
        if seen.insert(key) {
            let spec = symbol::get(key).expect("a bubble symbol");
            let id = ids.make(spec.key);
            shape_ids.insert(spec.key, id.clone());
            shape_rows.push((
                spec.key,
                id,
                spec.iso_symbol.unwrap_or(spec.key).to_string(),
            ));
        }
    }
    let mut groups: Vec<Object> = document
        .items
        .iter()
        .filter(|item| item.dexpi_class != "PipeTee")
        .map(|item| {
            item_group(
                document, ids, item, item_ids, port_ids, plant_ids, &shape_ids,
            )
        })
        .chain(
            document
                .pipes
                .iter()
                .map(|pipe| pipe_group(document, port_ids, connection_ids, pipe)),
        )
        .collect();
    for bubble in &document.bubbles {
        groups.push(bubble_group(document, plant_ids, &shape_ids, bubble));
    }
    for trip in &document.trips {
        groups.push(trip_group(document, plant_ids, trip));
    }
    for note in &document.notes {
        groups.push(note_group(document, plant_ids, note));
    }
    for line in crate::layout::signal_lines(document) {
        if let Some(group) = signal_group(document, plant_ids, &line) {
            groups.push(group);
        }
    }
    let _ = pipe_ids;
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
    plant_ids: &PlantIds,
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
    let item_id = plant_ids
        .connector
        .get(&item.id)
        .or_else(|| item_ids.get(&item.id))
        .cloned()
        .unwrap_or_default();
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
        let label_type = match item.kind {
            SymbolKind::Equipment => "Plant/Diagram.EquipmentTagNameLabel",
            SymbolKind::PipingComponent => "Plant/Diagram.ValveLabel",
            SymbolKind::OffPage => "Plant/Diagram.OffPageConnectorNumberLabel",
            SymbolKind::Actuator | SymbolKind::Annotation => "Plant/Diagram.CustomLabel",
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
    let mut children = vec![
        references("Represents", std::slice::from_ref(&item_id)),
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
    ];
    if !node_positions.is_empty() {
        children.push(components("NodePositions", node_positions));
    }
    Object {
        id: Some(ids.make(&format!("Group_{item_id}"))),
        name: None,
        ty: "Core/Diagram.RepresentationGroup".to_string(),
        children,
    }
}

fn port_position(item: &Item, port: &crate::model::Port) -> (f64, f64) {
    crate::symbol::place_point(port.dx, port.dy, item.rotation, item.mirrored)
}

fn shape_usage(
    document: &PnidDocument,
    ids: &BTreeMap<&'static str, String>,
    key: &'static str,
    x: f64,
    y: f64,
    rotation: f64,
    mirrored: bool,
) -> Option<Object> {
    let shape = ids.get(key)?.clone();
    Some(Object {
        id: None,
        name: None,
        ty: "Core/Diagram.ShapeUsage".to_string(),
        children: vec![
            data("IsMirrored", DataValue::Boolean(mirrored)),
            data("Position", point(x, document.height - y)),
            data("Rotation", DataValue::Double((-rotation).rem_euclid(360.0))),
            data("ScaleX", DataValue::Double(1.0)),
            data("ScaleY", DataValue::Double(1.0)),
            references("Shape", &[shape]),
        ],
    })
}

fn text_object(
    document: &PnidDocument,
    value: &str,
    x: f64,
    y: f64,
    size: f64,
    alignment: &str,
) -> Object {
    Object {
        id: None,
        name: None,
        ty: "Core/Diagram.Text".to_string(),
        children: vec![
            data(
                "Alignment",
                DataValue::Reference(format!("Core/Diagram.TextAlignment.{alignment}")),
            ),
            data("Color", color()),
            data("Font", DataValue::String("Arial".to_string())),
            data("Position", point(x, document.height - y)),
            data("Rotation", DataValue::Double(0.0)),
            data("Size", DataValue::Double(size)),
            data("Text", DataValue::String(value.to_string())),
        ],
    }
}

fn label_object(
    document: &PnidDocument,
    ty: &str,
    value: &str,
    x: f64,
    y: f64,
    size: f64,
    alignment: &str,
) -> Object {
    Object {
        id: None,
        name: None,
        ty: ty.to_string(),
        children: vec![components(
            "Elements",
            vec![text_object(document, value, x, y, size, alignment)],
        )],
    }
}

fn bubble_group(
    document: &PnidDocument,
    plant_ids: &PlantIds,
    shape_ids: &BTreeMap<&'static str, String>,
    bubble: &crate::model::Bubble,
) -> Object {
    let mut elements = Vec::new();
    if let Some(usage) = shape_usage(
        document,
        shape_ids,
        bubble.symbol(),
        bubble.x,
        bubble.y,
        0.0,
        false,
    ) {
        elements.push(usage);
    }
    elements.push(label_object(
        document,
        "Plant/Diagram.ProcessInstrumentationFunctionLabel",
        &format!("{} {}", bubble.letters(), bubble.tag),
        bubble.x,
        bubble.y,
        2.8,
        "CenterCenter",
    ));
    Object {
        id: None,
        name: None,
        ty: "Core/Diagram.RepresentationGroup".to_string(),
        children: vec![
            references(
                "Represents",
                &[plant_ids.pif.get(&bubble.id).cloned().unwrap_or_default()],
            ),
            components(
                "Groups",
                vec![Object {
                    id: None,
                    name: None,
                    ty: "Core/Diagram.Static".to_string(),
                    children: vec![components("Elements", elements)],
                }],
            ),
        ],
    }
}

fn trip_group(document: &PnidDocument, plant_ids: &PlantIds, trip: &crate::model::Trip) -> Object {
    Object {
        id: None,
        name: None,
        ty: "Core/Diagram.RepresentationGroup".to_string(),
        children: vec![
            references(
                "Represents",
                &[plant_ids.trip.get(&trip.id).cloned().unwrap_or_default()],
            ),
            components(
                "Groups",
                vec![label_object(
                    document,
                    "Plant/Diagram.CustomLabel",
                    &trip.text,
                    trip.x,
                    trip.y,
                    2.6,
                    "CenterCenter",
                )],
            ),
        ],
    }
}

fn note_group(document: &PnidDocument, plant_ids: &PlantIds, note: &crate::model::Note) -> Object {
    let texts: Vec<Object> = crate::layout::note_rows(note, crate::wording::Lang::Zh)
        .into_iter()
        .map(|(text, x, y)| text_object(document, &text, x, y, note.size, "LeftBottom"))
        .collect();
    Object {
        id: None,
        name: None,
        ty: "Core/Diagram.RepresentationGroup".to_string(),
        children: vec![
            references(
                "Represents",
                &[plant_ids.note.get(&note.id).cloned().unwrap_or_default()],
            ),
            components(
                "Groups",
                vec![Object {
                    id: None,
                    name: None,
                    ty: "Plant/Diagram.NoteTextLabel".to_string(),
                    children: vec![components("Elements", texts)],
                }],
            ),
        ],
    }
}

fn signal_group(
    document: &PnidDocument,
    plant_ids: &PlantIds,
    line: &crate::layout::SignalLine,
) -> Option<Object> {
    let key = if line
        .link
        .as_ref()
        .is_some_and(|link| !link.starts_with("drive:"))
    {
        plant_ids.line_link.get(line.link.as_ref()?)
    } else if line.kind == "measuring" {
        plant_ids.line_measuring.get(&line.bubble)
    } else {
        plant_ids.line_signal.get(&line.bubble)
    }?;
    if line.points.len() < 2 {
        return None;
    }
    let mut children: Vec<Child> = line
        .points
        .iter()
        .map(|&(x, y)| {
            Child::Data(Data {
                property: "InnerPoints".to_string(),
                values: vec![point(x, document.height - y)],
            })
        })
        .collect();
    children.push(data(
        "Stroke",
        stroke_with(
            0.25,
            if line.kind == "measuring" {
                "Solid"
            } else {
                "Dash"
            },
        ),
    ));
    let connector = Object {
        id: None,
        name: None,
        ty: "Core/Diagram.ConnectorLine".to_string(),
        children,
    };
    Some(Object {
        id: None,
        name: None,
        ty: "Core/Diagram.RepresentationGroup".to_string(),
        children: vec![
            references("Represents", std::slice::from_ref(key)),
            components(
                "Groups",
                vec![Object {
                    id: None,
                    name: None,
                    ty: "Core/Diagram.Static".to_string(),
                    children: vec![components("Elements", vec![connector])],
                }],
            ),
        ],
    })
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
            let primitives: Vec<Object> = if spec.geometry.is_empty() {
                vec![primitive(&SymbolPrimitive::Polyline {
                    points: &[(-2.5, 0.0), (2.5, 0.0)],
                    width: 0.25,
                    fill: None,
                })]
            } else {
                spec.geometry.iter().map(primitive).collect()
            };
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

/// A slope as DEXPI's percent, and whatever else was written with it.
fn slope_percent(text: &str) -> Option<(f64, String)> {
    let flat = text.trim().replace('：', ":").replace('％', "%");
    if let Some(rest) = flat.strip_prefix("1:") {
        let digits: String = rest
            .chars()
            .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
            .collect();
        if let Ok(run) = digits.parse::<f64>() {
            if run != 0.0 {
                return Some((
                    (100.0 / run * 1e6).round() / 1e6,
                    rest[digits.len()..].trim().to_string(),
                ));
            }
        }
    }
    let digits: String = flat
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
        .collect();
    if let Ok(percent) = digits.parse::<f64>() {
        let rest = flat[digits.len()..].trim_start();
        if let Some(rest) = rest.strip_prefix('%') {
            return Some((percent, rest.trim().to_string()));
        }
    }
    None
}

fn endpoint_item(
    document: &PnidDocument,
    item_ids: &BTreeMap<String, String>,
    nozzle_ids: &BTreeMap<(String, String), String>,
    item: &str,
    port: &str,
) -> String {
    if document
        .get(item)
        .is_some_and(|found| found.kind == SymbolKind::Equipment)
    {
        nozzle_ids
            .get(&(item.to_string(), port.to_string()))
            .cloned()
            .unwrap_or_default()
    } else {
        item_ids.get(item).cloned().unwrap_or_default()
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
    stroke_with(width, "Solid")
}

fn stroke_with(width: f64, dash: &str) -> DataValue {
    DataValue::Aggregated {
        ty: "Core/Diagram.Stroke".to_string(),
        data: vec![
            Data {
                property: "Color".to_string(),
                values: vec![color()],
            },
            Data {
                property: "DashStyle".to_string(),
                values: vec![DataValue::Reference(format!(
                    "Core/Diagram.DashStyle.{dash}"
                ))],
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
