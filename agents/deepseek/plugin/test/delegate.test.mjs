import assert from 'node:assert/strict'
import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'

import { apply } from '../delegate.js'

function contract(overrides = {}) {
  return {
    subject: 'PFD-001',
    lead: 'azoth-lead-draughting',
    question: 'Draw the PFD',
    inputs: [{ name: 'flow', value: 10, unit: 'm3/h', source: 'basis' }],
    artefacts: [
      {
        kind: 'drawing',
        workspace: 'drawings',
        path: 'study/drawings/AZ-FEED-10-PFD-001',
      },
    ],
    acceptance: ['tags reconcile'],
    checker: 'azoth-drawing-checker',
    stop_when: ['DEXPI validation fails'],
    budget: { minutes: 60, calcs: 0, external_commands: 0 },
    ...overrides,
  }
}

function harness({ hasPlan = true, teams } = {}) {
  const commands = new Map()
  const calls = { delegations: [], started: [], spawns: [], tasks: [], updates: [] }
  const service = {
    hasPlan: () => hasPlan,
    config: () => ({
      workspaces: [{ id: 'drawings', stem: true, required: ['svg', 'xml'] }],
    }),
    recordDelegation: (agent, value, projectRoot) => {
      calls.delegations.push({ agent, contract: value, projectRoot })
      return { id: 'C1', message: 'recorded' }
    },
    markStarted: (agent, id, name) => {
      calls.started.push({ id, name })
      return { id, status: 'started' }
    },
  }
  const ctx = {
    commands: {
      register: (definition) => {
        commands.set(definition.name, definition)
        return () => {}
      },
    },
    get: (name) =>
      name === 'azothPlan' ? service : name === 'agentTeams' ? teams : undefined,
    subagents: {
      startActivation: async (spec) => {
        calls.spawns.push(spec)
        return { childId: 'child-1', name: spec.name }
      },
    },
  }
  apply(ctx, { python: '/usr/bin/python3', workspaces: '/tmp/workspaces.toml' })
  return { commands, calls }
}

function invocation(value) {
  return {
    agent: { session: { id: 'root' } },
    rawInput: JSON.stringify(value),
    signal: new AbortController().signal,
  }
}

test('a delegation records the contract, creates the task and spawns the lead', async () => {
  const teams = {
    isEnabled: () => true,
    listTasks: () => [],
    createTask: async (_agent, request) => {
      teams.created = request
      return { id: 'T1', revision: 1, subject: request.subject }
    },
    updateTask: async (_agent, request) => {
      teams.updated = request
      return { id: 'T1' }
    },
  }
  const { commands, calls } = harness({ teams })
  const result = await commands.get('azoth-delegate').handler(
    invocation({ contract: contract(), project_root: 'study' }),
  )
  assert.equal(result.kind, 'success')
  assert.equal(calls.delegations.length, 1)
  assert.equal(calls.delegations[0].projectRoot, 'study')
  assert.equal(calls.spawns.length, 1)
  assert.equal(calls.spawns[0].agentPreset, 'azoth-lead-draughting')
  assert.match(calls.spawns[0].prompt[0].text, /flow = 10 m3\/h/)
  assert.match(calls.spawns[0].prompt[0].text, /study\/drawings\/AZ-FEED-10-PFD-001/)
  assert.match(calls.spawns[0].prompt[0].text, /required files: .*\.svg/)
  assert.equal(calls.started[0].id, 'C1')
  assert.equal(teams.created.subject, 'PFD-001')
  assert.equal(teams.updated.owner, 'child-1')
  assert.match(result.text, /contract C1 delegated/)
})

test('a delegation without an open plan is refused with the fallback instruction', async () => {
  const { commands, calls } = harness({ hasPlan: false })
  const result = await commands.get('azoth-delegate').handler(
    invocation({ contract: contract(), project_root: 'study' }),
  )
  assert.equal(result.kind, 'error')
  assert.match(result.text, /AZOTH_PLAN_REQUIRED/)
  assert.equal(calls.delegations.length, 0)
})

test('a malformed delegation is refused', async () => {
  const { commands } = harness()
  const result = await commands.get('azoth-delegate').handler({
    agent: { session: { id: 'root' } },
    rawInput: 'not json',
    signal: new AbortController().signal,
  })
  assert.equal(result.kind, 'error')
  assert.match(result.text, /JSON object/)
})

test('a packaged study folder is attached without re-scaffolding', async () => {
  const root = await mkdtemp(join(tmpdir(), 'azoth-study-test-'))
  try {
    const existing = join(root, 'old-study')
    await mkdir(existing)
    await writeFile(join(existing, 'manifest.toml'), 'schema = "azoth.feed-package/1"\n')
    const { commands } = harness()
    const attached = await commands
      .get('azoth-study')
      .handler(invocation({ path: existing, name: 'old-study', title: 'Old study' }))
    assert.equal(attached.kind, 'success')
    assert.match(attached.text, /"attached":true/)
    assert.match(attached.text, /"initialized":false/)
  } finally {
    await rm(root, { recursive: true, force: true })
  }
})

test('a non-empty folder without a package is a study conflict', async () => {
  const root = await mkdtemp(join(tmpdir(), 'azoth-study-test-'))
  try {
    const folder = join(root, 'busy')
    await mkdir(folder)
    await writeFile(join(folder, 'notes.txt'), 'not a package\n')
    const { commands } = harness()
    const result = await commands
      .get('azoth-study')
      .handler(invocation({ path: folder, name: 'busy' }))
    assert.equal(result.kind, 'error')
    assert.match(result.text, /AZOTH_STUDY_CONFLICT/)
  } finally {
    await rm(root, { recursive: true, force: true })
  }
})

test('a study path must end with its declared name', async () => {
  const root = await mkdtemp(join(tmpdir(), 'azoth-study-test-'))
  try {
    await mkdir(join(root, 'one'))
    const { commands } = harness()
    const result = await commands
      .get('azoth-study')
      .handler(invocation({ path: join(root, 'one'), name: 'two' }))
    assert.equal(result.kind, 'error')
    assert.match(result.text, /does not end with the study name/)
  } finally {
    await rm(root, { recursive: true, force: true })
  }
})
