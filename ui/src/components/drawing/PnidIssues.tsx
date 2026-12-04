/**
 * The connectivity findings the library computed: open nozzles, off-sheet
 * items, one-way components installed against the flow. A list, not a ruling
 * — the drawing can be issued with an open nozzle and the reader is told.
 */

import type { PnidIssue } from "../../wire/types";

export function PnidIssues({ issues }: { issues: PnidIssue[] }) {
  return (
    <aside className="pnid-issues" aria-label="P&ID issues">
      <h3>Checks</h3>
      {issues.length === 0 ? (
        <p className="pnid-hint">No connectivity findings.</p>
      ) : (
        <ul>
          {issues.map((issue, index) => (
            <li key={`${issue.kind}-${issue.item ?? ""}-${issue.port ?? index}`}>
              <strong>{issue.kind.replaceAll("_", " ")}</strong> {issue.detail}
            </li>
          ))}
        </ul>
      )}
    </aside>
  );
}
