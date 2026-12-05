// @vitest-environment jsdom
/**
 * The P&ID window against a fake door: the blank sheet opens, the palette is
 * the catalogue, and the status line reads the envelope's counts.
 */

import { render, screen, waitFor } from "@testing-library/react";
import { fireEvent } from "@testing-library/dom";
import { describe, expect, it, vi } from "vitest";

import { PnidWorkspace } from "../src/components/drawing/PnidWorkspace";
import type { PnidDoor, PnidSession } from "../src/wire/session";
import type { PnidCatalogue, PnidEnvelope } from "../src/wire/types";

const catalogue: PnidCatalogue = {
  sections: [{ key: "equipment", label: "设备" }],
  groups: [{ key: "CentrifugalPump", group: "Pump", label: "泵" }],
  symbols: [
    {
      key: "CentrifugalPump",
      dexpi_class: "CentrifugalPump",
      kind: "equipment",
      label: "离心泵",
      label_en: "Centrifugal Pump",
      role: "energy",
      width: 15,
      height: 15,
      tag_letter: "P",
      placeable: true,
    },
  ],
};

const envelope: PnidEnvelope = {
  ok: true,
  document: 'schema_version = 1\nid = "PID-101"\nwidth = 420.0\nheight = 297.0\n',
  drawing: {
    id: "PID-101",
    width: 420,
    height: 297,
    title_block: {},
    frame: [],
    items: [],
    pipes: [],
    labels: [],
    marks: [],
    bubbles: [],
    valve_bubbles: [],
    signals: [],
    trips: [],
    notes: [],
  },
  issues: [],
  history: { undo: 0, redo: 0 },
  counts: { items: 0, pipes: 0, open_ports: 0 },
};

function fakeDoor(): PnidDoor {
  const session: PnidSession = {
    apply: vi.fn(async () => envelope),
    undo: vi.fn(async () => envelope),
    redo: vi.fn(async () => envelope),
    exportDexpi: vi.fn(async () => ({
      xml: "<Model/>",
      written: 1,
      dropped: [],
      stand_ins: [],
    })),
    exportDxf: vi.fn(async () => ({ dxf: "0\nEOF\n", entities: 0, blocks: 0 })),
  };
  return {
    kind: "openable",
    blank: vi.fn(async () => ({ session, envelope })),
    open: vi.fn(async () => ({ session, envelope })),
    importProteus: vi.fn(async () => ({ session, envelope })),
    catalogue: vi.fn(async () => catalogue),
  };
}

describe("the P&ID window", () => {
  it("opens a blank sheet and draws the palette from the catalogue", async () => {
    const door = fakeDoor();
    render(
      <PnidWorkspace
        door={door}
        hidden={false}
        onInspect={() => {}}
        onInterface={() => {}}
      />,
    );
    expect(await screen.findByText(/0 items · 0 pipes/)).toBeTruthy();
    const symbol = await screen.findByRole("button", { name: /Centrifugal Pump/ });
    fireEvent.click(symbol);
    expect(symbol.className).toBe("pending");
    expect(door.blank).toHaveBeenCalledTimes(1);
    expect(door.catalogue).toHaveBeenCalledTimes(1);
  });

  it("says so when the door is the served one with no P&ID session", async () => {
    render(
      <PnidWorkspace
        door={null}
        hidden={false}
        onInspect={() => {}}
        onInterface={() => {}}
      />,
    );
    await waitFor(() => {
      expect(screen.getByText(/needs the browser module/)).toBeTruthy();
    });
  });
});
