/**
 * The symbol palette: the six sections OpenPnID's `_groups.json` declares,
 * each placeable symbol as a button.
 *
 * The vendored Chinese `label` stays beside the DEXPI class's Latin name; the
 * Latin name is the primary text because the editor's bundled fonts are
 * Latin. A click arms a symbol, and the next click on the sheet places it.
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

export function PnidPalette({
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
    <section className="pnid-palette" aria-label="P&ID symbols">
      {order.map((kind) => (
        <details key={kind} open>
          <summary>
            {labels.get(kind) ?? kind} <span className="pnid-count">{groups.get(kind)?.length}</span>
          </summary>
          <div className="pnid-symbols">
            {(groups.get(kind) ?? [])
              .slice()
              .sort((left, right) => left.label_en.localeCompare(right.label_en))
              .map((symbol) => (
                <button
                  key={symbol.key}
                  type="button"
                  className={pending === symbol.key ? "pending" : undefined}
                  aria-label={`${symbol.label_en} ${symbol.dexpi_class ?? symbol.key}`}
                  title={`${symbol.label_en} · ${symbol.label}`}
                  onClick={() => onPick(symbol.key)}
                >
                  {symbol.label_en}
                </button>
              ))}
          </div>
        </details>
      ))}
    </section>
  );
}
