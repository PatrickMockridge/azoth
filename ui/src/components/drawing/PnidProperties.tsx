/**
 * The selected item's card: tag, class and the attributes the symbol's
 * datasheet declares. The tag is the one edit here; a duplicate is refused by
 * the library and the sentence comes back as an exception.
 */

import { useEffect, useState } from "react";

import type { PnidBubble, PnidItem, PnidNote, PnidTrip } from "../../wire/types";

export function PnidProperties({
  item,
  bubble = null,
  note = null,
  trip = null,
  onChangeTag,
  onChangeBubbleTag,
  onChangeNoteText,
  onChangeTripText,
}: {
  item: PnidItem | null;
  bubble?: PnidBubble | null;
  note?: PnidNote | null;
  trip?: PnidTrip | null;
  onChangeTag: (item: string, tag: string) => void;
  onChangeBubbleTag?: (bubble: string, tag: string) => void;
  onChangeNoteText?: (note: string, text: string) => void;
  onChangeTripText?: (trip: string, text: string) => void;
}) {
  const [tag, setTag] = useState(item?.tag ?? "");
  useEffect(() => {
    setTag(item?.tag ?? "");
  }, [item?.id, item?.tag]);

  if (item === null) {
    if (bubble !== null) {
      return (
        <InstrumentCard
          title={bubble.tag}
          fields={[
            ["Class", bubble.kind === "interlock" ? "ProcessSafetyFunction" : "ProcessInstrumentationFunction"],
            ["Letters", `${bubble.first}${bubble.succ}`],
            ["Location", bubble.location],
            ["Measures", `${bubble.attached_to ?? "—"}${bubble.attached_port ? ` / ${bubble.attached_port}` : ""}`],
            ["Drives", bubble.signal_to ?? "—"],
            ["Voting", bubble.voting ?? "—"],
            ["SIL", bubble.sil ?? "—"],
          ]}
          value={bubble.tag}
          onCommit={(tag) => onChangeBubbleTag?.(bubble.id, tag)}
        />
      );
    }
    if (note !== null) {
      return (
        <TextCard
          title={note.number ? `Note ${note.number}` : "Note"}
          value={note.text}
          onCommit={(text) => onChangeNoteText?.(note.id, text)}
        />
      );
    }
    if (trip !== null) {
      return (
        <TextCard
          title="Electrical action"
          value={trip.text}
          onCommit={(text) => onChangeTripText?.(trip.id, text)}
        />
      );
    }
    return (
      <aside className="pnid-properties" aria-label="Selection">
        <p className="pnid-hint">Select a symbol to see its tag and nozzles.</p>
      </aside>
    );
  }
  const commit = () => {
    const next = tag.trim();
    if (next !== (item.tag ?? "")) {
      onChangeTag(item.id, next);
    }
  };
  return (
    <aside className="pnid-properties" aria-label="Selection">
      <h3>{item.tag ?? item.id}</h3>
      <dl>
        <dt>Class</dt>
        <dd>{item.dexpi_class}</dd>
        <dt>Kind</dt>
        <dd>{item.kind}</dd>
      </dl>
      <label>
        Tag
        <input
          value={tag}
          onChange={(event) => setTag(event.target.value)}
          onBlur={commit}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              commit();
              event.currentTarget.blur();
            }
          }}
        />
      </label>
      <h4>Nozzles</h4>
      <ul>
        {item.ports.map((port) => (
          <li key={port.name}>
            {port.name} · {port.side}
          </li>
        ))}
      </ul>
      <h4>Attributes</h4>
      <dl>
        {Object.entries(item.attrs)
          .filter(([, value]) => value !== "")
          .slice(0, 12)
          .map(([key, value]) => (
            <div key={key}>
              <dt>{key}</dt>
              <dd>{value}</dd>
            </div>
          ))}
      </dl>
    </aside>
  );
}

function InstrumentCard({
  title,
  fields,
  value,
  onCommit,
}: {
  title: string;
  fields: [string, string][];
  value: string;
  onCommit: (tag: string) => void;
}) {
  const [tag, setTag] = useState(value);
  useEffect(() => {
    setTag(value);
  }, [title, value]);
  const commit = () => {
    const next = tag.trim();
    if (next !== value) {
      onCommit(next);
    }
  };
  return (
    <aside className="pnid-properties" aria-label="Selection">
      <h3>{title}</h3>
      <dl>
        {fields.map(([key, value]) => (
          <div key={key}>
            <dt>{key}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <label>
        Tag
        <input
          value={tag}
          onChange={(event) => setTag(event.target.value)}
          onBlur={commit}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              commit();
              event.currentTarget.blur();
            }
          }}
        />
      </label>
    </aside>
  );
}

function TextCard({
  title,
  value,
  onCommit,
}: {
  title: string;
  value: string;
  onCommit: (text: string) => void;
}) {
  const [text, setText] = useState(value);
  useEffect(() => {
    setText(value);
  }, [title, value]);
  return (
    <aside className="pnid-properties" aria-label="Selection">
      <h3>{title}</h3>
      <label>
        Text
        <textarea
          rows={4}
          value={text}
          onChange={(event) => setText(event.target.value)}
          onBlur={() => {
            if (text !== value) {
              onCommit(text);
            }
          }}
        />
      </label>
    </aside>
  );
}
