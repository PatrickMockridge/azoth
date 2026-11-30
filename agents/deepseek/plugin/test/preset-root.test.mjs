import assert from 'node:assert/strict'
import test from 'node:test'

import { apply } from '../preset-root.js'

function harness({ composed, select } = {}) {
  const listeners = new Map()
  const calls = { select: [] }
  const presets = {
    composedPreset: () => composed,
    select: async (agent, id) => {
      calls.select.push([agent, id])
      if (select) return select(agent, id)
      return id
    },
  }
  const ctx = {
    on: (event, handler) => listeners.set(event, handler),
    get: (name) => (name === 'agentPresets' ? presets : undefined),
  }
  return { ctx, listeners, calls }
}

function created(source = 'startup', origin) {
  return { source, agent: { ctx: {}, session: { header: origin ? { origin } : {} } } }
}

test('apply requires a preset id', () => {
  const { ctx } = harness()
  assert.throws(() => apply(ctx, {}), /config.preset is required/)
})

test('the root startup selects the configured preset', async () => {
  const { ctx, listeners, calls } = harness()
  apply(ctx, { preset: 'azoth-planner' })
  await listeners.get('agent/created')(created('startup'))
  assert.equal(calls.select.length, 1)
  assert.equal(calls.select[0][1], 'azoth-planner')
})

test('a subagent is left to its own composition', async () => {
  const { ctx, listeners, calls } = harness()
  apply(ctx, { preset: 'azoth-planner' })
  await listeners.get('agent/created')(created('startup', 'subagent'))
  assert.equal(calls.select.length, 0)
})

test('resume, compact and clear do not select', async () => {
  const { ctx, listeners, calls } = harness()
  apply(ctx, { preset: 'azoth-planner' })
  for (const source of ['resume', 'compact', 'clear']) {
    await listeners.get('agent/created')(created(source))
  }
  assert.equal(calls.select.length, 0)
})

test('an already composed agent is not rebound', async () => {
  const { ctx, listeners, calls } = harness({ composed: 'azoth-engineer' })
  apply(ctx, { preset: 'azoth-planner' })
  await listeners.get('agent/created')(created('startup'))
  assert.equal(calls.select.length, 0)
})

test('a select rejection propagates', async () => {
  const { ctx, listeners } = harness({
    select: () => {
      throw new Error('agent-preset/locked')
    },
  })
  apply(ctx, { preset: 'azoth-planner' })
  await assert.rejects(listeners.get('agent/created')(created('startup')), /locked/)
})
