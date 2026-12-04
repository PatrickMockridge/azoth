/**
 * The P&ID envelope and catalogue, decoded from the wasm module's strings.
 *
 * The shapes are the Rust structs'; this is the boundary a renamed field
 * fails at rather than a widget three files away.
 */

import { describe, expect, it } from "vitest";

import {
  parsePnidCatalogue,
  parsePnidDexpiExport,
  parsePnidEnvelope,
  WireError,
} from "../src/wire/decode";

const envelope = {
  ok: true,
  document: 'schema_version = 1\nid = "PID-101"\nwidth = 420.0\nheight = 297.0\n',
  drawing: {
    id: "PID-101",
    width: 420,
    height: 297,
    title_block: {},
    frame: [],
    items: [
      {
        id: "CentrifugalPump-1",
        dexpi_class: "CentrifugalPump",
        kind: "equipment",
        tag: "P-101",
        attrs: { Ident: "P-101" },
        x: 100,
        y: 150,
        rotation: 0,
        mirrored: false,
        bbox: { min_x: 92.5, min_y: 142.5, max_x: 107.5, max_y: 157.5 },
        hit: { min_x: 92.5, min_y: 142.5, max_x: 107.5, max_y: 157.5 },
        off_page: null,
        ports: [
          {
            name: "discharge",
            side: "east",
            x: 107.5,
            y: 150,
            angle: 0,
            nozzle_id: "Nozzle-2",
            nozzle_class: null,
            sub_tag: null,
          },
        ],
        primitives: [
          {
            kind: "circle",
            center: { x: 100, y: 150 },
            radius: 7.5,
            width: 0.3,
            fill: null,
          },
          {
            kind: "text",
            at: { x: 100, y: 150 },
            text: "M",
            height: 7,
            rotation: 0,
            anchor: "middle",
            bold: false,
          },
        ],
      },
    ],
    pipes: [
      {
        id: "PipingNetworkSystem-1",
        from_item: "CentrifugalPump-1",
        from_port: "discharge",
        to_item: "Tank-1",
        to_port: "in",
        line_number: "L-101",
        fluid_code: "P",
        route: [
          { x: 107.5, y: 150 },
          { x: 230, y: 150 },
        ],
        jumps: [],
        primitives: [
          {
            kind: "polyline",
            points: [
              { x: 107.5, y: 150 },
              { x: 230, y: 150 },
            ],
            width: 0.5,
            fill: null,
          },
        ],
        pinned: false,
      },
    ],
    labels: [
      {
        at: { x: 100, y: 160 },
        text: "P-101",
        size: 3.4,
        anchor: "middle",
        owner: "CentrifugalPump-1",
        kind: "item",
      },
    ],
    marks: [],
    bubbles: [],
    valve_bubbles: [],
    signals: [],
    trips: [],
    notes: [],
  },
  issues: [
    { kind: "open_port", item: "CentrifugalPump-1", port: "drain", detail: "open" },
  ],
  history: { undo: 2, redo: 1 },
  counts: { items: 1, pipes: 1, open_ports: 1 },
  outcome: { placed: "CentrifugalPump-1", tag: "P-101" },
};

describe("the P&ID envelope", () => {
  it("decodes every addressed shape", () => {
    const parsed = parsePnidEnvelope(JSON.stringify(envelope));
    expect(parsed.ok).toBe(true);
    expect(parsed.drawing.items[0]?.tag).toBe("P-101");
    expect(parsed.drawing.items[0]?.attrs.Ident).toBe("P-101");
    expect(parsed.drawing.items[0]?.ports[0]?.nozzle_id).toBe("Nozzle-2");
    expect(parsed.drawing.items[0]?.primitives[1]?.kind).toBe("text");
    expect(parsed.drawing.pipes[0]?.route).toHaveLength(2);
    expect(parsed.issues[0]?.kind).toBe("open_port");
    expect(parsed.counts.pipes).toBe(1);
    expect(parsed.outcome?.placed).toBe("CentrifugalPump-1");
  });

  it("names the path when a field is the wrong shape", () => {
    const broken = structuredClone(envelope);
    (broken.drawing.items[0] as { x: unknown }).x = "100";
    expect(() => parsePnidEnvelope(JSON.stringify(broken))).toThrow(WireError);
    expect(() => parsePnidEnvelope(JSON.stringify(broken))).toThrow(/drawing\.items\[0\]\.x/);
  });
});

describe("the P&ID catalogue", () => {
  it("decodes the six-section palette payload", () => {
    const catalogue = parsePnidCatalogue(
      JSON.stringify({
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
      }),
    );
    expect(catalogue.sections[0]?.key).toBe("equipment");
    expect(catalogue.groups[0]?.group).toBe("Pump");
    expect(catalogue.symbols[0]?.placeable).toBe(true);
    expect(catalogue.symbols[0]?.tag_letter).toBe("P");
  });
});

describe("the DEXPI export report", () => {
  it("carries the XML and what was dropped", () => {
    const report = parsePnidDexpiExport(
      JSON.stringify({
        xml: "<Model/>",
        written: 75,
        dropped: ["CentrifugalPump-1:Service"],
        stand_ins: [],
      }),
    );
    expect(report.written).toBe(75);
    expect(report.dropped).toEqual(["CentrifugalPump-1:Service"]);
    expect(report.xml).toBe("<Model/>");
  });
});
