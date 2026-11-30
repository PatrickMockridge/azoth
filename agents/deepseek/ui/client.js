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
    'First run: choose your model provider and paste its API key in the setup dialog. ' +
    'The endpoint is filled in automatically and the provider’s default model is ' +
    'selected for you; change it in the composer’s model menu.',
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

let Modal
let Button

function FallbackModal({ open, title, className, onClose, children }) {
  if (!open) return null
  return React.createElement(
    'div',
    { className: 'azoth-modal-mask', role: 'presentation', onClick: onClose },
    React.createElement(
      'div',
      {
        className: [className, 'azoth-modal-dialog'].filter(Boolean).join(' '),
        role: 'dialog',
        'aria-modal': 'true',
        'aria-label': title,
        onClick: (event) => event.stopPropagation(),
      },
      children,
    ),
  )
}

function FallbackButton({ variant = 'ghost', size: _size, icon, className, children, ...rest }) {
  return React.createElement(
    'button',
    {
      type: 'button',
      className: ['azoth-button', `azoth-button-${variant}`, className].filter(Boolean).join(' '),
      ...rest,
    },
    icon == null ? null : icon,
    children,
  )
}

const PROVIDERS = [
  {
    id: 'deepseek-official',
    label: 'DeepSeek',
    ns: 'llm-deepseek',
    path: [],
    ref: 'DEEPSEEK_API_KEY',
    url: 'https://api.deepseek.com/anthropic',
    defaultModel: 'deepseek-flash',
  },
  {
    id: 'openai',
    label: 'OpenAI',
    ns: 'llm-pi-ai',
    path: ['providers', 'openai'],
    ref: 'OPENAI_API_KEY',
    url: 'https://api.openai.com/v1',
    defaultModel: 'gpt-5.5',
  },
  {
    id: 'anthropic',
    label: 'Anthropic',
    ns: 'llm-pi-ai',
    path: ['providers', 'anthropic'],
    ref: 'ANTHROPIC_API_KEY',
    url: 'https://api.anthropic.com',
    defaultModel: 'claude-sonnet-5',
  },
  {
    id: 'moonshotai',
    label: 'Kimi',
    ns: 'llm-pi-ai',
    path: ['providers', 'moonshotai'],
    ref: 'MOONSHOT_API_KEY',
    url: 'https://api.moonshot.ai/v1',
    defaultModel: 'kimi-k2.6',
  },
  {
    id: 'minimax',
    label: 'MiniMax',
    ns: 'llm-pi-ai',
    path: ['providers', 'minimax'],
    ref: 'MINIMAX_API_KEY',
    url: 'https://api.minimax.io/anthropic',
    defaultModel: 'MiniMax-M2.7',
  },
]

// The provider whose key the user just saved; the session picker prefers its
// default model over whichever provider group the catalog happens to list first.
let preferredProvider

const CONFIGURED_REFS = [...PROVIDERS.map((provider) => provider.ref), 'AZOTH_DSH_API_KEY']
const LEGAL_API_KEY = /^[\x21-\x7E]+$/
const EMPTY_STATE = { status: 'idle', routable: null, groups: [] }

const CHECKING_REASON = 'Checking model providers…'
const NO_KEY_REASON =
  'No model provider is configured. Open the setup dialog or Settings → Models to connect one.'
const PICK_MODEL_REASON = 'Choose a model to start.'
const CATALOG_ERROR_REASON =
  'The model catalog could not load. Open Settings → Models.'

