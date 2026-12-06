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
`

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

window.__ModuleLoader__.load({
  id: 'azoth-dsh-ui',
  factory(require) {
    const react = require('react')
    React = react && react.createElement ? react : react.default
    return {
      inject: [
        'slots',
        'uiWorkspace',
        'sessions',
        'modelDirectories',
        'conversation',
        'remote',
        'remote.credentials',
        'remote.llm',
        'remote.session',
        'remote.settings',
      ],
      apply(ctx) {
        installStyles()
        const providerConfig = Array.isArray(globalThis.__AZOTH_PROVIDERS__)
          ? globalThis.__AZOTH_PROVIDERS__
          : []
        const manualUrl =
          typeof globalThis.__AZOTH_MANUAL_URL__ === 'string' ? globalThis.__AZOTH_MANUAL_URL__ : ''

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
        }
      },
    }
  },
})
