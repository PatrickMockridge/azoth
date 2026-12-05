//! The P&ID editor, compiled for a browser.
//!
//! **Holds no logic.** Every call parses at most its argument and hands it to
//! `azoth_pnid`; the answer is the whole envelope, as a JSON string. The
//! drawing window draws the envelope and sends commands back, so it never
//! holds a second copy of the document.

use wasm_bindgen::prelude::*;

use azoth_pnid::editor::Editor;

use crate::failed;

/// A live P&ID: the session, as the browser holds it.
#[wasm_bindgen]
pub struct PnidEditor {
    editor: Editor,
}

#[wasm_bindgen]
impl PnidEditor {
    /// Open a native TOML document.
    ///
    /// # Errors
    /// A document this schema cannot read.
    #[wasm_bindgen(constructor)]
    pub fn new(document: &str) -> Result<PnidEditor, JsValue> {
        Editor::open(document)
            .map(|editor| PnidEditor { editor })
            .map_err(failed)
    }

    /// Apply one command, and answer with the envelope it left.
    ///
    /// # Errors
    /// A command that is not one, or a refusal from the document.
    pub fn apply(&mut self, command: &str) -> Result<String, JsValue> {
        let envelope = self.editor.apply_json(command).map_err(failed)?;
        serde_json::to_string(&envelope).map_err(failed)
    }

    /// Undo one checkpoint.
    ///
    /// # Errors
    /// A document that cannot be serialised, which the schema prevents.
    pub fn undo(&mut self) -> Result<String, JsValue> {
        let envelope = self.editor.undo().map_err(failed)?;
        serde_json::to_string(&envelope).map_err(failed)
    }

    /// Redo one checkpoint.
    ///
    /// # Errors
    /// A document that cannot be serialised, which the schema prevents.
    pub fn redo(&mut self) -> Result<String, JsValue> {
        let envelope = self.editor.redo().map_err(failed)?;
        serde_json::to_string(&envelope).map_err(failed)
    }

    /// The native TOML, which is what Save writes.
    ///
    /// # Errors
    /// A document that cannot be written, which the schema prevents.
    pub fn document(&self) -> Result<String, JsValue> {
        self.editor.document().to_toml().map_err(failed)
    }

    /// The absolute drawing alone, for a canvas that redraws without
    /// re-reading the envelope.
    ///
    /// # Errors
    /// A drawing that cannot be serialised.
    pub fn drawing(&self) -> Result<String, JsValue> {
        let drawing = azoth_pnid::projection::project(self.editor.document());
        serde_json::to_string(&drawing).map_err(failed)
    }

    /// The whole envelope as it stands.
    ///
    /// # Errors
    /// A document that cannot be serialised.
    pub fn envelope(&self) -> Result<String, JsValue> {
        let envelope = self.editor.envelope(None).map_err(failed)?;
        serde_json::to_string(&envelope).map_err(failed)
    }

    /// The connectivity findings alone.
    ///
    /// # Errors
    /// An issue list that cannot be serialised.
    pub fn check(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.editor.issues()).map_err(failed)
    }

    /// The DEXPI 2.0.1 XML and the report of what it could not carry.
    ///
    /// # Errors
    /// A non-finite quantity or a writer failure.
    pub fn export_dexpi(&self) -> Result<String, JsValue> {
        let report = azoth_pnid::dexpi::export(self.editor.document()).map_err(failed)?;
        serde_json::to_string(&report).map_err(failed)
    }

    /// The DXF text and its size, for Save As.
    ///
    /// # Errors
    /// A drawing that cannot be serialised.
    pub fn export_dxf(&self) -> Result<String, JsValue> {
        let view = azoth_pnid::projection::project(self.editor.document());
        let report = azoth_pnid::dxf::export(&view);
        serde_json::to_string(&report).map_err(failed)
    }
}

/// Read a Proteus file into a new editor.
///
/// # Errors
/// XML this reader cannot read, or a document that cannot be written.
#[wasm_bindgen]
pub fn pnid_import_proteus(xml: &str) -> Result<PnidEditor, JsValue> {
    let (document, _) = azoth_pnid::proteus_import::import(xml).map_err(failed)?;
    let text = document.to_toml().map_err(failed)?;
    Editor::open(&text)
        .map(|editor| PnidEditor { editor })
        .map_err(failed)
}

/// A blank A3 sheet, as the TOML a `PnidEditor` opens.
///
/// # Errors
/// A document that cannot be written, which the schema prevents.
#[wasm_bindgen]
pub fn pnid_blank() -> Result<String, JsValue> {
    azoth_pnid::PnidDocument::blank().to_toml().map_err(failed)
}

/// The symbol palette: the six sections, the DEXPI parent groups and every
/// symbol's name, extent and tag letter. Geometry stays in the projection.
///
/// # Errors
/// A catalogue that cannot be serialised.
#[wasm_bindgen]
pub fn pnid_catalogue_json() -> Result<String, JsValue> {
    serde_json::to_string(&azoth_pnid::catalogue_json()).map_err(failed)
}
