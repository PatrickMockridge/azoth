/**
 * The P&ID window's box, read as CSS text.
 *
 * jsdom applies no stylesheet, so the layout the shells give this window is
 * checked where it is written: the workspace must be a full-height column after
 * the layout files, the sheet must take the remaining height, and hiding must
 * still defeat the column's display rule.
 */

import { describe, expect, it } from "vitest";

import { FILES, block, blocks, read } from "./css";

const bodyOf = (file: string, selector: string): string | undefined =>
  blocks(read(file)).find((entry) =>
    entry.selector
      .split(",")
      .map((part) => part.trim())
      .includes(selector),
  )?.body;

describe("the P&ID workspace's box", () => {
  it("imports pnid.css after every layout so its display wins the tie", () => {
    const at = (name: string) => FILES.indexOf(name);
    expect(at("pnid.css")).toBeGreaterThan(at("layouts/mac.css"));
    expect(at("pnid.css")).toBeGreaterThan(at("layouts/xp.css"));
    expect(at("pnid.css")).toBeGreaterThan(at("layouts/cyberpunk.css"));
  });

  it("is a full-height column that hiding still defeats", () => {
    expect(block(read("pnid.css"), ".app.pnid-workspace")).toMatch(/display:\s*flex/);
    expect(block(read("pnid.css"), ".app.pnid-workspace[hidden]")).toMatch(/display:\s*none/);
    expect(block(read("pnid.css"), ".pnid-workspace")).toMatch(/height:\s*100%/);
    expect(block(read("pnid.css"), ".pnid-body")).toMatch(/min-height:\s*0/);
    expect(block(read("pnid.css"), ".pnid-body")).toMatch(
      /grid-template-columns:\s*minmax\(0,\s*1fr\)\s+250px/,
    );
  });

  it("drops the side track when the panel is collapsed", () => {
    expect(bodyOf("pnid.css", ".pnid-body.side-collapsed")).toMatch(
      /grid-template-columns:\s*minmax\(0,\s*1fr\)/,
    );
  });

  it("gives the DEXPI workspace four rows for four children", () => {
    expect(block(read("dexpi.css"), ".app.dexpi-workspace")).toMatch(
      /grid-template-rows:\s*auto auto 1fr auto/,
    );
  });

  it("still prints only the sheet", () => {
    const print = block(read("pnid.css"), "@media print");
    expect(print).toMatch(/\.pnid-canvas/);
    expect(print).toMatch(/visibility:\s*visible/);
  });
});
