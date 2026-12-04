//! The instrumented sheet the DEXPI and Proteus tests share.

use azoth_pnid::model::{ConnectOptions, OffPageRef, PnidDocument, Port};
use azoth_pnid::symbol::Side;

/// A connected, instrumented A3 sheet matching the captured rich drawing.
pub fn rich() -> PnidDocument {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block = azoth_pnid::model::TitleBlock {
        owner: "Azoth".to_string(),
        project: "OpenPnID port".to_string(),
        project_no: "PRJ-101".to_string(),
        plant: "Unit 100".to_string(),
        title: "Demo P&ID".to_string(),
        drawing_no: "PID-101".to_string(),
        revision: "B".to_string(),
        scale: "1:100".to_string(),
        date: "1970-01-01".to_string(),
        sheet: "1/2".to_string(),
        designer: "PM".to_string(),
        checker: "QA".to_string(),
        reviewer: "RV".to_string(),
        approver: "AP".to_string(),
        revisions: vec![
            [
                ("rev".to_string(), "A".to_string()),
                ("date".to_string(), "2026-01-01".to_string()),
                ("note".to_string(), "Issued for design".to_string()),
                ("by".to_string(), "PM".to_string()),
            ]
            .into_iter()
            .collect(),
            [
                ("rev".to_string(), "B".to_string()),
                ("date".to_string(), "2026-02-01".to_string()),
                ("note".to_string(), "Instrumentation added".to_string()),
                ("by".to_string(), "PM".to_string()),
            ]
            .into_iter()
            .collect(),
        ],
    };
    let pipe_in = document
        .place(
            "FlowInPipeOffPageConnector",
            35.0,
            170.0,
            Some("CP-101"),
            0.0,
        )
        .unwrap()
        .id
        .clone();
    let pump = document
        .place("CentrifugalPump", 70.0, 170.0, Some("P-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let valve = document
        .place("GateValve", 120.0, 170.0, Some("XV-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let fcv = document
        .place("GlobeValve", 180.0, 170.0, Some("FV-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let tank = document
        .place("StorageTank", 300.0, 170.0, Some("T-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let pipe_out = document
        .place(
            "FlowOutPipeOffPageConnector",
            370.0,
            170.0,
            Some("CP-102"),
            0.0,
        )
        .unwrap()
        .id
        .clone();

    let options = |line: &str| ConnectOptions {
        line_number: Some(line.to_string()),
        fluid_code: Some("P".to_string()),
        dn: Some("DN50".to_string()),
        piping_class: Some("A1A".to_string()),
        ..ConnectOptions::default()
    };
    document
        .connect(&pipe_in, "out", &pump, "suction", &options("L-100"))
        .unwrap();
    let first = document
        .connect(&pump, "discharge", &valve, "in", &options("L-101"))
        .unwrap()
        .id
        .clone();
    document
        .connect(&valve, "out", &fcv, "in", &options("L-101"))
        .unwrap();
    document
        .connect(&fcv, "out", &tank, "in", &options("L-101"))
        .unwrap();
    document
        .connect(&tank, "out", &pipe_out, "in", &options("L-102"))
        .unwrap();
    {
        let pipe = document
            .pipes
            .iter_mut()
            .find(|pipe| pipe.id == first)
            .unwrap();
        pipe.insulation = Some("H".to_string());
        pipe.slope = Some("1:100 → T-101".to_string());
    }
    {
        let tank_index = document
            .items
            .iter()
            .position(|item| item.id == tank)
            .unwrap();
        if let Some(port) = document.items[tank_index]
            .ports
            .iter_mut()
            .find(|port| port.name == "manhole")
        {
            port.nozzle_class = Some("AccessNozzle".to_string());
            port.sub_tag = Some("M1".to_string());
        }
        let nozzle_id = document.next_id("Nozzle");
        document.items[tank_index].ports.push(Port {
            name: "n1".to_string(),
            side: Side::East,
            dx: 10.0,
            dy: 10.0,
            nozzle_id,
            chamber_id: None,
            sub_tag: Some("N1".to_string()),
            nozzle_class: Some("InstrumentNozzle".to_string()),
            attrs: Default::default(),
            node_attrs: Default::default(),
        });
    }

    document
        .add_bubble(
            "FT-101",
            "F",
            "T",
            150.0,
            205.0,
            Some(&first),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
    let pipe = document.pipes.iter().find(|pipe| pipe.id == first).unwrap();
    let tap = document.point_on(pipe, 150.0, 170.0);
    document.bubbles[0].tap = Some([tap.0, tap.1]);
    document
        .add_bubble(
            "PT-101",
            "P",
            "T",
            270.0,
            220.0,
            Some(&tank),
            None,
            None,
            None,
            Some("n2"),
            None,
            None,
        )
        .unwrap();
    document
        .add_bubble(
            "LT-101",
            "L",
            "T",
            330.0,
            210.0,
            Some(&tank),
            None,
            None,
            None,
            Some("n1"),
            None,
            None,
        )
        .unwrap();
    document
        .add_bubble(
            "IS-101",
            "I",
            "S",
            220.0,
            245.0,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("interlock"),
        )
        .unwrap();
    let trip = document.add_trip("停泵 P-101", 300.0, 245.0).unwrap();
    let incoming = {
        let item = document
            .place(
                "FlowInSignalOffPageConnector",
                55.0,
                245.0,
                Some("SC-101"),
                0.0,
            )
            .unwrap();
        item.off_page = Some(OffPageRef {
            number: Some("1".to_string()),
            ref_drawing: Some("PID-102".to_string()),
            ref_connector: Some("2".to_string()),
            ref_item: None,
            linked_persistent: None,
        });
        item.id.clone()
    };
    let outgoing = {
        let item = document
            .place(
                "FlowOutSignalOffPageConnector",
                350.0,
                245.0,
                Some("SC-102"),
                0.0,
            )
            .unwrap();
        item.off_page = Some(OffPageRef {
            number: Some("2".to_string()),
            ref_drawing: Some("PID-102".to_string()),
            ref_connector: Some("1".to_string()),
            ref_item: None,
            linked_persistent: None,
        });
        item.id.clone()
    };

    document.make_control_valve(&fcv, None).unwrap();
    document.bubbles[0].signal_to = Some(fcv.clone());
    document.add_signal("PT-101", &fcv).unwrap();
    document.add_signal("FT-101", "IS-101").unwrap();
    document.add_signal("IS-101", &trip).unwrap();
    document.add_signal(&incoming, "IS-101").unwrap();
    document.add_signal("IS-101", &outgoing).unwrap();

    let note = document
        .add_note(
            "设备附近严禁明火\n检修时执行盲板抽堵",
            40.0,
            100.0,
            Some("1"),
            3.0,
        )
        .unwrap();
    document
        .update_note(
            &note,
            &azoth_pnid::model::NoteUpdate {
                about: Some(vec![tank, first]),
                ..azoth_pnid::model::NoteUpdate::default()
            },
        )
        .unwrap();
    document
}