function AzothHero({ hero, children, setup }) {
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
      React.createElement('p', { className: 'azoth-muted' }, setup || CARD.setup),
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
          Button,
          {
            key: text,
            variant: 'outline',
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
  const preferred = [preferredProvider, state.current && state.current.provider]
  let group
  for (const id of preferred) {
    if (!id) continue
    group = groups.find((item) => item.id === id)
    if (group) break
  }
  if (!group) group = groups[0]
  const meta = PROVIDERS.find((provider) => provider.id === group.id)
  const wanted = meta && meta.defaultModel
  const model = (wanted && group.models.find((item) => item.id === wanted)) || group.models[0]
  if (!model) return undefined
  return { provider: group.id, model: model.id }
}

function configurationOps(provider, keyRef, url) {
  const ops = [{ op: 'set', path: [...provider.path, 'baseURL'], value: url }]
  if (provider.ns === 'llm-pi-ai') {
    if (provider.label) {
      ops.push({ op: 'set', path: [...provider.path, 'displayName'], value: provider.label })
    }
    ops.push({ op: 'set', path: [...provider.path, 'apiKeyEnv'], value: keyRef })
  }
  return ops
}

function validEndpoint(value) {
  let parsed
  try {
    parsed = new URL(value)
  } catch {
    return false
  }
  return (
    (parsed.protocol === 'http:' || parsed.protocol === 'https:') &&
    parsed.username === '' &&
    parsed.password === '' &&
    parsed.search === '' &&
    parsed.hash === ''
  )
}

function SetupDialog({
  providerId,
  keyValue,
  keyConfigured,
  url,
  customEndpoint,
  busy,
  error,
  onProvider,
  onKey,
  onUrl,
  onToggleEndpoint,
  onSubmit,
}) {
  const provider = PROVIDERS.find((item) => item.id === providerId) || PROVIDERS[0]
  return React.createElement(
    Modal,
    {
      open: true,
      headless: true,
      title: 'Connect a model provider',
      onClose: () => {},
      className: 'azoth-setup-dialog',
    },
    React.createElement(
      'div',
      { className: 'azoth-setup-content' },
      React.createElement('h2', { className: 'azoth-setup-title' }, 'Connect a model provider'),
      React.createElement(
        'p',
        { className: 'azoth-setup-description' },
        'Choose a provider and paste its API key. The endpoint is filled in for you; ' +
          'change it only for a proxy or gateway.',
      ),
      React.createElement(
        'div',
        { className: 'azoth-setup-providers', role: 'group', 'aria-label': 'Provider' },
        PROVIDERS.map((item) =>
          React.createElement(
            'button',
            {
              key: item.id,
              type: 'button',
              className: 'azoth-setup-provider',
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
            { className: 'azoth-field-label', htmlFor: 'azoth-setup-key' },
            keyConfigured
              ? `${provider.label} API key (already saved)`
              : `${provider.label} API key`,
          ),
          React.createElement('input', {
            id: 'azoth-setup-key',
            className: 'azoth-input',
            type: 'password',
            autoComplete: 'new-password',
            'data-modal-autofocus': true,
            value: keyValue,
            disabled: busy,
            placeholder: keyConfigured
              ? 'Leave blank to keep the saved key'
              : 'Paste your API key',
            onChange: (event) => onKey(event.target.value),
          }),
        ),
        customEndpoint
          ? React.createElement(
              'div',
              { className: 'azoth-field' },
              React.createElement(
                'label',
                { className: 'azoth-field-label', htmlFor: 'azoth-setup-endpoint' },
                'API endpoint',
              ),
              React.createElement('input', {
                id: 'azoth-setup-endpoint',
                className: 'azoth-input',
                type: 'url',
                value: url,
                disabled: busy,
                onChange: (event) => onUrl(event.target.value),
              }),
              React.createElement(
                'p',
                { className: 'azoth-endpoint' },
                React.createElement(
                  'button',
                  {
                    type: 'button',
                    className: 'azoth-link',
                    disabled: busy,
                    onClick: () => {
                      onUrl(provider.url)
                      onToggleEndpoint()
                    },
                  },
                  'Use the default endpoint',
                ),
              ),
            )
          : React.createElement(
              'p',
              { className: 'azoth-endpoint' },
              'Endpoint: ',
              React.createElement('code', null, provider.url),
              ' ',
              React.createElement(
                'button',
                {
                  type: 'button',
                  className: 'azoth-link',
                  disabled: busy,
                  onClick: onToggleEndpoint,
                },
                'Change',
              ),
            ),
        error
          ? React.createElement('p', { className: 'azoth-error', role: 'alert' }, error)
          : null,
        React.createElement(
          'div',
          { className: 'azoth-actions' },
          React.createElement(
            Button,
            { type: 'submit', variant: 'primary', disabled: busy },
            busy ? 'Connecting…' : `Connect ${provider.label}`,
          ),
        ),
      ),
      React.createElement(
        'p',
        { className: 'azoth-footnote' },
        'Other providers and custom model lists live in Settings → Models.',
      ),
    ),
  )
}

window.__ModuleLoader__.load({
  id: 'azoth-dsh-ui',
  factory(require) {
    const react = require('react')
    React = react && react.createElement ? react : react.default
    let primitives = {}
    try {
      primitives = require('@deepseek-ai/dsh-client-ui-primitives') || {}
    } catch {
      primitives = {}
    }
    // Button is a forwardRef object, not a bare function, so accept either shape.
    Modal = primitives.Modal != null ? primitives.Modal : FallbackModal
    Button = primitives.Button != null ? primitives.Button : FallbackButton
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

        function SetupGate() {
          const [providerId, setProviderId] = React.useState(PROVIDERS[0].id)
          const [keyValue, setKeyValue] = React.useState('')
          const [url, setUrl] = React.useState(PROVIDERS[0].url)
          const [customEndpoint, setCustomEndpoint] = React.useState(false)
          const [busy, setBusy] = React.useState(false)
          const [error, setError] = React.useState(undefined)
          const [visible, setVisible] = React.useState(undefined)
          const [configuredRefs, setConfiguredRefs] = React.useState([])

          React.useEffect(() => {
            let live = true
            void (async () => {
              try {
                const routes = await ctx.remote.llm.listProviders()
                if (!live) return
                if (
                  routes.ok &&
                  routes.value.some((route) => route.id === 'azoth-gateway')
                ) {
                  setVisible(false)
                  return
                }
                const described = await ctx.remote.credentials.describe(CONFIGURED_REFS)
                if (!live) return
                if (described.ok) {
                  setConfiguredRefs(
                    CONFIGURED_REFS.filter(
                      (ref) =>
                        described.value[ref] &&
                        described.value[ref].configured === true,
                    ),
                  )
                }
                const catalog = await ctx.remote.session.modelCatalog()
                if (!live) return
                if (!catalog.ok) {
                  setVisible(false)
                  return
                }
                setVisible(catalog.value.groups.length === 0)
              } catch {
                if (live) setVisible(false)
              }
            })()
            return () => {
              live = false
            }
          }, [])

          React.useEffect(() => {
            if (visible !== true || typeof document === 'undefined') return
            const root = document.getElementById('root')
            if (!root) return
            const previous = root.inert
            root.inert = true
            return () => {
              root.inert = previous
            }
          }, [visible])

          const provider = PROVIDERS.find((item) => item.id === providerId) || PROVIDERS[0]

          const chooseProvider = (id) => {
            const next = PROVIDERS.find((item) => item.id === id) || PROVIDERS[0]
            setProviderId(next.id)
            setUrl(next.url)
            setCustomEndpoint(false)
            setError(undefined)
          }

          const submit = async (event) => {
            event.preventDefault()
            const key = keyValue.trim()
            const endpoint = customEndpoint ? url.trim() : provider.url
            const keyConfigured = configuredRefs.includes(provider.ref)
            if (!keyConfigured && key.length === 0) {
              setError('Enter the provider API key.')
              return
            }
            if (key.length > 0 && !LEGAL_API_KEY.test(key)) {
              setError('The API key contains characters DSH cannot store.')
              return
            }
            if (!validEndpoint(endpoint)) {
              setError('Enter an http(s) API endpoint without credentials, query or fragment.')
              return
            }
            setBusy(true)
            setError(undefined)
            try {
              const written = await ctx.remote.settings.mutate(
                provider.ns,
                configurationOps(provider, provider.ref, endpoint),
                undefined,
              )
              if (!written.ok) {
                setError(written.error.message)
                return
              }
              if (key.length > 0) {
                const stored = await ctx.remote.credentials.set(provider.ref, key)
                if (!stored.ok) {
                  setError(stored.error.message)
                  return
                }
              }
              preferredProvider = provider.id
              setKeyValue('')
              setVisible(false)
            } catch (failure) {
              setError(
                failure && failure.message
                  ? failure.message
                  : 'The provider could not be saved.',
              )
            } finally {
              setBusy(false)
            }
          }

          if (visible !== true) return null
          return React.createElement(SetupDialog, {
            providerId,
            keyValue,
            keyConfigured: configuredRefs.includes(provider.ref),
            url,
            customEndpoint,
            busy,
            error,
            onProvider: chooseProvider,
            onKey: setKeyValue,
            onUrl: setUrl,
            onToggleEndpoint: () => setCustomEndpoint((open) => !open),
            onSubmit: submit,
          })
        }
        SetupGate.Dialog = SetupDialog
        SetupGate.configurationOps = configurationOps
        SetupGate.validEndpoint = validEndpoint

        ctx.slots.inject('shell.overlay', () =>
          ctx.slots.register(
            { name: 'shell.overlay', id: 'azoth-provider-setup', order: -1000 },
            SetupGate,
          ),
        )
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
        // DSH's workspace row click expands the row; the global New Session then
        // uses the current workspace. Remember the row that was clicked so the
        // global button opens the workspace the user chose.
        let chosenWorkspace
        if (typeof document !== 'undefined') {
          document.addEventListener(
            'click',
            (event) => {
              const target = event.target
              if (!target || typeof target.closest !== 'function') return
              const row = target.closest('[data-row-key^="workspace:"]')
              if (row === null) return
              chosenWorkspace = row.getAttribute('data-row-key').slice('workspace:'.length)
            },
            true,
          )
          document.addEventListener(
            'click',
            (event) => {
              if (chosenWorkspace === undefined) return
              const target = event.target
              if (!target || typeof target.closest !== 'function') return
              const button = target.closest('button')
              if (button === null || button.closest('[data-row-key^="workspace:"]') !== null) return
              if (button.innerText.trim() !== 'New Session') return
              event.preventDefault()
              event.stopPropagation()
              ctx.uiWorkspace.startSession(chosenWorkspace)
              chosenWorkspace = undefined
            },
            true,
          )
        }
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
