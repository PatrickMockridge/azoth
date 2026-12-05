/**
 * The middleware as a browser reaches it: the wasm module, in the page.
 *
 * **One door of two, and nothing here decides anything.** `open` hands the document to the library,
 * `apply` hands it one command, and both answer with the envelope the library built. The other door
 * is `./http.ts`, and the interface both implement is `./session.ts`.
 */

import init, {
  Editor,
  Exchange,
  PnidEditor,
  SafetyEditor,
  SheetEditor,
  palette_json,
  pnid_blank,
  pnid_import_proteus,
  pnid_catalogue_json,
} from "../wasm/pkg/azoth_wasm.js";
import {
  parseCatalogue,
  parseDexpiExport,
  parseDexpiView,
  parseEnvelope,
  parsePnidCatalogue,
  parsePnidDexpiExport,
  parsePnidDxfExport,
  parsePnidEnvelope,
  parseSafetyEnvelope,
  parseSheetEnvelope,
} from "./decode";
import type {
  Doors,
  ExchangeDoor,
  Opened,
  OpenableDoor,
  PnidDoor,
  PnidOpened,
  PnidSession,
  SafetyOpened,
  SafetySession,
  SafetyTarget,
  Session,
  SheetOpened,
  SheetSession,
} from "./session";
import type { PnidCommand } from "./pnidCommands";
import type { SafetyCommand } from "./safetyCommands";
import type { SheetCommand } from "./sheetCommands";
import type {
  Catalogue,
  Command,
  DexpiExport,
  DexpiViewResponse,
  Envelope,
  ExecutionOrder,
  ExchangeOptions,
  SafetyEnvelope,
  SheetEnvelope,
} from "./types";

/**
 * The module's session.
 *
 * **`async` and not `Promise.resolve` around the call, because a refusal is thrown synchronously.**
 * A command the library cannot read answers with an exception rather than an envelope, and a method
 * that wrapped the call would throw *before* a promise existed — which is the one shape a caller
 * writing `.catch` cannot see.
 */
class WasmSession implements Session {
  readonly #editor: Editor;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  async apply(command: Command): Promise<Envelope> {
    return parseEnvelope(this.#editor.apply(JSON.stringify(command)));
  }

