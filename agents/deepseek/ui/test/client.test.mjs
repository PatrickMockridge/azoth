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
}

function load() {
  let module
  const window = { __ModuleLoader__: { load: (loaded) => (module = loaded) } }
  vm.runInNewContext(SOURCE, { window, console })
  assert.equal(module.id, 'azoth-dsh-ui')
  const slots = new Map()
  const ctx = new Proxy(
    {
      slots: {
        inject(_name, register) {
          register()
        },
        register(meta, component) {
          const key = meta.key === undefined ? meta.name : meta.name + ':' + meta.key
          slots.set(key, { meta, component })
          return meta
        },
      },
      uiWorkspace: {
        startSession() {},
      },
    },
    {
      get(target, prop) {
        if (prop === 'config') {
          throw new Error('ctx.config is not injectable into a browser plugin')
        }
        return target[prop]
      },
    },
  )
  module.factory(() => React).apply(ctx)
  return slots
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

test('the UI registers a welcome card and a starter list', () => {
  const slots = load()
  assert.deepEqual([...slots.keys()], [
    'conversation.hero.frame',
    'conversation.hero.options',
    'settings.models.provider-card:llm-pi-ai',
    'settings.models.provider-card:llm-deepseek',
  ])
  assert.equal(slots.get('conversation.hero.frame').meta.id, 'azoth-welcome')
  assert.equal(slots.get('conversation.hero.options').meta.id, 'azoth-starters')
})

test('the key prompt names the provider and its env var when keyConfigured is false', () => {
  const prompt = load().get('settings.models.provider-card:llm-pi-ai').component
  const tree = prompt({
    provider: { provider: 'openai', displayName: 'OpenAI' },
    configured: true,
    keyConfigured: false,
  })
  const words = text(tree)
  assert.match(words, /OpenAI/)
  assert.match(words, /OPENAI_API_KEY/)
  assert.match(words, /Settings -> Models/)
})

test('the key prompt is absent when the key is configured or the card is a draft', () => {
  const prompt = load().get('settings.models.provider-card:llm-deepseek').component
  assert.equal(
    prompt({
      provider: { provider: 'deepseek-official', displayName: 'DeepSeek' },
      configured: true,
      keyConfigured: true,
    }),
    null,
  )
  assert.equal(
    prompt({
      provider: { provider: 'deepseek-official', displayName: 'DeepSeek' },
      configured: false,
      keyConfigured: false,
    }),
    null,
  )
  assert.equal(prompt({}), null)
})

test('the hero card names the domain, FEED and the screening boundary', () => {
  const hero = load().get('conversation.hero.frame').component
  const tree = hero({ hero: true, children: React.createElement('div', null, 'conversation') })
  const words = text(tree)
  assert.match(words, /Azoth · process engineering/)
  assert.match(words, /FEED here means Front-End Engineering Design/)
  assert.match(words, /screening values, not design deliverables/)
  assert.match(words, /Settings → Models/)
  assert.match(words, /conversation/)
})

test('the card renders only on the blank home', () => {
  const hero = load().get('conversation.hero.frame').component
  assert.equal(hero({ hero: false, children: 'conversation' }), 'conversation')
})

test('three starters fill and submit the composer', () => {
  const starters = load().get('conversation.hero.options').component
  const actions = { draft: '', submits: 0, setDraft(value) { this.draft = value }, submit() { this.submits += 1 } }
  const tree = starters({ inputActions: actions })
  assert.match(text(tree), /Try an azoth question/)
  const found = buttons(tree)
  assert.equal(found.length, 3)
  assert.match(text(found[0]), /Size a pump/)
  assert.match(text(found[1]), /demo separator/)
  assert.match(text(found[2]), /relief and fire/)
  found[2].props.onClick()
  assert.match(actions.draft, /relief and fire/)
  assert.equal(actions.submits, 1)
})

test('starters are inert without composer actions', () => {
  const starters = load().get('conversation.hero.options').component
  const found = buttons(starters({ inputActions: undefined }))
  assert.equal(found.length, 3)
  assert.ok(found.every((button) => button.props.disabled))
})
