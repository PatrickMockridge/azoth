/**
 * The editable P&ID sheet: a plain SVG, no graph library.
 *
 * **The Rust projection is the geometry.** Items arrive as absolute placed
 * primitives with a transformed click rectangle and absolute nozzles; pipes
 * arrive with their routed centre line. The canvas draws those and hit-tests
 * the same rectangles and points, so there is no second copy of a symbol or a
 * route. Pan and zoom change the `viewBox`; the sheet's own frame is
 * millimetres, Y up, and every primitive is flipped once here.
 */

import { useRef, useState } from "react";

import { sheetPoint, snap } from "../../state/pnid";
import type { PnidDrawing, PnidPoint, PnidPrimitive } from "../../wire/types";

export interface PnidSelection {
  kind: "item" | "pipe";
  id: string;
}

interface Wire {
  item: string;
  port: string;
}

interface Drag {
  id: string;
  start: PnidPoint;
  origin: PnidPoint;
  dx: number;
  dy: number;
}

interface View {
  w: number;
  h: number;
}

export function PnidCanvas({
  drawing,
  selected,
  pending,
  onSelect,
  onPlace,
  onMove,
  onConnect,
}: {
  drawing: PnidDrawing;
  selected: PnidSelection | null;
  pending: string | null;
  onSelect: (selection: PnidSelection | null) => void;
  onPlace: (key: string, x: number, y: number) => void;
  onMove: (id: string, x: number, y: number) => void;
  onConnect: (from: Wire, to: Wire) => void;
}) {
  const svg = useRef<SVGSVGElement | null>(null);
  const [view, setView] = useState<View>({ w: drawing.width, h: drawing.height });
  const [drag, setDrag] = useState<Drag | null>(null);
  const [wire, setWire] = useState<Wire | null>(null);

  const pointOf = (event: { clientX: number; clientY: number }): PnidPoint | null => {
    const element = svg.current;
    if (element === null) {
      return null;
    }
    return sheetPoint(element, event.clientX, event.clientY, drawing.height);
  };

  const finishDrag = () => {
    if (drag !== null) {
      onMove(drag.id, snap(drag.origin.x + drag.dx), snap(drag.origin.y + drag.dy));
      setDrag(null);
    }
  };

  return (
    <div className={`pnid-canvas${pending === null ? "" : " placing"}`}>
      <div className="pnid-zoom">
        <button
          type="button"
          onClick={() => setView({ w: drawing.width, h: drawing.height })}
        >
          Fit
        </button>
        <button
          type="button"
          onClick={() =>
            setView((current) => ({
              ...current,
              w: current.w * 1.1,
              h: current.h * 1.1,
            }))
          }
        >
          +
        </button>
        <button
          type="button"
          onClick={() =>
            setView((current) => ({
              ...current,
              w: current.w * 0.9,
              h: current.h * 0.9,
            }))
          }
        >
          −
        </button>
      </div>
      <svg
        ref={svg}
        className="pnid-svg"
        viewBox={`0 0 ${view.w} ${view.h}`}
        role="img"
        aria-label={drawing.id}
        onWheel={(event) => {
          event.preventDefault();
          const scale = event.deltaY < 0 ? 0.9 : 1.1;
          setView((current) => ({
            ...current,
            w: current.w * scale,
            h: current.h * scale,
          }));
        }}
        onPointerMove={(event) => {
          const point = pointOf(event);
          if (point === null) {
            return;
          }
          if (drag !== null) {
            setDrag({
              ...drag,
              dx: point.x - drag.start.x,
              dy: point.y - drag.start.y,
            });
          }
        }}
        onPointerUp={finishDrag}
        onPointerLeave={finishDrag}
        onClick={(event) => {
          if (event.target !== event.currentTarget) {
            return;
          }
          onSelect(null);
        }}
      >
        <rect
          className="pnid-paper"
          x={0}
          y={0}
          width={drawing.width}
          height={drawing.height}
          onPointerDown={(event) => {
            const point = pointOf(event);
            if (point === null) {
              return;
            }
            if (pending !== null) {
              onPlace(pending, snap(point.x), snap(point.y));
              return;
            }
            onSelect(null);
          }}
        />
        {drawing.pipes.map((pipe) => (
          <polyline
            key={pipe.id}
            className={`pnid-pipe${selected?.kind === "pipe" && selected.id === pipe.id ? " selected" : ""}`}
            points={pipe.route
              .map((point) => `${point.x},${drawing.height - point.y}`)
              .join(" ")}
            onPointerDown={(event) => {
              event.stopPropagation();
              onSelect({ kind: "pipe", id: pipe.id });
            }}
          />
        ))}
        {drawing.items.map((item) => {
          const offset = drag?.id === item.id ? drag : null;
          return (
            <g
              key={item.id}
              className={`pnid-item${selected?.kind === "item" && selected.id === item.id ? " selected" : ""}`}
              transform={
                offset === null
                  ? undefined
                  : `translate(${offset.dx} ${-offset.dy})`
              }
              onPointerDown={(event) => {
                event.stopPropagation();
                const point = pointOf(event);
                if (point === null) {
                  return;
                }
                onSelect({ kind: "item", id: item.id });
                setDrag({
                  id: item.id,
                  start: point,
                  origin: { x: item.x, y: item.y },
                  dx: 0,
                  dy: 0,
                });
              }}
            >
              {item.primitives.map((primitive, index) => (
                <Primitive key={index} primitive={primitive} height={drawing.height} />
              ))}
              {item.ports.map((port) => (
                <circle
                  key={port.name}
                  className={`pnid-port${wire?.item === item.id && wire.port === port.name ? " wired" : ""}`}
                  cx={port.x}
                  cy={drawing.height - port.y}
                  r={1.6}
                  onPointerDown={(event) => {
                    event.stopPropagation();
                    if (wire === null) {
                      setWire({ item: item.id, port: port.name });
                      return;
                    }
                    if (wire.item !== item.id || wire.port !== port.name) {
                      onConnect(wire, { item: item.id, port: port.name });
                    }
                    setWire(null);
                  }}
                />
              ))}
              {selected?.kind === "item" && selected.id === item.id ? (
                <rect
                  className="pnid-outline"
                  x={item.hit.min_x}
                  y={drawing.height - item.hit.max_y}
                  width={item.hit.max_x - item.hit.min_x}
                  height={item.hit.max_y - item.hit.min_y}
                  fill="none"
                />
              ) : null}
            </g>
          );
        })}
      </svg>
    </div>
  );
}

