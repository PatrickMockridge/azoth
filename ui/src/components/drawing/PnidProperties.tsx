/**
 * The selected item's card: tag, class and the attributes the symbol's
 * datasheet declares. The tag is the one edit here; a duplicate is refused by
 * the library and the sentence comes back as an exception.
 */

import { useEffect, useState } from "react";

import type { PnidItem } from "../../wire/types";

export function PnidProperties({
  item,
  onChangeTag,
}: {
  item: PnidItem | null;
  onChangeTag: (item: string, tag: string) => void;
}) {
  const [tag, setTag] = useState(item?.tag ?? "");
  useEffect(() => {
    setTag(item?.tag ?? "");
  }, [item?.id, item?.tag]);

  if (item === null) {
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
