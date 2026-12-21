//! The drawing set: manifest loading, connector pairing and set checks.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use azoth_pnid::model::{ConnectOptions, Item, OffPageRef, PnidDocument};
use azoth_pnid::set::{DrawingSet, LoadedSet, issues};
use azoth_pnid::sheet::zone_of;

const WIDTH: f64 = 420.0;
const HEIGHT: f64 = 297.0;

fn options(line: &str) -> ConnectOptions {
    ConnectOptions {
        line_number: Some(line.to_string()),
        ..ConnectOptions::default()
    }
}

fn sheet(number: &str, sheet: &str) -> PnidDocument {
    let mut document = PnidDocument::blank();
    document.id = number.to_string();
    document.width = WIDTH;
    document.height = HEIGHT;
    document.title_block.drawing_no = number.to_string();
    document.title_block.sheet = sheet.to_string();
    document
}

#[allow(clippy::too_many_arguments)]
fn off_page(
    document: &mut PnidDocument,
    class: &str,
    tag: &str,
    x: f64,
    y: f64,
    number: &str,
    ref_drawing: &str,
    ref_connector: &str,
) {
    let id = document
        .place(class, x, y, Some(tag), 0.0)
        .expect("places the connector")
        .id
        .clone();
    let partner_x = 150.0;
    let partner_y = 150.0;
    let partner_zone = zone_of(partner_x, partner_y, WIDTH, HEIGHT);
    let item = document.get_mut(&id);
    item.off_page = Some(OffPageRef {
        number: Some(number.to_string()),
        ref_drawing: Some(ref_drawing.to_string()),
        ref_connector: Some(ref_connector.to_string()),
        ref_item: None,
        linked_persistent: None,
    });
    item.attrs.insert("PartnerZone".to_string(), partner_zone);
}

trait GetMut {
    fn get_mut(&mut self, id: &str) -> &mut Item;
}

impl GetMut for PnidDocument {
    fn get_mut(&mut self, id: &str) -> &mut Item {
        self.items
            .iter_mut()
            .find(|item| item.id == id)
            .expect("the item exists")
    }
}

