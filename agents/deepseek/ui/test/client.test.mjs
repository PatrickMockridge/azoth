import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'

const SOURCE = readFileSync(fileURLToPath(new URL('../client.js', import.meta.url)), 'utf8')

const React = {
  createElement(type, props, ...children) {
    return { type, props: props ?? {}, children: children.flat(Infinity) }
  },
  useState(initial) {
    return [typeof initial === 'function' ? initial() : initial, () => {}]
  },
  useEffect() {},
  useMemo(fn) {
    return fn()
  },
  useRef(value) {
    return { current: value }
  },
  useSyncExternalStore(_subscribe, getSnapshot) {
    return getSnapshot()
  },
}

function FakeModal({ open, title, className, children }) {
  if (!open) return null
  return React.createElement(
    'div',
    { role: 'dialog', 'aria-modal': 'true', 'aria-label': title, className },
    children,
  )
}

function FakeButton({ variant, size, icon, className, children, ...rest }) {
  return React.createElement(
    'button',
    { ...rest, className: [variant, className].filter(Boolean).join(' ') },
    icon ?? null,
    children,
  )
}

const primitives = { Modal: FakeModal, Button: FakeButton }

function directory(state) {
  return {
    store: {
      getSnapshot: () => state,
      subscribe: () => () => {},
    },
    load: async () => state,
  }
}

function load(overrides = {}, options = {}) {
  let module
  const window = { __ModuleLoader__: { load: (loaded) => (module = loaded) } }
  vm.runInNewContext(SOURCE, { window, console, URL })
  assert.equal(module.id, 'azoth-dsh-ui')
  const slots = new Map()
  const blocks = []
  const base = {
    slots: {
      inject(_name, register) {
        register()
      },
      register(meta, component) {
        slots.set(meta.name, { meta, component })
        return meta
      },
    },
    uiWorkspace: { startSession() {} },
    sessions: { list: { getSnapshot: () => ({ byId: {} }) } },
    modelDirectories: {
      directoryFor: () => directory({ status: 'ready', routable: false, groups: [] }),
    },
    conversation: { blocks: { set: (sessionId, block) => blocks.push({ sessionId, block }) } },
    remote: {
      credentials: {
        describe: async () => ({ ok: true, value: {} }),
        set: async () => ({ ok: true, value: undefined }),
      },
      settings: { mutate: async () => ({ ok: true, value: {} }) },
    },
    ...overrides,
  }
  const ctx = new Proxy(base, {
    get(target, property) {
      if (property === 'config') throw new Error('ctx.config must not be read')
      return target[property]
    },
  })
  module.factory((identifier) => {
    if (identifier === 'react') return React
    if (identifier === '@deepseek-ai/dsh-client-ui-primitives' && !options.noPrimitives) {
      return primitives
    }
    throw new Error(`unexpected require: ${identifier}`)
  }).apply(ctx)
  return { slots, ctx, blocks }
}

function text(node) {
  if (typeof node === 'string' || typeof node === 'number') return String(node)
  if (Array.isArray(node)) return node.map(text).join(' ')
  if (!node || typeof node !== 'object') return ''
  return text(node.children)
}

function buttons(node, found = []) {
  if (Array.isArray(node)) {
    node.forEach((child) => buttons(child, found))
  } else if (node && typeof node === 'object') {
    if (node.type === 'button') found.push(node)
    buttons(node.children, found)
  }
  return found
}

function invoke(node) {
  const props = { ...node.props }
  if (node.children.length === 1) props.children = node.children[0]
  else if (node.children.length > 1) props.children = node.children
  return node.type(props)
}

function render(node) {
  if (Array.isArray(node)) return node.flatMap(render)
  if (node === null || node === undefined || typeof node !== 'object') return node
  if (typeof node.type === 'function') return render(invoke(node))
  return { ...node, children: (node.children || []).flatMap(render) }
}

function elements(node, predicate, found = []) {
  if (Array.isArray(node)) {
    node.forEach((child) => elements(child, predicate, found))
  } else if (node && typeof node === 'object') {
    if (node.type && predicate(node)) found.push(node)
    elements(node.children, predicate, found)
  }
  return found
}

