// @vitest-environment jsdom
/**
 * The P&ID window against a fake door: the blank sheet opens, the header's
 * grouped selector is the catalogue, and the status line reads the envelope's
 * counts.
 */

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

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
    {
      key: "Agitator",
      dexpi_class: "Agitator",
      kind: "equipment",
      label: "搅拌器",
      label_en: "Agitator",
      role: "agitation",
      width: 15,
      height: 15,
      tag_letter: "A",
      placeable: true,
    },
    {
      key: "SparePump",
      dexpi_class: "CentrifugalPump",
      kind: "equipment",
      label: "备用泵",
      label_en: "Spare Pump",
      role: "energy",
      width: 15,
      height: 15,
      tag_letter: "P",
      placeable: false,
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

function projectedDoor(openedEnvelope: PnidEnvelope) {
  const session: PnidSession = {
    apply: vi.fn(async () => openedEnvelope),
    undo: vi.fn(async () => openedEnvelope),
    redo: vi.fn(async () => openedEnvelope),
    exportDexpi: vi.fn(async () => ({
      xml: "<Model/>",
      written: 1,
      dropped: [],
      stand_ins: [],
    })),
    exportDxf: vi.fn(async () => ({ dxf: "0\nEOF\n", entities: 0, blocks: 0 })),
  };
  return {
    kind: "openable" as const,
    blank: vi.fn(async () => ({ session, envelope })),
    open: vi.fn(async () => ({ session, envelope: openedEnvelope })),
    importProteus: vi.fn(async () => ({ session, envelope })),
    catalogue: vi.fn(async () => catalogue),
  };
}

afterEach(cleanup);

describe("the P&ID window", () => {
  it("opens a blank sheet and arms a symbol from the grouped selector", async () => {
    const door = fakeDoor();
    const { container } = render(
      <PnidWorkspace
        door={door}
        hidden={false}
        onInspect={() => {}}
        onInterface={() => {}}
      />,
    );
    expect(await screen.findByText(/0 items · 0 pipes/)).toBeTruthy();

    const select = (await screen.findByRole("combobox", {
      name: "Place symbol",
    })) as HTMLSelectElement;

    const groups = container.querySelectorAll("optgroup");
    expect(groups).toHaveLength(1);
    expect(groups[0]?.getAttribute("label")).toBe("设备");

    // Sorted by the Latin name; the non-placeable entry is not offered.
    const options = [...container.querySelectorAll("option")].slice(1);
    expect(options.map((option) => option.textContent)).toEqual([
      "Agitator",
      "Centrifugal Pump",
    ]);
    expect(container.querySelector('option[value="SparePump"]')).toBeNull();

    fireEvent.change(select, { target: { value: "CentrifugalPump" } });
    expect(select.value).toBe("CentrifugalPump");
    expect(screen.getByRole("status").textContent).toMatch(/Placing Centrifugal Pump/);

    fireEvent.change(select, { target: { value: "Agitator" } });
    expect(select.value).toBe("Agitator");
    expect(screen.getByRole("status").textContent).toMatch(/Placing Agitator/);

    fireEvent.keyDown(window, { key: "Escape" });
    expect(select.value).toBe("");
    expect(screen.queryByRole("status")).toBeNull();

    expect(door.blank).toHaveBeenCalledTimes(1);
    expect(door.catalogue).toHaveBeenCalledTimes(1);
  });

  it("collapses and restores the properties and checks panel", async () => {
    const { container } = render(
      <PnidWorkspace
        door={fakeDoor()}
        hidden={false}
        onInspect={() => {}}
        onInterface={() => {}}
      />,
    );
    await screen.findByText(/0 items · 0 pipes/);

    const toggle = screen.getByRole("button", { name: "Inspector" });
    const side = container.querySelector<HTMLElement>("#pnid-side");
    const body = container.querySelector<HTMLElement>(".pnid-body");

    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(side?.hidden).toBe(false);

    fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(side?.hidden).toBe(true);
    expect(body?.className).toContain("side-collapsed");

    fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(side?.hidden).toBe(false);
  });

  it("opens a projected design sheet as a one-way snapshot", async () => {
    const projectedDoc =
      'schema_version = 1\nid = "P&ID-101"\n[doc_attrs]\n"azoth.design.project" = "Example plant"\n';
    const opened: PnidEnvelope = {
      ...envelope,
      document: projectedDoc,
      counts: { items: 1, pipes: 0, open_ports: 0 },
    };
    const door = projectedDoor(opened);
    const { container } = render(
      <PnidWorkspace
        door={door}
        hidden={false}
        onInspect={() => {}}
        onInterface={() => {}}
      />,
    );
    expect(await screen.findByText(/0 items · 0 pipes/)).toBeTruthy();

    const input = container.querySelector<HTMLInputElement>('input[type="file"]');
    expect(input).not.toBeNull();
    const file = { text: async () => projectedDoc };
    fireEvent.change(input!, { target: { files: [file] } });

    await waitFor(() => {
      expect(door.open).toHaveBeenCalledWith(projectedDoc);
    });
    expect(await screen.findByText(/1 items · 0 pipes/)).toBeTruthy();
    const note = await screen.findByText(/Projected design snapshot/);
    expect(note.textContent).toMatch(/do not write back to the design model/);
    expect(screen.queryByText(/Placing/)).toBeNull();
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