/// Two sheets with one paired line connector, one paired signal connector and
/// the equipment tag on the first sheet.
fn clean_set() -> LoadedSet {
    let mut first = sheet("PID-101", "1 OF 2");
    let pump = first
        .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 0.0)
        .expect("pump")
        .id
        .clone();
    let valve_a = first
        .place("GateValve", 250.0, 150.0, None, 0.0)
        .expect("valve")
        .id
        .clone();
    off_page(
        &mut first,
        "FlowOutPipeOffPageConnector",
        "1",
        350.0,
        150.0,
        "1",
        "PID-102",
        "2",
    );
    let out_pipe = first
        .items
        .iter()
        .find(|item| item.dexpi_class == "FlowOutPipeOffPageConnector")
        .unwrap()
        .id
        .clone();
    first
        .connect(&valve_a, "out", &out_pipe, "in", &options("L-101"))
        .expect("pipes the outgoing connector");
    let _ = pump;
    let signal_a = first
        .place(
            "FlowOutSignalOffPageConnector",
            320.0,
            220.0,
            Some("SC-1"),
            0.0,
        )
        .expect("signal connector")
        .id
        .clone();
    {
        let item = first.get_mut(&signal_a);
        item.off_page = Some(OffPageRef {
            number: Some("3".to_string()),
            ref_drawing: Some("PID-102".to_string()),
            ref_connector: Some("4".to_string()),
            ref_item: None,
            linked_persistent: None,
        });
        item.attrs.insert(
            "PartnerZone".to_string(),
            zone_of(200.0, 220.0, WIDTH, HEIGHT),
        );
    }
    first
        .add_bubble(
            "IS-101",
            "I",
            "S",
            200.0,
            220.0,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("interlock"),
        )
        .ok();
    first.add_signal("IS-101", &signal_a).ok();

    let mut second = sheet("PID-102", "2 OF 2");
    let valve_b = second
        .place("GateValve", 250.0, 150.0, None, 0.0)
        .expect("valve")
        .id
        .clone();
    let in_pipe = second
        .place("FlowInPipeOffPageConnector", 150.0, 150.0, Some("2"), 0.0)
        .expect("incoming connector")
        .id
        .clone();
    {
        let item = second.get_mut(&in_pipe);
        item.off_page = Some(OffPageRef {
            number: Some("2".to_string()),
            ref_drawing: Some("PID-101".to_string()),
            ref_connector: Some("1".to_string()),
            ref_item: None,
            linked_persistent: None,
        });
        item.attrs.insert(
            "PartnerZone".to_string(),
            zone_of(350.0, 150.0, WIDTH, HEIGHT),
        );
    }
    second
        .connect(&in_pipe, "out", &valve_b, "in", &options("L-101"))
        .expect("pipes the incoming connector");
    let signal_b = second
        .place(
            "FlowInSignalOffPageConnector",
            200.0,
            220.0,
            Some("SC-2"),
            0.0,
        )
        .expect("signal connector")
        .id
        .clone();
    {
        let item = second.get_mut(&signal_b);
        item.off_page = Some(OffPageRef {
            number: Some("4".to_string()),
            ref_drawing: Some("PID-101".to_string()),
            ref_connector: Some("3".to_string()),
            ref_item: None,
            linked_persistent: None,
        });
        item.attrs.insert(
            "PartnerZone".to_string(),
            zone_of(320.0, 220.0, WIDTH, HEIGHT),
        );
    }
    let pressure = second
        .place("GateValve", 290.0, 220.0, Some("XV-102"), 0.0)
        .expect("valve")
        .id
        .clone();
    second.add_signal(&signal_b, &pressure).ok();

    let set = DrawingSet {
        schema_version: 1,
        project: "Test".to_string(),
        title: "Set".to_string(),
        lines: vec!["L-101".to_string()],
        sheets: vec![
            azoth_pnid::set::SetSheet {
                number: "PID-101".to_string(),
                title: "First".to_string(),
                file: "PID-101.pnid.toml".to_string(),
                kind: "process".to_string(),
            },
            azoth_pnid::set::SetSheet {
                number: "PID-102".to_string(),
                title: "Second".to_string(),
                file: "PID-102.pnid.toml".to_string(),
                kind: "process".to_string(),
            },
        ],
    };
    LoadedSet {
        set,
        members: vec![
            azoth_pnid::set::SetMember {
                entry: azoth_pnid::set::SetSheet {
                    number: "PID-101".to_string(),
                    title: "First".to_string(),
                    file: "PID-101.pnid.toml".to_string(),
                    kind: "process".to_string(),
                },
                document: first,
            },
            azoth_pnid::set::SetMember {
                entry: azoth_pnid::set::SetSheet {
                    number: "PID-102".to_string(),
                    title: "Second".to_string(),
                    file: "PID-102.pnid.toml".to_string(),
                    kind: "process".to_string(),
                },
                document: second,
            },
        ],
    }
}

fn codes(loaded: &LoadedSet) -> Vec<String> {
    issues(loaded)
        .into_iter()
        .map(|finding| finding.code)
        .collect()
}

#[test]
fn a_clean_paired_set_has_no_findings() {
    let loaded = clean_set();
    assert_eq!(issues(&loaded), Vec::new());
}

#[test]
fn a_connector_without_a_partner_is_set_01() {
    let mut loaded = clean_set();
    loaded.members[1]
        .document
        .items
        .retain(|item| item.dexpi_class != "FlowInSignalOffPageConnector");
    assert!(codes(&loaded).contains(&"SET-01".to_string()));
}

#[test]
fn a_wrong_partner_zone_is_set_02() {
    let mut loaded = clean_set();
    let item = loaded.members[0]
        .document
        .items
        .iter_mut()
        .find(|item| item.dexpi_class == "FlowOutPipeOffPageConnector")
        .unwrap();
    item.attrs
        .insert("PartnerZone".to_string(), "A1".to_string());
    assert!(codes(&loaded).contains(&"SET-02".to_string()));
}

