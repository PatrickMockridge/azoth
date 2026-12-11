// The DSH project commands: a typed delegation and a one-button study workspace.
//
// `/azoth-delegate <json>` records a contract through the guard service, creates the Team
// task, and spawns the chosen lead with the contract rendered as its brief.
// `/azoth-study <json>` validates a study folder, scaffolds the FEED package when it is
// empty, and leaves the workspace adoption/session start to the browser.
//
// It imports nothing from @deepseek-ai/*: the plugin mounts by absolute path. Node
// built-ins and the pure bridge are enough.

import { readdir, stat } from 'node:fs/promises'
import { basename } from 'node:path'

import { runFeedBridge } from './bridge.js'

export const name = 'azoth-delegate'
export const inject = ['commands', 'subagents', 'azothPlan']

const DEFAULT_TIMEOUT_MS = 120_000
const DEFAULT_MAX_OUTPUT_BYTES = 4_194_304

function bridgeConfig(config = {}) {
  if (typeof config.python !== 'string' || config.python === '') {
    throw new Error('azoth-delegate: config.python is required')
  }
  return {
    python: config.python,
    pythonpath: Array.isArray(config.pythonpath) ? config.pythonpath : [],
    cwd: config.cwd,
    timeoutMs: Number(config.timeoutMs) || DEFAULT_TIMEOUT_MS,
    maxOutputBytes: Number(config.maxOutputBytes) || DEFAULT_MAX_OUTPUT_BYTES,
    workspaces: config.workspaces,
  }
}

function parseJson(raw) {
  const value = String(raw ?? '').trim()
  if (!value) throw new Error('the command needs a JSON object')
  let parsed
  try {
    parsed = JSON.parse(value)
  } catch {
    throw new Error('the command needs a JSON object')
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    throw new Error('the command needs a JSON object')
  }
  return parsed
}

function failure(error) {
  const message = error && error.message ? String(error.message) : String(error)
  return { kind: 'error', text: message }
}

