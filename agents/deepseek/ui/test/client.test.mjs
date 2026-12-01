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

function load(overrides = {}) {
  let module
  const window = { __ModuleLoader__: { load: (loaded) => (module = loaded) } }
  vm.runInNewContext(SOURCE, { window, console, URL })
  assert.equal(module.id, 'azoth-dsh-ui')
  const slots = new Map()
  const blocks = []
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
    },
    uiWorkspace: { startSession() {} },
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
  const internals = module
    .factory((identifier) => {
      if (identifier === 'react') return React
      throw new Error(`unexpected require: ${identifier}`)
    })
    .apply(ctx)
  return {
    slots,
    ctx,
    blocks,
    internals,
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
})

test('the hero card is neutral and names FEED, screening and Settings → Models', () => {
  const hero = load().entry('conversation.hero.frame', 'azoth-welcome').component
  const tree = hero({ hero: true, children: React.createElement('div', null, 'conversation') })
  const words = text(tree)
  assert.match(words, /Azoth · process engineering/)
  assert.match(words, /FEED here means Front-End Engineering Design/)
  assert.match(words, /By default the demo flowsheet is loaded/)
  assert.match(words, /screening values, not design deliverables/)
  assert.match(words, /DSH Settings → Models/)
  assert.match(words, /composer’s model menu/)
  assert.doesNotMatch(words, /Engineer — paired/)
  assert.doesNotMatch(words, /new-session mode selector/)
  assert.equal(buttons(tree).length, 0)
})

test('the card renders only on the blank home', () => {
  const hero = load().entry('conversation.hero.frame', 'azoth-welcome').component
  assert.equal(hero({ hero: false, children: 'conversation' }), 'conversation')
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
