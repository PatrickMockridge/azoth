//! `azoth pnid` - the P&ID editor's command-line door.
//!
//! Everything here is a call into `azoth_pnid` and a string out: the same
//! envelope the wasm module answers with, the same projection the canvas draws,
//! the same DEXPI and DXF writers. A refused edit is exit 2, because the
//! refusal is the answer.

use std::path::Path;

use azoth_pnid::editor::Editor;
use azoth_pnid::model::PnidDocument;
use azoth_pnid::{catalogue, dexpi, dxf, projection, proteus_import};

use crate::cli::{PnidCatalogueArgs, PnidEditArgs, PnidExportArgs, PnidImportArgs, PnidInputArgs};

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