test('the UI registers the startup setup, key gate, welcome card and starters', () => {
  const { slots } = load()
  assert.deepEqual([...slots.keys()], [
    'shell.overlay',
    'conversation.input.dock',
    'conversation.hero.frame',
    'conversation.hero.options',
  ])
  assert.equal(slots.get('shell.overlay').meta.id, 'azoth-provider-setup')
  assert.equal(slots.get('conversation.input.dock').meta.id, 'azoth-key-gate')
  assert.equal(slots.get('conversation.hero.frame').meta.id, 'azoth-welcome')
  assert.equal(slots.get('conversation.hero.options').meta.id, 'azoth-starters')
})

test('the hero card names the domain, FEED, the screening boundary and the setup dialog', () => {
  const hero = load().slots.get('conversation.hero.frame').component
  const tree = hero({ hero: true, children: React.createElement('div', null, 'conversation') })
  const words = text(tree)
  assert.match(words, /Azoth · process engineering/)
  assert.match(words, /FEED here means Front-End Engineering Design/)
  assert.match(words, /screening values, not design deliverables/)
  assert.match(words, /Engineer — paired/)
  assert.match(words, /new-session mode selector/)
  assert.match(words, /paste its API key/)
  assert.match(words, /endpoint is filled in automatically/)
  assert.match(words, /setup dialog/)
  assert.match(words, /conversation/)
})

test('the card renders only on the blank home', () => {
  const hero = load().slots.get('conversation.hero.frame').component
  assert.equal(hero({ hero: false, children: 'conversation' }), 'conversation')
})

test('gateReason explains the freeze and clears only for a routable model', () => {
  const gate = load().slots.get('conversation.input.dock').component
  assert.equal(gate.gateReason(undefined), 'Checking model providers…')
  assert.equal(gate.gateReason({ status: 'loading', routable: null, groups: [] }), 'Checking model providers…')
  assert.equal(gate.gateReason({ status: 'error', routable: false, groups: [] }), 'The model catalog could not load. Open Settings → Models.')
  assert.equal(
    gate.gateReason({ status: 'ready', routable: false, groups: [] }),
    'No model provider is configured. Open the setup dialog or Settings → Models to connect one.',
  )
  assert.equal(
    gate.gateReason({ status: 'ready', routable: false, groups: [{ id: 'openai' }] }),
    'Choose a model to start.',
  )
  assert.equal(gate.gateReason({ status: 'ready', routable: true, groups: [{ id: 'openai' }] }), undefined)
})

test('a keyed provider starts on its default model, and no key stays blocked', () => {
  const gate = load().slots.get('conversation.input.dock').component
  const state = (overrides) => ({
    status: 'ready',
    routable: false,
    groups: [],
    current: null,
    pending: null,
    ...overrides,
  })
  const pick = (overrides) =>
    JSON.parse(JSON.stringify(gate.defaultSelection(state(overrides)) ?? null))
  assert.deepEqual(
    pick({ groups: [{ id: 'openai', models: [{ id: 'gpt-4o' }, { id: 'gpt-5.5' }] }] }),
    { provider: 'openai', model: 'gpt-5.5' },
  )
  assert.deepEqual(
    pick({ groups: [{ id: 'openai', models: [{ id: 'gpt-4o' }] }] }),
    { provider: 'openai', model: 'gpt-4o' },
  )
  assert.deepEqual(
    pick({
      current: { provider: 'anthropic', model: 'retired-model' },
      groups: [
        { id: 'openai', models: [{ id: 'gpt-4o' }] },
        { id: 'anthropic', models: [{ id: 'claude-sonnet-5' }] },
      ],
    }),
    { provider: 'anthropic', model: 'claude-sonnet-5' },
  )
  assert.equal(pick({ groups: [] }), null)
  assert.equal(
    pick({
      routable: true,
      current: { provider: 'openai', model: 'gpt-4o' },
      groups: [{ id: 'openai', models: [{ id: 'gpt-4o' }] }],
    }),
    null,
  )
  assert.equal(pick({ status: 'loading', routable: null }), null)
})