function slug(value, fallback = 'delegation') {
  let base = String(value ?? '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 28)
  if (!/^[a-z]/.test(base)) base = `az-${base}`.slice(0, 28)
  return base || fallback
}

function artefactFiles(artefact, workspaces) {
  const workspace = (workspaces ?? []).find((row) => row.id === artefact.workspace)
  if (!workspace?.stem) return []
  return (workspace.required ?? []).map((suffix) => `${artefact.path}.${suffix}`)
}

function brief(contract, workspaces) {
  const lines = [
    `You are the lead for contract ${contract.id}: ${contract.subject}.`,
    '',
    `Question: ${contract.question}`,
    '',
    'Inputs (use these values and units; cite the source):',
    ...contract.inputs.map(
      (input) => `- ${input.name} = ${input.value} ${input.unit} (source: ${input.source})`,
    ),
    '',
    'Artefacts (write only these paths; do not write elsewhere):',
  ]
  for (const artefact of contract.artefacts) {
    lines.push(`- ${artefact.kind} [${artefact.workspace ?? 'unclassified'}]: ${artefact.path}`)
    const files = artefactFiles(artefact, workspaces)
    if (files.length) lines.push(`  required files: ${files.join(', ')}`)
  }
  lines.push('', 'Acceptance:')
  for (const item of contract.acceptance) lines.push(`- ${item}`)
  lines.push('', `Independent checker: ${contract.checker}. Do not sign your own artefact.`)
  lines.push('Stop when:')
  for (const item of contract.stop_when) lines.push(`- ${item}`)
  lines.push(
    '',
    `Budget: ${contract.budget.minutes} minutes, ${contract.budget.calcs} calculations, ` +
      `${contract.budget.external_commands} external commands.`,
    '',
    'Return the artefact paths and the evidence the checker needs. Do not return prose in place',
    'of the artefacts.',
  )
  return lines.join('\n')
}

async function createTeamTask(ctx, agent, contract) {
  const teams = typeof ctx.get === 'function' ? ctx.get('agentTeams') : undefined
  if (!teams || typeof teams.isEnabled !== 'function' || !teams.isEnabled(agent)) return null
  try {
    const tasks = typeof teams.listTasks === 'function' ? teams.listTasks(agent) : []
    const existing = tasks.find(
      (task) => task.subject === contract.subject && task.status !== 'deleted',
    )
    if (existing) return { task: existing, created: false }
    const task = await teams.createTask(agent, {
      subject: contract.subject,
      description: contract.question,
      writeScopes: contract.artefacts.map((artefact) => artefact.path),
    })
    return { task, created: true }
  } catch {
    return null
  }
}

async function assignTask(ctx, agent, task, childSessionId) {
  if (!task) return
  const teams = typeof ctx.get === 'function' ? ctx.get('agentTeams') : undefined
  if (!teams || typeof teams.updateTask !== 'function') return
  try {
    await teams.updateTask(agent, {
      taskId: task.id,
      expectedRevision: task.revision,
      action: 'reassign',
      owner: childSessionId,
    })
  } catch {
    // The board row is a convenience; the contract and the child are the authority.
  }
}

async function delegate(ctx, config, invocation) {
  const plan = typeof ctx.get === 'function' ? ctx.get('azothPlan') : undefined
  if (!plan || typeof plan.recordDelegation !== 'function') {
    return { kind: 'error', text: 'azoth_plan: the planning guard is not mounted' }
  }
  const agent = invocation.agent
  if (!agent) return { kind: 'error', text: 'azoth_plan: no calling agent' }
  let payload
  try {
    payload = parseJson(invocation.rawInput)
  } catch (error) {
    return failure(error)
  }
  const contract = payload.contract
  if (!contract || typeof contract !== 'object' || Array.isArray(contract)) {
    return { kind: 'error', text: 'azoth-delegate: `contract` must be an object' }
  }
  const projectRoot = payload.project_root
  if (!plan.hasPlan(agent)) {
    return {
      kind: 'error',
      text:
        'AZOTH_PLAN_REQUIRED: open the study plan first. The form offers "Start study & ' +
        'delegate", which sends the same payload to the planner; the direct command is ' +
        'available once the plan exists.',
    }
  }
  let recorded
  try {
    recorded = plan.recordDelegation(agent, contract, projectRoot)
  } catch (error) {
    return failure(error)
  }
  const agentName = slug(contract.subject)
  const team = await createTeamTask(ctx, agent, contract)
  let activation
  try {
    activation = await ctx.subagents.startActivation({
      provider: 'spawn',
      label: contract.subject,
      name: agentName,
      agentPreset: contract.lead,
      prompt: [{ type: 'text', text: brief({ ...contract, id: recorded.id }, plan.config().workspaces) }],
      parent: agent,
      signal: new AbortController().signal,
      delivery: 'parent',
    })
  } catch (error) {
    const reason = error && error.message ? String(error.message) : String(error)
    return {
      kind: 'error',
      text:
        `contract ${recorded.id} is recorded but the lead could not be spawned: ${reason}. ` +
        'The existing contractGate can start it from the planner, or fix the preset and retry.',
    }
  }
  try {
    plan.markStarted(agent, recorded.id, activation.name)
  } catch {
    // The spawn happened; a failed marker is a view lag, not a lost delegation.
  }
  await assignTask(ctx, agent, team?.task, activation.childId)
  const warning = team === null ? ' (Team task unavailable)' : ''
  return {
    kind: 'success',
    text:
      `contract ${recorded.id} delegated to ${contract.lead} as ${activation.name}` +
      `${warning}: ${contract.subject}`,
  }
}

async function study(ctx, config, invocation) {
  let payload
  try {
    payload = parseJson(invocation.rawInput)
  } catch (error) {
    return failure(error)
  }
  const path = typeof payload.path === 'string' ? payload.path.trim() : ''
  const studyName = typeof payload.name === 'string' ? payload.name.trim() : ''
  if (!path || !(path.startsWith('/') || /^[A-Za-z]:[\\/]/.test(path))) {
    return { kind: 'error', text: 'azoth-study: `path` must be an absolute directory' }
  }
  if (!/^[a-z0-9][a-z0-9-]*$/.test(studyName)) {
    return { kind: 'error', text: 'azoth-study: `name` must be one lowercase slug' }
  }
  if (basename(path.replaceAll('\\', '/')) !== studyName) {
    return {
      kind: 'error',
      text: `azoth-study: ${path} does not end with the study name "${studyName}"`,
    }
  }
  let info
  try {
    info = await stat(path)
  } catch {
    return { kind: 'error', text: `azoth-study: ${path} does not exist` }
  }
  if (!info.isDirectory()) {
    return { kind: 'error', text: `azoth-study: ${path} is not a directory` }
  }
  let entries
  try {
    entries = await readdir(path)
  } catch (error) {
    const reason = error && error.message ? String(error.message) : String(error)
    return { kind: 'error', text: `azoth-study: cannot read ${path}: ${reason}` }
  }
  const hasManifest = entries.includes('manifest.toml')
  if (!hasManifest && entries.length > 0) {
    return {
      kind: 'error',
      text:
        `AZOTH_STUDY_CONFLICT: ${path} is not empty and has no manifest.toml. ` +
        'Choose a new folder name or an existing FEED package.',
    }
  }
  let initialized = false
  if (!hasManifest) {
    try {
      await runFeedBridge(
        {
          action: 'package',
          command: 'init',
          path,
          case: studyName,
          revision: 'A',
        },
        config,
        { signal: invocation.signal },
      )
      initialized = true
    } catch (error) {
      const reason = error && error.message ? String(error.message) : String(error)
      return { kind: 'error', text: `azoth-study: package init failed for ${path}: ${reason}` }
    }
  }
  return {
    kind: 'success',
    text: `azoth-study-result: ${JSON.stringify({ path, initialized, attached: hasManifest })}`,
  }
}

export function apply(ctx, config = {}) {
  const bridge = bridgeConfig(config)
  ctx.commands.register({
    name: 'azoth-delegate',
    description: 'Record a delegation contract and spawn the named lead with its brief',
    handler: (invocation) => delegate(ctx, bridge, invocation),
  })
  ctx.commands.register({
    name: 'azoth-study',
    description: 'Validate a study folder and scaffold its FEED package when empty',
    handler: (invocation) => study(ctx, bridge, invocation),
  })
}
