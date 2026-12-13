import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'

const SOURCE = readFileSync(fileURLToPath(new URL('../client.js', import.meta.url)), 'utf8')

const MODE_IDS = [
  'azoth-planner',
  'azoth-engineer',
  'azoth-engineer-checker',
  'azoth-hazop-chair',
  'azoth-intake-clerk',
]

const PROVIDERS = [
  {
    id: 'deepseek-official',
    label: 'DeepSeek',
    ns: 'llm-deepseek',
    path: [],
    ref: 'DEEPSEEK_API_KEY',
    defaultModel: 'deepseek-flash',
    models: ['deepseek-flash', 'deepseek-v4-pro'],
  },
  {
    id: 'openai',
    label: 'OpenAI',
    ns: 'llm-pi-ai',
    path: ['providers', 'openai'],
    ref: 'OPENAI_API_KEY',
    defaultModel: 'gpt-5.5',
    models: ['gpt-5.5'],
  },
  {
    id: 'anthropic',
    label: 'Anthropic',
    ns: 'llm-pi-ai',
    path: ['providers', 'anthropic'],
    ref: 'ANTHROPIC_API_KEY',
    defaultModel: 'claude-sonnet-5',
    models: ['claude-sonnet-5'],
  },
  {
    id: 'moonshotai',
    label: 'Kimi (Moonshot)',
    ns: 'llm-pi-ai',
    path: ['providers', 'moonshotai'],
    ref: 'MOONSHOT_API_KEY',
    defaultModel: 'kimi-k2.6',
    models: ['kimi-k2.6'],
  },
  {
    id: 'minimax',
    label: 'MiniMax',
    ns: 'llm-pi-ai',
    path: ['providers', 'minimax'],
    ref: 'MINIMAX_API_KEY',
    defaultModel: 'MiniMax-M2.7',
    models: ['MiniMax-M2.7'],
  },
]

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

function snapshot(state) {
  return {
    getSnapshot: () => state,
    subscribe: () => () => {},
  }
}

function directory(state) {
  return {
    store: snapshot(state),
    load: async () => state,
  }
}

const STATE = {
  ready: { status: 'ready', routable: true, groups: [{ id: 'deepseek' }] },
  noKey: { status: 'ready', routable: false, groups: [] },
  pick: { status: 'ready', routable: false, groups: [{ id: 'deepseek' }] },
  error: { status: 'error', routable: false, groups: [] },
  loading: { status: 'loading', routable: null, groups: [] },
}

function load(overrides = {}, config = { providers: PROVIDERS }) {
  let module
  const window = { __ModuleLoader__: { load: (loaded) => (module = loaded) } }
  const sandbox = {
    window,
    console,
    URL,
    __AZOTH_PROVIDERS__: config.providers,
    __AZOTH_MANUAL_URL__: config.manualUrl,
    __AZOTH_WORKSPACES__: config.workspaces,
    __AZOTH_ROSTER__: config.roster,
    __AZOTH_BRAND__: config.brand,
  }
  vm.runInNewContext(SOURCE, sandbox)
  assert.equal(module.id, 'azoth-dsh-ui')
  const slots = new Map()
  const blocks = []
  const settingsWrites = []
  const credentialWrites = []
  let ctx
  const base = {
    slots: {
      inject(_name, register) {
        register()
      },
      register(meta, component) {
        const list = slots.get(meta.name) || []
        list.push({ meta, component })
        slots.set(meta.name, list)
        return meta
      },
    },
    modelDirectories: {
      directoryFor: () => directory(STATE.noKey),
    },
    conversation: { blocks: { set: (sessionId, block) => blocks.push({ sessionId, block }) } },
    sessions: { list: snapshot({ ids: [], byId: {} }) },
    remote: {
      agentPresets: {
        list: async () => ({ ok: true, value: { presets: [] } }),
        select: async (_sessionId, presetId) => ({ ok: true, value: presetId }),
      },
      llm: {
        listConfigurableProviders: async () => ({ ok: true, value: [] }),
      },
      session: {
        modelCatalog: async () => ({ ok: true, value: { groups: [] } }),
      },
      settings: {
        mutate: async (ns, ops, revision) => {
          settingsWrites.push({ ns, ops, revision })
          return { ok: true, value: { revision: 1, user: {} } }
        },
      },
      credentials: {
        set: async (ref, value) => {
          credentialWrites.push({ ref, value })
          return { ok: true, value: {} }
        },
        describe: async (refs) => ({
          ok: true,
          value: Object.fromEntries(refs.map((ref) => [ref, { configured: false }])),
        }),
      },
      commands: {
        execute: async () => ({ ok: true, value: { kind: 'success', text: 'ok' } }),
      },
      subagents: {
        prompt: async () => ({ ok: true, value: {} }),
        interruptByUser: async () => ({ ok: true, value: {} }),
      },
      directoryPicker: {
        list: async () => ({
          ok: true,
          value: { path: '/tmp', home: '/tmp', crumbs: [], entries: [], truncated: false },
        }),
        createDirectory: async (parent, name) => ({ ok: true, value: `${parent}/${name}` }),
      },
    },
    uiWorkspace: { startSession() {} },
    uiConversation: { binding: () => ({ activate() {} }) },
    workspaces: {
      list: snapshot({ items: [] }),
      create: async (input) => ({
        workspaceId: 'workspace-1',
        title: 'study',
        path: input.path,
        sessionIds: [],
      }),
      rename: async (workspaceId, title) => ({
        workspaceId,
        title,
        path: '',
        sessionIds: [],
      }),
    },
    inject(_deps, callback) {
      callback(ctx)
    },
    ...overrides,
  }
  ctx = new Proxy(base, {
    get(target, property) {
      if (property === 'config') throw new Error('ctx.config must not be read')
      return target[property]
    },
  })
  const exported = module.factory((identifier) => {
    if (identifier === 'react') return React
    throw new Error(`unexpected require: ${identifier}`)
  })
  exported.apply(ctx)
  const internals = sandbox.__AZOTH_INTERNALS__
  return {
    slots,
    ctx,
    blocks,
    internals,
    inject: exported.inject,
    settingsWrites,
    credentialWrites,
    entries(name) {
      return slots.get(name) || []
    },
    entry(name, id) {
      const found = (slots.get(name) || []).find((item) => item.meta.id === id)
      assert.ok(found, `${name} has no ${id}`)
      return found
    },
  }
}

