//! `azoth pnid` - the P&ID editor's command-line door.
//!
//! Everything here is a call into `azoth_pnid` and a string out: the same
//! envelope the wasm module answers with, the same projection the canvas draws,
//! the same DEXPI and DXF writers. A refused edit is exit 2, because the
//! refusal is the answer.

use std::path::Path;

use azoth_pnid::editor::Editor;
use azoth_pnid::generate::{FromFlowsheetOptions, SheetSize, from_flowsheet as generate_sheet};
use azoth_pnid::model::PnidDocument;
use azoth_pnid::set::DrawingSet;
use azoth_pnid::{catalogue, dexpi, dxf, projection, proteus_import, reconcile, set, svg};

use crate::cli::{
    PnidCatalogueArgs, PnidEditArgs, PnidExportArgs, PnidFromFlowsheetArgs, PnidImportArgs,
    PnidInputArgs, PnidReconcileArgs, PnidRenderArgs, PnidSetArgs, PnidSetCommand,
};

/// What a verb produced: whether it succeeded, and the text to print.
pub struct Outcome {
    pub ok: bool,
    pub text: String,
}

fn read_input(input: Option<&Path>) -> Result<String, String> {
    match input {
        Some(path) => {
            std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
        }
        None => PnidDocument::blank()
            .to_toml()
            .map_err(|error| error.to_string()),
    }
}

fn write_out(out: &str, text: &str) -> Result<(), String> {
    if out == "-" {
        print!("{text}");
        return Ok(());
    }
    std::fs::write(out, text).map_err(|error| format!("{out}: {error}"))
}

/// `catalogue`.
///
/// # Errors
/// Nothing the library can refuse.
pub fn catalogue_command(args: &PnidCatalogueArgs) -> Result<Outcome, String> {
    if args.json {
        return Ok(Outcome {
            ok: true,
            text: serde_json::to_string_pretty(&serde_json::json!({
                "sections": azoth_pnid::SECTIONS,
                "groups": azoth_pnid::GROUPS,
                "symbols": catalogue().iter().map(|symbol| serde_json::json!({
                    "key": symbol.key,
                    "dexpi_class": symbol.dexpi_class,
                    "kind": symbol.kind.section(),
                    "label": symbol.label,
                    "label_en": symbol.label_en,
                    "role": symbol.role,
                    "width": symbol.width(),
                    "height": symbol.height(),
                    "tag_letter": symbol.tag_letter,
                    "placeable": symbol.is_placeable(),
                })).collect::<Vec<_>>(),
            }))
            .map_err(|error| error.to_string())?
                + "\n",
        });
    }
    let mut text = String::new();
    for section in azoth_pnid::SECTIONS {
        text.push_str(&format!("{}\n", section.label));
        for symbol in catalogue()
            .iter()
            .filter(|symbol| symbol.kind.section() == section.key)
        {
            text.push_str(&format!("  {:<36} {}\n", symbol.key, symbol.label_en));
        }
    }
    Ok(Outcome { ok: true, text })
}

/// `check` and `drawing`.
///
/// # Errors
/// A document that does not read.
pub fn inspect(args: &PnidInputArgs, drawing: bool) -> Result<Outcome, String> {
    let text = read_input(args.input.as_deref())?;
    let editor = Editor::open(&text).map_err(|error| error.to_string())?;
    let envelope = editor.envelope(None).map_err(|error| error.to_string())?;
    if drawing {
        let view = projection::project(editor.document());
        return Ok(Outcome {
            ok: true,
            text: serde_json::to_string_pretty(&view).map_err(|error| error.to_string())? + "\n",
        });
    }
    if args.json {
        return Ok(Outcome {
            ok: envelope.ok,
            text: serde_json::to_string_pretty(&serde_json::json!({
                "ok": envelope.ok,
                "issues": envelope.issues,
                "counts": envelope.counts,
                "history": envelope.history,
            }))
            .map_err(|error| error.to_string())?
                + "\n",
        });
    }
    let mut out = String::new();
    for issue in &envelope.issues {
        out.push_str(&format!("{:<28} {}\n", issue.kind, issue.detail));
    }
    if out.is_empty() {
        out.push_str("no findings\n");
    }
    Ok(Outcome {
        ok: true,
        text: out,
    })
}

/// `edit`.
///
/// # Errors
/// A document that does not read, or a command that is not one.
pub fn edit(args: &PnidEditArgs) -> Result<Outcome, String> {
    let text = read_input(args.input.as_deref())?;
    let mut editor = Editor::open(&text).map_err(|error| error.to_string())?;
    let envelope = match editor.apply_json(&args.command) {
        Ok(envelope) => envelope,
        Err(error) => {
            return Ok(Outcome {
                ok: false,
                text: format!("{error}\n"),
            });
        }
    };
    if let Some(out) = &args.out {
        write_out(out, &envelope.document)?;
    }
    let text = if args.json {
        serde_json::to_string_pretty(&envelope).map_err(|error| error.to_string())? + "\n"
    } else if args.out.is_some() {
        String::new()
    } else {
        envelope.document
    };
    Ok(Outcome { ok: true, text })
}

