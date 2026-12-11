//! The first-cut P&ID from a flowsheet, and its reconciliation.

use std::path::Path;

use azoth_pnid::generate::{FromFlowsheetOptions, SheetSize, from_flowsheet};
use azoth_pnid::{projection, reconcile, svg};

fn demo() -> azoth_process::flowsheet::Flowsheet {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../specs/flowsheets/demo.toml"),
    )
    .expect("the demo flowsheet");
    azoth_process::flowsheet::Flowsheet::from_toml(&text).expect("the demo reads")
}

#[test]
fn the_demo_becomes_a_tagged_sheet_with_its_lines() {
    let flowsheet = demo();
    let options = FromFlowsheetOptions {
        sheet: SheetSize::A1,
        drawing_no: "AZ-DEMO-PID-001".to_string(),
        revision: "A".to_string(),
        ..Default::default()
    };
    let (document, report) = from_flowsheet(&flowsheet, &options).expect("the demo is placeable");
    assert_eq!(
        report.items,
        flowsheet.instances.len() + flowsheet.inputs.len() + flowsheet.products.len()
    );
    assert_eq!(
        report.pipes,
        flowsheet.connections.len() + flowsheet.recycles.len()
    );
    assert!(
        report.unmapped_units.is_empty(),
        "{:?}",
        report.unmapped_units
    );
    assert!(
        report.unplaced_connections.is_empty(),
        "{:?}",
        report.unplaced_connections
    );

    let check = reconcile::reconcile(&document, &flowsheet);
    assert!(check.is_clean(), "{check:?}");

    let view = projection::project(&document);
    let sheet = svg::svg(&view);
    assert!(sheet.contains("AZ-DEMO-PID-001"));
    for instance in &flowsheet.instances {
        assert!(
            document
                .items
                .iter()
                .any(|item| item.attrs.get("instance") == Some(&instance.id)),
            "{} is on the drawing",
            instance.id
        );
    }
}

#[test]
fn the_feed_sheet_places_every_unit_it_can_name() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../case-studies/azoth-feed-09/model/feed09.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(flowsheet) = azoth_process::flowsheet::Flowsheet::from_toml(&text) else {
        return;
    };
    let options = FromFlowsheetOptions {
        sheet: SheetSize::A1,
        title: "Blue hydrogen process flow diagram".to_string(),
        drawing_no: "AZ-FEED-09-PFD-001".to_string(),
        revision: "C".to_string(),
        ..Default::default()
    };
    let (document, report) = from_flowsheet(&flowsheet, &options).expect("the feed is placeable");
    assert_eq!(
        report.items,
        flowsheet.instances.len() + flowsheet.inputs.len() + flowsheet.products.len()
    );
    assert!(
        report.unmapped_units.is_empty(),
        "the palette mapping must cover the feed: {:?}",
        report.unmapped_units
    );
    let check = reconcile::reconcile(&document, &flowsheet);
    assert!(check.missing_instances.is_empty(), "{check:?}");
    assert!(check.extra_instances.is_empty(), "{check:?}");
}
