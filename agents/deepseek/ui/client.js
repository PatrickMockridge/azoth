let React

const NEUTRAL_COPY = {
  summary: 'Ask a process-engineering question, or choose a mode for this new session.',
  team: 'The mode is chosen in the DSH preset chip.',
}

const MODE_COPY = {
  'azoth-planner': {
    summary:
      'The planner routes the question to a lead or specialist, and the reviewer checks the answer.',
    team: 'Team: planner, group leads, one specialist per skill, and the reviewer.',
  },
  'azoth-engineer': {
    summary: 'One engineer for a lookup, a calculation or a small task, with no second signature.',
    team: 'Team: one engineer.',
  },
  'azoth-engineer-checker': {
    summary: 'A checker owns the brief’s scope and signs; the originator plans and calculates.',
    team: 'Team: checker, originator, report editor, data scientist and data visualiser.',
  },
  'azoth-hazop-chair': {
    summary: 'The chair runs nodes and guidewords with process, safety and scribe roles.',
    team: 'Team: chair, process, safety and scribe.',
  },
  'azoth-intake-clerk': {
    summary: 'The clerk checks the supplied evidence and returns a verdict before a calculation.',
    team: 'Team: clerk, reader, assessor and auditor.',
  },
}

const NEUTRAL_STARTERS = [
  {
    label: 'Pump sizing',
    prompt: 'Size a pump for 100 m³/h of water at 8 bar discharge.',
  },
  {
    label: 'Demo separator',
    prompt: 'Check the demo separator at its current conditions.',
  },
  {
    label: 'Relief & fire',
    prompt: 'What can azoth calculate for relief and fire cases?',
  },
]

const STARTERS_BY_MODE = {
  'azoth-planner': NEUTRAL_STARTERS,
  'azoth-engineer': NEUTRAL_STARTERS,
  'azoth-engineer-checker': [
    {
      label: 'Checked pump sizing',
      prompt:
        'Check a pump sizing for 100 m³/h of water at 8 bar discharge; state the brief scope and sign it.',
    },
    {
      label: 'Checked separator',
      prompt: 'Check the demo separator at its current conditions against the brief, and sign the result.',
    },
    {
      label: 'Relief & fire brief',
      prompt:
        'What can azoth calculate for relief and fire cases? Set the brief scope and identify what needs a checker.',
    },
  ],
  'azoth-hazop-chair': [
    {
      label: 'HAZOP the demo',
      prompt:
        'Run a HAZOP on the demo flowsheet: nodes, guidewords, causes, consequences and safeguards.',
    },
    {
      label: 'Relief & fire nodes',
      prompt: 'Which relief and fire nodes should the HAZOP cover for the demo flowsheet?',
    },
    {
      label: 'HAZOP roles',
      prompt: 'Explain the chair, process, safety and scribe roles in this HAZOP study.',
    },
  ],
  'azoth-intake-clerk': [
    {
      label: 'Review the gas analysis',
      prompt: 'Review agents/intake/examples/gas-analysis.toml before a calculation.',
    },
    {
      label: 'Find data gaps',
      prompt: 'What hard and soft gaps are in the supplied dossier?',
    },
    {
      label: 'Data requests',
      prompt: 'Draft the data requests for the gaps in the supplied dossier.',
    },
  ],
}

const MODE_NEXT = 'The DSH preset chip and this panel choose the same session mode.'
const ROLE_NOTE = 'Other presets in the roster are team roles; the mode chooses them.'

const CARD = {
  title: 'Azoth · process engineering',
  body:
    'Ask in plant terms: pumps, pipes, valves, separators, exchangers, relief, fire or ' +
    'HAZOP. azoth runs the calculation and shows its source and verification.',
  note:
    'FEED here means Front-End Engineering Design. By default the demo flowsheet is loaded; ' +
    'results are screening values, not design deliverables.',
  setup:
    'First run: connect a model provider and save its key in DSH Settings → Models. ' +
    'Once a key resolves, the provider’s default model is selected and the composer opens; ' +
    'change the model in the composer’s model menu.',
}

const STYLE_ID = 'azoth-dsh-styles'

// Every colour below resolves through a token the shipped DSH theme defines. Names
// authored without the theme in front of you (--dsw-alias-fg-primary and friends) do
// not exist and fall back to light-mode literals, which is how a dialog goes black on
// black in the dark theme.
const STYLES = `
.azoth-hero {
  margin: 0 auto 16px;
  max-width: 720px;
  padding: 16px 18px;
  border: 0.5px solid var(--dsw-alias-border-l3);
  border-radius: var(--dsw-radius-lg);
  background: var(--dsw-alias-bg-layer-1);
  color: var(--dsw-alias-label-primary);
  font: inherit;
  font-size: 14px;
  line-height: 1.5;
}
.azoth-hero-title {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}
.azoth-hero-body {
  margin: 6px 0 0;
}
.azoth-muted {
  margin: 8px 0 0;
  color: var(--dsw-alias-label-secondary);
  font-size: 13px;
  line-height: 1.5;
}
.azoth-manual {
  display: inline-block;
  margin-top: 8px;
  color: var(--dsw-alias-label-primary);
  font-size: 13px;
  text-decoration: underline;
}
.azoth-starters {
  max-width: 720px;
}
.azoth-starters-title {
  margin: 0 0 2px;
  color: var(--dsw-alias-label-secondary);
  font-size: 13px;
}
.azoth-starters-hint {
  margin: 6px 0 0;
  color: var(--dsw-alias-label-secondary);
  font-size: 12px;
  line-height: 18px;
}
.azoth-starter-row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 8px;
}
.azoth-studio {
  max-width: 720px;
  margin: 0 auto 12px;
  padding: 10px 12px;
  border: 0.5px solid var(--dsw-alias-border-l3);
  border-radius: var(--dsw-radius-lg);
  background: var(--dsw-alias-bg-layer-1);
  color: var(--dsw-alias-label-primary);
  font: inherit;
  font-size: 13px;
  line-height: 1.5;
}
.azoth-studio-head {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 8px;
}
.azoth-studio-title {
  color: var(--dsw-alias-label-secondary);
  font-size: 12px;
}
.azoth-studio-current {
  font-weight: 600;
}
.azoth-studio-modes {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 8px;
}
.azoth-studio-note {
  margin: 6px 0 0;
  color: var(--dsw-alias-label-secondary);
  font-size: 12px;
  line-height: 1.5;
}
.azoth-studio-more {
  margin-top: 8px;
}
.azoth-studio-more summary {
  cursor: pointer;
  color: var(--dsw-alias-label-secondary);
  font-size: 12px;
}
.azoth-modal-mask {
  position: fixed;
  inset: 0;
  z-index: 900;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: var(--dsw-alias-bg-mask-1);
}
.azoth-modal-dialog {
  box-sizing: border-box;
  max-height: 100%;
  overflow-y: auto;
  padding: 24px;
  border-radius: var(--dsw-radius-panel);
  background: var(--dsw-alias-bg-layer-2);
  box-shadow: var(--dsw-elevation-prominent);
}
.azoth-signin {
  max-width: 560px;
  color: var(--dsw-alias-label-primary);
  font: inherit;
}
.azoth-signin-title {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}
.azoth-signin-providers {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  margin-top: 14px;
}
.azoth-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 16px;
}
.azoth-field-label {
  font-size: 12px;
  line-height: 18px;
  font-weight: 500;
  color: var(--dsw-alias-label-secondary);
}
.azoth-input {
  box-sizing: border-box;
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border: 0.5px solid var(--dsw-alias-border-l4);
  border-radius: var(--dsw-radius-md);
  font: inherit;
  font-size: 14px;
  line-height: 22px;
  background: var(--dsw-alias-bg-layer-1);
  color: var(--dsw-alias-label-primary);
}
.azoth-input:focus {
  outline: none;
  border-color: var(--dsw-alias-state-business-primary);
}
.azoth-input::placeholder {
  color: var(--dsw-alias-label-dimmed);
}
.azoth-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 18px;
}
.azoth-button {
  box-sizing: border-box;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  height: 36px;
  padding: 0 14px;
  border: none;
  border-radius: var(--dsw-radius-md);
  font: inherit;
  font-size: 14px;
  line-height: 22px;
  cursor: pointer;
}
.azoth-button:disabled {
  opacity: 0.4;
  cursor: default;
}
.azoth-button-outline {
  border: 0.5px solid var(--dsw-alias-border-l3);
  background: transparent;
  color: var(--dsw-alias-label-primary);
}
.azoth-button-outline:hover:not(:disabled) {
  background: var(--dsw-alias-interactive-bg-hover-solid);
}
.azoth-button-primary {
  background: var(--dsw-alias-button-primary-fill);
  color: var(--dsw-alias-label-primary-foreground);
}
.azoth-button-primary:hover:not(:disabled) {
  background: var(--dsw-alias-button-primary-hover);
}
.azoth-button-outline.azoth-mode-button[aria-pressed="true"] {
  border-color: var(--dsw-alias-state-business-primary);
  background: var(--dsw-alias-state-business-tertiary);
}
.azoth-button:focus-visible {
  outline: none;
  box-shadow: 0 0 2px 2px var(--dsw-focus-ring-color, var(--dsw-alias-state-business-primary));
}
.azoth-error {
  margin: 10px 0 0;
  font-size: 12px;
  line-height: 18px;
  color: var(--dsw-alias-state-error-primary);
}
.azoth-workspace {
  max-width: 720px;
  margin: 0 auto 12px;
  padding: 10px 12px;
  border: 0.5px solid var(--dsw-alias-border-l3);
  border-radius: var(--dsw-radius-lg);
  background: var(--dsw-alias-bg-layer-1);
  color: var(--dsw-alias-label-primary);
  font: inherit;
  font-size: 13px;
}
.azoth-workspace-head {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 8px;
}
.azoth-workspace-label {
  color: var(--dsw-alias-label-secondary);
  font-size: 12px;
}
.azoth-workspace-title {
  font-weight: 600;
}
.azoth-workspace-path {
  display: block;
  margin-top: 4px;
  font-family: monospace;
  font-size: 11px;
  line-height: 1.5;
  color: var(--dsw-alias-label-secondary);
  overflow-wrap: anywhere;
}
.azoth-workspace-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 8px;
}
.azoth-project {
  max-width: 1100px;
  margin: 0 auto;
  padding: 0 16px 24px;
  color: var(--dsw-alias-label-primary);
  font: inherit;
  font-size: 13px;
}
.azoth-project-header {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 10px;
  padding: 12px 0;
  border-bottom: 0.5px solid var(--dsw-alias-border-l3);
}
.azoth-project-title {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}
.azoth-project-meta {
  color: var(--dsw-alias-label-secondary);
  font-size: 12px;
}
.azoth-project-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 12px;
  margin-top: 12px;
}
.azoth-project-section {
  padding: 12px;
  border: 0.5px solid var(--dsw-alias-border-l3);
  border-radius: var(--dsw-radius-lg);
  background: var(--dsw-alias-bg-layer-1);
}
.azoth-project-section-title {
  margin: 0 0 8px;
  font-size: 13px;
  font-weight: 600;
}
.azoth-agent-row {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 8px;
  padding: 5px 0;
  border-bottom: 0.5px solid var(--dsw-alias-border-l3);
}
.azoth-agent-name {
  font-weight: 500;
}
.azoth-agent-meta {
  color: var(--dsw-alias-label-secondary);
  font-size: 12px;
}
.azoth-agent-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  margin-left: auto;
}
.azoth-gantt {
  overflow-x: auto;
}
.azoth-gantt-row {
  display: grid;
  grid-template-columns: 150px minmax(0, 1fr);
  gap: 8px;
  align-items: center;
  padding: 3px 0;
}
.azoth-gantt-label {
  font-size: 12px;
  color: var(--dsw-alias-label-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.azoth-gantt-track {
  position: relative;
  height: 24px;
  border-radius: var(--dsw-radius-sm);
  background: var(--dsw-alias-bg-layer-2);
}
.azoth-gantt-bar {
  position: absolute;
  top: 4px;
  height: 16px;
  border-radius: var(--dsw-radius-sm);
  font-size: 10px;
  line-height: 16px;
  padding: 0 4px;
  color: var(--dsw-alias-label-primary-foreground);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.azoth-gantt-bar-live {
  opacity: 0.55;
}
.azoth-bar-open {
  background: var(--dsw-alias-state-idle-primary);
}
.azoth-bar-started {
  background: var(--dsw-alias-state-business-primary);
}
.azoth-bar-partial {
  background: var(--dsw-alias-state-warn-primary);
}
.azoth-bar-delivered {
  background: var(--dsw-alias-state-success-primary);
}
.azoth-bar-carried {
  background: var(--dsw-alias-state-warn-secondary);
}
.azoth-bar-blocked {
  background: var(--dsw-alias-state-error-primary);
}
.azoth-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;
}
.azoth-table th {
  padding: 4px;
  text-align: left;
  font-weight: 500;
  color: var(--dsw-alias-label-secondary);
  border-bottom: 0.5px solid var(--dsw-alias-border-l3);
}
.azoth-table td {
  padding: 4px;
  vertical-align: top;
  border-bottom: 0.5px solid var(--dsw-alias-border-l3);
}
.azoth-matrix-path {
  font-family: monospace;
  font-size: 11px;
  overflow-wrap: anywhere;
}
.azoth-challenge {
  display: grid;
  gap: 6px;
}
.azoth-challenge-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: flex-start;
}
.azoth-challenge-input {
  box-sizing: border-box;
  min-height: 56px;
  width: 100%;
  padding: 6px 8px;
  border: 0.5px solid var(--dsw-alias-border-l4);
  border-radius: var(--dsw-radius-md);
  background: var(--dsw-alias-bg-layer-1);
  color: var(--dsw-alias-label-primary);
  font: inherit;
  font-size: 13px;
}
.azoth-delegate {
  display: grid;
  gap: 8px;
}
.azoth-delegate-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.azoth-delegate-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1fr) auto;
  gap: 4px;
}
.azoth-delegate-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  justify-content: flex-end;
}
.azoth-study-browser {
  max-height: 180px;
  overflow: auto;
  border: 0.5px solid var(--dsw-alias-border-l3);
  border-radius: var(--dsw-radius-md);
}
.azoth-study-entry {
  display: block;
  width: 100%;
  padding: 4px 8px;
  border: none;
  background: transparent;
  color: var(--dsw-alias-label-primary);
  font: inherit;
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}
.azoth-study-entry:hover {
  background: var(--dsw-alias-interactive-bg-hover-solid);
}
.azoth-study-crumbs {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}
.azoth-study-path {
  font-family: monospace;
  font-size: 11px;
  overflow-wrap: anywhere;
  color: var(--dsw-alias-label-secondary);
}
.azoth-status {
  font-size: 12px;
  color: var(--dsw-alias-label-secondary);
}
.azoth-status-error {
  color: var(--dsw-alias-state-error-primary);
}
`