/// `export`.
///
/// # Errors
/// A document that does not read, an unknown format, or a writer failure.
pub fn export(args: &PnidExportArgs) -> Result<Outcome, String> {
    let text = read_input(args.input.as_deref())?;
    let document = PnidDocument::open(&text).map_err(|error| error.to_string())?;
    let (payload, report) = match args.format.as_str() {
        "dexpi" => {
            let export = dexpi::export(&document).map_err(|error| error.to_string())?;
            let report = serde_json::json!({
                "format": "dexpi",
                "written": export.written,
                "dropped": export.dropped,
                "stand_ins": export.stand_ins,
            });
            (export.xml, report)
        }
        "dxf" => {
            let view = projection::project(&document);
            let drawing = dxf::records(&view);
            (
                dxf::write(&drawing),
                serde_json::json!({
                    "format": "dxf",
                    "entities": drawing.entities.len(),
                    "blocks": drawing.blocks.len(),
                }),
            )
        }
        other => return Err(format!("unknown export format `{other}`; use dexpi or dxf")),
    };
    write_out(&args.out, &payload)?;
    let text = if args.json {
        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())? + "\n"
    } else {
        String::new()
    };
    Ok(Outcome { ok: true, text })
}

/// `import`.
///
/// # Errors
/// A Proteus file that does not read.
pub fn import(args: &PnidImportArgs) -> Result<Outcome, String> {
    let xml = std::fs::read_to_string(&args.input)
        .map_err(|error| format!("{}: {error}", args.input.display()))?;
    let (document, report) = proteus_import::import(&xml).map_err(|error| error.to_string())?;
    let toml = document.to_toml().map_err(|error| error.to_string())?;
    write_out(&args.out, &toml)?;
    let text = if args.json {
        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())? + "\n"
    } else {
        String::new()
    };
    Ok(Outcome { ok: true, text })
}

/// `from-flowsheet`.
///
/// # Errors
/// A flowsheet that does not read, a sheet name that is not A0-A4, or a symbol the mapping
/// names but the set does not have.
pub fn from_flowsheet(args: &PnidFromFlowsheetArgs) -> Result<Outcome, String> {
    let text = std::fs::read_to_string(&args.flowsheet)
        .map_err(|error| format!("{}: {error}", args.flowsheet.display()))?;
    let flowsheet =
        azoth_process::flowsheet::Flowsheet::from_toml(&text).map_err(|error| error.to_string())?;
    let sheet = match args.sheet.to_ascii_lowercase().as_str() {
        "a0" => SheetSize::A0,
        "a1" => SheetSize::A1,
        "a2" => SheetSize::A2,
        "a3" => SheetSize::A3,
        "a4" => SheetSize::A4,
        other => return Err(format!("`{other}` is not a sheet size; use A0..A4")),
    };
    let options = FromFlowsheetOptions {
        sheet,
        title: args
            .title
            .clone()
            .unwrap_or_else(|| "Process flow diagram".to_string()),
        drawing_no: args
            .drawing_no
            .clone()
            .unwrap_or_else(|| "PID-001".to_string()),
        revision: args.revision.clone().unwrap_or_else(|| "A".to_string()),
        project: args.project.clone().unwrap_or_default(),
        plant: args.plant.clone().unwrap_or_default(),
    };
    let (document, report) =
        generate_sheet(&flowsheet, &options).map_err(|error| error.to_string())?;
    let toml = document.to_toml().map_err(|error| error.to_string())?;
    write_out(&args.out, &toml)?;
    let rendered = if args.json || args.report.is_some() {
        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
    } else {
        render_generation(&report)
    };
    if let Some(path) = &args.report {
        std::fs::write(path, format!("{rendered}\n"))
            .map_err(|error| format!("{}: {error}", path.display()))?;
        return Ok(Outcome {
            ok: report.is_clean(),
            text: format!("wrote {} and {}\n", args.out, path.display()),
        });
    }
    Ok(Outcome {
        ok: report.is_clean(),
        text: rendered + "\n",
    })
}

fn render_generation(report: &azoth_pnid::generate::FromFlowsheetReport) -> String {
    let mut lines = vec![
        format!("items: {}", report.items),
        format!("pipes: {}", report.pipes),
    ];
    for (label, values) in [
        ("unmapped units", &report.unmapped_units),
        ("unplaced connections", &report.unplaced_connections),
        ("port guesses", &report.port_guesses),
        ("instruments not drawn", &report.instruments_not_drawn),
        ("warnings", &report.warnings),
    ] {
        if !values.is_empty() {
            lines.push(format!("{label}:"));
            for value in values {
                lines.push(format!("  {value}"));
            }
        }
    }
    lines.join("\n")
}

