/**
 * The P&ID fixtures, through the same parsers the window runs.
 *
 * `gen_ui_fixtures.py` writes these through `azoth pnid`; this reads them as
 * the wire types, so a renamed field fails here rather than in a widget.
 */

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { parsePnidCatalogue, parsePnidEnvelope } from "../src/wire/decode";
import catalogueJson from "./fixtures/pnid-catalogue.json";
import envelopeJson from "./fixtures/pnid-envelope.json";

const fixture = (name: string) =>
  readFileSync(fileURLToPath(new URL(`./fixtures/${name}`, import.meta.url)), "utf8");

describe("the P&ID fixtures", () => {
  it("carry the palette the CLI prints", () => {
    const catalogue = parsePnidCatalogue(JSON.stringify(catalogueJson));
    expect(catalogue.symbols).toHaveLength(143);
    expect(catalogue.symbols.some((symbol) => symbol.key === "CentrifugalPump")).toBe(true);
    expect(catalogue.symbols.find((symbol) => symbol.key === "CentrifugalPump")?.tag_letter).toBe(
      "P",
    );
  });

  it("carry an envelope with the placed pump", () => {
    const envelope = parsePnidEnvelope(JSON.stringify(envelopeJson));
    expect(envelope.counts.items).toBe(1);
    expect(envelope.drawing.items[0]?.tag).toBe("P-101");
    expect(envelope.drawing.frame.length).toBeGreaterThan(0);
  });

  it("carry a DEXPI export and a DXF export", () => {
    expect(fixture("pnid-dexpi.xml")).toContain("Core/EngineeringModel");
    expect(fixture("pnid-dxf.dxf")).toContain("AC1015");
  });
});
