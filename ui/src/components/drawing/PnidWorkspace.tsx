/**
 * The P&ID editor: palette, canvas, properties and checks over one envelope.
 *
 * The session is the door's; every edit is one command and every answer is
 * the whole envelope. The canvas draws the envelope's absolute drawing, so a
 * placement, a drag or a wire shows the library's reading of the document and
 * not a local preview that could disagree with it.
 */

import { useEffect, useRef, useState } from "react";

import { caseMenuCommands, type InterfaceId } from "../../interfaces";
import { manualHome } from "../../manual";
import { saveText } from "../../save";
import { standardMenus, type CommandSpec, type MenuSpec } from "../../commands/model";
import { pickPipe } from "../../state/pnid";
import type { PnidCommand } from "../../wire/pnidCommands";
import type { PnidDoor, PnidSession } from "../../wire/session";
import type { PnidCatalogue, PnidEnvelope } from "../../wire/types";
import { MenuBar } from "../MenuBar";
import { PnidCanvas, type PnidSelection } from "./PnidCanvas";
import { PnidIssues } from "./PnidIssues";
import { PnidProperties } from "./PnidProperties";
import { PnidSymbolSelect } from "./PnidSymbolSelect";

export function PnidWorkspace({
  door,
  hidden,
  onInspect,
  onInterface,
}: {
  door: PnidDoor | null;
  hidden: boolean;
  onInspect: () => void;
  onInterface: (id: InterfaceId) => void;
}) {
  const [session, setSession] = useState<PnidSession | null>(null);
  const [envelope, setEnvelope] = useState<PnidEnvelope | null>(null);
  const [catalogue, setCatalogue] = useState<PnidCatalogue | null>(null);
  const [selected, setSelected] = useState<PnidSelection | null>(null);
  const [pending, setPending] = useState<string | null>(null);
  const [sideCollapsed, setSideCollapsed] = useState(false);
  const [fault, setFault] = useState<string | null>(null);
  const [projected, setProjected] = useState(false);
  const opening = useRef<HTMLInputElement>(null);
  const importing = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (door === null) {
      return;
    }
    let live = true;
    void door.blank().then(
      (opened) => {
        if (live) {
          setSession(opened.session);
          setEnvelope(opened.envelope);
        }
      },
      (error: unknown) => {
        if (live) {
          setFault(String(error));
        }
      },
    );
    void door.catalogue().then(
      (found) => {
        if (live) {
          setCatalogue(found);
        }
      },
      (error: unknown) => {
        if (live) {
          setFault(String(error));
        }
      },
    );
    return () => {
      live = false;
    };
  }, [door]);

  const send = async (command: PnidCommand) => {
    if (session === null) {
      return;
    }
    setFault(null);
    try {
      setEnvelope(await session.apply(command));
    } catch (error) {
      setFault(String(error));
    }
  };

  const openText = async (text: string) => {
    if (door === null) {
      return;
    }
    setFault(null);
    try {
      const opened = await door.open(text);
      setSession(opened.session);
      setEnvelope(opened.envelope);
      setSelected(null);
      setPending(null);
      // A sheet projected by the design engine is one-way: edits in this window
      // change this snapshot, never the design model that produced it.
      setProjected(text.includes("azoth.design."));
    } catch (error) {
      setFault(String(error));
    }
  };

  const importProteus = async (xml: string) => {
    if (door === null) {
      return;
    }
    setFault(null);
    try {
      const opened = await door.importProteus(xml);
      setSession(opened.session);
      setEnvelope(opened.envelope);
      setSelected(null);
      setPending(null);
      setProjected(false);
    } catch (error) {
      setFault(String(error));
    }
  };

  const newSheet = async () => {
    if (door === null) {
      return;
    }
    try {
      const opened = await door.blank();
      setSession(opened.session);
      setEnvelope(opened.envelope);
      setSelected(null);
      setPending(null);
      setProjected(false);
    } catch (error) {
      setFault(String(error));
    }
  };

  const undo = async () => {
    if (session !== null) {
      setEnvelope(await session.undo());
    }
  };
  const redo = async () => {
    if (session !== null) {
      setEnvelope(await session.redo());
    }
  };

  const chosen =
    selected?.kind === "item"
      ? (envelope?.drawing.items.find((item) => item.id === selected.id) ?? null)
      : null;
  const chosenBubble =
    selected?.kind === "bubble"
      ? (envelope?.drawing.bubbles.find((bubble) => bubble.id === selected.id) ?? null)
      : null;
  const chosenNote =
    selected?.kind === "note"
      ? (envelope?.drawing.notes.find((note) => note.id === selected.id) ?? null)
      : null;
  const chosenTrip =
    selected?.kind === "trip"
      ? (envelope?.drawing.trips.find((trip) => trip.id === selected.id) ?? null)
      : null;
  const issues = envelope?.issues ?? [];
  const pendingLabel =
    pending === null
      ? null
      : (catalogue?.symbols.find((symbol) => symbol.key === pending)?.label_en ?? pending);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (hidden) {
        return;
      }
      if (event.key === "Escape" && pending !== null) {
        setPending(null);
      }
      const target = event.target;
      if (
        target instanceof HTMLElement &&
        ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)
      ) {
        return;
      }
      const modifier = event.metaKey || event.ctrlKey;
      if (modifier && event.key.toLowerCase() === "z") {
        event.preventDefault();
        if (event.shiftKey) {
          void redo();
        } else {
          void undo();
        }
      } else if (event.key === "Delete" || event.key === "Backspace") {
        if (selected !== null) {
          event.preventDefault();
          void send({ command: "delete", id: selected.id });
          setSelected(null);
        }
      } else if (event.key.toLowerCase() === "r" && selected?.kind === "item") {
        void send({ command: "rotate", item: selected.id });
      } else if (event.key.toLowerCase() === "m" && selected?.kind === "item") {
        void send({ command: "mirror", item: selected.id });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const place = (key: string, x: number, y: number) => {
    const symbol = catalogue?.symbols.find((entry) => entry.key === key);
    const pipe =
      envelope === null ? null : pickPipe(envelope.drawing, { x, y }, 4);
    if (symbol?.kind === "piping_component" && pipe !== null) {
      void send({
        command: "insert_on_pipe",
        pipe,
        dexpi_class: key,
        x,
        y,
      });
    } else {
      void send({ command: "place", dexpi_class: key, x, y });
    }
    setPending(null);
  };

  const caseCommands: CommandSpec[] = [
    {
      id: "pnid-new",
      label: "New P&ID",
      menu: "case",
      run: () => void newSheet(),
      enabled: door !== null,
      hint: "a blank A3 sheet",
    },
    {
      id: "pnid-open",
      label: "Open…",
      menu: "case",
      run: () => opening.current?.click(),
      enabled: door !== null,
      hint: "open a native .pnid.toml, including a sheet projected from the design engine",
    },
    {
      id: "pnid-save",
      label: "Save",
      menu: "case",
      run: () => {
        if (envelope !== null) {
          void saveText(`${envelope.drawing.id}.pnid.toml`, envelope.document, "text/plain");
        }
      },
      enabled: envelope !== null,
      hint: "save the native TOML",
    },
    {
      id: "pnid-export-dexpi",
      label: "Export DEXPI XML…",
      menu: "case",
      run: () => {
        if (session === null) {
          return;
        }
        void session.exportDexpi().then(
          (report) => {
            void saveText(
              `${envelope?.drawing.id ?? "drawing"}.dexpi.xml`,
              report.xml,
              "application/xml",
            );
          },
          (error: unknown) => setFault(String(error)),
        );
      },
      enabled: session !== null,
      hint: "write the Plant and Diagram packages",
    },
    {
      id: "pnid-export-dxf",
      label: "Export DXF…",
      menu: "case",
      run: () => {
        if (session === null) {
          return;
        }
        void session.exportDxf().then(
          (report) => {
            void saveText(
              `${envelope?.drawing.id ?? "drawing"}.dxf`,
              report.dxf,
              "application/dxf",
            );
          },
          (error: unknown) => setFault(String(error)),
        );
      },
      enabled: session !== null,
      hint: "write the CAD exchange",
    },
    {
      id: "pnid-import-proteus",
      label: "Import Proteus…",
      menu: "case",
      run: () => importing.current?.click(),
      enabled: door !== null,
      hint: "read a DEXPI 1.x P&ID",
    },
    {
      id: "pnid-print",
      label: "Print / PDF…",
      menu: "case",
      run: () => window.print(),
      enabled: envelope !== null,
      hint: "print the sheet at its ISO size",
    },
    {
      id: "pnid-inspect",
      label: "Inspect a DEXPI drawing…",
      menu: "case",
      run: onInspect,
      enabled: true,
      hint: "switch to the read-only DEXPI viewer",
    },
  ];
  const editCommands: CommandSpec[] = [
    {
      id: "pnid-undo",
      label: "Undo",
      menu: "edit",
      run: () => void undo(),
      enabled: (envelope?.history.undo ?? 0) > 0,
      shortcut: "Ctrl/Cmd+Z",
    },
    {
      id: "pnid-redo",
      label: "Redo",
      menu: "edit",
      run: () => void redo(),
      enabled: (envelope?.history.redo ?? 0) > 0,
      shortcut: "Ctrl/Cmd+Shift+Z",
    },
    {
      id: "pnid-delete",
      label: "Delete",
      menu: "edit",
      run: () => {
        if (selected !== null) {
          void send({ command: "delete", id: selected.id });
          setSelected(null);
        }
      },
      enabled: selected !== null,
      shortcut: "Del",
    },
    {
      id: "pnid-rotate",
      label: "Rotate 90°",
      menu: "edit",
      run: () => {
        if (selected?.kind === "item") {
          void send({ command: "rotate", item: selected.id });
        }
      },
      enabled: selected?.kind === "item",
      shortcut: "R",
    },
    {
      id: "pnid-mirror",
      label: "Mirror",
      menu: "edit",
      run: () => {
        if (selected?.kind === "item") {
          void send({ command: "mirror", item: selected.id });
        }
      },
      enabled: selected?.kind === "item",
      shortcut: "M",
    },
    {
      id: "pnid-duplicate",
      label: "Duplicate",
      menu: "edit",
      run: () => {
        if (selected?.kind === "item") {
          void send({ command: "duplicate", ids: [selected.id] });
        }
      },
      enabled: selected?.kind === "item",
      shortcut: "Ctrl/Cmd+D",
    },
    {
      id: "pnid-align-flow",
      label: "Straighten flow",
      menu: "edit",
      run: () => void send({ command: "align_flow" }),
      enabled: envelope !== null && envelope.counts.pipes > 0,
      hint: "turn every pipe drawn against the flow it makes plain",
    },
  ];
  const helpCommands: CommandSpec[] = [
    {
      id: "pnid-manual",
      label: "User manual",
      menu: "help",
      run: () => window.open(manualHome(), "_blank", "noopener"),
      enabled: true,
    },
  ];
  const menus: MenuSpec[] = standardMenus([
    ...caseMenuCommands(caseCommands, {
      active: "drawing",
      onChoose: onInterface,
    }),
    ...editCommands,
    ...helpCommands,
  ]);

  return (
    <div className="app pnid-workspace" hidden={hidden}>
      <header className="pnid-header">
        <MenuBar menus={menus} />
        {catalogue === null ? (
          <span className="pnid-placing">Loading symbols…</span>
        ) : (
          <PnidSymbolSelect catalogue={catalogue} pending={pending} onPick={setPending} />
        )}
        {pendingLabel === null ? null : (
          <span className="pnid-placing" role="status" aria-live="polite">
            Placing {pendingLabel} — click the sheet, Esc cancels
          </span>
        )}
        <span className="pnid-header-spacer" />
        <span className="pnid-mode">P&ID editor</span>
        <button
          type="button"
          className="pnid-panel-toggle"
          aria-expanded={!sideCollapsed}
          aria-controls="pnid-side"
          title="show or hide the properties and checks panel"
          onClick={() => setSideCollapsed((current) => !current)}
        >
          Inspector
          {issues.length === 0 ? null : <span className="pnid-badge">{issues.length}</span>}
        </button>
        <button type="button" className="pnid-inspect" onClick={onInspect}>
          Inspect DEXPI
        </button>
        <input
          ref={opening}
          type="file"
          accept=".toml,text/plain"
          hidden
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file !== undefined) {
              void file.text().then(openText);
            }
            event.target.value = "";
          }}
        />
        <input
          ref={importing}
          type="file"
          accept=".xml,application/xml,text/xml"
          hidden
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file !== undefined) {
              void file.text().then(importProteus);
            }
            event.target.value = "";
          }}
        />
      </header>
      {fault === null ? null : (
        <p className="pnid-fault" role="alert">
          {fault}
        </p>
      )}
      {projected ? (
        <p className="pnid-snapshot" role="status">
          Projected design snapshot — edits here do not write back to the design model.
        </p>
      ) : null}
      <div className={`pnid-body${sideCollapsed ? " side-collapsed" : ""}`}>
        {envelope === null ? (
          <p className="pnid-hint">The P&ID editor needs the browser module.</p>
        ) : (
          <PnidCanvas
            drawing={envelope.drawing}
            selected={selected}
            pending={pending}
            onSelect={setSelected}
            onPlace={place}
            onMove={(id, x, y) => void send({ command: "move", item: id, x, y })}
            onConnect={(from, to) =>
              void send({
                command: "connect",
                from_item: from.item,
                from_port: from.port,
                to_item: to.item,
                to_port: to.port,
              })
            }
          />
        )}
        <div className="pnid-side" id="pnid-side" hidden={sideCollapsed}>
          <PnidProperties
            item={chosen}
            bubble={chosenBubble}
            note={chosenNote}
            trip={chosenTrip}
            onChangeTag={(item, tag) =>
              void send({ command: "update_item", item, tag })
            }
            onChangeBubbleTag={(bubble, tag) =>
              void send({ command: "update_bubble", bubble, set: { tag } })
            }
            onChangeNoteText={(note, text) =>
              void send({ command: "update_note", note, set: { text } })
            }
            onChangeTripText={(trip, text) =>
              void send({ command: "update_trip", trip, text })
            }
          />
          <PnidIssues issues={issues} />
        </div>
      </div>
      <footer className="pnid-status">
        {envelope === null
          ? "no sheet"
          : `${envelope.counts.items} items · ${envelope.counts.pipes} pipes · ${envelope.counts.open_ports} open nozzles · ${envelope.history.undo} undo`}
      </footer>
    </div>
  );
}