/// `render`.
///
/// # Errors
/// A document that does not read or an SVG that cannot be written.
pub fn render(args: &PnidRenderArgs) -> Result<Outcome, String> {
    let text = std::fs::read_to_string(&args.input)
        .map_err(|error| format!("{}: {error}", args.input.display()))?;
    let document = PnidDocument::open(&text).map_err(|error| error.to_string())?;
    let view = projection::project(&document);
    let sheet = svg::svg(&view);
    write_out(&args.out, &sheet)?;
    Ok(Outcome {
        ok: true,
        text: String::new(),
    })
}

/// `reconcile`.
///
/// # Errors
/// A drawing or flowsheet that does not read.
pub fn reconcile(args: &PnidReconcileArgs) -> Result<Outcome, String> {
    let drawing = std::fs::read_to_string(&args.input)
        .map_err(|error| format!("{}: {error}", args.input.display()))?;
    let document = PnidDocument::open(&drawing).map_err(|error| error.to_string())?;
    let flowsheet_text = std::fs::read_to_string(&args.flowsheet)
        .map_err(|error| format!("{}: {error}", args.flowsheet.display()))?;
    let flowsheet = azoth_process::flowsheet::Flowsheet::from_toml(&flowsheet_text)
        .map_err(|error| error.to_string())?;
    let report = reconcile::reconcile(&document, &flowsheet);
    let text = if args.json {
        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())? + "\n"
    } else if report.is_clean() {
        "drawing and flowsheet agree\n".to_string()
    } else {
        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())? + "\n"
    };
    Ok(Outcome {
        ok: report.is_clean(),
        text,
    })
}

fn stem(number: &str) -> String {
    let out: String = number
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
        .collect();
    if out.is_empty() {
        "sheet".to_string()
    } else {
        out
    }
}

/// `set`: check, render or exchange a multi-sheet drawing set.
///
/// # Errors
/// A manifest or sheet that does not read, or a writer failure.
pub fn set(args: &PnidSetArgs) -> Result<Outcome, String> {
    match &args.command {
        PnidSetCommand::Check { input, json } => {
            let loaded = DrawingSet::open(input).map_err(|error| error.to_string())?;
            let findings = set::issues(&loaded);
            if *json {
                let text = serde_json::to_string_pretty(&serde_json::json!({
                    "ok": findings.is_empty(),
                    "issues": findings,
                    "sheets": loaded.members.len(),
                }))
                .map_err(|error| error.to_string())?
                    + "\n";
                return Ok(Outcome {
                    ok: findings.is_empty(),
                    text,
                });
            }
            let mut text = String::new();
            for finding in &findings {
                text.push_str(&format!(
                    "{:<8} {}: {}\n",
                    finding.code, finding.at, finding.message
                ));
            }
            if text.is_empty() {
                text.push_str("no findings\n");
            } else {
                text.push_str(&format!("\n{} findings\n", findings.len()));
            }
            Ok(Outcome {
                ok: findings.is_empty(),
                text,
            })
        }
        PnidSetCommand::Export {
            input,
            format,
            out,
            json,
        } => {
            if format != "dexpi" {
                return Err(format!("unknown set export format `{format}`; use dexpi"));
            }
            let loaded = DrawingSet::open(input).map_err(|error| error.to_string())?;
            let export = set::export_dexpi(&loaded).map_err(|error| error.to_string())?;
            write_out(out, &export.xml)?;
            let text = if *json {
                serde_json::to_string_pretty(&serde_json::json!({
                    "format": "dexpi",
                    "sheets": loaded
                        .members
                        .iter()
                        .filter(|member| member.entry.kind != "legend")
                        .count(),
                    "written": export.written,
                    "dropped": export.dropped,
                    "stand_ins": export.stand_ins,
                }))
                .map_err(|error| error.to_string())?
                    + "\n"
            } else {
                String::new()
            };
            Ok(Outcome { ok: true, text })
        }
        PnidSetCommand::Render { input, out } => {
            let loaded = DrawingSet::open(input).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))?;
            let mut text = String::new();
            for member in &loaded.members {
                let view = projection::project(&member.document);
                let sheet = svg::svg(&view);
                let path = out.join(format!("{}.svg", stem(&member.entry.number)));
                std::fs::write(&path, sheet)
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                text.push_str(&format!("wrote {}\n", path.display()));
            }
            Ok(Outcome { ok: true, text })
        }
    }
}