#[test]
fn a_line_number_mismatch_is_set_03() {
    let mut loaded = clean_set();
    for pipe in &mut loaded.members[1].document.pipes {
        if pipe.line_number.as_deref() == Some("L-101") {
            pipe.line_number = Some("L-999".to_string());
        }
    }
    assert!(codes(&loaded).contains(&"SET-03".to_string()));
}

#[test]
fn same_direction_or_same_sheet_is_set_04() {
    let mut loaded = clean_set();
    let second = &mut loaded.members[1].document;
    let incoming = second
        .items
        .iter()
        .find(|item| item.dexpi_class == "FlowInPipeOffPageConnector")
        .unwrap()
        .id
        .clone();
    for item in &mut second.items {
        if item.id == incoming {
            item.dexpi_class = "FlowOutPipeOffPageConnector".to_string();
        }
    }
    assert!(codes(&loaded).contains(&"SET-04".to_string()));

    let mut same_sheet = clean_set();
    let item = same_sheet.members[0]
        .document
        .items
        .iter_mut()
        .find(|item| item.dexpi_class == "FlowOutPipeOffPageConnector")
        .unwrap();
    if let Some(reference) = &mut item.off_page {
        reference.ref_drawing = Some("PID-101".to_string());
    }
    assert!(codes(&same_sheet).contains(&"SET-04".to_string()));
}

#[test]
fn a_tag_on_two_sheets_is_set_05() {
    let mut loaded = clean_set();
    loaded.members[1]
        .document
        .place("CentrifugalPump", 80.0, 80.0, Some("P-101"), 0.0)
        .expect("duplicate across sheets does not violate the per-sheet rule");
    assert!(codes(&loaded).contains(&"SET-05".to_string()));
}

#[test]
fn missing_line_duplicate_number_and_bad_sheet_text_are_set_06() {
    let mut loaded = clean_set();
    loaded.set.lines.push("L-404".to_string());
    assert!(codes(&loaded).contains(&"SET-06".to_string()));

    let mut duplicate = clean_set();
    duplicate.members[1].entry.number = "PID-101".to_string();
    duplicate.members[1].document.title_block.drawing_no = "PID-101".to_string();
    duplicate.members[1].document.id = "PID-101".to_string();
    assert!(codes(&duplicate).contains(&"SET-06".to_string()));

    let mut wrong_sheet = clean_set();
    wrong_sheet.members[1].document.title_block.sheet = "2/2".to_string();
    assert!(codes(&wrong_sheet).contains(&"SET-06".to_string()));
}

#[test]
fn the_legend_is_numbered_but_not_checked_for_tags_or_lines() {
    let mut loaded = clean_set();
    let mut legend = sheet("P&ID-000", "1 OF 3");
    legend
        .meta_attrs
        .insert("azoth.legend".to_string(), "true".to_string());
    for (member, sheet_text) in loaded.members.iter_mut().zip(["2 OF 3", "3 OF 3"]) {
        member.document.title_block.sheet = sheet_text.to_string();
    }
    let entry = azoth_pnid::set::SetSheet {
        number: "P&ID-000".to_string(),
        title: "Legend".to_string(),
        file: "PID-000.pnid.toml".to_string(),
        kind: "legend".to_string(),
    };
    loaded.members.insert(
        0,
        azoth_pnid::set::SetMember {
            entry,
            document: legend,
        },
    );
    loaded.set.sheets.insert(
        0,
        azoth_pnid::set::SetSheet {
            number: "P&ID-000".to_string(),
            title: "Legend".to_string(),
            file: "PID-000.pnid.toml".to_string(),
            kind: "legend".to_string(),
        },
    );
    assert_eq!(issues(&loaded), Vec::new());
}

#[test]
fn the_manifest_round_trips_through_toml_and_refuses_a_bad_version() {
    let loaded = clean_set();
    let text = loaded.set.to_toml().expect("writes");
    let parsed = DrawingSet::parse(&text).expect("reads");
    assert_eq!(parsed, loaded.set);
    let bad = text.replace("schema_version = 1", "schema_version = 2");
    assert!(DrawingSet::parse(&bad).is_err());
}