test('the setup dialog asks for a provider and a key, with the endpoint automatic', () => {
  const gate = load().slots.get('shell.overlay').component
  const tree = render(
    gate.Dialog({
      providerId: 'openai',
      keyValue: '',
      url: 'https://api.openai.com/v1',
      customEndpoint: false,
      busy: false,
      error: undefined,
      onProvider() {},
      onKey() {},
      onUrl() {},
      onToggleEndpoint() {},
      onSubmit() {},
    }),
  )
  const words = text(tree)
  assert.match(words, /Connect a model provider/)
  assert.match(words, /endpoint is filled in for you/)
  assert.match(words, /Endpoint:\s+https:\/\/api\.openai\.com\/v1/)
  assert.match(words, /OpenAI API key/)
  const chips = buttons(tree).filter((button) => 'aria-pressed' in button.props)
  assert.equal(chips.length, 5)
  assert.equal(chips.find((button) => text(button) === 'OpenAI').props['aria-pressed'], true)
  const passwords = elements(tree, (node) => node.props.type === 'password')
  assert.equal(passwords.length, 1)
  assert.equal(passwords[0].props['data-modal-autofocus'], true)
  assert.equal(elements(tree, (node) => node.props.type === 'url').length, 0)
  const submit = buttons(tree).find((button) => button.props.type === 'submit')
  assert.match(text(submit), /Connect OpenAI/)
})

test('the endpoint field appears only under the optional disclosure', () => {
  const gate = load().slots.get('shell.overlay').component
  const tree = render(
    gate.Dialog({
      providerId: 'openai',
      keyValue: '',
      url: 'https://api.openai.com/v1',
      customEndpoint: true,
      busy: false,
      error: undefined,
      onProvider() {},
      onKey() {},
      onUrl() {},
      onToggleEndpoint() {},
      onSubmit() {},
    }),
  )
  const inputs = elements(tree, (node) => node.props.type === 'url')
  assert.equal(inputs.length, 1)
  assert.equal(inputs[0].props.value, 'https://api.openai.com/v1')
  assert.match(text(tree), /Use the default endpoint/)
})

test('the setup keeps an already configured key when the field is blank', () => {
  const gate = load().slots.get('shell.overlay').component
  const tree = render(
    gate.Dialog({
      providerId: 'openai',
      keyValue: '',
      keyConfigured: true,
      url: 'https://api.openai.com/v1',
      customEndpoint: false,
      busy: false,
      error: undefined,
      onProvider() {},
      onKey() {},
      onUrl() {},
      onToggleEndpoint() {},
      onSubmit() {},
    }),
  )
  const words = text(tree)
  assert.match(words, /already saved/)
  const passwords = elements(tree, (node) => node.props.type === 'password')
  assert.equal(passwords[0].props.placeholder, 'Leave blank to keep the saved key')
})

test('the setup still renders when the UI primitives are unavailable', () => {
  const gate = load({}, { noPrimitives: true }).slots.get('shell.overlay').component
  const tree = render(
    gate.Dialog({
      providerId: 'deepseek-official',
      keyValue: '',
      url: 'https://api.deepseek.com/anthropic',
      customEndpoint: false,
      busy: false,
      error: undefined,
      onProvider() {},
      onKey() {},
      onUrl() {},
      onToggleEndpoint() {},
      onSubmit() {},
    }),
  )
  const dialog = elements(tree, (node) => node.props.role === 'dialog')[0]
  assert.ok(dialog)
  assert.match(dialog.props.className, /azoth-setup-dialog/)
  assert.match(text(dialog), /DeepSeek API key/)
  assert.match(text(dialog), /Endpoint:\s+https:\/\/api\.deepseek\.com\/anthropic/)
})

