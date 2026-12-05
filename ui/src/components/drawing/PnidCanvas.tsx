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
  kind: "item" | "pipe" | "bubble" | "note" | "trip";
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
  x: number;
  y: number;
  w: number;
  h: number;
}

interface Pan {
  clientX: number;
  clientY: number;
  view: View;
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
  const [view, setView] = useState<View>({
    x: 0,
    y: 0,
    w: drawing.width,
    h: drawing.height,
  });
  const [drag, setDrag] = useState<Drag | null>(null);
  const [pan, setPan] = useState<Pan | null>(null);
  const [wire, setWire] = useState<Wire | null>(null);

  const zoomAbout = (scale: number, clientX: number, clientY: number) => {
    const element = svg.current;
    if (element === null) {
      return;
    }
    const rect = element.getBoundingClientRect();
    const px = view.x + ((clientX - rect.left) / rect.width) * view.w;
    const py = view.y + ((clientY - rect.top) / rect.height) * view.h;
    setView({
      x: px - (px - view.x) * scale,
      y: py - (py - view.y) * scale,
      w: view.w * scale,
      h: view.h * scale,
    });
  };

  const zoom = (scale: number) => {
    setView((current) => ({
      x: current.x + (current.w * (1 - scale)) / 2,
      y: current.y + (current.h * (1 - scale)) / 2,
      w: current.w * scale,
      h: current.h * scale,
    }));
  };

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
          onClick={() =>
            setView({ x: 0, y: 0, w: drawing.width, h: drawing.height })
          }
        >
          Fit
        </button>
        <button type="button" onClick={() => zoom(1.1)}>
          +
        </button>
        <button type="button" onClick={() => zoom(0.9)}>
          −
        </button>
      </div>
      <svg
        ref={svg}
        className="pnid-svg"
        viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`}
        role="img"
        aria-label={drawing.id}
        onWheel={(event) => {
          event.preventDefault();
          zoomAbout(event.deltaY < 0 ? 0.9 : 1.1, event.clientX, event.clientY);
        }}
        onPointerDown={(event) => {
          if (event.button !== 1 && !event.shiftKey) {
            return;
          }
          event.preventDefault();
          setPan({ clientX: event.clientX, clientY: event.clientY, view });
        }}
        onPointerMove={(event) => {
          if (pan !== null) {
            const rect = svg.current?.getBoundingClientRect();
            if (rect === undefined) {
              return;
            }
            const dx = ((event.clientX - pan.clientX) / rect.width) * pan.view.w;
            const dy = ((event.clientY - pan.clientY) / rect.height) * pan.view.h;
            setView({ ...pan.view, x: pan.view.x - dx, y: pan.view.y - dy });
            return;
          }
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
        onPointerUp={() => {
          setPan(null);
          finishDrag();
        }}
        onPointerLeave={() => {
          setPan(null);
          finishDrag();
        }}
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
            if (event.shiftKey || event.button === 1) {
              return;
            }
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
        <g className="pnid-frame">
          {drawing.frame.map((primitive, index) => (
            <Primitive key={index} primitive={primitive} height={drawing.height} />
          ))}
        </g>
        {drawing.pipes.map((pipe) => (
          <g
            key={pipe.id}
            className={`pnid-pipe${selected?.kind === "pipe" && selected.id === pipe.id ? " selected" : ""}`}
            onPointerDown={(event) => {
              event.stopPropagation();
              onSelect({ kind: "pipe", id: pipe.id });
            }}
          >
            {pipe.primitives.map((primitive, index) => (
              <Primitive key={index} primitive={primitive} height={drawing.height} />
            ))}
          </g>
        ))}
        {drawing.signals.map((signal, index) => (
          <g className={`pnid-signal ${signal.kind}`} key={`${signal.bubble}-${index}`}>
            {signal.primitives.map((primitive, at) => (
              <Primitive key={at} primitive={primitive} height={drawing.height} />
            ))}
          </g>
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
        {drawing.bubbles.map((bubble) => (
          <g
            key={bubble.id}
            className={`pnid-bubble${selected?.kind === "bubble" && selected.id === bubble.id ? " selected" : ""}`}
            onPointerDown={(event) => {
              event.stopPropagation();
              onSelect({ kind: "bubble", id: bubble.id });
            }}
          >
            {bubble.primitives.map((primitive, index) => (
              <Primitive key={index} primitive={primitive} height={drawing.height} />
            ))}
          </g>
        ))}
        {drawing.valve_bubbles.map((bubble) => (
          <g
            key={bubble.valve}
            className="pnid-bubble valve"
            onPointerDown={(event) => {
              event.stopPropagation();
              onSelect({ kind: "item", id: bubble.valve });
            }}
          >
            {bubble.primitives.map((primitive, index) => (
              <Primitive key={index} primitive={primitive} height={drawing.height} />
            ))}
          </g>
        ))}
        {drawing.trips.map((trip) => (
          <g
            key={trip.id}
            className={`pnid-trip${selected?.kind === "trip" && selected.id === trip.id ? " selected" : ""}`}
            onPointerDown={(event) => {
              event.stopPropagation();
              onSelect({ kind: "trip", id: trip.id });
            }}
          >
            {trip.primitives.map((primitive, index) => (
              <Primitive key={index} primitive={primitive} height={drawing.height} />
            ))}
          </g>
        ))}
        {drawing.notes.map((note) => (
          <g
            key={note.id}
            className={`pnid-note${selected?.kind === "note" && selected.id === note.id ? " selected" : ""}`}
            onPointerDown={(event) => {
              event.stopPropagation();
              onSelect({ kind: "note", id: note.id });
            }}
          >
            <rect
              x={note.bounds.min_x}
              y={drawing.height - note.bounds.max_y}
              width={note.bounds.max_x - note.bounds.min_x}
              height={note.bounds.max_y - note.bounds.min_y}
              fill="transparent"
            />
            {note.primitives.map((primitive, index) => (
              <Primitive key={index} primitive={primitive} height={drawing.height} />
            ))}
          </g>
        ))}
        {drawing.marks.map((mark, index) => (
          <g className={`pnid-mark ${mark.kind}`} key={`${mark.symbol}-${index}`}>
            {mark.primitives.map((primitive, at) => (
              <Primitive key={at} primitive={primitive} height={drawing.height} />
            ))}
          </g>
        ))}
        {drawing.labels.map((label, index) => (
          <text
            key={`${label.kind}-${label.owner}-${index}`}
            className={`pnid-label ${label.kind}`}
            x={label.at.x}
            y={drawing.height - label.at.y}
            fontSize={label.size}
            textAnchor={label.anchor === "start" ? "start" : label.anchor === "end" ? "end" : "middle"}
          >
            {label.text}
          </text>
        ))}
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
          textAnchor={primitive.anchor}
          dominantBaseline="middle"
          fontWeight={primitive.bold ? 600 : "normal"}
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