function text(node) {
  if (typeof node === 'string' || typeof node === 'number') return String(node)
  if (Array.isArray(node)) return node.map(text).join(' ')
  if (!node || typeof node !== 'object') return ''
  return text(node.children)
}

function find(node, predicate) {
  if (Array.isArray(node)) {
    for (const child of node) {
      const match = find(child, predicate)
      if (match !== undefined) return match
    }
    return undefined
  }
  if (!node || typeof node !== 'object') return undefined
  if (predicate(node)) return node
  return find(node.children, predicate)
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

function links(node, found = []) {
  if (Array.isArray(node)) {
    node.forEach((child) => links(child, found))
  } else if (node && typeof node === 'object') {
    if (node.type === 'a') found.push(node)
    links(node.children, found)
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

function roster(rows) {
  return { status: 'ready', rows }
}

const ROSTER = roster([
  { id: 'azoth-planner', name: 'Planner', isDefault: true },
  { id: 'azoth-engineer', name: 'Engineer — solo' },
  { id: 'azoth-engineer-checker', name: 'Engineer — paired (checker + originator)' },
  { id: 'azoth-hazop-chair', name: 'HAZOP study' },
  { id: 'azoth-intake-clerk', name: 'Intake review' },
  { id: 'azoth-lead-piping', name: 'Piping lead' },
  { id: 'azoth-broken', name: 'Broken', broken: 'cannot compose' },
])

test('the UI registers the key gate, welcome card, starters and studio', () => {
  const { entries } = load()
  assert.deepEqual(
    entries('conversation.input.dock').map((item) => item.meta.id).sort(),
    ['azoth-key-gate', 'azoth-studio'],
  )
  assert.equal(entries('conversation.hero.frame')[0].meta.id, 'azoth-welcome')
  assert.equal(entries('conversation.hero.options')[0].meta.id, 'azoth-starters')
  assert.equal(entries('conversation.input.dock')[0].meta.order, 1000)
  assert.equal(
    entries('conversation.input.dock').find((item) => item.meta.id === 'azoth-studio').meta
      .order,
    900,
  )
})

test('the UI does not claim the DSH preset chip or a second module entry', () => {
  const { slots } = load()
  assert.equal(slots.has('conversation.hero.agentPreset'), false)
  assert.doesNotMatch(SOURCE, /conversation\.hero\.agentPreset/)
  assert.equal(SOURCE.match(/__ModuleLoader__\.load/g).length, 1)
  assert.doesNotMatch(SOURCE, /const PROVIDERS/)
  assert.doesNotMatch(SOURCE, /data-row-key/)
  assert.doesNotMatch(SOURCE, /New Session/)
  assert.doesNotMatch(SOURCE, /api\.(openai|deepseek)\.com/)
  assert.doesNotMatch(SOURCE, /patrickmockridge\.github\.io/)
})

const MANUAL = 'https://patrickmockridge.github.io/azoth/manual/using/deepseek-harness.html'

test('the hero and studio link the launcher manual when one is supplied', () => {
  const loaded = load({}, { providers: PROVIDERS, manualUrl: MANUAL })
  const hero = loaded.entry('conversation.hero.frame', 'azoth-welcome').component
  const heroTree = render(
    hero({ hero: true, children: React.createElement('div', null, 'conversation') }),
  )
  const heroLink = links(heroTree).find((node) => node.props.href === MANUAL)
  assert.ok(heroLink)
  assert.equal(heroLink.props.target, '_blank')
  assert.equal(heroLink.props.rel, 'noreferrer')
  assert.match(text(heroLink), /Open the manual/)

  const studioTree = render(
    loaded.internals.AzothStudioView({
      roster: ROSTER,
      current: 'azoth-planner',
      blank: true,
      busy: false,
      onChoose: () => {},
      manualUrl: MANUAL,
    }),
  )
  const studioLink = links(studioTree).find((node) => node.props.href === MANUAL)
  assert.ok(studioLink)
  assert.equal(studioLink.props.target, '_blank')
  assert.equal(studioLink.props.rel, 'noreferrer')
  assert.match(text(studioLink), /Open the manual/)
})

test('no manual URL renders no manual link', () => {
  const hero = load().entry('conversation.hero.frame', 'azoth-welcome').component
  const tree = render(hero({ hero: true, children: 'conversation' }))
  assert.equal(links(tree).length, 0)
})

test('the hero card is neutral and names FEED, screening and Settings → Models', () => {
  const hero = load().entry('conversation.hero.frame', 'azoth-welcome').component
  const tree = render(
    hero({ hero: true, children: React.createElement('div', null, 'conversation') }),
  )
  const words = text(tree)
  assert.match(words, /Azoth · process engineering/)
  assert.match(words, /FEED here means Front-End Engineering Design/)
  assert.match(words, /By default the demo flowsheet is loaded/)
  assert.match(words, /screening values, not design deliverables/)
  assert.match(words, /DSH Settings → Models/)
  assert.match(words, /composer’s model menu/)
  assert.doesNotMatch(words, /Engineer — paired/)
  assert.doesNotMatch(words, /new-session mode selector/)
  assert.doesNotMatch(words, /Size a pump for 100 m³\/h of water/)
})

test('the card renders only on the blank home', () => {
  const hero = load().entry('conversation.hero.frame', 'azoth-welcome').component
  assert.match(text(render(hero({ hero: false, children: 'conversation' }))), /conversation/)
})

test('gateReason gives a distinct reason and location for each freeze', () => {
  const { gateReason } = load().internals
  assert.equal(gateReason(undefined), 'Checking model providers…')
  assert.equal(gateReason(STATE.loading), 'Checking model providers…')
  assert.match(gateReason(STATE.error), /Check the provider and key in DSH Settings → Models/)
  assert.match(gateReason(STATE.noKey), /connect a provider and save its key/)
  assert.match(gateReason(STATE.pick), /composer model menu/)
  assert.equal(gateReason(STATE.ready), undefined)
})

test('starterHint explains each freeze without repeating the gate sentence', () => {
  const { starterHint } = load().internals
  assert.equal(starterHint(STATE.loading, false), 'Checking model providers…')
  assert.equal(starterHint(STATE.error, false), 'Check the provider in DSH Settings → Models.')
  assert.equal(starterHint(STATE.noKey, false), 'Connect a provider in DSH Settings → Models.')
  assert.equal(starterHint(STATE.pick, false), 'Choose a model in the composer.')
  assert.equal(starterHint(STATE.ready, false), 'The composer is not ready yet.')
  assert.equal(starterHint(STATE.ready, true), undefined)
})

test('a keyed provider starts on its catalog default, and no key stays blocked', () => {
  const { defaultSelection } = load().internals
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
    JSON.parse(JSON.stringify(defaultSelection(state(overrides)) ?? null))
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

test('mode copy covers every session root and every entry has a team and starters', () => {
  const { copyFor, startersFor, rootModeRows } = load().internals
  assert.deepEqual(
    rootModeRows(ROSTER).map((row) => row.id),
    MODE_IDS,
  )
  for (const id of MODE_IDS) {
    const copy = copyFor(id)
    assert.ok(copy.summary, `${id} has no summary`)
    assert.ok(copy.team, `${id} has no team`)
    assert.equal(startersFor(id).length, 3, `${id} does not carry three starters`)
  }
  assert.equal(copyFor('azoth-planner').team.includes('reviewer'), true)
  assert.equal(startersFor('azoth-unknown').length, 3)
})

test('the starters follow the mode and fill the composer with the full prompt', () => {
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
  const { entry } = load({
    modelDirectories: { directoryFor: () => directory(STATE.ready) },
    sessions: {
      list: snapshot({
        ids: ['session-1'],
        byId: {
          'session-1': {
            id: 'session-1',
            blank: true,
            projectionValues: { agentPreset: 'azoth-hazop-chair' },
          },
        },
      }),
    },
  })
  const starters = entry('conversation.hero.options', 'azoth-starters').component
  const tree = render(starters({ inputActions: actions, sessionId: 'session-1' }))
  assert.match(text(tree), /Try a question/)
  assert.match(text(tree), /HAZOP the demo/)
  assert.doesNotMatch(text(tree), /Pump sizing/)
  const found = buttons(tree)
  assert.equal(found.length, 3)
  assert.match(found[0].props['aria-label'], /Run a HAZOP/)
  assert.equal(found[0].props.title, found[0].props['aria-label'])
  assert.equal(found[0].props.disabled, false)
  found[0].props.onClick()
  assert.match(actions.draft, /Run a HAZOP on the demo flowsheet/)
  assert.equal(actions.submits, 1)
})

test('disabled starters explain the freeze and point to Settings → Models', () => {
  const cases = [
    [STATE.noKey, /Connect a provider in DSH Settings → Models/],
    [STATE.error, /Check the provider in DSH Settings → Models/],
    [STATE.pick, /Choose a model in the composer/],
  ]
  for (const [state, pattern] of cases) {
    const { entry } = load({ modelDirectories: { directoryFor: () => directory(state) } })
    const starters = entry('conversation.hero.options', 'azoth-starters').component
    const tree = render(starters({ inputActions: { setDraft() {}, submit() {} }, sessionId: 's' }))
    assert.match(text(tree), pattern)
    const found = buttons(tree)
    assert.ok(found.every((button) => button.props.disabled))
    assert.ok(found.every((button) => button.props['aria-describedby'] === 'azoth-starters-hint'))
  }
  const { entry } = load({ modelDirectories: { directoryFor: () => directory(STATE.ready) } })
  const inert = entry('conversation.hero.options', 'azoth-starters').component
  const tree = render(inert({ inputActions: undefined, sessionId: 's' }))
  assert.match(text(tree), /The composer is not ready yet/)
})

test('the studio derives its mode cards from the roster, not a second list', () => {
  const { AzothStudioView } = load().internals
  const tree = AzothStudioView({
    roster: ROSTER,
    current: 'azoth-engineer-checker',
    blank: true,
    busy: false,
    onChoose() {},
    defaultRow: ROSTER.rows[0],
  })
  const words = text(tree)
  assert.match(words, /Engineer — paired/)
  assert.match(words, /Use default \(Planner\)/)
  assert.match(words, /Team: checker/)
  assert.match(words, /DSH preset chip and this panel/)
  assert.match(words, /Other presets in the roster are team roles/)
  const pressed = buttons(tree).filter((button) => button.props['aria-pressed'] === true)
  assert.equal(pressed.length, 1)
  assert.match(text(pressed[0]), /Engineer — paired/)
})

test('the studio takes the current mode from the session projection', () => {
  const { modeForSession, presetOf } = load().internals
  const list = {
    ids: ['blank', 'started'],
    byId: {
      blank: {
        id: 'blank',
        blank: true,
        retainedBy: { mainView: 1 },
        projectionValues: { agentPreset: 'azoth-planner' },
      },
      started: {
        id: 'started',
        blank: false,
        projectionValues: { agentPreset: 'azoth-intake-clerk' },
      },
    },
  }
  assert.equal(modeForSession(list, 'started'), 'azoth-intake-clerk')
  assert.equal(modeForSession(list, 'blank'), 'azoth-planner')
  assert.equal(modeForSession({ ids: [], byId: {} }, 'x'), undefined)
  assert.equal(presetOf({ projectionValues: { agentPreset: null } }), undefined)
})

test('the studio leaves mode selection available when the model gate is blocked', () => {
  const { AzothStudioView } = load().internals
  const tree = AzothStudioView({
    roster: ROSTER,
    current: 'azoth-planner',
    blank: true,
    busy: false,
    gateText: 'No model provider is connected.',
    onChoose() {},
    defaultRow: ROSTER.rows[0],
  })
  assert.ok(buttons(tree).every((button) => button.props.disabled === false))
  assert.match(text(tree), /No model provider is connected/)
})

test('a blank session selects its mode through the preset remote', async () => {
  const calls = []
  const remote = {
    agentPresets: {
      select: async (sessionId, presetId) => {
        calls.push([sessionId, presetId])
        return { ok: true, value: presetId }
      },
    },
  }
  const { chooseMode } = load().internals
  const result = await chooseMode({
    session: { id: 'session-1', blank: true },
    presetId: 'azoth-hazop-chair',
    remote,
    workspace: { startSession() {} },
  })
  assert.equal(result.kind, 'selected')
  assert.deepEqual(calls, [['session-1', 'azoth-hazop-chair']])
})

test('a started session starts a new session in the chosen mode', async () => {
  const started = []
  const { chooseMode } = load().internals
  const result = await chooseMode({
    session: { id: 'session-1', blank: false },
    presetId: 'azoth-intake-clerk',
    remote: { agentPresets: { select: async () => assert.fail('select on a started session') } },
    workspace: { startSession: (workspaceId, options) => started.push([workspaceId, options]) },
  })
  assert.equal(result.kind, 'started')
  assert.equal(started.length, 1)
  assert.equal(started[0][0], undefined)
  assert.equal(started[0][1].agentPreset, 'azoth-intake-clerk')
})

test('a refused selection is an alert with the chip as the next action', async () => {
  const { chooseMode, AzothStudioView } = load().internals
  const result = await chooseMode({
    session: { id: 'session-1', blank: true },
    presetId: 'azoth-planner',
    remote: {
      agentPresets: {
        select: async () => ({ ok: false, error: { code: 'agent-preset/locked' } }),
      },
    },
    workspace: { startSession() {} },
  })
  assert.equal(result.kind, 'refused')
  assert.match(result.reason, /first turn fixed this session’s mode/)
  const tree = AzothStudioView({
    roster: ROSTER,
    current: 'azoth-planner',
    blank: true,
    busy: false,
    error: result.reason,
    onChoose() {},
    defaultRow: ROSTER.rows[0],
  })
  const alert = tree.children.find(
    (child) => child && child.props && child.props.role === 'alert',
  )
  assert.ok(alert)
  assert.match(text(alert), /first turn fixed/)
})

test('the studio offers the default only when the current mode differs', () => {
  const { AzothStudioView } = load().internals
  const base = {
    roster: ROSTER,
    blank: true,
    busy: false,
    onChoose() {},
    defaultRow: ROSTER.rows[0],
  }
  assert.doesNotMatch(
    text(AzothStudioView({ ...base, current: 'azoth-planner' })),
    /Use default/,
  )
  assert.match(
    text(AzothStudioView({ ...base, current: 'azoth-engineer' })),
    /Use default \(Planner\)/,
  )
})

test('the studio renders a started session as a new-session disclosure', () => {
  const { AzothStudioView } = load().internals
  const tree = AzothStudioView({
    roster: ROSTER,
    current: 'azoth-engineer',
    blank: false,
    busy: false,
    onChoose() {},
  })
  const words = text(tree)
  assert.match(words, /Engineer — solo/)
  assert.match(words, /Start a new session in another mode/)
  assert.doesNotMatch(words, /Use default/)
  assert.doesNotMatch(words, /Team: one engineer/)
})

test('readRoster treats an unavailable gateway and an empty roster as unavailable', async () => {
  const { readRoster } = load().internals
  assert.equal((await readRoster(undefined)).status, 'unavailable')
  assert.equal(
    (await readRoster({ agentPresets: { list: async () => ({ ok: true, value: { presets: [] } }) } }))
      .status,
    'unavailable',
  )
  assert.equal(
    (
      await readRoster({
        agentPresets: {
          list: async () => ({
            ok: false,
            error: { code: 'gateway/invocation-unavailable' },
          }),
        },
      })
    ).status,
    'unavailable',
  )
  assert.equal(
    (
      await readRoster({
        agentPresets: { list: async () => ({ ok: false, error: { code: 'gateway/internal' } }) },
      })
    ).status,
    'error',
  )
  const ready = await readRoster({
    agentPresets: {
      list: async () => ({ ok: true, value: { presets: [{ id: 'azoth-planner' }] } }),
    },
  })
  assert.equal(ready.status, 'ready')
  assert.equal(ready.rows.length, 1)
  assert.equal(ready.rows[0].id, 'azoth-planner')
})

test('styles use only DSH theme tokens and no hard-coded colours', () => {
  const style = SOURCE.slice(SOURCE.indexOf('const STYLES = `'), SOURCE.indexOf('`\n\nfunction installStyles'))
  assert.doesNotMatch(style, /#[0-9a-fA-F]{3,8}\b/)
  assert.doesNotMatch(style, /\brgba?\(/)
  assert.doesNotMatch(style, /\bhsla?\(/)
  for (const match of style.matchAll(/var\((--[^,)]+)/g)) {
    assert.match(match[1], /^--dsw-/, `theme token ${match[1]} is not a DSH token`)
  }
})

test('every style class is referenced by the client', () => {
  const style = SOURCE.slice(SOURCE.indexOf('const STYLES = `'), SOURCE.indexOf('`\n\nfunction installStyles'))
  const classes = new Set([...style.matchAll(/\.(azoth-[a-z-]+)/g)].map((match) => match[1]))
  for (const name of classes) {
    assert.ok(
      SOURCE.includes(`'${name}`) || SOURCE.includes(` ${name}`) || SOURCE.includes(`${name} `),
      `${name} is styled but never rendered`,
    )
  }
})

test('the sign-in slot renders the launcher provider table', () => {
  const { AzothSignInView } = load().internals
  const tree = AzothSignInView({
    providers: PROVIDERS,
    provider: PROVIDERS[1],
    keyValue: '',
    busy: false,
    error: undefined,
    onProvider() {},
    onKey() {},
    onSubmit() {},
    onLater() {},
  })
  const words = text(tree)
  assert.match(words, /Connect a model provider/)
  assert.match(words, /OpenAI API key/)
  assert.match(words, /model lists and later changes live in Settings → Models/)
  const found = buttons(tree)
  assert.deepEqual(
    found.map((button) => text(button)),
    ['DeepSeek', 'OpenAI', 'Anthropic', 'Kimi (Moonshot)', 'MiniMax', 'Configure later', 'Connect OpenAI'],
  )
  const pressed = found.filter((button) => button.props['aria-pressed'] === true)
  assert.equal(pressed.length, 1)
  assert.equal(text(pressed[0]), 'OpenAI')
  const input = find(tree, (node) => node.props && node.props.id === 'azoth-signin-key')
  assert.ok(input)
  assert.equal(input.props.type, 'password')
  assert.equal(input.props['data-modal-autofocus'], true)
})

test('the sign-in shows a refusal in the alert role', () => {
  const { AzothSignInView } = load().internals
  const tree = AzothSignInView({
    providers: PROVIDERS,
    provider: PROVIDERS[0],
    keyValue: 'x',
    busy: false,
    error: 'The key could not be stored.',
    onProvider() {},
    onKey() {},
    onSubmit() {},
    onLater() {},
  })
  const alert = find(tree, (node) => node.props && node.props.role === 'alert')
  assert.ok(alert)
  assert.match(text(alert), /could not be stored/)
})

test('signInOps names the pi-ai profile and the adapter endpoint', () => {
  const { signInOps } = load().internals
  const ops = JSON.parse(
    JSON.stringify(
      signInOps(PROVIDERS[1], { defaultBaseURL: 'https://api.openai.com/v1' }),
    ),
  )
  assert.deepEqual(ops, [
    { op: 'set', path: ['providers', 'openai', 'baseURL'], value: 'https://api.openai.com/v1' },
    { op: 'set', path: ['providers', 'openai', 'displayName'], value: 'OpenAI' },
    { op: 'set', path: ['providers', 'openai', 'apiKeyEnv'], value: 'OPENAI_API_KEY' },
  ])
  assert.equal(signInOps(PROVIDERS[0], undefined).length, 0)
})

test('saveProvider writes the profile, then stores the key', async () => {
  const { saveProvider } = load().internals
  const calls = []
  const remote = {
    settings: {
      mutate: async (ns, ops, revision) => {
        calls.push(['settings', ns, ops, revision])
        return { ok: true, value: { revision: 1, user: {} } }
      },
    },
    credentials: {
      set: async (ref, value) => {
        calls.push(['credential', ref, value])
        return { ok: true, value: {} }
      },
    },
  }
  const entry = { provider: 'openai', settingsNs: 'llm-pi-ai', defaultBaseURL: 'https://api.openai.com/v1' }
  assert.equal(await saveProvider(remote, PROVIDERS[1], entry, '  sk-test  '), undefined)
  assert.equal(calls[0][0], 'settings')
  assert.equal(calls[0][1], 'llm-pi-ai')
  assert.equal(calls[0][3], undefined)
  assert.equal(calls[1][0], 'credential')
  assert.equal(calls[1][1], 'OPENAI_API_KEY')
  assert.equal(calls[1][2], 'sk-test')
})

test('saveProvider refuses an empty or unstorable key before writing', async () => {
  const { saveProvider } = load().internals
  const remote = {
    settings: { mutate: async () => assert.fail('settings wrote for a refused key') },
    credentials: { set: async () => assert.fail('credential wrote for a refused key') },
  }
  assert.equal(
    await saveProvider(remote, PROVIDERS[1], undefined, '   '),
    'Enter the provider API key.',
  )
  assert.match(
    await saveProvider(remote, PROVIDERS[1], undefined, 'bad key'),
    /cannot store/,
  )
})

test('directoryEntry joins the provider on its settings namespace', () => {
  const { directoryEntry } = load().internals
  const entry = { provider: 'openai', settingsNs: 'llm-pi-ai' }
  assert.equal(directoryEntry([entry], PROVIDERS[1]), entry)
  assert.equal(directoryEntry([], PROVIDERS[1]), undefined)
  assert.equal(directoryEntry(undefined, PROVIDERS[1]), undefined)
})

const WORKSPACES = {
  drawings: {
    label: 'Drawings',
    root: 'drawings/',
    kinds: ['drawing'],
    stem: true,
    required: ['svg', 'xml'],
    checker: 'azoth-drawing-checker',
    produces: true,
    planner_may_write: false,
  },
  report: {
    label: 'Report',
    root: 'report/',
    kinds: ['report'],
    checker: 'azoth-report-editor',
    produces: true,
    planner_may_write: true,
  },
}

const PROJECT_ROSTER = {
  leads: [{ id: 'azoth-lead-draughting', label: 'Draughting lead' }],
  experts: [],
  checkers: ['azoth-drawing-checker', 'azoth-report-editor'],
  limits: { maxDepth: 2, maxActiveSubagents: 64, maxTasks: 256 },
}

const BRAND = {
  product: 'Azoth',
  tagline: 'Process engineering',
  icon: '<svg xmlns="http://www.w3.org/2000/svg"></svg>',
}

function projectFixture() {
  return {
    schema: 'azoth.project/1',
    projectRoot: 'study',
    plan: { problem: 'Draw the FEED', criteria: ['tags'], riskBand: 'low', decisions: [{ id: 'D1' }] },
    contracts: [
      {
        id: 'C1',
        subject: 'PFD-001',
        lead: 'azoth-lead-draughting',
        question: 'Draw the PFD',
        inputs: [],
        artefacts: [
          {
            kind: 'drawing',
            workspace: 'drawings',
            path: 'study/drawings/AZ-FEED-10-PFD-001',
            checker: 'azoth-drawing-checker',
          },
        ],
        acceptance: [],
        checker: 'azoth-drawing-checker',
        blocked_by: [],
        stop_when: [],
        budget: { minutes: 60, calcs: 0, external_commands: 0 },
        status: 'delivered',
        at: '2026-12-11T10:00:00.000Z',
        startedAt: '2026-12-11T10:01:00.000Z',
        deliveredAt: '2026-12-11T10:30:00.000Z',
      },
    ],
    deliverables: [
      {
        contract: 'C1',
        status: 'delivered',
        at: '2026-12-11T10:30:00.000Z',
        artefacts: [
          {
            kind: 'drawing',
            path: 'study/drawings/AZ-FEED-10-PFD-001',
            checked_by: 'azoth-drawing-checker',
            verdict: 'pass',
            evidence: 'tags reconcile',
          },
        ],
      },
    ],
    signoffs: [],
  }
}

function treeFixture() {
  return {
    byId: {
      root: {
        id: 'root',
        title: 'Planner',
        projectionValues: { agentPreset: 'azoth-planner' },
      },
      lead: {
        id: 'lead',
        title: 'Draughting lead',
        parentSessionId: 'root',
        projectionValues: { agentPreset: 'azoth-lead-draughting' },
      },
    },
  }
}

test('the workspace registry normalizes objects and arrays', () => {
  const { workspaceRows } = load().internals
  assert.equal(workspaceRows(WORKSPACES).length, 2)
  assert.equal(workspaceRows({ workspace: WORKSPACES }).length, 2)
  assert.equal(workspaceRows([{ id: 'drawings', root: 'drawings/' }])[0].id, 'drawings')
  assert.equal(workspaceRows(undefined).length, 0)
})

test('the workspace line resolves the session cwd and title', () => {
  const { workspaceForSession } = load().internals
  const rows = [
    { workspaceId: 'w1', title: 'Study', path: '/studies/one', sessionIds: ['s1'] },
  ]
  const found = workspaceForSession({ cwd: '/studies/one' }, { items: rows }, 's1')
  assert.equal(found.workspaceId, 'w1')
  assert.equal(found.title, 'Study')
  assert.equal(found.path, '/studies/one')
  assert.equal(workspaceForSession({ cwd: '/other' }, { items: rows }, 's2').path, '/other')
})

test('the project tree and root follow the session lineage', () => {
  const { rootSessionId, projectTree } = load().internals
  const list = treeFixture()
  assert.equal(rootSessionId(list, 'lead'), 'root')
  assert.equal(
    JSON.stringify(projectTree(list, 'root').map((row) => [row.id, row.depth])),
    JSON.stringify([
      ['root', 0],
      ['lead', 1],
    ]),
  )
})

test('the Gantt turns contracts into agent lanes and bars', () => {
  const { buildGantt } = load().internals
  const list = treeFixture()
  const tree = [{ ...list.byId.root, depth: 0 }, { ...list.byId.lead, depth: 1 }]
  const gantt = buildGantt(projectFixture(), tree, {}, Date.parse('2026-12-11T11:00:00Z'))
  const lane = gantt.lanes.find((item) => item.id === 'lead')
  assert.ok(lane)
  assert.equal(lane.bars[0].label, 'PFD-001')
  assert.equal(lane.bars[0].status, 'delivered')
  assert.ok(gantt.end > gantt.start)
})

test('the deliverable matrix joins the contract, the checker and the file set', () => {
  const { deliverableRows } = load().internals
  const rows = deliverableRows(projectFixture(), workspaceRowsLocal())
  assert.equal(rows.length, 1)
  assert.equal(rows[0].producer, 'azoth-lead-draughting')
  assert.equal(rows[0].checkedBy, 'azoth-drawing-checker')
  assert.equal(rows[0].verdict, 'pass')
  assert.deepEqual(rows[0].files, [
    'study/drawings/AZ-FEED-10-PFD-001.svg',
    'study/drawings/AZ-FEED-10-PFD-001.xml',
  ])
})

function workspaceRowsLocal() {
  return load().internals.workspaceRows(WORKSPACES)
}

test('a delegation payload fills the workspace root and refuses missing fields', () => {
  const { delegationPayload } = load().internals
  const built = delegationPayload(
    {
      projectRoot: 'study',
      subject: 'PFD-001',
      lead: 'azoth-lead-draughting',
      question: 'Draw the PFD',
      inputs: [{ name: 'flow', value: '10', unit: 'm3/h', source: 'basis' }],
      artefacts: [{ kind: 'drawing', path: 'AZ-FEED-10-PFD-001' }],
      acceptance: 'tags reconcile',
      stopWhen: 'DEXPI invalid',
      blockedBy: '',
      minutes: '60',
      calcs: '0',
      external: '0',
      checker: '',
    },
    WORKSPACES,
  )
  assert.equal(built.ok, true)
  assert.equal(built.payload.contract.artefacts[0].path, 'study/drawings/AZ-FEED-10-PFD-001')
  assert.equal(built.payload.contract.checker, 'azoth-drawing-checker')
  const bad = delegationPayload({ projectRoot: 'study' }, WORKSPACES)
  assert.equal(bad.ok, false)
  assert.match(bad.error, /subject/)
})

test('the challenge target distinguishes the planner from a child', () => {
  const { challengeTarget } = load().internals
  assert.equal(challengeTarget(treeFixture(), 'root', 'root').kind, 'root')
  assert.equal(challengeTarget(treeFixture(), 'root', 'lead').kind, 'child')
  assert.equal(challengeTarget(treeFixture(), 'root', 'missing'), undefined)
})

test('the brand helpers name Azoth and carry the icon', () => {
  const { brandTitle, brandIconHref } = load({ brand: BRAND }).internals
  assert.equal(brandTitle(BRAND), 'Azoth · Process engineering')
  assert.match(brandIconHref(BRAND), /^data:image\/svg\+xml,/)
  assert.equal(brandIconHref({}), undefined)
})

test('a title the runtime writes keeps Azoth first', () => {
  const { azothFirstTitle } = load({ brand: BRAND }).internals
  const azoth = (title) => azothFirstTitle(title, 'Azoth')
  assert.equal(azoth('DeepSeek Harness'), 'Azoth — DeepSeek Harness')
  assert.equal(azoth('Pump sizing — DeepSeek Harness'), 'Azoth — Pump sizing — DeepSeek Harness')
  assert.equal(azoth('Azoth · Process engineering'), 'Azoth · Process engineering')
  assert.equal(azoth(''), 'Azoth')
})

test('the browser entry injects every remote service it reads', () => {
  // **A sub-remote is its own service.** Reading `remote.agentPresets` while only
  // `remote` is injected throws in the real host, and a hand-built ctx cannot see it
  // because the mock answers the property regardless of the declaration.
  const { inject } = load()
  for (const service of [
    'remote',
    'remote.commands',
    'remote.agentPresets',
    'remote.subagents',
    'remote.directoryPicker',
  ]) {
    assert.ok(inject.includes(service), `inject omits ${service}`)
  }
})

test('the UI registers the project view, strip, study dialog and Azoth brand', () => {
  const ui = load({ workspaces: WORKSPACES, roster: PROJECT_ROSTER, brand: BRAND })
  assert.equal(ui.entry('conversation.view', 'azoth-project').meta.label(), 'Project')
  assert.ok(ui.entry('conversation.session.header.actions', 'azoth-project-strip'))
  assert.ok(ui.entry('shell.overlay', 'azoth-new-study'))
  assert.equal(ui.entries('sidebar.brand.mark').length, 1)
  assert.equal(ui.entries('sidebar.brand.name').length, 1)
})

test('the project strip and workspace line render the location and counts', () => {
  const { AzothProjectStrip, WorkspaceLine } = load({
    workspaces: WORKSPACES,
    roster: PROJECT_ROSTER,
    brand: BRAND,
  }).internals
  const strip = render(
    AzothProjectStrip({
      counts: { agents: 2, contracts: 2, delivered: 1, risks: 1 },
      workspace: { path: '/studies/one', title: 'Study' },
      onOpen() {},
    }),
  )
  assert.match(text(strip), /1\/2 delivered/)
  assert.match(text(strip), /\/studies\/one|one/)
  const line = render(
    WorkspaceLine({
      workspace: { path: '/studies/one', title: 'Study' },
      onNewStudy() {},
    }),
  )
  assert.match(text(line), /\/studies\/one/)
  assert.match(text(line), /New study workspace/)
})

test('the project view renders the matrix and the delegation form', () => {
  const { AzothProjectView } = load({
    workspaces: WORKSPACES,
    roster: PROJECT_ROSTER,
    brand: BRAND,
  }).internals
  const list = treeFixture()
  const tree = [
    { ...list.byId.root, depth: 0 },
    { ...list.byId.lead, depth: 1 },
  ]
  const view = render(
    AzothProjectView({
      project: projectFixture(),
      tree,
      timings: {},
      team: { tasks: [] },
      workspace: { path: '/studies/one', title: 'Study' },
      workspaces: workspaceRowsLocal(),
      roster: PROJECT_ROSTER,
      onOpenAgent() {},
      onInterrupt() {},
      onChallenge: async () => ({ ok: true, text: 'sent' }),
      onDelegate: async () => ({ ok: true, text: 'delegated' }),
      onSendToPlanner: async () => ({ ok: true, text: 'sent' }),
      onCopyPath() {},
    }),
  )
  const body = text(view)
  assert.match(body, /study\/drawings\/AZ-FEED-10-PFD-001/)
  assert.match(body, /Deliverables and checks/)
  assert.match(body, /Delegate a work package/)
  assert.match(body, /Challenge an agent/)
})