test('the setup writes the endpoint and the pi-ai key reference, never the key', () => {
  const gate = load().slots.get('shell.overlay').component
  assert.deepEqual(
    JSON.parse(
      JSON.stringify(
        gate.configurationOps(
          { ns: 'llm-pi-ai', path: ['providers', 'openai'] },
          'OPENAI_API_KEY',
          'https://gateway.example/v1',
        ),
      ),
    ),
    [
      { op: 'set', path: ['providers', 'openai', 'baseURL'], value: 'https://gateway.example/v1' },
      { op: 'set', path: ['providers', 'openai', 'apiKeyEnv'], value: 'OPENAI_API_KEY' },
    ],
  )
  assert.deepEqual(
    JSON.parse(
      JSON.stringify(
        gate.configurationOps(
          { ns: 'llm-pi-ai', path: ['providers', 'openai'], label: 'OpenAI' },
          'OPENAI_API_KEY',
          'https://api.openai.com/v1',
        ),
      ),
    ),
    [
      { op: 'set', path: ['providers', 'openai', 'baseURL'], value: 'https://api.openai.com/v1' },
      { op: 'set', path: ['providers', 'openai', 'displayName'], value: 'OpenAI' },
      { op: 'set', path: ['providers', 'openai', 'apiKeyEnv'], value: 'OPENAI_API_KEY' },
    ],
  )
  assert.deepEqual(
    JSON.parse(
      JSON.stringify(
        gate.configurationOps(
          { ns: 'llm-deepseek', path: [] },
          'DEEPSEEK_API_KEY',
          'https://api.deepseek.com/anthropic',
        ),
      ),
    ),
    [{ op: 'set', path: ['baseURL'], value: 'https://api.deepseek.com/anthropic' }],
  )
  const serialised = JSON.stringify(
    gate.configurationOps({ ns: 'llm-pi-ai', path: ['providers', 'openai'] }, 'OPENAI_API_KEY', 'https://x'),
  )
  assert.doesNotMatch(serialised, /sk-/)
})

test('the setup accepts http(s) endpoints without credentials, query or fragment', () => {
  const gate = load().slots.get('shell.overlay').component
  assert.equal(gate.validEndpoint('https://api.openai.com/v1'), true)
  assert.equal(gate.validEndpoint('http://localhost:8080/v1'), true)
  assert.equal(gate.validEndpoint('ftp://api.openai.com'), false)
  assert.equal(gate.validEndpoint('https://user:pass@api.openai.com'), false)
  assert.equal(gate.validEndpoint('https://api.openai.com?x=1'), false)
  assert.equal(gate.validEndpoint('https://api.openai.com#frag'), false)
  assert.equal(gate.validEndpoint('not a url'), false)
})

test('three starters fill and submit the composer when routable', () => {
  const starters = load({
    modelDirectories: {
      directoryFor: () => directory({ status: 'ready', routable: true, groups: [{ id: 'openai' }] }),
    },
  }).slots.get('conversation.hero.options').component
  const actions = { draft: '', submits: 0, setDraft(value) { this.draft = value }, submit() { this.submits += 1 } }
  const tree = render(starters({ inputActions: actions, sessionId: 'session-1' }))
  assert.match(text(tree), /Try an azoth question/)
  const found = buttons(tree)
  assert.equal(found.length, 3)
  assert.match(text(found[0]), /Size a pump/)
  assert.match(text(found[1]), /demo separator/)
  assert.match(text(found[2]), /relief and fire/)
  assert.ok(found.every((button) => button.props.disabled === false))
  found[2].props.onClick()
  assert.match(actions.draft, /relief and fire/)
  assert.equal(actions.submits, 1)
})

test('starters are disabled without a routable model or composer actions', () => {
  const blocked = load({
    modelDirectories: {
      directoryFor: () => directory({ status: 'ready', routable: false, groups: [] }),
    },
  }).slots.get('conversation.hero.options').component
  const actions = { setDraft() {}, submit() {} }
  const found = buttons(render(blocked({ inputActions: actions, sessionId: 'session-1' })))
  assert.equal(found.length, 3)
  assert.ok(found.every((button) => button.props.disabled))

  const inert = load().slots.get('conversation.hero.options').component
  const missing = buttons(render(inert({ inputActions: undefined, sessionId: 'session-1' })))
  assert.equal(missing.length, 3)
  assert.ok(missing.every((button) => button.props.disabled))
})
