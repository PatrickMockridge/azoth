/**
 * The symbol picker: the six sections OpenPnID's `_groups.json` declares, as a
 * grouped dropdown in the header.
 *
 * The vendored Chinese `label` stays beside the DEXPI class's Latin name; the
 * Latin name is the primary text because the editor's bundled fonts are Latin.
 * Choosing a symbol arms it, and the next click on the sheet places it.
 */

import type { PnidCatalogue, PnidSymbol } from "../../wire/types";

const SECTION_ORDER = [
  "equipment",
  "piping_component",
  "instrument",
  "actuator",
  "off_page",
  "annotation",
];

export function PnidSymbolSelect({
  catalogue,
  pending,
  onPick,
}: {
  catalogue: PnidCatalogue;
  pending: string | null;
  onPick: (key: string) => void;
}) {
  const labels = new Map(catalogue.sections.map((section) => [section.key, section.label]));
  const groups = new Map<string, PnidSymbol[]>();
  for (const symbol of catalogue.symbols) {
    if (!symbol.placeable) {
      continue;
    }
    const list = groups.get(symbol.kind) ?? [];
    list.push(symbol);
    groups.set(symbol.kind, list);
  }
  const order = [
    ...SECTION_ORDER.filter((key) => groups.has(key)),
    ...[...groups.keys()].filter((key) => !SECTION_ORDER.includes(key)).sort(),
  ];

  return (
    <label className="pnid-symbol-choice">
      <span className="pnid-symbol-label">Symbol</span>
      <select
        className="pnid-symbol-select"
        aria-label="Place symbol"
        value={pending ?? ""}
        onChange={(event) => {
          const key = event.currentTarget.value;
          if (key !== "") {
            onPick(key);
          }
        }}
      >
        <option value="">Choose a symbol…</option>
        {order.map((kind) => (
          <optgroup key={kind} label={labels.get(kind) ?? kind}>
            {(groups.get(kind) ?? [])
              .slice()
              .sort((left, right) => left.label_en.localeCompare(right.label_en))
              .map((symbol) => (
                <option
                  key={symbol.key}
                  value={symbol.key}
                  title={`${symbol.label_en} · ${symbol.label}${symbol.dexpi_class ? ` · ${symbol.dexpi_class}` : ""}`}
                >
                  {symbol.label_en}
                </option>
              ))}
          </optgroup>
        ))}
      </select>
    </label>
  );
}