function Primitive({ primitive, height }: { primitive: PnidPrimitive; height: number }) {
  const stroke = { fill: "none", stroke: "#111", strokeLinecap: "round" as const };
  switch (primitive.kind) {
    case "polyline":
      return (
        <polyline
          points={primitive.points
            .map((point) => `${point.x},${height - point.y}`)
            .join(" ")}
          {...stroke}
          strokeWidth={primitive.width}
          fill={fillColor(primitive.fill)}
        />
      );
    case "circle":
      return (
        <circle
          cx={primitive.center.x}
          cy={height - primitive.center.y}
          r={primitive.radius}
          {...stroke}
          strokeWidth={primitive.width}
          fill={fillColor(primitive.fill)}
        />
      );
    case "arc": {
      const start = onCircle(primitive, primitive.start, height);
      const end = onCircle(primitive, primitive.end, height);
      const span = Math.abs(primitive.end - primitive.start) % 360;
      return (
        <path
          d={`M ${start.x} ${start.y} A ${primitive.radius} ${primitive.radius} 0 ${span > 180 ? 1 : 0} 1 ${end.x} ${end.y}`}
          {...stroke}
          strokeWidth={primitive.width}
        />
      );
    }
    case "text":
      return (
        <text
          x={primitive.at.x}
          y={height - primitive.at.y}
          fontSize={primitive.height}
          textAnchor="middle"
          dominantBaseline="middle"
          fill="#111"
          transform={
            primitive.rotation === 0
              ? undefined
              : `rotate(${-primitive.rotation} ${primitive.at.x} ${height - primitive.at.y})`
          }
        >
          {primitive.text}
        </text>
      );
  }
}

function fillColor(fill: "white" | "stroke" | null): string {
  if (fill === "white") {
    return "#ffffff";
  }
  return fill === "stroke" ? "#111" : "none";
}

function onCircle(
  arc: { center: PnidPoint; radius: number },
  degrees: number,
  height: number,
): PnidPoint {
  const radians = (degrees * Math.PI) / 180;
  return {
    x: arc.center.x + arc.radius * Math.cos(radians),
    y: height - (arc.center.y + arc.radius * Math.sin(radians)),
  };
}
