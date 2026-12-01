let React

const STARTERS = [
  'Size a pump for 100 m³/h of water at 8 bar discharge.',
  'Check the demo separator at its current conditions.',
  'What can azoth calculate for relief and fire cases?',
]

const CARD = {
  title: 'Azoth · process engineering',
  body:
    'Ask in plant terms: pumps, pipes, valves, separators, exchangers, relief, fire or ' +
    'HAZOP. azoth runs the calculation and shows its source and verification.',
  note:
    'FEED here means Front-End Engineering Design. The demo flowsheet is loaded; ' +
    'results are screening values, not design deliverables.',
  mode:
    'For a brief-driven study, choose Engineer — paired in the new-session mode selector; ' +
    'the checker owns the scope and signs the deliverable.',
  setup:
    'First run: connect a model provider and paste its API key in Settings → Models. ' +
    'The endpoint comes from the provider’s DSH catalog; once a key resolves the ' +
    'provider’s default model is selected, and you can change it in the composer’s model menu.',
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
.azoth-list {
  margin: 10px 0 0;
  padding-left: 20px;
  color: var(--dsw-alias-label-secondary);
  font-size: 13px;
  line-height: 1.5;
}
.azoth-starters {
  max-width: 720px;
}
.azoth-starters-title {
  margin: 0 0 2px;
  color: var(--dsw-alias-label-secondary);
  font-size: 13px;
}
.azoth-starter-row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 8px;
}
.azoth-setup-dialog {
  width: min(600px, 100%);
  max-height: 100%;
  padding: 0;
}
.azoth-setup-content {
  display: flex;
  flex-direction: column;
  min-height: 0;
  padding: 28px;
  box-sizing: border-box;
  overflow-y: auto;
  color: var(--dsw-alias-label-primary);
  font: inherit;
}
.azoth-setup-title {
  margin: 0;
  font-size: 20px;
  line-height: 28px;
  font-weight: 500;
  color: var(--dsw-alias-label-primary);
}
.azoth-setup-description {
  margin: 8px 0 0;
  font-size: 14px;
  line-height: 24px;
  color: var(--dsw-alias-label-secondary);
}
.azoth-setup-providers {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  margin-top: 24px;
}
.azoth-setup-provider {
  box-sizing: border-box;
  height: 40px;
  padding: 0 12px;
  border: 0.5px solid var(--dsw-alias-border-l3);
  border-radius: var(--dsw-radius-md);
  background: transparent;
  color: var(--dsw-alias-label-primary);
  font: inherit;
  font-size: 14px;
  line-height: 22px;
  cursor: pointer;
}
.azoth-setup-provider[aria-pressed="true"] {
  border-color: var(--dsw-alias-state-business-primary);
  background: var(--dsw-alias-state-business-tertiary);
}
.azoth-setup-provider:focus-visible {
  outline: none;
  box-shadow: 0 0 0 2px var(--dsw-focus-ring-color, var(--dsw-alias-state-business-primary));
}
.azoth-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 20px;
}
.azoth-field-label {
  display: inline-flex;
  align-items: center;
  gap: 10px;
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
.azoth-endpoint {
  margin: 10px 0 0;
  font-size: 12px;
  line-height: 18px;
  color: var(--dsw-alias-label-tertiary);
  overflow-wrap: anywhere;
}
.azoth-endpoint code {
  font: inherit;
}
.azoth-link {
  padding: 0;
  border: none;
  background: none;
  color: var(--dsw-alias-state-business-primary);
  font: inherit;
  font-size: 12px;
  line-height: 18px;
  cursor: pointer;
  text-decoration: underline;
}
.azoth-error {
  margin: 10px 0 0;
  font-size: 12px;
  line-height: 18px;
  color: var(--dsw-alias-state-error-primary);
}
.azoth-actions {
  display: flex;
  justify-content: flex-end;
  margin-top: 24px;
}
.azoth-footnote {
  margin: 16px 0 0;
  font-size: 12px;
  line-height: 18px;
  color: var(--dsw-alias-label-tertiary);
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
.azoth-button-primary {
  background: var(--dsw-alias-button-primary-fill);
  color: var(--dsw-alias-label-primary-foreground);
}
.azoth-button-primary:hover:not(:disabled) {
  background: var(--dsw-alias-button-primary-hover);
}
.azoth-button-outline {
  border: 0.5px solid var(--dsw-alias-border-l3);
  background: transparent;
  color: var(--dsw-alias-label-primary);
}
.azoth-button-outline:hover:not(:disabled) {
  background: var(--dsw-alias-interactive-bg-hover-solid);
}
.azoth-button:focus-visible {
  outline: none;
  box-shadow: 0 0 0 2px var(--dsw-focus-ring-color, var(--dsw-alias-state-business-primary));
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
  border-radius: var(--dsw-radius-panel);
  background: var(--dsw-alias-bg-layer-2);
  box-shadow: var(--dsw-elevation-prominent);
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

const CHECKING_REASON = 'Checking model providers…'
const NO_KEY_REASON =
  'No model provider is configured. Open Settings → Models to connect one.'
const PICK_MODEL_REASON = 'Choose a model to start.'
const CATALOG_ERROR_REASON =
  'The model catalog could not load. Open Settings → Models.'

function AzothHero({ hero, children }) {
  if (!hero) return children
  return React.createElement(
    'div',
    { style: { display: 'contents' } },
    React.createElement(
      'section',
      { className: 'azoth-hero', 'aria-label': 'Azoth process engineering' },
      React.createElement('strong', { className: 'azoth-hero-title' }, CARD.title),
      React.createElement('p', { className: 'azoth-hero-body' }, CARD.body),
      React.createElement('p', { className: 'azoth-muted' }, CARD.note),
      React.createElement('p', { className: 'azoth-muted' }, CARD.mode),
      React.createElement('p', { className: 'azoth-muted' }, CARD.setup),
      React.createElement(
        'ul',
        { className: 'azoth-list' },
        STARTERS.map((text) => React.createElement('li', { key: text }, text)),
      ),
    ),
    children,
  )
}

function AzothStarters({ inputActions, disabled }) {
  const ready = !disabled && Boolean(inputActions && inputActions.setDraft && inputActions.submit)
  return React.createElement(
    'div',
    { className: 'azoth-starters' },
    React.createElement('div', { className: 'azoth-starters-title' }, 'Try an azoth question'),
    React.createElement(
      'div',
      { className: 'azoth-starter-row' },
      STARTERS.map((text) =>
        React.createElement(
          'button',
          {
            key: text,
            type: 'button',
            className: 'azoth-button azoth-button-outline',
            disabled: !ready,
            onClick: () => {
              if (!ready) return
              inputActions.setDraft(text)
              inputActions.submit()
            },
          },
          text,
        ),
      ),
    ),
  )
}

function gateReason(state) {
  if (!state || state.status === 'idle' || state.status === 'loading') return CHECKING_REASON
  if (state.status === 'error') return CATALOG_ERROR_REASON
  if (state.routable === true) return undefined
  if (!state.groups || state.groups.length === 0) return NO_KEY_REASON
  return PICK_MODEL_REASON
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

window.__ModuleLoader__.load({
  id: 'azoth-dsh-ui',
  factory(require) {
    const react = require('react')
    React = react && react.createElement ? react : react.default
    return {
      inject: ['slots', 'modelDirectories', 'conversation'],
      apply(ctx) {
        installStyles()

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
          return React.createElement(AzothStarters, {
            ...props,
            disabled: gateReason(state) !== undefined,
          })
        }

        ctx.slots.inject('conversation.input.dock', () =>
          ctx.slots.register(
            { name: 'conversation.input.dock', id: 'azoth-key-gate', order: 1000 },
            ComposerGate,
          ),
        )
        ctx.slots.inject('conversation.hero.frame', () =>
          ctx.slots.register(
            { name: 'conversation.hero.frame', id: 'azoth-welcome', order: -100 },
            AzothHero,
          ),
        )
        ctx.slots.inject('conversation.hero.options', () =>
          ctx.slots.register(
            {
              name: 'conversation.hero.options',
              id: 'azoth-starters',
              order: 100,
              label: 'Azoth starters',
            },
            StartersGate,
          ),
        )
      },
    }
  },
})