function createStore(initial) {
  let value = initial
  const listeners = new Set()
  return {
    getSnapshot: () => value,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    set: (next) => {
      value = next
      for (const listener of listeners) listener()
    },
  }
}

function workspaceRows(registry) {
  if (!registry) return []
  if (Array.isArray(registry)) {
    return registry
      .filter((row) => row && typeof row === 'object')
      .map((row) => ({ ...row, id: String(row.id ?? '') }))
  }
  if (typeof registry !== 'object') return []
  const source =
    registry.workspace && typeof registry.workspace === 'object' ? registry.workspace : registry
  return Object.entries(source).map(([id, row]) => ({
    id,
    ...(row && typeof row === 'object' ? row : {}),
  }))
}

function workspaceById(rows, id) {
  return (rows || []).find((row) => row.id === id)
}

function workspaceForSession(sessionRow, workspaceSnapshot, sessionId) {
  const items =
    workspaceSnapshot && Array.isArray(workspaceSnapshot.items) ? workspaceSnapshot.items : []
  const bySession = items.find(
    (item) => Array.isArray(item.sessionIds) && item.sessionIds.includes(sessionId),
  )
  const cwd = sessionRow && typeof sessionRow.cwd === 'string' ? sessionRow.cwd : ''
  const byPath = cwd ? items.find((item) => item.path === cwd) : undefined
  const match = bySession ?? byPath
  const tail = cwd ? cwd.replaceAll('\\', '/').replace(/\/$/, '').split('/').pop() : ''
  return {
    workspaceId: match?.workspaceId,
    title: match?.title || tail || 'Workspace',
    path: cwd || match?.path || '',
  }
}

function rootSessionId(list, sessionId) {
  let current = sessionId
  const seen = new Set()
  const byId = (list && list.byId) || {}
  while (current && byId[current] && !seen.has(current)) {
    seen.add(current)
    const parent = byId[current].parentSessionId
    if (!parent) break
    current = parent
  }
  return current ?? sessionId
}

function projectTree(list, rootId) {
  const byId = (list && list.byId) || {}
  if (!byId[rootId]) return []
  const children = new Map()
  for (const [id, row] of Object.entries(byId)) {
    if (!row || !row.parentSessionId) continue
    const bucket = children.get(row.parentSessionId) || []
    bucket.push(id)
    children.set(row.parentSessionId, bucket)
  }
  const rows = []
  const walk = (id, depth) => {
    const row = byId[id]
    if (!row) return
    rows.push({ id, depth, ...row })
    for (const child of children.get(id) || []) walk(child, depth + 1)
  }
  walk(rootId, 0)
  return rows
}

function toMs(value) {
  if (typeof value === 'number' && Number.isFinite(value)) return value
  if (typeof value === 'string' && value) {
    const parsed = Date.parse(value)
    if (Number.isFinite(parsed)) return parsed
  }
  return null
}

function projectLane(tree, agentId) {
  return (tree || []).find((row) => row.id === agentId)
}

function buildGantt(project, tree, timings, now = Date.now()) {
  const contracts = (project && project.contracts) || []
  const lanes = []
  const laneFor = new Map()
  const ensure = (id, label, preset) => {
    if (laneFor.has(id)) return laneFor.get(id)
    const lane = { id, label, preset, bars: [] }
    laneFor.set(id, lane)
    lanes.push(lane)
    return lane
  }
  for (const row of tree || []) {
    const preset = row.projectionValues?.agentPreset
    ensure(row.id, row.title || preset || row.id, preset)
  }
  const unassigned = ensure('unassigned', 'Unassigned', undefined)
  let start = now
  let end = now
  for (const contract of contracts) {
    const at = toMs(contract.at)
    const started = toMs(contract.startedAt) ?? toMs(contract.spawnedAt)
    const delivered = toMs(contract.deliveredAt)
    const from = at ?? started ?? now
    const to = delivered ?? (contract.status === 'delivered' || contract.status === 'carried' ? from : now)
    const agent = (tree || []).find(
      (row) => row.projectionValues?.agentPreset === contract.lead,
    )
    const lane = agent ? ensure(agent.id, agent.title || contract.lead, contract.lead) : unassigned
    lane.bars.push({
      kind: 'contract',
      id: contract.id,
      label: contract.subject,
      status: contract.status,
      from,
      to: Math.max(to, from + 1000),
      contract,
    })
    start = Math.min(start, from)
    end = Math.max(end, to)
  }
  for (const row of tree || []) {
    const timing = timings && timings[row.id]
    if (!timing || !timing.active || !Number.isFinite(timing.active.since)) continue
    const lane = ensure(row.id, row.title || row.id, row.projectionValues?.agentPreset)
    lane.bars.push({
      kind: 'live',
      id: `${row.id}-live`,
      label: 'active',
      status: row.running ? 'started' : 'open',
      from: timing.active.since,
      to: Math.max(now, timing.active.since + 1000),
    })
    start = Math.min(start, timing.active.since)
  }
  if (end <= start) end = start + 60_000
  return { start, end: Math.max(end, now), lanes, contracts }
}

function deliverableRows(project, workspaces) {
  const contracts = (project && project.contracts) || []
  const deliverables = (project && project.deliverables) || []
  const rows = []
  for (const contract of contracts) {
    for (const artefact of contract.artefacts || []) {
      const records = deliverables.filter((item) => item.contract === contract.id)
      const matching = records
        .flatMap((item) => (item.artefacts || []).map((record) => ({ ...record, at: item.at })))
        .filter((record) => record.kind === artefact.kind && record.path === artefact.path)
      const last = matching[matching.length - 1]
      const workspace = workspaceById(workspaces, artefact.workspace)
      const files = workspace?.stem
        ? (workspace.required || []).map((suffix) => `${artefact.path}.${suffix}`)
        : [artefact.path]
      rows.push({
        contract: contract.id,
        subject: contract.subject,
        kind: artefact.kind,
        workspace: artefact.workspace || workspace?.id || '',
        path: artefact.path,
        files,
        producer: contract.lead,
        checker: artefact.checker || contract.checker,
        checkedBy: last?.checked_by,
        verdict: last?.verdict,
        evidence: last?.evidence,
        status: contract.status,
      })
    }
  }
  return rows
}

function challengeTarget(list, rootId, agentId) {
  const id = agentId || rootId
  if (id === rootId) return { kind: 'root', sessionId: rootId, mode: 'root' }
  const row = list && list.byId ? list.byId[id] : undefined
  if (!row) return undefined
  const catalog = list?.projectionsBySession?.[row.parentSessionId]?.values?.subagentCatalog || []
  const entry = catalog.find((item) => item.id === id)
  return {
    kind: 'child',
    childSessionId: id,
    parentSessionId: row.parentSessionId,
    mode: entry?.mode || 'unknown',
  }
}

