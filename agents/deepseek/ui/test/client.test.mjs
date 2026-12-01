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

function directory(state) {
  return {
    store: {
      getSnapshot: () => state,
      subscribe: () => () => {},
    },
    load: async () => state,
  }
}

function load(overrides = {}) {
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
    modelDirectories: {
      directoryFor: () => directory({ status: 'ready', routable: false, groups: [] }),
    },
    conversation: { blocks: { set: (sessionId, block) => blocks.push({ sessionId, block }) } },
    ...overrides,
  }
  const ctx = new Proxy(base, {
    get(target, property) {
      if (property === 'config') throw new Error('ctx.config must not be read')
      return target[property]
    },
  })
  module
    .factory((identifier) => {
      if (identifier === 'react') return React
      throw new Error(`unexpected require: ${identifier}`)
    })
    .apply(ctx)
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

test('the UI registers the key gate, welcome card and starters', () => {
  const { slots } = load()
  assert.deepEqual([...slots.keys()], [
    'conversation.input.dock',
    'conversation.hero.frame',
    'conversation.hero.options',
  ])
  assert.equal(slots.get('conversation.input.dock').meta.id, 'azoth-key-gate')
  assert.equal(slots.get('conversation.hero.frame').meta.id, 'azoth-welcome')
  assert.equal(slots.get('conversation.hero.options').meta.id, 'azoth-starters')
})

test('the UI carries no provider table and no DOM selector', () => {
  assert.doesNotMatch(SOURCE, /const PROVIDERS/)
  assert.doesNotMatch(SOURCE, /data-row-key/)
  assert.doesNotMatch(SOURCE, /New Session/)
  assert.doesNotMatch(SOURCE, /api\.openai\.com/)
})

test('the hero card names the domain, FEED, the screening boundary and Settings → Models', () => {
  const hero = load().slots.get('conversation.hero.frame').component
  const tree = hero({ hero: true, children: React.createElement('div', null, 'conversation') })
  const words = text(tree)
  assert.match(words, /Azoth · process engineering/)
  assert.match(words, /FEED here means Front-End Engineering Design/)
  assert.match(words, /screening values, not design deliverables/)
  assert.match(words, /Engineer — paired/)
  assert.match(words, /new-session mode selector/)
  assert.match(words, /Settings → Models/)
  assert.match(words, /DSH catalog/)
  assert.match(words, /conversation/)
})

test('the card renders only on the blank home', () => {
  const hero = load().slots.get('conversation.hero.frame').component
  assert.equal(hero({ hero: false, children: 'conversation' }), 'conversation')
})

test('gateReason explains the freeze and clears only for a routable model', () => {
  const gate = load().slots.get('conversation.input.dock').component
  assert.equal(gate.gateReason(undefined), 'Checking model providers…')
  assert.equal(
    gate.gateReason({ status: 'loading', routable: null, groups: [] }),
    'Checking model providers…',
  )
  assert.equal(
    gate.gateReason({ status: 'error', routable: false, groups: [] }),
    'The model catalog could not load. Open Settings → Models.',
  )
  assert.equal(
    gate.gateReason({ status: 'ready', routable: false, groups: [] }),
    'No model provider is configured. Open Settings → Models to connect one.',
  )
  assert.equal(
    gate.gateReason({ status: 'ready', routable: false, groups: [{ id: 'openai' }] }),
    'Choose a model to start.',
  )
  assert.equal(
    gate.gateReason({ status: 'ready', routable: true, groups: [{ id: 'openai' }] }),
    undefined,
  )
})

test('a keyed provider starts on its catalog default, and no key stays blocked', () => {
  const gate = load().slots.get('conversation.input.dock').component
  const state = (overrides) => ({
    status: 'ready',
    routable: false,
    groups: [],
    current: null,
    pending: null,
    default: null,
    ...overrides,
  })
  const pick = (overrides) =>
    JSON.parse(JSON.stringify(gate.defaultSelection(state(overrides)) ?? null))
  assert.deepEqual(
    pick({ groups: [{ id: 'openai', models: [{ id: 'gpt-4o' }, { id: 'gpt-5.5' }] }] }),
    { provider: 'openai', model: 'gpt-4o' },
  )
  assert.deepEqual(
    pick({
      default: { provider: 'openai', model: 'gpt-5.5' },
      groups: [{ id: 'openai', models: [{ id: 'gpt-4o' }, { id: 'gpt-5.5' }] }],
    }),
    { provider: 'openai', model: 'gpt-5.5' },
  )
  assert.deepEqual(
    pick({
      default: { provider: 'anthropic', model: 'claude-sonnet-5' },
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

test('three starters fill and submit the composer when routable', () => {
  const starters = load({
    modelDirectories: {
      directoryFor: () =>
        directory({ status: 'ready', routable: true, groups: [{ id: 'openai' }] }),
    },
  }).slots.get('conversation.hero.options').component
  const actions = {
    draft: '',
    submits: 0,
    setDraft(value) {
      this.draft = value
    },
    submit() {
      this.submits += 1
    },
  }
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
