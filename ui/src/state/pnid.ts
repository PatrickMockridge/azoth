/**
 * The P&ID canvas's arithmetic: the 2.5 mm grid, the screen boundary and hit
 * tests, all against the geometry the Rust projection supplied.
 *
 * **The drawn geometry is the hit geometry.** An item's click target and a
 * pipe's route come from the envelope, so a canvas that picks with a second
 * calculation would drift from the picture the moment one of them changed.
 * The SVG is drawn in sheet units with Y flipped; both conversions live here.
 */

import type { PnidDrawing, PnidItem, PnidPoint, PnidPort } from "../wire/types";

/** The symbols' grid, from `server.py::GRID`. */
export const PNID_GRID = 2.5;

/** Round a sheet coordinate to the grid, ties to even like Python's `round`. */
export function snap(value: number): number {
  const steps = value / PNID_GRID;
  const lower = Math.floor(steps);
  const fraction = steps - lower;
  const even = lower % 2 === 0 ? lower : lower + 1;
  const chosen = fraction === 0.5 ? even : Math.round(steps);
  return chosen * PNID_GRID;
}

/** A pointer position as sheet coordinates (millimetres, Y up). */
export function sheetPoint(
  svg: SVGSVGElement,
  clientX: number,
  clientY: number,
  sheetHeight: number,
): PnidPoint | null {
  const matrix = svg.getScreenCTM();
  if (matrix === null) {
    return null;
  }
  const point = svg.createSVGPoint();
  point.x = clientX;
  point.y = clientY;
  const local = point.matrixTransform(matrix.inverse());
  return { x: local.x, y: sheetHeight - local.y };
}

/** The topmost item whose click target contains a point. */
export function pickItem(drawing: PnidDrawing, point: PnidPoint): PnidItem | null {
  for (let index = drawing.items.length - 1; index >= 0; index -= 1) {
    const item = drawing.items[index];
    if (item === undefined) {
      continue;
    }
    if (
      point.x >= item.hit.min_x &&
      point.x <= item.hit.max_x &&
      point.y >= item.hit.min_y &&
      point.y <= item.hit.max_y
    ) {
      return item;
    }
  }
  return null;
}

/** The nearest port within `tolerance` millimetres, ports first so a wire can start. */
export function pickPort(
  drawing: PnidDrawing,
  point: PnidPoint,
  tolerance = 4,
): { item: PnidItem; port: PnidPort } | null {
  let best: { item: PnidItem; port: PnidPort; distance: number } | null = null;
  for (const item of drawing.items) {
    for (const port of item.ports) {
      const distance = Math.hypot(port.x - point.x, port.y - point.y);
      if (distance <= tolerance && (best === null || distance < best.distance)) {
        best = { item, port, distance };
      }
    }
  }
  return best === null ? null : { item: best.item, port: best.port };
}

/** The nearest pipe whose drawn route passes within `tolerance`. */
export function pickPipe(
  drawing: PnidDrawing,
  point: PnidPoint,
  tolerance = 2.5,
): string | null {
  let best: { id: string; distance: number } | null = null;
  for (const pipe of drawing.pipes) {
    for (let index = 1; index < pipe.route.length; index += 1) {
      const a = pipe.route[index - 1];
      const b = pipe.route[index];
      if (a === undefined || b === undefined) {
        continue;
      }
      const distance = distanceToSegment(point, a, b);
      if (distance <= tolerance && (best === null || distance < best.distance)) {
        best = { id: pipe.id, distance };
      }
    }
  }
  return best?.id ?? null;
}

export function distanceToSegment(point: PnidPoint, a: PnidPoint, b: PnidPoint): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const length = dx * dx + dy * dy;
  if (length === 0) {
    return Math.hypot(point.x - a.x, point.y - a.y);
  }
  const t = Math.max(0, Math.min(1, ((point.x - a.x) * dx + (point.y - a.y) * dy) / length));
  return Math.hypot(a.x + t * dx - point.x, a.y + t * dy - point.y);
}

/** An SVG y for a sheet y: the canvas draws Y down, the document Y up. */
export function flipY(height: number, y: number): number {
  return height - y;
}