function slugFrom(value) {
  let base = String(value ?? '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 28)
  if (!/^[a-z]/.test(base)) base = `az-${base}`.slice(0, 28)
  return base || 'study'
}

function brandTitle(brand) {
  const product = (brand && brand.product) || 'Azoth'
  const tagline = (brand && brand.tagline) || 'Process engineering'
  return tagline ? `${product} · ${tagline}` : product
}

function brandIconHref(brand) {
  const icon = brand && brand.icon
  if (typeof icon !== 'string' || !icon.trim()) return undefined
  return `data:image/svg+xml,${encodeURIComponent(icon)}`
}

/** The tab title with the product first, for a title something else wrote. */
function azothFirstTitle(current, product) {
  const prefix = typeof product === 'string' && product.trim() ? product : 'Azoth'
  if (typeof current !== 'string' || current.trim() === '') return prefix
  return current.startsWith(prefix) ? current : `${prefix} — ${current}`
}

/**
 * Hold the tab title against the runtime's own.
 *
 * DSH's layout writes `document.title` on mount and on every session-title change
 * (`<session> — DeepSeek Harness`), after this entry's apply has run, and its product
 * name is hardcoded. The entry keeps Azoth first by rewriting each title it writes; a
 * title already beginning with the product is left alone, so the rewrite does not loop.
 */
function keepBrandTitle(product) {
  if (typeof document === 'undefined' || typeof MutationObserver === 'undefined') return
  if (typeof document.getElementsByTagName !== 'function') return
  const element = document.getElementsByTagName('title')[0]
  if (!element) return
  const enforce = () => {
    const desired = azothFirstTitle(document.title, product)
    if (desired !== document.title) document.title = desired
  }
  enforce()
  new MutationObserver(enforce).observe(element, {
    childList: true,
    characterData: true,
    subtree: true,
  })
}

function installBrand(brand) {
  if (typeof document === 'undefined') return
  const title = brandTitle(brand)
  if (title) document.title = title
  keepBrandTitle((brand && brand.product) || 'Azoth')
  if (typeof document.querySelector === 'function') {
    const meta = document.querySelector('meta[name="apple-mobile-web-app-title"]')
    if (meta && typeof meta.setAttribute === 'function') {
      meta.setAttribute('content', (brand && brand.product) || 'Azoth')
    }
  }
  const href = brandIconHref(brand)
  if (!href || !document.head || typeof document.createElement !== 'function') return
  for (const rel of ['icon', 'apple-touch-icon']) {
    const link = document.createElement('link')
    link.rel = rel
    link.href = href
    if (rel === 'icon') link.type = 'image/svg+xml'
    document.head.appendChild(link)
  }
}

function installStyles() {
  if (typeof document === 'undefined' || document.getElementById(STYLE_ID)) return
  const style = document.createElement('style')
  style.id = STYLE_ID
  style.textContent = STYLES
  document.head.appendChild(style)
}

const EMPTY_STATE = { status: 'idle', routable: null, groups: [] }
const LOADING_ROSTER = { status: 'loading', rows: [] }

const LEGAL_API_KEY = /^[\x21-\x7E]+$/

const CHECKING_REASON = 'Checking model providers…'
const NO_KEY_REASON =
  'No model provider is connected. Open DSH Settings → Models, connect a provider and ' +
  'save its key; the composer unlocks when a model resolves.'
const PICK_MODEL_REASON = 'Choose a model in the composer model menu to start.'
const CATALOG_ERROR_REASON =
  'The model catalog could not load. Check the provider and key in DSH Settings → Models, ' +
  'then reload this session.'

const HINT_CHECKING = 'Checking model providers…'
const HINT_NO_KEY = 'Connect a provider in DSH Settings → Models.'
const HINT_CATALOG = 'Check the provider in DSH Settings → Models.'
const HINT_PICK = 'Choose a model in the composer.'
const HINT_NOT_READY = 'The composer is not ready yet.'

const ROSTER_UNAVAILABLE =
  'The preset roster is not available in this session. Use the DSH preset chip to choose the mode.'
const ROSTER_ERROR =
  'The preset roster could not load. Use the DSH preset chip to choose the mode.'

function copyFor(mode) {
  return (mode && MODE_COPY[mode]) || NEUTRAL_COPY
}

function startersFor(mode) {
  return (mode && STARTERS_BY_MODE[mode]) || NEUTRAL_STARTERS
}

function presetOf(session) {
  const value = session && session.projectionValues && session.projectionValues.agentPreset
  return typeof value === 'string' && value.length > 0 ? value : undefined
}

function mainBlankSession(list) {
  if (!list || !list.byId) return undefined
  for (const row of Object.values(list.byId)) {
    if (row && row.blank === true && ((row.retainedBy && row.retainedBy.mainView) ?? 0) > 0) {
      return row
    }
  }
  return undefined
}

function modeForSession(list, sessionId) {
  const row = list && list.byId && sessionId !== undefined ? list.byId[sessionId] : undefined
  return presetOf(row) || presetOf(mainBlankSession(list))
}

function rosterRows(roster) {
  return roster && Array.isArray(roster.rows) ? roster.rows : []
}

function modeName(roster, id) {
  const row = rosterRows(roster).find((item) => item && item.id === id)
  return (row && row.name) || id
}

function rootModeRows(roster) {
  return rosterRows(roster).filter(
    (row) => row && !row.broken && Object.prototype.hasOwnProperty.call(MODE_COPY, row.id),
  )
}

function otherModeRows(roster) {
  return rosterRows(roster).filter(
    (row) => row && !row.broken && !Object.prototype.hasOwnProperty.call(MODE_COPY, row.id),
  )
}

function defaultModeRow(roster) {
  const rows = rootModeRows(roster)
  return rows.find((row) => row.isDefault) || rows[0]
}

async function readRoster(remote) {
  const presets = remote && remote.agentPresets
  if (!presets || typeof presets.list !== 'function') {
    return { status: 'unavailable', rows: [] }
  }
  try {
    const result = await presets.list()
    if (!result || result.ok !== true) {
      const code = result && result.error && result.error.code
      return {
        status: code === 'gateway/invocation-unavailable' ? 'unavailable' : 'error',
        rows: [],
      }
    }
    const rows =
      result.value && Array.isArray(result.value.presets) ? result.value.presets : []
    return rows.length > 0 ? { status: 'ready', rows } : { status: 'unavailable', rows: [] }
  } catch {
    return { status: 'error', rows: [] }
  }
}

function refusalReason(result) {
  const error = result && result.error
  const code = error && error.code
  const details = (error && error.details) || {}
  if (code === 'agent-preset/locked') {
    return 'The first turn fixed this session’s mode. Start a new session to change it.'
  }
  if (code === 'agent-preset/not-found') {
    return 'That mode is not in this deployment’s roster. Use the DSH preset chip to choose another.'
  }
  if (code === 'agent-preset/invalid' && details.reason) return String(details.reason)
  return 'The mode did not change. Use the DSH preset chip to choose the mode.'
}

async function chooseMode({ session, presetId, remote, workspace }) {
  const presets = remote && remote.agentPresets
  try {
    if (!session || session.blank === true) {
      if (!presets || typeof presets.select !== 'function') {
        return {
          kind: 'refused',
          reason:
            'The mode cannot change from this panel. Use the DSH preset chip to choose the mode.',
        }
      }
      if (session && session.id !== undefined) {
        const result = await presets.select(session.id, presetId)
        if (result && result.ok === true) return { kind: 'selected', id: presetId }
        return { kind: 'refused', reason: refusalReason(result) }
      }
    }
    if (workspace && typeof workspace.startSession === 'function') {
      workspace.startSession(undefined, { agentPreset: presetId })
      return { kind: 'started', id: presetId }
    }
    return {
      kind: 'refused',
      reason: 'A new session cannot start from this panel. Use the DSH preset chip to start one.',
    }
  } catch (error) {
    return {
      kind: 'refused',
      reason: error && error.message ? String(error.message) : 'The mode changed nothing.',
    }
  }
}

function gateReason(state) {
  if (!state || state.status === 'idle' || state.status === 'loading') return CHECKING_REASON
  if (state.status === 'error') return CATALOG_ERROR_REASON
  if (state.routable === true) return undefined
  if (!state.groups || state.groups.length === 0) return NO_KEY_REASON
  return PICK_MODEL_REASON
}

function starterHint(state, ready) {
  if (ready) return undefined
  if (!state || state.status === 'idle' || state.status === 'loading') return HINT_CHECKING
  if (state.status === 'error') return HINT_CATALOG
  if (state.routable === true) return HINT_NOT_READY
  if (!state.groups || state.groups.length === 0) return HINT_NO_KEY
  return HINT_PICK
}

/**
 * The model a keyed provider should start on. A usable catalog with no routable
 * selection means one key is configured but nothing is chosen: pick the provider
 * the user just connected, else the provider already selected, else the first
 * group, and prefer that provider's declared default model when the catalog
 * carries it. No groups means no key, and the composer stays blocked.
 */
function defaultSelection(state) {
  if (!state || state.status !== 'ready' || state.routable !== false) return undefined
  if (state.pending) return undefined
  const groups = (state.groups || []).filter(
    (group) => group.models && group.models.length > 0,
  )
  if (groups.length === 0) return undefined
  const preferred = [
    state.default && state.default.provider,
    state.current && state.current.provider,
  ]
  let group
  for (const id of preferred) {
    if (!id) continue
    group = groups.find((item) => item.id === id)
    if (group) break
  }
  if (!group) group = groups[0]
  const wanted =
    state.default && state.default.provider === group.id ? state.default.model : undefined
  const model = (wanted && group.models.find((item) => item.id === wanted)) || group.models[0]
  if (!model) return undefined
  return { provider: group.id, model: model.id }
}

function directoryEntry(directory, provider) {
  const rows = Array.isArray(directory) ? directory : []
  return (
    rows.find((entry) => entry && entry.provider === provider.id && entry.settingsNs === provider.ns) ||
    rows.find((entry) => entry && entry.provider === provider.id)
  )
}

function signInOps(provider, entry) {
  const ops = []
  if (entry && entry.defaultBaseURL) {
    ops.push({ op: 'set', path: [...provider.path, 'baseURL'], value: entry.defaultBaseURL })
  }
  if (provider.ns === 'llm-pi-ai') {
    if (provider.label) {
      ops.push({ op: 'set', path: [...provider.path, 'displayName'], value: provider.label })
    }
    ops.push({ op: 'set', path: [...provider.path, 'apiKeyEnv'], value: provider.ref })
  }
  return ops
}

async function saveProvider(remote, provider, entry, key) {
  const value = String(key || '').trim()
  if (value.length === 0) return 'Enter the provider API key.'
  if (!LEGAL_API_KEY.test(value)) return 'The API key contains characters DSH cannot store.'
  try {
    const ops = signInOps(provider, entry)
    if (ops.length > 0) {
      const written = await remote.settings.mutate(provider.ns, ops, undefined)
      if (!written || written.ok !== true) {
        return (written && written.error && written.error.message) || 'The provider could not be saved.'
      }
    }
    const stored = await remote.credentials.set(provider.ref, value)
    if (!stored || stored.ok !== true) {
      return (stored && stored.error && stored.error.message) || 'The key could not be stored.'
    }
    return undefined
  } catch (failure) {
    return failure && failure.message ? String(failure.message) : 'The provider could not be saved.'
  }
}

function refreshModelDirectories(ctx) {
  const list = ctx.sessions && ctx.sessions.list ? ctx.sessions.list.getSnapshot() : undefined
  if (!list || !list.byId) return
  for (const row of Object.values(list.byId)) {
    if (!row || row.blank !== true) continue
    try {
      const directory = ctx.modelDirectories.directoryFor(row.id)
      if (directory) void directory.load().catch(() => {})
    } catch {
      // The gate loads on its own next mount; a missing directory is not a save failure.
    }
  }
}

function AzothSignInView({
  providers,
  provider,
  keyValue,
  busy,
  error,
  onProvider,
  onKey,
  onSubmit,
  onLater,
}) {
  return React.createElement(
    'div',
    { className: 'azoth-signin' },
    React.createElement('h3', { className: 'azoth-signin-title' }, 'Connect a model provider'),
    React.createElement(
      'p',
      { className: 'azoth-muted' },
      'Choose a provider and save its API key. Endpoints come from the provider ' +
        'adapters; model lists and later changes live in Settings → Models.',
    ),
    React.createElement(
      'div',
      { className: 'azoth-signin-providers', role: 'group', 'aria-label': 'Provider' },
      providers.map((item) =>
        React.createElement(
          'button',
          {
            key: item.id,
            type: 'button',
            className: 'azoth-button azoth-button-outline azoth-mode-button',
            'aria-pressed': item.id === provider.id,
            disabled: busy,
            onClick: () => onProvider(item.id),
          },
          item.label,
        ),
      ),
    ),
    React.createElement(
      'form',
      { onSubmit },
      React.createElement(
        'div',
        { className: 'azoth-field' },
        React.createElement(
          'label',
          { className: 'azoth-field-label', htmlFor: 'azoth-signin-key' },
          `${provider.label} API key`,
        ),
        React.createElement('input', {
          id: 'azoth-signin-key',
          className: 'azoth-input',
          type: 'password',
          autoComplete: 'new-password',
          'data-modal-autofocus': true,
          value: keyValue,
          disabled: busy,
          placeholder: 'Paste your API key',
          onChange: (event) => onKey(event.target.value),
        }),
      ),
      error === undefined
        ? undefined
        : React.createElement('p', { className: 'azoth-error', role: 'alert' }, error),
      React.createElement(
        'div',
        { className: 'azoth-actions' },
        React.createElement(
          'button',
          {
            type: 'button',
            className: 'azoth-button azoth-button-outline',
            disabled: busy,
            onClick: onLater,
          },
          'Configure later',
        ),
        React.createElement(
          'button',
          { type: 'submit', className: 'azoth-button azoth-button-primary', disabled: busy },
          busy ? 'Connecting…' : `Connect ${provider.label}`,
        ),
      ),
    ),
  )
}

function ManualLink({ url }) {
  if (!url) return undefined
  return React.createElement(
    'a',
    { className: 'azoth-manual', href: url, target: '_blank', rel: 'noreferrer' },
    'Open the manual',
  )
}

function AzothHero({ hero, children, manualUrl }) {
  if (!hero) return children
  return React.createElement(
    'div',
    { style: { display: 'contents' } },
    React.createElement(
      'section',
      { className: 'azoth-hero', 'aria-label': 'Azoth process engineering' },
      React.createElement('h2', { className: 'azoth-hero-title' }, CARD.title),
      React.createElement('p', { className: 'azoth-hero-body' }, CARD.body),
      React.createElement('p', { className: 'azoth-muted' }, CARD.note),
      React.createElement('p', { className: 'azoth-muted' }, CARD.setup),
      React.createElement(ManualLink, { url: manualUrl }),
    ),
    children,
  )
}

function AzothStarters({ inputActions, disabled, mode, hint }) {
  const ready = !disabled && Boolean(inputActions && inputActions.setDraft && inputActions.submit)
  const items = startersFor(mode)
  return React.createElement(
    'div',
    { className: 'azoth-starters' },
    React.createElement('div', { className: 'azoth-starters-title' }, 'Try a question'),
    React.createElement(
      'div',
      { className: 'azoth-starter-row', role: 'group', 'aria-label': 'Starter questions' },
      items.map((item) =>
        React.createElement(
          'button',
          {
            key: item.label,
            type: 'button',
            className: 'azoth-button azoth-button-outline',
            title: item.prompt,
            'aria-label': item.prompt,
            'aria-describedby': hint === undefined ? undefined : 'azoth-starters-hint',
            disabled: !ready,
            onClick: () => {
              if (!ready) return
              inputActions.setDraft(item.prompt)
              inputActions.submit()
            },
          },
          item.label,
        ),
      ),
    ),
    hint === undefined
      ? undefined
      : React.createElement('p', { id: 'azoth-starters-hint', className: 'azoth-starters-hint' }, hint),
  )
}

function AzothStudioView({
  roster,
  current,
  blank,
  gateText,
  busy,
  error,
  onChoose,
  defaultRow,
  manualUrl,
  workspace,
  onNewStudy,
}) {
  const rows = rootModeRows(roster)
  const others = otherModeRows(roster)
  const copy = copyFor(current)
  const currentName = current
    ? modeName(roster, current)
    : blank
      ? 'Choose a mode'
      : 'Mode not reported'

  const status =
    roster.status === 'unavailable'
      ? ROSTER_UNAVAILABLE
      : roster.status === 'error'
        ? ROSTER_ERROR
        : undefined

  const modes = React.createElement(
    'div',
    { className: 'azoth-studio-modes', role: 'group', 'aria-label': 'Choose a session mode' },
    rows.map((row) =>
      React.createElement(
        'button',
        {
          key: row.id,
          type: 'button',
          className: 'azoth-button azoth-button-outline azoth-mode-button',
          'aria-pressed': row.id === current,
          disabled: busy,
          title: row.description,
          onClick: () => onChoose(row.id),
        },
        row.name || row.id,
      ),
    ),
    defaultRow && current !== defaultRow.id
      ? React.createElement(
          'button',
          {
            key: 'default',
            type: 'button',
            className: 'azoth-button azoth-button-outline azoth-mode-button',
            disabled: busy,
            onClick: () => onChoose(defaultRow.id),
          },
          `Use default (${defaultRow.name || defaultRow.id})`,
        )
      : undefined,
  )

  return React.createElement(
    'section',
    { className: 'azoth-studio', 'aria-label': 'Azoth session mode' },
    React.createElement(WorkspaceLine, { workspace, onNewStudy }),
    React.createElement(
      'div',
      { className: 'azoth-studio-head' },
      React.createElement('span', { className: 'azoth-studio-title' }, 'Session mode'),
      React.createElement(
        'span',
        { className: 'azoth-studio-current', 'aria-live': 'polite' },
        currentName,
      ),
    ),
    blank
      ? React.createElement('div', null, modes)
      : React.createElement(
          'details',
          { className: 'azoth-studio-more' },
          React.createElement(
            'summary',
            null,
            'Start a new session in another mode',
          ),
          modes,
        ),
    status === undefined
      ? undefined
      : React.createElement('p', { className: 'azoth-studio-note' }, status),
    blank && rows.length > 0
      ? React.createElement('p', { className: 'azoth-studio-note' }, copy.summary)
      : undefined,
    blank && rows.length > 0
      ? React.createElement('p', { className: 'azoth-studio-note' }, copy.team)
      : undefined,
    blank && rows.length > 0
      ? React.createElement('p', { className: 'azoth-studio-note' }, MODE_NEXT)
      : undefined,
    gateText === undefined
      ? undefined
      : React.createElement('p', { className: 'azoth-studio-note' }, gateText),
    others.length > 0
      ? React.createElement('p', { className: 'azoth-studio-note' }, ROLE_NOTE)
      : undefined,
    error === undefined
      ? undefined
      : React.createElement('p', { className: 'azoth-error', role: 'alert' }, error),
    React.createElement(ManualLink, { url: manualUrl }),
  )
}

function delegationPayload(form, workspaces) {
  const value = (item) => (typeof item === 'string' ? item.trim() : '')
  const errors = []
  const subject = value(form.subject)
  const lead = value(form.lead)
  const question = value(form.question)
  const projectRoot = value(form.projectRoot).replace(/^\.\//, '').replace(/\/+$/, '')
  if (!subject) errors.push('a subject is required')
  if (!lead) errors.push('a lead is required')
  if (!question) errors.push('a question is required')
  const inputs = (form.inputs || [])
    .map((input) => ({
      name: value(input.name),
      value: value(input.value),
      unit: value(input.unit),
      source: value(input.source),
    }))
    .filter((input) => input.name || input.value || input.unit || input.source)
  if (!inputs.length) errors.push('at least one typed input is required')
  for (const input of inputs) {
    if (!input.name || !input.unit || !input.source || input.value === '') {
      errors.push(`input ${input.name || '(unnamed)'} needs a value, unit and source`)
    }
  }
  const artefacts = (form.artefacts || [])
    .map((artefact) => {
      const kind = value(artefact.kind)
      const workspace = workspaceRows(workspaces).find((row) => (row.kinds || []).includes(kind))
      let path = value(artefact.path)
      if (path && !path.startsWith('/') && !path.includes('/')) {
        const root = String(workspace?.root || '').replace(/^\/+|\/+$/g, '')
        path = [projectRoot.replace(/^\/+|\/+$/g, ''), root, path].filter(Boolean).join('/')
      }
      return { kind, workspace: workspace?.id, path }
    })
    .filter((artefact) => artefact.kind || artefact.path)
  if (!artefacts.length) errors.push('at least one artefact is required')
  for (const artefact of artefacts) {
    if (!artefact.kind || !artefact.path) errors.push('every artefact needs a kind and a path')
  }
  const acceptance = String(form.acceptance || '')
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
  const stopWhen = String(form.stopWhen || '')
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
  const blockedBy = String(form.blockedBy || '')
    .split(',')
    .map((line) => line.trim())
    .filter(Boolean)
  if (!acceptance.length) errors.push('at least one acceptance check is required')
  if (!stopWhen.length) errors.push('at least one stop condition is required')
  const checker =
    value(form.checker) ||
    workspaceRows(workspaces).find((row) => row.checker)?.checker ||
    ''
  if (!checker) errors.push('a checker is required')
  const minutes = Number(form.minutes)
  const calcs = Number(form.calcs)
  const external = Number(form.external)
  if (!Number.isFinite(minutes) || minutes <= 0) errors.push('the minute budget must be positive')
  if (!Number.isInteger(calcs) || calcs < 0) errors.push('the calculation budget must be a non-negative integer')
  if (!Number.isInteger(external) || external < 0) {
    errors.push('the external-command budget must be a non-negative integer')
  }
  const contract = {
    subject,
    lead,
    question,
    inputs,
    artefacts: artefacts.map((artefact) => ({
      kind: artefact.kind,
      ...(artefact.workspace ? { workspace: artefact.workspace } : {}),
      path: artefact.path,
    })),
    acceptance,
    checker,
    blocked_by: blockedBy,
    stop_when: stopWhen,
    budget: { minutes, calcs, external_commands: external },
  }
  return {
    ok: errors.length === 0,
    error: errors.join('; '),
    payload: { contract, project_root: projectRoot },
  }
}

function AzothBrandMark({ size = 24, brand }) {
  const icon = brand && typeof brand.icon === 'string' ? brand.icon.trim() : ''
  if (icon) {
    return React.createElement('span', {
      style: { display: 'inline-flex', width: size, height: size },
      dangerouslySetInnerHTML: { __html: icon },
    })
  }
  return React.createElement(
    'span',
    { className: 'azoth-agent-name', style: { fontSize: size } },
    'a',
  )
}

function AzothBrandName({ brand }) {
  const product = (brand && brand.product) || 'Azoth'
  return React.createElement('span', { className: 'azoth-agent-name' }, product.toLowerCase())
}

function WorkspaceLine({ workspace, onNewStudy }) {
  const [copied, setCopied] = React.useState(false)
  const path = (workspace && workspace.path) || ''
  const copy = () => {
    if (!path) return
    try {
      const clipboard = globalThis.navigator && globalThis.navigator.clipboard
      if (clipboard && typeof clipboard.writeText === 'function') {
        void clipboard.writeText(path).then(
          () => setCopied(true),
          () => setCopied(false),
        )
        return
      }
    } catch {
      // A browser without the async clipboard keeps the path visible; no dead button.
    }
    setCopied(false)
  }
  return React.createElement(
    'div',
    { className: 'azoth-workspace', 'aria-label': 'Current workspace' },
    React.createElement(
      'div',
      { className: 'azoth-workspace-head' },
      React.createElement('span', { className: 'azoth-workspace-label' }, 'Workspace'),
      React.createElement(
        'span',
        { className: 'azoth-workspace-title' },
        (workspace && workspace.title) || 'Workspace',
      ),
    ),
    path
      ? React.createElement('code', { className: 'azoth-workspace-path', title: path }, path)
      : React.createElement(
          'p',
          { className: 'azoth-muted' },
          'No workspace is reported for this session yet.',
        ),
    React.createElement(
      'div',
      { className: 'azoth-workspace-actions' },
      path
        ? React.createElement(
            'button',
            { type: 'button', className: 'azoth-button azoth-button-outline', onClick: copy },
            copied ? 'Copied' : 'Copy path',
          )
        : undefined,
      React.createElement(
        'button',
        { type: 'button', className: 'azoth-button azoth-button-outline', onClick: onNewStudy },
        'New study workspace',
      ),
    ),
  )
}

const BAR_CLASS = {
  open: 'azoth-bar-open',
  started: 'azoth-bar-started',
  partial: 'azoth-bar-partial',
  delivered: 'azoth-bar-delivered',
  carried: 'azoth-bar-carried',
  blocked: 'azoth-bar-blocked',
}

function roleOf(row) {
  const preset = (row && row.projectionValues && row.projectionValues.agentPreset) || ''
  if (preset === 'azoth-planner') return 'planner'
  if (preset.startsWith('azoth-lead-')) return 'lead'
  if (preset.includes('checker') || preset.includes('reviewer') || preset.includes('assistant')) {
    return 'checker'
  }
  return 'specialist'
}

function elapsedLabel(timing, now) {
  if (!timing) return ''
  let ms = Number(timing.settledMs) || 0
  if (timing.active && Number.isFinite(timing.active.since)) {
    ms += Math.max(0, now - timing.active.since)
  }
  if (ms < 60_000) return `${Math.round(ms / 1000)}s`
  return `${Math.round(ms / 60_000)}m`
}

function AzothProjectStrip({ counts, workspace, onOpen }) {
  const tail = workspace && workspace.path ? workspace.path.replaceAll('\\', '/').split('/').pop() : ''
  const label =
    `${counts.agents} agents · ${counts.delivered}/${counts.contracts} delivered · ` +
    `${counts.risks} open risks`
  return React.createElement(
    'button',
    {
      type: 'button',
      className: 'azoth-button azoth-button-outline',
      onClick: onOpen,
      title: (workspace && workspace.path) || 'Open the project view',
      'aria-label': `Open the project view: ${label}`,
    },
    React.createElement('span', null, 'Project'),
    tail ? React.createElement('span', { className: 'azoth-agent-meta' }, ` · ${tail}`) : undefined,
    React.createElement('span', { className: 'azoth-agent-meta' }, ` · ${label}`),
  )
}

function AzothProjectView({
  project,
  tree,
  timings,
  team,
  workspace,
  workspaces,
  roster,
  onOpenAgent,
  onInterrupt,
  onChallenge,
  onDelegate,
  onSendToPlanner,
  onCopyPath,
  delegationAvailable = true,
}) {
  const [challengeAgent, setChallengeAgent] = React.useState('')
  const [challengeText, setChallengeText] = React.useState('')
  const [challengeState, setChallengeState] = React.useState({ busy: false, message: '', error: '' })
  const [form, setForm] = React.useState({
    projectRoot: (project && project.projectRoot) || '',
    subject: '',
    lead: (roster && roster.leads && roster.leads[0] && roster.leads[0].id) || '',
    question: '',
    inputs: [{ name: '', value: '', unit: '', source: '' }],
    artefacts: [{ kind: 'calculation-sheet', path: '' }],
    acceptance: '',
    stopWhen: '',
    blockedBy: '',
    minutes: '60',
    calcs: '0',
    external: '0',
    checker: '',
  })
  const [delegateState, setDelegateState] = React.useState({ busy: false, message: '', error: '' })
  const now = Date.now()
  const gantt = buildGantt(project, tree, timings, now)
  const span = Math.max(1, gantt.end - gantt.start)
  const matrix = deliverableRows(project, workspaces)
  const risks = ((project && project.contracts) || []).filter(
    (contract) =>
      (contract.artefacts || []).some((artefact) => artefact.kind === 'risk-row') &&
      !['delivered', 'carried'].includes(contract.status),
  )
  const signoffs = (project && project.signoffs) || []
  const plan = project && project.plan
  const planOpen = Boolean(plan && plan.problem)
  const kinds = []
  for (const row of workspaces || []) {
    for (const kind of row.kinds || []) {
      if (row.produces !== false) kinds.push({ kind, workspace: row })
    }
  }
  const setField = (name, value) => setForm((current) => ({ ...current, [name]: value }))
  const setRow = (field, index, key, value) =>
    setForm((current) => {
      const rows = current[field].map((row, at) => (at === index ? { ...row, [key]: value } : row))
      return { ...current, [field]: rows }
    })
  const addRow = (field, row) =>
    setForm((current) => ({ ...current, [field]: [...current[field], row] }))
  const submitDelegate = async (toPlanner) => {
    if (delegationAvailable === false) {
      setDelegateState({
        busy: false,
        message: '',
        error:
          'Delegation needs the planner hierarchy. Start a session in Planner mode; the ' +
          'solo engineer and the studies use their own teams.',
      })
      return
    }
    const built = delegationPayload(form, workspaces)
    if (!built.ok) {
      setDelegateState({ busy: false, message: '', error: built.error })
      return
    }
    setDelegateState({ busy: true, message: '', error: '' })
    try {
      const result = toPlanner
        ? await onSendToPlanner(built.payload)
        : await onDelegate(built.payload, planOpen)
      setDelegateState({
        busy: false,
        message: result.ok ? result.text : '',
        error: result.ok ? '' : result.text,
      })
    } catch (error) {
      setDelegateState({
        busy: false,
        message: '',
        error: error && error.message ? String(error.message) : 'The delegation failed.',
      })
    }
  }
  const submitChallenge = async () => {
    if (!challengeText.trim()) return
    setChallengeState({ busy: true, message: '', error: '' })
    try {
      const result = await onChallenge(
        challengeAgent || (tree[0] && tree[0].id),
        challengeText,
      )
      setChallengeState({
        busy: false,
        message: result.ok ? result.text : '',
        error: result.ok ? '' : result.text,
      })
      if (result.ok) setChallengeText('')
    } catch (error) {
      setChallengeState({
        busy: false,
        message: '',
        error: error && error.message ? String(error.message) : 'The message failed.',
      })
    }
  }
  const checkerFor = (kind) => {
    const found = kinds.find((item) => item.kind === kind)
    return (found && found.workspace.checker) || (form.checker || '')
  }
  return React.createElement(
    'div',
    { className: 'azoth-project' },
    React.createElement(
      'header',
      { className: 'azoth-project-header' },
      React.createElement('h2', { className: 'azoth-project-title' }, 'Project'),
      React.createElement(
        'span',
        { className: 'azoth-project-meta' },
        workspace && workspace.path ? `Workspace: ${workspace.path}` : 'Workspace not reported',
      ),
      React.createElement(
        'span',
        { className: 'azoth-project-meta' },
        `Study root: ${(project && project.projectRoot) || '.'}`,
      ),
      React.createElement(
        'span',
        { className: 'azoth-project-meta' },
        planOpen ? `Plan: ${plan.problem}` : 'No plan open yet',
      ),
      React.createElement(
        'span',
        { className: 'azoth-project-meta' },
        `Risk: ${(plan && plan.riskBand) || 'unscored'}`,
      ),
    ),
    React.createElement(
      'div',
      { className: 'azoth-project-grid' },
      React.createElement(
        'section',
        { className: 'azoth-project-section' },
        React.createElement('h3', { className: 'azoth-project-section-title' }, 'Agents'),
        tree.length === 0
          ? React.createElement('p', { className: 'azoth-muted' }, 'No agents are reported yet.')
          : tree.map((row) =>
              React.createElement(
                'div',
                { className: 'azoth-agent-row', key: row.id },
                React.createElement(
                  'span',
                  { className: 'azoth-agent-name' },
                  row.title || row.projectionValues?.agentPreset || row.id,
                ),
                React.createElement('span', { className: 'azoth-agent-meta' }, roleOf(row)),
                React.createElement(
                  'span',
                  { className: 'azoth-agent-meta' },
                  row.running ? 'running' : 'idle',
                ),
                React.createElement(
                  'span',
                  { className: 'azoth-agent-meta' },
                  ((team && team.tasks) || []).find(
                    (task) => task.ownerId === row.id && task.status !== 'deleted',
                  )?.status || '',
                ),
                React.createElement(
                  'span',
                  { className: 'azoth-agent-meta' },
                  elapsedLabel(timings[row.id], now),
                ),
                React.createElement(
                  'span',
                  { className: 'azoth-agent-actions' },
                  React.createElement(
                    'button',
                    {
                      type: 'button',
                      className: 'azoth-button azoth-button-outline',
                      onClick: () => onOpenAgent(row),
                    },
                    'Open',
                  ),
                  React.createElement(
                    'button',
                    {
                      type: 'button',
                      className: 'azoth-button azoth-button-outline',
                      onClick: () => setChallengeAgent(row.id),
                    },
                    'Challenge',
                  ),
                  row.depth > 0
                    ? React.createElement(
                        'button',
                        {
                          type: 'button',
                          className: 'azoth-button azoth-button-outline',
                          onClick: () => onInterrupt(row),
                        },
                        'Interrupt',
                      )
                    : undefined,
                ),
              ),
            ),
      ),
      React.createElement(
        'section',
        { className: 'azoth-project-section' },
        React.createElement('h3', { className: 'azoth-project-section-title' }, 'Timeline'),
        React.createElement(
          'div',
          { className: 'azoth-gantt' },
          gantt.lanes.map((lane) =>
            React.createElement(
              'div',
              { className: 'azoth-gantt-row', key: lane.id },
              React.createElement('span', { className: 'azoth-gantt-label', title: lane.label }, lane.label),
              React.createElement(
                'div',
                { className: 'azoth-gantt-track' },
                lane.bars.map((bar) => {
                  const left = Math.max(0, Math.min(100, ((bar.from - gantt.start) / span) * 100))
                  const width = Math.max(1.5, Math.min(100 - left, ((bar.to - bar.from) / span) * 100))
                  return React.createElement(
                    'button',
                    {
                      type: 'button',
                      key: bar.id,
                      className: `azoth-gantt-bar ${BAR_CLASS[bar.status] || BAR_CLASS.open}${
                        bar.kind === 'live' ? ' azoth-gantt-bar-live' : ''
                      }`,
                      style: { left: `${left}%`, width: `${width}%` },
                      title: bar.label,
                      onClick: () => setChallengeAgent(lane.id),
                    },
                    bar.label,
                  )
                }),
              ),
            ),
          ),
        ),
      ),
      React.createElement(
        'section',
        { className: 'azoth-project-section' },
        React.createElement('h3', { className: 'azoth-project-section-title' }, 'Deliverables and checks'),
        matrix.length === 0
          ? React.createElement('p', { className: 'azoth-muted' }, 'No contract artefacts yet.')
          : React.createElement(
              'table',
              { className: 'azoth-table' },
              React.createElement(
                'thead',
                null,
                React.createElement(
                  'tr',
                  null,
                  ['Artefact', 'Workspace', 'Producer', 'Checker', 'Verdict', 'Status'].map((label) =>
                    React.createElement('th', { key: label }, label),
                  ),
                ),
              ),
              React.createElement(
                'tbody',
                null,
                matrix.map((row) =>
                  React.createElement(
                    'tr',
                    { key: `${row.contract}:${row.kind}:${row.path}` },
                    React.createElement(
                      'td',
                      null,
                      React.createElement('div', { className: 'azoth-matrix-path' }, row.path),
                      React.createElement(
                        'button',
                        {
                          type: 'button',
                          className: 'azoth-button azoth-button-outline',
                          onClick: () => onCopyPath(row.path),
                        },
                        'Copy path',
                      ),
                    ),
                    React.createElement('td', null, row.workspace),
                    React.createElement('td', null, row.producer),
                    React.createElement('td', null, row.checkedBy || row.checker),
                    React.createElement('td', null, row.verdict || 'not checked'),
                    React.createElement('td', null, row.status),
                  ),
                ),
              ),
            ),
      ),
      React.createElement(
        'section',
        { className: 'azoth-project-section' },
        React.createElement('h3', { className: 'azoth-project-section-title' }, 'Risks and sign-offs'),
        risks.length === 0
          ? React.createElement('p', { className: 'azoth-muted' }, 'No open risk-row contracts.')
          : React.createElement(
              'ul',
              null,
              risks.map((contract) =>
                React.createElement('li', { key: contract.id }, `${contract.id}: ${contract.subject}`),
              ),
            ),
        signoffs.length === 0
          ? undefined
          : React.createElement(
              'ul',
              null,
              signoffs.map((signoff, index) =>
                React.createElement(
                  'li',
                  { key: `${signoff.stage}:${index}` },
                  `${signoff.stage}: ${signoff.verdict} by ${signoff.by}`,
                ),
              ),
            ),
      ),
      React.createElement(
        'section',
        { className: 'azoth-project-section' },
        React.createElement('h3', { className: 'azoth-project-section-title' }, 'Challenge an agent'),
        React.createElement(
          'div',
          { className: 'azoth-challenge' },
          React.createElement(
            'div',
            { className: 'azoth-challenge-row' },
            React.createElement(
              'select',
              {
                className: 'azoth-input',
                value: challengeAgent,
                onChange: (event) => setChallengeAgent(event.target.value),
                'aria-label': 'Agent to challenge',
              },
              tree.map((row) =>
                React.createElement(
                  'option',
                  { key: row.id, value: row.id },
                  row.title || row.projectionValues?.agentPreset || row.id,
                ),
              ),
            ),
          ),
          React.createElement('textarea', {
            className: 'azoth-challenge-input',
            value: challengeText,
            placeholder: 'Ask the agent to justify a number, a method or an artefact.',
            onChange: (event) => setChallengeText(event.target.value),
          }),
          React.createElement(
            'div',
            { className: 'azoth-challenge-row' },
            React.createElement(
              'button',
              {
                type: 'button',
                className: 'azoth-button azoth-button-primary',
                disabled: challengeState.busy || !challengeText.trim(),
                onClick: submitChallenge,
              },
              challengeState.busy ? 'Sending…' : 'Send challenge',
            ),
            challengeState.message
              ? React.createElement('span', { className: 'azoth-status' }, challengeState.message)
              : undefined,
            challengeState.error
              ? React.createElement('span', { className: 'azoth-status-error' }, challengeState.error)
              : undefined,
          ),
        ),
      ),
      React.createElement(
        'section',
        { className: 'azoth-project-section' },
        React.createElement('h3', { className: 'azoth-project-section-title' }, 'Delegate a work package'),
        delegationAvailable === false
          ? React.createElement(
              'p',
              { className: 'azoth-muted' },
              'Delegation needs the planner hierarchy. Start a session in Planner mode; the ' +
                'solo engineer and the studies use their own teams.',
            )
          : undefined,
        React.createElement(
          'div',
          { className: 'azoth-delegate' },
          React.createElement(
            'div',
            { className: 'azoth-delegate-grid' },
            React.createElement('input', {
              className: 'azoth-input',
              placeholder: 'Study root (e.g. case-studies/azoth-feed-10)',
              value: form.projectRoot,
              onChange: (event) => setField('projectRoot', event.target.value),
              'aria-label': 'Study root',
            }),
            React.createElement(
              'select',
              {
                className: 'azoth-input',
                value: form.lead,
                onChange: (event) => setField('lead', event.target.value),
                'aria-label': 'Owner lead',
              },
              (roster && roster.leads ? roster.leads : []).map((lead) =>
                React.createElement('option', { key: lead.id, value: lead.id }, lead.label || lead.id),
              ),
            ),
            React.createElement('input', {
              className: 'azoth-input',
              placeholder: 'Subject',
              value: form.subject,
              onChange: (event) => setField('subject', event.target.value),
              'aria-label': 'Subject',
            }),
            React.createElement('input', {
              className: 'azoth-input',
              placeholder: 'Question / brief',
              value: form.question,
              onChange: (event) => setField('question', event.target.value),
              'aria-label': 'Question',
            }),
          ),
          React.createElement(
            'div',
            null,
            React.createElement('p', { className: 'azoth-project-meta' }, 'Inputs'),
            form.inputs.map((input, index) =>
              React.createElement(
                'div',
                { className: 'azoth-delegate-row', key: `input-${index}` },
                React.createElement('input', {
                  className: 'azoth-input',
                  placeholder: 'Name',
                  value: input.name,
                  onChange: (event) => setRow('inputs', index, 'name', event.target.value),
                }),
                React.createElement('input', {
                  className: 'azoth-input',
                  placeholder: 'Value',
                  value: input.value,
                  onChange: (event) => setRow('inputs', index, 'value', event.target.value),
                }),
                React.createElement('input', {
                  className: 'azoth-input',
                  placeholder: 'Unit',
                  value: input.unit,
                  onChange: (event) => setRow('inputs', index, 'unit', event.target.value),
                }),
                React.createElement('input', {
                  className: 'azoth-input',
                  placeholder: 'Source',
                  value: input.source,
                  onChange: (event) => setRow('inputs', index, 'source', event.target.value),
                }),
                React.createElement(
                  'button',
                  {
                    type: 'button',
                    className: 'azoth-button azoth-button-outline',
                    onClick: () =>
                      setForm((current) => ({
                        ...current,
                        inputs: current.inputs.filter((_, at) => at !== index),
                      })),
                  },
                  'Remove',
                ),
              ),
            ),
            React.createElement(
              'button',
              {
                type: 'button',
                className: 'azoth-button azoth-button-outline',
                onClick: () => addRow('inputs', { name: '', value: '', unit: '', source: '' }),
              },
              'Add input',
            ),
          ),
          React.createElement(
            'div',
            null,
            React.createElement('p', { className: 'azoth-project-meta' }, 'Artefact'),
            form.artefacts.map((artefact, index) =>
              React.createElement(
                'div',
                { className: 'azoth-delegate-row', key: `artefact-${index}` },
                React.createElement(
                  'select',
                  {
                    className: 'azoth-input',
                    value: artefact.kind,
                    onChange: (event) => {
                      setRow('artefacts', index, 'kind', event.target.value)
                      setField('checker', checkerFor(event.target.value))
                    },
                  },
                  kinds.map((item) =>
                    React.createElement(
                      'option',
                      { key: item.kind, value: item.kind },
                      `${item.kind} (${item.workspace.id})`,
                    ),
                  ),
                ),
                React.createElement('input', {
                  className: 'azoth-input',
                  placeholder: 'Stem or path',
                  value: artefact.path,
                  onChange: (event) => setRow('artefacts', index, 'path', event.target.value),
                }),
                React.createElement(
                  'button',
                  {
                    type: 'button',
                    className: 'azoth-button azoth-button-outline',
                    onClick: () =>
                      setForm((current) => ({
                        ...current,
                        artefacts: current.artefacts.filter((_, at) => at !== index),
                      })),
                  },
                  'Remove',
                ),
                React.createElement(
                  'span',
                  { className: 'azoth-agent-meta' },
                  checkerFor(artefact.kind),
                ),
                React.createElement('span', null),
              ),
            ),
            React.createElement(
              'button',
              {
                type: 'button',
                className: 'azoth-button azoth-button-outline',
                onClick: () =>
                  addRow('artefacts', { kind: kinds[0]?.kind || 'calculation-sheet', path: '' }),
              },
              'Add artefact',
            ),
          ),
          React.createElement(
            'div',
            { className: 'azoth-delegate-grid' },
            React.createElement('textarea', {
              className: 'azoth-challenge-input',
              placeholder: 'Acceptance checks, one per line',
              value: form.acceptance,
              onChange: (event) => setField('acceptance', event.target.value),
              'aria-label': 'Acceptance checks',
            }),
            React.createElement('textarea', {
              className: 'azoth-challenge-input',
              placeholder: 'Stop conditions, one per line',
              value: form.stopWhen,
              onChange: (event) => setField('stopWhen', event.target.value),
              'aria-label': 'Stop conditions',
            }),
            React.createElement('input', {
              className: 'azoth-input',
              placeholder: 'Blocked by (comma-separated)',
              value: form.blockedBy,
              onChange: (event) => setField('blockedBy', event.target.value),
            }),
            React.createElement(
              'select',
              {
                className: 'azoth-input',
                value: form.checker,
                onChange: (event) => setField('checker', event.target.value),
                'aria-label': 'Independent checker',
              },
              React.createElement('option', { value: '' }, 'Workspace checker'),
              ((roster && roster.checkers) || []).map((checker) =>
                React.createElement('option', { key: checker, value: checker }, checker),
              ),
            ),
            React.createElement('input', {
              className: 'azoth-input',
              type: 'number',
              min: '1',
              value: form.minutes,
              onChange: (event) => setField('minutes', event.target.value),
              'aria-label': 'Budget minutes',
            }),
            React.createElement('input', {
              className: 'azoth-input',
              type: 'number',
              min: '0',
              value: form.calcs,
              onChange: (event) => setField('calcs', event.target.value),
              'aria-label': 'Budget calculations',
            }),
            React.createElement('input', {
              className: 'azoth-input',
              type: 'number',
              min: '0',
              value: form.external,
              onChange: (event) => setField('external', event.target.value),
              'aria-label': 'Budget external commands',
            }),
          ),
          React.createElement(
            'div',
            { className: 'azoth-delegate-actions' },
            React.createElement(
              'button',
              {
                type: 'button',
                className: 'azoth-button azoth-button-primary',
                disabled: delegateState.busy || delegationAvailable === false,
                onClick: () => submitDelegate(false),
              },
              delegateState.busy
                ? 'Working…'
                : planOpen
                  ? 'Delegate'
                  : 'Start study & delegate',
            ),
            React.createElement(
              'button',
              {
                type: 'button',
                className: 'azoth-button azoth-button-outline',
                disabled: delegateState.busy || delegationAvailable === false,
                onClick: () => submitDelegate(true),
              },
              'Send to planner',
            ),
            delegateState.message
              ? React.createElement('span', { className: 'azoth-status' }, delegateState.message)
              : undefined,
            delegateState.error
              ? React.createElement('span', { className: 'azoth-status-error' }, delegateState.error)
              : undefined,
          ),
        ),
      ),
    ),
  )
}

function AzothNewStudyView({ state, actions, onClose }) {
  const listing = state.listing
  const resolved = [state.parent, state.name].filter(Boolean).join('/')
  return React.createElement(
    'div',
    { className: 'azoth-modal-mask', role: 'presentation' },
    React.createElement(
      'div',
      {
        className: 'azoth-modal-dialog',
        role: 'dialog',
        'aria-modal': 'true',
        'aria-label': 'New study workspace',
      },
      React.createElement('h3', { className: 'azoth-signin-title' }, 'New study workspace'),
      React.createElement(
        'p',
        { className: 'azoth-muted' },
        'Pick a parent folder and a name. The app creates the folder, scaffolds the FEED ' +
          'package, adopts the workspace and starts the planner.',
      ),
      React.createElement(
        'div',
        { className: 'azoth-field' },
        React.createElement('span', { className: 'azoth-field-label' }, 'Parent folder'),
        state.browseError
          ? React.createElement('input', {
              className: 'azoth-input',
              value: state.parent,
              placeholder: '/absolute/parent/folder',
              onChange: (event) => actions.setParent(event.target.value),
              'aria-label': 'Parent folder',
            })
          : React.createElement(
              'div',
              null,
              React.createElement(
                'div',
                { className: 'azoth-study-crumbs' },
                ((listing && listing.crumbs) || []).map((crumb) =>
                  React.createElement(
                    'button',
                    {
                      type: 'button',
                      key: crumb.path,
                      className: 'azoth-study-entry',
                      onClick: () => actions.navigate(crumb.path),
                    },
                    crumb.name,
                  ),
                ),
              ),
              React.createElement(
                'div',
                { className: 'azoth-study-browser' },
                ((listing && listing.entries) || []).map((entry) =>
                  React.createElement(
                    'button',
                    {
                      type: 'button',
                      key: entry.path,
                      className: 'azoth-study-entry',
                      onClick: () => actions.navigate(entry.path),
                    },
                    entry.name,
                  ),
                ),
              ),
              React.createElement(
                'div',
                { className: 'azoth-challenge-row' },
                React.createElement('input', {
                  className: 'azoth-input',
                  placeholder: 'New folder name',
                  value: state.folderName,
                  onChange: (event) => actions.setFolderName(event.target.value),
                  'aria-label': 'New folder name',
                }),
                React.createElement(
                  'button',
                  {
                    type: 'button',
                    className: 'azoth-button azoth-button-outline',
                    disabled: state.busy || !state.folderName.trim(),
                    onClick: actions.createFolder,
                  },
                  'Create folder',
                ),
              ),
            ),
        React.createElement('code', { className: 'azoth-study-path' }, state.parent || ' '),
      ),
      React.createElement(
        'div',
        { className: 'azoth-field' },
        React.createElement('label', { className: 'azoth-field-label', htmlFor: 'azoth-study-name' }, 'Study name'),
        React.createElement('input', {
          id: 'azoth-study-name',
          className: 'azoth-input',
          value: state.name,
          placeholder: 'azoth-feed-10',
          onChange: (event) => actions.setName(event.target.value),
        }),
      ),
      React.createElement(
        'div',
        { className: 'azoth-field' },
        React.createElement('label', { className: 'azoth-field-label', htmlFor: 'azoth-study-title' }, 'Title'),
        React.createElement('input', {
          id: 'azoth-study-title',
          className: 'azoth-input',
          value: state.title,
          onChange: (event) => actions.setTitle(event.target.value),
        }),
      ),
      React.createElement(
        'div',
        { className: 'azoth-field' },
        React.createElement('label', { className: 'azoth-field-label', htmlFor: 'azoth-study-question' }, 'Opening question (optional)'),
        React.createElement('textarea', {
          id: 'azoth-study-question',
          className: 'azoth-challenge-input',
          value: state.question,
          onChange: (event) => actions.setQuestion(event.target.value),
        }),
      ),
      React.createElement('code', { className: 'azoth-study-path' }, resolved || ' '),
      state.error
        ? React.createElement('p', { className: 'azoth-status-error', role: 'alert' }, state.error)
        : React.createElement(
            'p',
            { className: 'azoth-status' },
            state.step === 'idle' ? '' : state.step,
          ),
      React.createElement(
        'div',
        { className: 'azoth-actions' },
        React.createElement(
          'button',
          { type: 'button', className: 'azoth-button azoth-button-outline', onClick: onClose },
          'Cancel',
        ),
        React.createElement(
          'button',
          {
            type: 'button',
            className: 'azoth-button azoth-button-primary',
            disabled: state.busy || !state.parent || !state.name,
            onClick: actions.create,
          },
          state.busy ? 'Creating…' : 'Create study workspace',
        ),
      ),
    ),
  )
}

window.__ModuleLoader__.load({
  id: 'azoth-dsh-ui',
  factory(require) {
    const react = require('react')
    React = react && react.createElement ? react : react.default
    return {
      inject: [
        'slots',
        'uiWorkspace',
        'uiConversation',
        'sessions',
        'workspaces',
        'modelDirectories',
        'conversation',
        'remote',
        'remote.credentials',
        'remote.llm',
        'remote.session',
        'remote.settings',
        'remote.commands',
        'remote.agentPresets',
        'remote.subagents',
        'remote.directoryPicker',
        'remote.workspace',
      ],
      apply(ctx) {
        installStyles()
        const providerConfig = Array.isArray(globalThis.__AZOTH_PROVIDERS__)
          ? globalThis.__AZOTH_PROVIDERS__
          : []
        const manualUrl =
          typeof globalThis.__AZOTH_MANUAL_URL__ === 'string' ? globalThis.__AZOTH_MANUAL_URL__ : ''
        const workspaceConfig =
          globalThis.__AZOTH_WORKSPACES__ && typeof globalThis.__AZOTH_WORKSPACES__ === 'object'
            ? globalThis.__AZOTH_WORKSPACES__
            : {}
        const rosterConfig =
          globalThis.__AZOTH_ROSTER__ && typeof globalThis.__AZOTH_ROSTER__ === 'object'
            ? globalThis.__AZOTH_ROSTER__
            : {}
        const brandConfig =
          globalThis.__AZOTH_BRAND__ && typeof globalThis.__AZOTH_BRAND__ === 'object'
            ? globalThis.__AZOTH_BRAND__
            : {}
        const workspaceList = workspaceRows(workspaceConfig)
        installBrand(brandConfig)
        const newStudyRequest = createStore(null)

        function useStore(store) {
          return React.useSyncExternalStore(
            (notify) => (store ? store.subscribe(notify) : () => {}),
            () => (store ? store.getSnapshot() : EMPTY_STATE),
          )
        }

        function directoryFor(sessionId) {
          if (sessionId === undefined) return undefined
          try {
            return ctx.modelDirectories.directoryFor(sessionId)
          } catch {
            return undefined
          }
        }

        function useDirectory(sessionId) {
          const directory = React.useMemo(() => directoryFor(sessionId), [sessionId])
          React.useEffect(() => {
            if (directory) void directory.load().catch(() => {})
          }, [directory])
          return directory
        }

        function ComposerGate({ sessionId }) {
          const directory = useDirectory(sessionId)
          const state = useStore(directory && directory.store)
          const reason = directory ? gateReason(state) : undefined
          React.useEffect(() => {
            if (sessionId === undefined) return
            ctx.conversation.blocks.set(
              sessionId,
              reason === undefined ? undefined : { reason },
            )
            return () => {
              ctx.conversation.blocks.set(sessionId, undefined)
            }
          }, [sessionId, reason])
          React.useEffect(() => {
            if (!directory) return
            const selection = defaultSelection(state)
            if (!selection) return
            void directory.select(selection).catch(() => {})
          }, [directory, state])
          return null
        }
        ComposerGate.gateReason = gateReason
        ComposerGate.defaultSelection = defaultSelection

        function StartersGate(props) {
          const directory = useDirectory(props.sessionId)
          const state = useStore(directory && directory.store)
          const sessions = ctx.sessions
          const list = useStore(sessions && sessions.list)
          const mode = modeForSession(list, props.sessionId)
          const actionsReady = Boolean(
            props.inputActions && props.inputActions.setDraft && props.inputActions.submit,
          )
          const hint = starterHint(state, gateReason(state) === undefined && actionsReady)
          return React.createElement(AzothStarters, {
            ...props,
            mode,
            hint,
            disabled: gateReason(state) !== undefined,
          })
        }

        function StudioDock(props, services) {
          const list = useStore(services.sessions.list)
          const directory = useDirectory(props.sessionId)
          const modelState = useStore(directory && directory.store)
          const [roster, setRoster] = React.useState(LOADING_ROSTER)
          const [busy, setBusy] = React.useState(false)
          const [error, setError] = React.useState(undefined)
          React.useEffect(() => {
            let live = true
            readRoster(services.remote).then((next) => {
              if (live) setRoster(next)
            })
            return () => {
              live = false
            }
          }, [services.remote])
          const row =
            props.sessionId !== undefined && list && list.byId
              ? list.byId[props.sessionId]
              : undefined
          const blank = !row || row.blank === true
          const projected = modeForSession(list, props.sessionId)
          const fallback = defaultModeRow(roster)
          const current = projected || (blank && fallback ? fallback.id : undefined)
          const workspaceState = useStore(services.workspaces && services.workspaces.list)
          const workspace = workspaceForSession(row, workspaceState, props.sessionId)
          const onNewStudy = () => newStudyRequest.set({ sessionId: props.sessionId })
          const onChoose = (presetId) => {
            setBusy(true)
            setError(undefined)
            void chooseMode({
              session: row,
              presetId,
              remote: services.remote,
              workspace: services.uiWorkspace,
            }).then((result) => {
              if (result.kind === 'refused') setError(result.reason)
              setBusy(false)
            })
          }
          return React.createElement(AzothStudioView, {
            roster,
            current,
            blank,
            gateText: gateReason(modelState),
            busy,
            error,
            onChoose,
            defaultRow: blank && roster.status === 'ready' ? fallback : undefined,
            manualUrl,
            workspace,
            onNewStudy,
          })
        }
        StudioDock.displayName = 'AzothStudio'

        function ProviderSignIn({ complete, services }) {
          const [providerId, setProviderId] = React.useState(
            providerConfig.length > 0 ? providerConfig[0].id : undefined,
          )
          const [keyValue, setKeyValue] = React.useState('')
          const [busy, setBusy] = React.useState(false)
          const [error, setError] = React.useState(undefined)
          const [directory, setDirectory] = React.useState([])
          React.useEffect(() => {
            let live = true
            services.remote.llm
              .listConfigurableProviders()
              .then((result) => {
                if (live && result && result.ok) setDirectory(result.value)
              })
              .catch(() => {})
            return () => {
              live = false
            }
          }, [services.remote])
          const provider =
            providerConfig.find((item) => item.id === providerId) || providerConfig[0]
          if (!provider) {
            return React.createElement(
              'div',
              { className: 'azoth-signin' },
              React.createElement(
                'p',
                { className: 'azoth-muted' },
                'No provider catalogue was supplied. Configure the provider in DSH Settings → Models.',
              ),
              React.createElement(
                'div',
                { className: 'azoth-actions' },
                React.createElement(
                  'button',
                  {
                    type: 'button',
                    className: 'azoth-button azoth-button-outline',
                    onClick: complete,
                  },
                  'Close',
                ),
              ),
            )
          }
          const onSubmit = (event) => {
            event.preventDefault()
            setBusy(true)
            setError(undefined)
            void saveProvider(
              services.remote,
              provider,
              directoryEntry(directory, provider),
              keyValue,
            ).then((failure) => {
              setBusy(false)
              if (failure) {
                setError(failure)
                return
              }
              setKeyValue('')
              refreshModelDirectories(services)
              complete()
            })
          }
          return React.createElement(AzothSignInView, {
            providers: providerConfig,
            provider,
            keyValue,
            busy,
            error,
            onProvider: setProviderId,
            onKey: setKeyValue,
            onSubmit,
            onLater: complete,
          })
        }
        ProviderSignIn.displayName = 'AzothProviderSignIn'

        ctx.slots.inject('conversation.input.dock', () => {
          ctx.slots.register(
            { name: 'conversation.input.dock', id: 'azoth-key-gate', order: 1000 },
            ComposerGate,
          )
        })
        function WelcomeGate(props) {
          return React.createElement(
            'div',
            { style: { display: 'contents' } },
            React.createElement(AzothHero, { ...props, manualUrl }),
            React.createElement(ProviderSetup),
          )
        }
        WelcomeGate.displayName = 'AzothWelcomeGate'
        ctx.slots.inject('conversation.hero.frame', () => {
          ctx.slots.register(
            { name: 'conversation.hero.frame', id: 'azoth-welcome', order: -100 },
            WelcomeGate,
          )
        })
        ctx.slots.inject('conversation.hero.options', () => {
          ctx.slots.register(
            {
              name: 'conversation.hero.options',
              id: 'azoth-starters',
              order: 100,
              label: 'Azoth starters',
            },
            StartersGate,
          )
        })
        ctx.slots.inject('conversation.input.dock', () => {
          ctx.slots.register(
            {
              name: 'conversation.input.dock',
              id: 'azoth-studio',
              order: 900,
              label: 'Azoth session mode',
            },
            (props) => StudioDock(props, ctx),
          )
        })
        function ProviderSetup() {
          const [visible, setVisible] = React.useState(true)
          React.useEffect(() => {
            let live = true
            const timeout = new Promise((resolve) => setTimeout(() => resolve(undefined), 1500))
            void (async () => {
              try {
                const list =
                  ctx.sessions && ctx.sessions.list
                    ? ctx.sessions.list.getSnapshot()
                    : undefined
                const blank =
                  list && list.byId
                    ? Object.values(list.byId).find(
                        (row) =>
                          row &&
                          row.blank === true &&
                          ((row.retainedBy && row.retainedBy.mainView) ?? 0) > 0,
                      )
                    : undefined
                if (!blank) return
                const directory = ctx.modelDirectories.directoryFor(blank.id)
                if (!directory) return
                await Promise.race([directory.load(), timeout])
                if (!live) return
                const state = directory.store.getSnapshot()
                if (state && state.routable === true) setVisible(false)
              } catch {
                // Keep the picker open: a catalog that cannot be read is not a connected provider.
              }
            })()
            return () => {
              live = false
            }
          }, [])
          if (!visible) return null
          return React.createElement(
            'div',
            { className: 'azoth-modal-mask', role: 'presentation' },
            React.createElement(
              'div',
              {
                className: 'azoth-modal-dialog',
                role: 'dialog',
                'aria-modal': 'true',
                'aria-label': 'Connect a model provider',
              },
              React.createElement(ProviderSignIn, {
                complete: () => setVisible(false),
                services: ctx,
              }),
            ),
          )
        }
        ProviderSetup.displayName = 'AzothProviderSetup'

        function requestId() {
          try {
            return globalThis.crypto?.randomUUID?.() ?? `azoth-${Date.now()}-${Math.random()}`
          } catch {
            return `azoth-${Date.now()}-${Math.random()}`
          }
        }

        function timeZone() {
          try {
            return Intl.DateTimeFormat().resolvedOptions().timeZone
          } catch {
            return 'UTC'
          }
        }

        function useWorkspaceState() {
          return useStore(ctx.workspaces && ctx.workspaces.list)
        }

        function NewStudyDialogSlot() {
          const request = useStore(newStudyRequest)
          const sessions = useStore(ctx.sessions.list)
          const [state, setState] = React.useState({
            step: 'idle',
            busy: false,
            error: '',
            parent: '',
            name: '',
            title: '',
            question: '',
            listing: null,
            browseError: '',
            folderName: '',
          })

          const loadListing = async (path) => {
            try {
              const result = await ctx.remote.directoryPicker.list(
                path,
                new AbortController().signal,
              )
              if (!result || result.ok !== true) {
                throw new Error(
                  (result && result.error && result.error.message) ||
                    'Directory browsing is unavailable.',
                )
              }
              setState((current) => ({
                ...current,
                listing: result.value,
                browseError: '',
                parent: result.value.path,
              }))
            } catch (error) {
              setState((current) => ({
                ...current,
                listing: null,
                browseError:
                  error && error.message ? String(error.message) : 'Directory browsing is unavailable.',
                parent: path || current.parent,
              }))
            }
          }

          React.useEffect(() => {
            if (!request) return undefined
            let live = true
            setState({
              step: 'idle',
              busy: false,
              error: '',
              parent: '',
              name: '',
              title: '',
              question: '',
              listing: null,
              browseError: '',
              folderName: '',
            })
            void (async () => {
              try {
                const result = await ctx.remote.directoryPicker.list(
                  undefined,
                  new AbortController().signal,
                )
                if (!live) return
                if (result && result.ok === true) {
                  setState((current) => ({
                    ...current,
                    listing: result.value,
                    parent: result.value.path,
                  }))
                } else {
                  setState((current) => ({
                    ...current,
                    browseError:
                      (result && result.error && result.error.message) ||
                      'Directory browsing is unavailable.',
                  }))
                }
              } catch (error) {
                if (!live) return
                setState((current) => ({
                  ...current,
                  browseError:
                    error && error.message
                      ? String(error.message)
                      : 'Directory browsing is unavailable.',
                }))
              }
            })()
            return () => {
              live = false
            }
          }, [request])

          const navigate = (path) => {
            void loadListing(path)
          }
          const setName = (value) => {
            setState((current) => ({
              ...current,
              name: value,
              title:
                current.title === '' || current.title === slugFrom(current.name)
                  ? slugFrom(value)
                  : current.title,
            }))
          }
          const createFolder = async () => {
            const folder = state.folderName.trim()
            if (!folder || !state.parent) return
            try {
              const result = await ctx.remote.directoryPicker.createDirectory(state.parent, folder)
              if (result && result.ok === true) {
                setState((current) => ({ ...current, folderName: '' }))
                navigate(result.value)
                return
              }
              if (result && result.error && result.error.code === 'directory-picker/exists') {
                setState((current) => ({ ...current, folderName: '' }))
                navigate(`${state.parent.replace(/\/$/, '')}/${folder}`)
                return
              }
              throw new Error(
                (result && result.error && result.error.message) || 'The folder could not be created.',
              )
            } catch (error) {
              setState((current) => ({
                ...current,
                error: error && error.message ? String(error.message) : 'The folder could not be created.',
              }))
            }
          }
          const create = async () => {
            const parent = state.parent.trim()
            const name = state.name.trim()
            if (!parent || !name) {
              setState((current) => ({ ...current, error: 'Choose a parent folder and a study name.' }))
              return
            }
            if (!/^[a-z0-9][a-z0-9-]*$/.test(name)) {
              setState((current) => ({
                ...current,
                error: 'The study name must be a lowercase slug.',
              }))
              return
            }
            const sessionId =
              (request && request.sessionId) ?? (mainBlankSession(sessions) && mainBlankSession(sessions).id)
            if (sessionId === undefined) {
              setState((current) => ({ ...current, error: 'No session is available for the command.' }))
              return
            }
            const path = `${parent.replace(/\/$/, '')}/${name}`
            setState((current) => ({ ...current, busy: true, step: 'creating', error: '' }))
            try {
              const made = await ctx.remote.directoryPicker.createDirectory(parent, name)
              if (!made || (made.ok !== true && made.error?.code !== 'directory-picker/exists')) {
                throw new Error(
                  (made && made.error && made.error.message) ||
                    `Could not create ${path}`,
                )
              }
              setState((current) => ({ ...current, step: 'scaffolding' }))
              const command = await ctx.remote.commands.execute(
                sessionId,
                `/azoth-study ${JSON.stringify({ path, name, title: state.title.trim() || name })}`,
                [],
              )
              if (!command || command.ok !== true) {
                throw new Error(
                  (command && command.error && command.error.message) ||
                    `The study command failed for ${path}`,
                )
              }
              if (command.value && command.value.kind === 'error') {
                throw new Error(command.value.text || `The study command failed for ${path}`)
              }
              setState((current) => ({ ...current, step: 'adopting' }))
              const workspace = await ctx.workspaces.create({ path })
              const title = state.title.trim() || name
              if (workspace.title !== title) {
                await ctx.workspaces.rename(workspace.workspaceId, title)
              }
              setState((current) => ({ ...current, step: 'starting' }))
              ctx.uiWorkspace.startSession(workspace.workspaceId, {
                agentPreset: 'azoth-planner',
                ...(state.question.trim() ? { prompt: state.question.trim() } : {}),
              })
              newStudyRequest.set(null)
            } catch (error) {
              setState((current) => ({
                ...current,
                busy: false,
                step: 'idle',
                error: error && error.message ? String(error.message) : 'The study workspace failed.',
              }))
            }
          }
          if (!request) return null
          return React.createElement(AzothNewStudyView, {
            state,
            onClose: () => newStudyRequest.set(null),
            actions: {
              navigate,
              setParent: (value) => setState((current) => ({ ...current, parent: value })),
              setName,
              setTitle: (value) => setState((current) => ({ ...current, title: value })),
              setQuestion: (value) => setState((current) => ({ ...current, question: value })),
              setFolderName: (value) => setState((current) => ({ ...current, folderName: value })),
              createFolder,
              create,
            },
          })
        }
        NewStudyDialogSlot.displayName = 'AzothNewStudyDialog'

        function ProjectSlot(props) {
          const list = useStore(ctx.sessions.list)
          const workspaceState = useWorkspaceState()
          const sessionId = props.sessionId
          const rootId = rootSessionId(list, sessionId)
          const project = list?.projectionsBySession?.[rootId]?.values?.azothProject
          const tree = projectTree(list, rootId)
          const timings = {}
          for (const row of tree) {
            timings[row.id] = list?.projectionsBySession?.[row.id]?.values?.subagentTiming
          }
          const team = list?.projectionsBySession?.[rootId]?.values?.agentTeam
          const workspace = workspaceForSession(list?.byId?.[rootId], workspaceState, rootId)
          const treeIds = tree.map((row) => row.id).join(',')
          React.useEffect(() => {
            if (!ctx.sessions || typeof ctx.sessions.refreshProjections !== 'function') return
            void ctx.sessions.refreshProjections(rootId).catch?.(() => {})
            for (const row of tree) {
              void ctx.sessions.refreshProjections(row.id).catch?.(() => {})
            }
          }, [rootId, treeIds])

          const openAgent = (row) => {
            const address = ctx.sessions.subagentAddress?.(row.id)
            ctx.uiWorkspace.openSession(address ?? row.id)
          }
          const interrupt = (row) => {
            void ctx.remote.subagents.interruptByUser(row.id).catch?.(() => {})
          }
          const challenge = async (agentId, text) => {
            const target = challengeTarget(list, rootId, agentId)
            if (!target) return { ok: false, text: 'That agent is not in this project.' }
            try {
              if (target.kind === 'root') {
                const binding = ctx.sessions.binding?.(rootId)
                if (!binding) return { ok: false, text: 'The planner session is not available.' }
                const result = await binding.session.prompt([{ type: 'text', text }], 'queue')
                return result && result.ok
                  ? { ok: true, text: 'Challenge delivered to the planner.' }
                  : {
                      ok: false,
                      text:
                        (result && result.error && result.error.message) ||
                        'The challenge was refused.',
                    }
              }
              const result = await ctx.remote.subagents.prompt({
                requestId: requestId(),
                childSessionId: target.childSessionId,
                delivery: 'queue',
                content: [{ type: 'text', text }],
                clientTimeZone: timeZone(),
              })
              return result && result.ok
                ? { ok: true, text: 'Challenge delivered; open the agent to read the reply.' }
                : {
                    ok: false,
                    text:
                      (result && result.error && result.error.message) ||
                      'That agent cannot take a follow-up; ask the planner to relay.',
                  }
            } catch (error) {
              return {
                ok: false,
                text: error && error.message ? String(error.message) : 'The challenge failed.',
              }
            }
          }
          const sendToPlanner = async (payload) => {
            const binding = ctx.sessions.binding?.(rootId)
            if (!binding) return { ok: false, text: 'The planner session is not available.' }
            const result = await binding.session.prompt(
              [{ type: 'text', text: `azoth-delegate: ${JSON.stringify(payload)}` }],
              'queue',
            )
            return result && result.ok
              ? { ok: true, text: 'Delegation sent to the planner.' }
              : {
                  ok: false,
                  text:
                    (result && result.error && result.error.message) ||
                    'The planner did not accept the delegation.',
                }
          }
          const delegate = async (payload, planOpen) => {
            if (!planOpen) return sendToPlanner(payload)
            try {
              const result = await ctx.remote.commands.execute(
                rootId,
                `/azoth-delegate ${JSON.stringify(payload)}`,
                [],
              )
              if (!result || result.ok !== true) {
                return {
                  ok: false,
                  text:
                    (result && result.error && result.error.message) ||
                    'The delegation command failed.',
                }
              }
              if (result.value && result.value.kind === 'error') {
                return { ok: false, text: result.value.text || 'The delegation was refused.' }
              }
              return {
                ok: true,
                text: (result.value && result.value.text) || 'Delegation recorded.',
              }
            } catch (error) {
              return {
                ok: false,
                text: error && error.message ? String(error.message) : 'The delegation failed.',
              }
            }
          }
          const copyPath = (path) => {
            try {
              const clipboard = globalThis.navigator && globalThis.navigator.clipboard
              if (clipboard && typeof clipboard.writeText === 'function') {
                void clipboard.writeText(path).catch(() => {})
              }
            } catch {
              // The path stays visible in the matrix; copying is a convenience.
            }
          }
          const rootPreset = list?.byId?.[rootId]?.projectionValues?.agentPreset
          return React.createElement(AzothProjectView, {
            project,
            tree,
            timings,
            team,
            workspace,
            workspaces: workspaceList,
            roster: rosterConfig,
            delegationAvailable: !rootPreset || rootPreset === 'azoth-planner',
            onOpenAgent: openAgent,
            onInterrupt: interrupt,
            onChallenge: challenge,
            onDelegate: delegate,
            onSendToPlanner: sendToPlanner,
            onCopyPath: copyPath,
          })
        }
        ProjectSlot.displayName = 'AzothProject'

        function ProjectStripSlot(props) {
          const list = useStore(ctx.sessions.list)
          const workspaceState = useWorkspaceState()
          const rootId = rootSessionId(list, props.sessionId)
          const project = list?.projectionsBySession?.[rootId]?.values?.azothProject
          const tree = projectTree(list, rootId)
          const workspace = workspaceForSession(list?.byId?.[rootId], workspaceState, rootId)
          const contracts = (project && project.contracts) || []
          const counts = {
            agents: tree.length,
            contracts: contracts.length,
            delivered: contracts.filter((contract) =>
              ['delivered', 'carried'].includes(contract.status),
            ).length,
            risks: contracts.filter(
              (contract) =>
                (contract.artefacts || []).some((artefact) => artefact.kind === 'risk-row') &&
                !['delivered', 'carried'].includes(contract.status),
            ).length,
          }
          return React.createElement(AzothProjectStrip, {
            counts,
            workspace,
            onOpen: () => {
              const binding = ctx.uiConversation && ctx.uiConversation.binding
              if (binding) binding(props.sessionId).activate('azoth-project')
            },
          })
        }
        ProjectStripSlot.displayName = 'AzothProjectStrip'

        ctx.slots.inject('conversation.view', () => {
          ctx.slots.register(
            {
              name: 'conversation.view',
              id: 'azoth-project',
              order: 20,
              label: () => 'Project',
            },
            ProjectSlot,
          )
        })
        ctx.slots.inject('conversation.session.header.actions', () => {
          ctx.slots.register(
            {
              name: 'conversation.session.header.actions',
              id: 'azoth-project-strip',
              order: 15,
            },
            ProjectStripSlot,
          )
        })
        ctx.slots.inject('shell.overlay', () => {
          ctx.slots.register(
            { name: 'shell.overlay', id: 'azoth-new-study' },
            NewStudyDialogSlot,
          )
        })
        ctx.slots.inject('sidebar.brand.mark', () => {
          ctx.slots.register({ name: 'sidebar.brand.mark' }, (props) =>
            React.createElement(AzothBrandMark, { ...props, brand: brandConfig }),
          )
        })
        ctx.slots.inject('sidebar.brand.name', () => {
          ctx.slots.register({ name: 'sidebar.brand.name' }, () =>
            React.createElement(AzothBrandName, { brand: brandConfig }),
          )
        })

        globalThis.__AZOTH_INTERNALS__ = {
          gateReason,
          starterHint,
          defaultSelection,
          copyFor,
          startersFor,
          presetOf,
          mainBlankSession,
          modeForSession,
          readRoster,
          refuseReason: refusalReason,
          rootModeRows,
          otherModeRows,
          modeName,
          defaultModeRow,
          chooseMode,
          directoryEntry,
          signInOps,
          saveProvider,
          AzothSignInView,
          AzothHero,
          AzothStarters,
          AzothStudioView,
          workspaceRows,
          workspaceForSession,
          rootSessionId,
          projectTree,
          buildGantt,
          deliverableRows,
          challengeTarget,
          delegationPayload,
          brandTitle,
          azothFirstTitle,
          brandIconHref,
          AzothBrandMark,
          AzothBrandName,
          WorkspaceLine,
          AzothProjectView,
          AzothProjectStrip,
          AzothNewStudyView,
        }
      },
    }
  },
})