  async run(): Promise<Envelope> {
    return parseEnvelope(this.#editor.run());
  }

  async setOrder(order: ExecutionOrder): Promise<Envelope> {
    return parseEnvelope(this.#editor.set_order(order));
  }
}

class WasmDoor implements OpenableDoor {
  readonly kind = "openable" as const;

  async catalogue(withTools = false): Promise<Catalogue> {
    return parseCatalogue(palette_json(withTools));
  }

  async open(document: string): Promise<Opened> {
    // **Both, from one construction.** The envelope the editor opens on is the one this session
    // already stands at, so asking the module for it afterwards would spend a call on a fact that
    // was in hand — and a door that had to be polled to boot would be a different shape from this
    // one for no reason.
    const editor = new Editor(document);
    return { session: new WasmSession(editor), envelope: parseEnvelope(editor.envelope()) };
  }
}

/** The calculation book behind the same module. */
class WasmSheetSession implements SheetSession {
  readonly #editor: SheetEditor;

  constructor(editor: SheetEditor) {
    this.#editor = editor;
  }

  async apply(command: SheetCommand): Promise<SheetEnvelope> {
    return parseSheetEnvelope(this.#editor.apply(JSON.stringify(command)));
  }

  async calculate(sheet: string | null): Promise<SheetEnvelope> {
    return parseSheetEnvelope(this.#editor.calculate(sheet ?? undefined));
  }
}

class WasmSheetDoor {
  readonly kind = "openable" as const;

  async open(document: string): Promise<SheetOpened> {
    const editor = new SheetEditor(document);
    return {
      session: new WasmSheetSession(editor),
      envelope: parseSheetEnvelope(editor.envelope()),
    };
  }
}

/** The safety study behind the same module. */
class WasmSafetySession implements SafetySession {
  readonly #editor: SafetyEditor;

  constructor(editor: SafetyEditor) {
    this.#editor = editor;
  }

  async apply(command: SafetyCommand): Promise<SafetyEnvelope> {
    return parseSafetyEnvelope(this.#editor.apply(JSON.stringify(command)));
  }

  async calculate(target: SafetyTarget | null): Promise<SafetyEnvelope> {
    return parseSafetyEnvelope(
      this.#editor.calculate(target === null ? undefined : JSON.stringify(target)),
    );
  }
}

class WasmSafetyDoor {
  readonly kind = "openable" as const;

  async open(document: string): Promise<SafetyOpened> {
    const editor = new SafetyEditor(document);
    return {
      session: new WasmSafetySession(editor),
      envelope: parseSafetyEnvelope(editor.envelope()),
    };
  }
}

/** The drawing exchange behind the module. **Stateless**: it holds no document. */
class WasmExchange implements ExchangeDoor {
  async inspect(xml: string): Promise<DexpiViewResponse> {
    return parseDexpiView(new Exchange().inspect(xml));
  }

  async exportFlowsheet(
    document: string,
    profile: "process" | "plant",
    options: ExchangeOptions,
  ): Promise<DexpiExport> {
    return parseDexpiExport(
      new Exchange().export_flowsheet(document, profile, JSON.stringify(options)),
    );
  }
}

/** The P&ID editor behind the same module. */
class WasmPnidSession implements PnidSession {
  readonly #editor: PnidEditor;

  constructor(editor: PnidEditor) {
    this.#editor = editor;
  }

  async apply(command: PnidCommand): Promise<ReturnType<typeof parsePnidEnvelope>> {
    return parsePnidEnvelope(this.#editor.apply(JSON.stringify(command)));
  }

  async undo(): Promise<ReturnType<typeof parsePnidEnvelope>> {
    return parsePnidEnvelope(this.#editor.undo());
  }

  async redo(): Promise<ReturnType<typeof parsePnidEnvelope>> {
    return parsePnidEnvelope(this.#editor.redo());
  }

  async exportDexpi() {
    return parsePnidDexpiExport(this.#editor.export_dexpi());
  }

  async exportDxf() {
    return parsePnidDxfExport(this.#editor.export_dxf());
  }
}

class WasmPnidDoor implements PnidDoor {
  readonly kind = "openable" as const;

  async blank(): Promise<PnidOpened> {
    return this.open(pnid_blank());
  }

  async open(document: string): Promise<PnidOpened> {
    const editor = new PnidEditor(document);
    return {
      session: new WasmPnidSession(editor),
      envelope: parsePnidEnvelope(editor.envelope()),
    };
  }

  async importProteus(xml: string): Promise<PnidOpened> {
    const editor = pnid_import_proteus(xml);
    return {
      session: new WasmPnidSession(editor),
      envelope: parsePnidEnvelope(editor.envelope()),
    };
  }

  async catalogue() {
    return parsePnidCatalogue(pnid_catalogue_json());
  }
}

/**
 * The P&ID editor on its own, for a page whose other doors are served.
 *
 * The drawing window is wasm-only in this tranche: `azoth serve` has no P&ID
 * session, and a served page still needs the module for the editor.
 */
export async function pnidDoor(): Promise<PnidDoor> {
  await init();
  return new WasmPnidDoor();
}

/**
 * The P&ID door for a served page, loading the module only when it is used.
 *
 * **A served page must not fetch the wasm module just because it exists.** The
 * drawing editor needs it, but a page whose other four doors are `azoth serve`
 * is loaded over the socket; its first call to `blank`, `open` or `catalogue`
 * is what brings the module in, and not before.
 */
export function lazyPnidDoor(): PnidDoor {
  let ready: Promise<PnidDoor> | null = null;
  const module = (): Promise<PnidDoor> => (ready ??= pnidDoor());
  return {
    kind: "openable",
    blank: async () => (await module()).blank(),
    open: async (document) => (await module()).open(document),
    importProteus: async (xml) => (await module()).importProteus(xml),
    catalogue: async () => (await module()).catalogue(),
  };
}

/**
 * Load the module, and both doors with it.
 *
 * The wasm is fetched beside the glue `wasm-pack` wrote (`new URL(..., import.meta.url)`), and
 * `vite` emits it as an asset — which is why the module is built with `--target web` rather than
 * `bundler`: no plugin, no second loader, and the same code path a static host serves.
 */
export async function moduleDoors(): Promise<Doors> {
  await init();
  return {
    flowsheet: new WasmDoor(),
    sheets: new WasmSheetDoor(),
    safety: new WasmSafetyDoor(),
    exchange: new WasmExchange(),
    pnid: new WasmPnidDoor(),
  };
}
