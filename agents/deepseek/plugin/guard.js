// The DSH planning guard: a decision tree over azoth calculations.
//
// It imports nothing from @deepseek-ai/*. `ctx.tools.guard` holds `azoth_calc` while a
// decision is tripped or a review is due; `tools/post-execute` prepends the reason to the
// result; `ctx.systemPrompt` carries the protocol. State is per session in this process,
// and every plan result and every trip or checkpoint banner carries a bounded plan-record
// line for the human and for resume.

export const name = 'azoth-plan'
export const inject = ['tools']

const CATEGORIES = [
  'numerical',
  'validity',
  'evidence',
  'applicability',
  'consistency',
  'feasibility',
  'requirement',
  'budget',
  'judgment',
]
const FALSIFIERS = [
  'error',
  'non_finite',
  'hard_warning',
  'any_warning',
  'out_of_range',
  'intake_refused',
  'intake_hard_gap',
  'manual',
]
const AUTOMATIC = new Set(FALSIFIERS.filter((falsifier) => falsifier !== 'manual'))
const DEFAULT_HARD = ['SOLVER_NOT_CONVERGED', 'TRIVIAL_SOLUTION', 'FALLBACK_TO_INPUT']
const DEFAULT_CATEGORIES = {
  SOLVER_NOT_CONVERGED: 'numerical',
  TRIVIAL_SOLUTION: 'numerical',
  FALLBACK_TO_INPUT: 'numerical',
  OUT_OF_VALID_RANGE: 'validity',
  RANGE_CHECK_SKIPPED: 'validity',
  TRANSITIONAL_FLOW: 'validity',
  MISSING_EVIDENCE: 'evidence',
}
const DEFAULT_POLICY =
  'Open a plan before multi-step work. Record candidates, assumptions and the reason a ' +
  'result changes the decision. A trip holds calculations until the decision is reopened ' +
  'or the assumption is resolved with evidence.'
const SNAPSHOT_MARKER = 'plan-record (guard state; do not edit):'
const MAX_RENDER_BYTES = 65_536
const MAX_CANDIDATES = 12
const MAX_ASSUMPTIONS = 20
const MAX_TOTAL_ASSUMPTIONS = 100
const MAX_DECISIONS = 20
const MAX_STEPS = 100
const MAX_TRIPS = 200
const MAX_PERMITS = 20
const MAX_EXTERNAL_LOG = 60
const MAX_QUESTIONS = 12
const MAX_BASIS = 40
const MAX_FAILURES = 100
const MAX_TARGETS = 10
const MAX_COMPARISONS = 50
const MAX_JOBS = 30
const MAX_DISPENSATIONS = 10
const PERMIT_SCOPES = ['once', 'step', 'session']
const DISPENSATION_LEVELS = ['input', 'route', 'reduce', 'omit']
// The class of the block decides which responses are admissible. An `input` is
// information a source can supply; it cannot rescue a numerical, validity,
// consistency, feasibility or budget block without being the shortcut the class
// forbids. An applicability route must name its branch or give a bound.
const DISPENSATION_MATRIX = {
  numerical: ['route', 'reduce', 'omit'],
  validity: ['route', 'reduce', 'omit'],
  evidence: ['input', 'route', 'reduce', 'omit'],
  applicability: ['route', 'reduce', 'omit'],
  consistency: ['route', 'reduce', 'omit'],
  feasibility: ['route', 'reduce', 'omit'],
  requirement: ['input', 'route', 'reduce', 'omit'],
  budget: ['route', 'reduce', 'omit'],
  judgment: ['input', 'route', 'reduce', 'omit'],
}
const DISPENSATION_STAGES = ['propose', 'grant', 'decline', 'close']
const DISPENSATION_DISPOSITIONS = ['closed', 'carried', 'falsified']
const SOURCE_KINDS = ['published', 'databank', 'measured', 'user', 'judgment']
const DISPENSATION_MODES = ['ask', 'deny']
const FILE_WRITE_TOOLS = new Set(['write', 'edit', 'apply_patch', 'multi_edit'])
const PROTECTED_WRITE_PREFIXES = [
  'crates/',
  'python/src/azoth/',
  'specs/models/',
  'specs/schema/',
  'data/components/',
  'validation/neqsim/',
]
const STEP_KINDS = [
  'lookup',
  'thermo',
  'steady',
  'transport',
  'transient',
  'field',
  'solver',
  'check',
  'report',
]
const STEP_STATUSES = ['active', 'done', 'failed']
const FIDELITIES = ['thermo', 'steady', 'transient', 'field', 'olga']
const PRIORITIES = ['primary', 'secondary']
const BASIS_CHECKS = [
  'flow',
  'diameter',
  'pressure_drop',
  'composition',
  'units',
  'gauge',
  'consistency',
]
const BASIS_VERDICTS = ['pass', 'warn', 'fail']
const REQUIRED_BASIS = {
  thermo: ['composition', 'consistency'],
  steady: ['composition', 'consistency'],
  transport: ['flow', 'diameter', 'pressure_drop', 'composition', 'consistency'],
  transient: ['flow', 'diameter', 'pressure_drop', 'composition', 'consistency'],
  field: ['flow', 'diameter', 'pressure_drop', 'composition', 'consistency'],
  solver: ['flow', 'diameter', 'pressure_drop', 'composition', 'consistency'],
  olga: ['flow', 'diameter', 'pressure_drop', 'composition', 'consistency'],
}
const RISK_FACTORS = [
  'closed_balances',
  'cross_domain_coupling',
  'unverified_models',
  'contractual_traceability',
  'basis_feasibility',
]
const RISK_BANDS = ['low', 'medium', 'high']
const SIGNOFF_STAGES = ['pre-delegation', 'pre-report']
const SIGNOFF_VERDICTS = ['pass', 'hold']
const FINDING_SEVERITIES = ['blocking', 'advisory']
const MAX_SIGNOFFS = 20
const MAX_FINDINGS = 50
const REPORT_WRITE_PREFIX = 'report/'
const MAX_CONTRACTS = 40
const MAX_DELIVERABLES = 120
const CONTRACT_KINDS = [
  'drawing',
  'calculation-sheet',
  'data-analysis',
  'figure',
  'economics-table',
  'risk-row',
  'report',
  'package',
]
const CONTRACT_STATUSES = ['open', 'started', 'partial', 'delivered', 'carried']
const DELIVERABLE_STATUSES = ['partial', 'delivered', 'carried']
const DEFAULT_CHECKERS = [
  'azoth-drawing-checker',
  'azoth-calculation-checker',
  'azoth-report-editor',
  'azoth-data-scientist',
  'azoth-data-visualiser',
  'azoth-reviewer',
  'azoth-planner-assistant',
]
const PRODUCER_FOLDERS = [
  'drawings/',
  'calculations/',
  'data/',
  'model/',
  'economics/',
  'risks/',
  'hazop/',
]

// ---------------------------------------------------------------------------------------
// deliverable workspaces
//
// One registry binds a contract artefact kind to a study-folder root, a naming rule, the
// file set a stem stands for, and the independent checker. The launcher passes the parsed
// agents/deepseek/workspaces.toml as cfg.workspaces; the guard owns the kind coverage check
// so the JS enum and the TOML cannot drift silently.

const PASSTHROUGH_SCHEMA = { parse: (value) => value }

function cleanWorkspacePath(value, field) {
  if (typeof value !== 'string' || !value.trim()) {
    throw new Error(`azoth-plan: ${field} must be a non-empty string`)
  }
  const path = value.trim().replaceAll('\\', '/').replace(/^\.\//, '')
  if (path.startsWith('/') || /^[A-Za-z]:\//.test(path) || path.split('/').includes('..')) {
    throw new Error(`azoth-plan: ${field} must be a relative path without ".."`)
  }
  return path
}

function normalizeWorkspaces(raw, checkers) {
  if (raw === undefined || raw === null) return null
  if (typeof raw !== 'object' || Array.isArray(raw)) {
    throw new Error('azoth-plan: workspaces must be a table')
  }
  const source =
    raw.workspace && typeof raw.workspace === 'object' && !Array.isArray(raw.workspace)
      ? raw.workspace
      : raw
  const rows = []
  const kindOwner = new Map()
  for (const [idValue, item] of Object.entries(source)) {
    const id = String(idValue)
    if (!item || typeof item !== 'object' || Array.isArray(item)) {
      throw new Error(`azoth-plan: workspace.${id} must be a table`)
    }
    const produces = item.produces !== false
    const rootValue = item.root === undefined ? '' : item.root
    if (typeof rootValue !== 'string') {
      throw new Error(`azoth-plan: workspace.${id}.root must be a string`)
    }
    const root = rootValue === '' ? '' : cleanWorkspacePath(rootValue, `workspace.${id}.root`)
    if (root !== '' && !root.endsWith('/')) {
      throw new Error(`azoth-plan: workspace.${id}.root must end with "/"`)
    }
    const kinds = Array.isArray(item.kinds) ? item.kinds.map(String) : []
    if (!produces && kinds.length) {
      throw new Error(`azoth-plan: workspace.${id} is an input workspace and cannot own kinds`)
    }
    for (const kind of kinds) {
      if (!CONTRACT_KINDS.includes(kind)) {
        throw new Error(`azoth-plan: workspace.${id} names unknown kind "${kind}"`)
      }
      if (kindOwner.has(kind)) {
        throw new Error(
          `azoth-plan: kind "${kind}" is claimed by ${kindOwner.get(kind)} and ${id}`,
        )
      }
      kindOwner.set(kind, id)
    }
    const checker = item.checker === undefined ? null : String(item.checker)
    if (produces && kinds.length) {
      if (!checker) throw new Error(`azoth-plan: workspace.${id} needs a checker`)
      if (!checkers.includes(checker)) {
        throw new Error(
          `azoth-plan: workspace.${id}.checker "${checker}" is not a configured deliverable checker`,
        )
      }
    }
    let naming = null
    if (item.naming !== undefined) {
      naming = String(item.naming)
      try {
        new RegExp(naming)
      } catch {
        throw new Error(`azoth-plan: workspace.${id}.naming is not a valid regular expression`)
      }
    }
    rows.push({
      id,
      label: typeof item.label === 'string' ? item.label : id,
      root,
      kinds,
      stem: item.stem === true,
      naming,
      required: Array.isArray(item.required)
        ? item.required.map(String).filter((suffix) => suffix.length > 0)
        : [],
      files: Array.isArray(item.files)
        ? item.files.map(String).filter((file) => file.length > 0)
        : [],
      checker,
      planner_may_write: item.planner_may_write === true,
      produces,
      skill: typeof item.skill === 'string' ? item.skill : null,
    })
  }
  for (const kind of CONTRACT_KINDS) {
    if (!kindOwner.has(kind)) {
      throw new Error(`azoth-plan: no workspace owns contract kind "${kind}"`)
    }
  }
  return rows
}

function workspaceForKind(workspaces, kind) {
  return (workspaces ?? []).find((row) => row.kinds.includes(kind)) ?? null
}

function workspaceForPath(workspaces, projectRoot, path) {
  if (!workspaces || !path) return null
  const root = projectRoot ? `${projectRoot}/` : ''
  if (root && !path.startsWith(root)) return null
  const relative = root ? path.slice(root.length) : path
  for (const row of workspaces) {
    if (row.root === '' && row.files.includes(relative)) return row
  }
  let best = null
  for (const row of workspaces) {
    if (row.root === '') continue
    if (relative.startsWith(row.root) && (!best || row.root.length > best.root.length)) {
      best = row
    }
  }
  return best
}

function workspaceNamingMatches(row, relative) {
  if (!row?.naming) return true
  const name = relative.slice(row.root.length)
  return new RegExp(row.naming).test(name)
}

function workspaceCovers(row, artefact, path) {
  if (!row || !artefact) return false
  if (path === artefact.path) return true
  if (artefact.path.endsWith('/')) return path.startsWith(artefact.path)
  if (!row.stem) return false
  const prefix = `${artefact.path}.`
  if (!path.startsWith(prefix)) return false
  return row.required.includes(path.slice(prefix.length))
}

function rootSessionOf(session, sessions) {
  let current = session
  const seen = new Set()
  while (current && current.header?.parentSession) {
    if (!current.id || seen.has(current.id)) break
    seen.add(current.id)
    const parent = sessions?.get?.(current.header.parentSession)
    if (!parent) break
    current = parent
  }
  return current ?? session
}

function projectPlanFor(session, sessions, planFor) {
  if (!session) return null
  const root = rootSessionOf(session, sessions)
  return planFor(root)
}

function isRootSession(session) {
  return Boolean(session) && !session.header?.parentSession
}

function ancestorContract(session, project, sessions) {
  if (!session || !project) return null
  const contracts = project.contracts ?? []
  let current = session
  const seen = new Set()
  while (current) {
    if (current.id) {
      if (seen.has(current.id)) break
      seen.add(current.id)
    }
    const preset = current.header?.agentPreset
    if (preset) {
      const contract = contracts.find(
        (item) => item.lead === preset && ['open', 'started', 'partial'].includes(item.status),
      )
      if (contract) return contract
    }
    const parentId = current.header?.parentSession
    if (!parentId) break
    const parent = sessions?.get?.(parentId)
    if (!parent) break
    current = parent
  }
  return null
}

function relativeWritePath(session, projectRoot, raw) {
  if (!raw) return null
  let path = raw.trim().replaceAll('\\', '/').replace(/^\.\//, '')
  const cwd = session?.header?.cwd
  if (path.startsWith('/') || /^[A-Za-z]:\//.test(path)) {
    if (!cwd) return null
    const base = cwd.replaceAll('\\', '/').replace(/\/$/, '')
    const root = projectRoot ? `${base}/${projectRoot}` : base
    if (path.startsWith(`${root}/`)) path = path.slice(root.length + 1)
    else if (path.startsWith(`${base}/`)) path = path.slice(base.length + 1)
    else return null
  }
  if (path.split('/').includes('..')) return null
  return path
}

const OUTPUT_SCHEMA = { type: 'object', additionalProperties: true }

let sequence = 0
const plans = new Map()
//: exec -> {permitId, command, mode} for a bash call the pre-execute stage let through.
const externalRuns = new WeakMap()
//: exec -> {id} for an azoth_plan grant the pre-execute stage asked the user to approve.
const dispensationAsks = new WeakMap()

function nextSequence() {
  sequence += 1
  return sequence
}

function now() {
  return new Date().toISOString()
}

function uuid() {
  try {
    return globalThis.crypto?.randomUUID?.() ?? `azoth-plan-${nextSequence()}`
  } catch {
    return `azoth-plan-${nextSequence()}`
  }
}

function content(text) {
  const value = String(text ?? '')
  if (Buffer.byteLength(value) <= MAX_RENDER_BYTES) return [{ type: 'text', text: value }]
  return [
    {
      type: 'text',
      text: `${value.slice(0, MAX_RENDER_BYTES)}\n... truncated; call azoth_plan status for the record`,
    },
  ]
}

function has(object, key) {
  return Object.prototype.hasOwnProperty.call(object, key)
}

function normalizeConfig(config = {}) {
  const hard = Array.isArray(config.hardWarningCodes)
    ? config.hardWarningCodes
    : DEFAULT_HARD
  const categories = {}
  for (const [code, category] of Object.entries(DEFAULT_CATEGORIES)) {
    categories[code] = category
  }
  for (const [code, category] of Object.entries(config.warningCategories ?? {})) {
    if (typeof category === 'string' && CATEGORIES.includes(category)) {
      categories[code] = category
    }
  }
  const riskRaw = config.risk && typeof config.risk === 'object' ? config.risk : null
  let risk = {
    enabled: false,
    factors: RISK_FACTORS,
    assistant: 'azoth-planner-assistant',
    lowMax: 2,
    mediumMax: 3,
    omittedBand: 'high',
    preDelegationBands: RISK_BANDS,
    coValidationBands: ['high'],
    preReportBands: ['medium', 'high'],
    closureBands: ['high'],
    plannerLeads: [],
  }
  if (riskRaw && riskRaw.enabled !== false) {
    const factors =
      Array.isArray(riskRaw.factors) && riskRaw.factors.length
        ? riskRaw.factors.map(String)
        : RISK_FACTORS
    const lowMax = integer(riskRaw.lowMax, 2, 1, 4)
    const mediumMax = integer(riskRaw.mediumMax, Math.max(lowMax + 1, 3), lowMax + 1, 5)
    const bands = (value, fallback) =>
      Array.isArray(value) ? value.filter((band) => RISK_BANDS.includes(band)) : fallback
    risk = {
      enabled: true,
      factors,
      assistant:
        typeof riskRaw.assistant === 'string' && riskRaw.assistant
          ? riskRaw.assistant
          : 'azoth-planner-assistant',
      lowMax,
      mediumMax,
      omittedBand: RISK_BANDS.includes(riskRaw.omittedBand) ? riskRaw.omittedBand : 'high',
      preDelegationBands: bands(riskRaw.preDelegationBands, RISK_BANDS),
      coValidationBands: bands(riskRaw.coValidationBands, ['high']),
      preReportBands: bands(riskRaw.preReportBands, ['medium', 'high']),
      closureBands: bands(riskRaw.closureBands, ['high']),
      plannerLeads: Array.isArray(riskRaw.plannerLeads)
        ? riskRaw.plannerLeads.map(String)
        : [],
    }
  }
  const deliverableCheckers =
    Array.isArray(config.deliverableCheckers) && config.deliverableCheckers.length
      ? config.deliverableCheckers.map(String)
      : DEFAULT_CHECKERS
  return {
    policy: typeof config.policy === 'string' && config.policy.trim() ? config.policy : DEFAULT_POLICY,
    requirePlanAfter: integer(config.requirePlanAfter, 1, 0, 1000),
    minimumCandidates: integer(config.minimumCandidates, 2, 2, MAX_CANDIDATES),
    reviewAfterCalcs: integer(config.reviewAfterCalcs, 6, 0, 1000),
    hardCodes: new Set(hard.filter((code) => typeof code === 'string')),
    categories,
    resolveRequiresCleanCalc: config.resolveRequiresCleanCalc === true,
    externalCompute: ['ask', 'deny', 'allow'].includes(config.externalCompute)
      ? config.externalCompute
      : 'ask',
    dispensation: DISPENSATION_MODES.includes(config.dispensation)
      ? config.dispensation
      : 'ask',
    gateSanctionedBridge: config.gateSanctionedBridge !== false,
    reviewAfterMinutes: integer(config.reviewAfterMinutes, 30, 0, 10_080),
    failureTripAfter: integer(config.failureTripAfter, 3, 0, 100),
    risk,
    contracts: config.contracts === true,
    deliverableCheckers,
    workspaces: normalizeWorkspaces(config.workspaces, deliverableCheckers),
  }
}

function integer(value, fallback, minimum, maximum) {
  if (!Number.isInteger(value)) return fallback
  return Math.min(maximum, Math.max(minimum, value))
}

// ---------------------------------------------------------------------------------------
// bash classification
//
// The guard sees the shell command, not what it computes. These classes are the policy
// boundary: azoth's own tools pass, read-only inspection passes, and an interpreter is
// external work that needs a permit.

const READONLY_COMMANDS = new Set([
  'cat', 'head', 'tail', 'less', 'more', 'wc', 'ls', 'stat', 'file', 'pwd', 'tree', 'grep',
  'rg', 'diff', 'sort', 'uniq', 'cut', 'tr', 'column', 'jq', 'sha256sum', 'md5sum', 'date',
  'which', 'echo', 'printf', 'true', 'false', 'test', 'basename', 'dirname', 'realpath', 'du',
  'df', 'ps', 'nproc', 'free',
])
const NEUTRAL_COMMANDS = new Set([
  'mkdir', 'rmdir', 'cp', 'mv', 'rm', 'touch', 'chmod', 'chown', 'ln', 'sed', 'sleep', 'kill',
  'export', 'unset', 'cd', 'set', 'wait', 'jobs',
])
const GIT_READ = new Set([
  'status', 'log', 'diff', 'show', 'branch', 'rev-parse', 'ls-files', 'grep', 'blame',
  'describe', 'remote', 'tag',
])
const EXTERNAL_COMMANDS = new Set([
  'python', 'python3', 'pytest', 'maturin', 'cargo', 'rustc', 'node', 'npm', 'npx', 'yarn',
  'pnpm', 'uv', 'pip', 'Rscript', 'julia', 'java', 'javac', 'make', 'cmake', 'ninja', 'bash',
  'sh', 'zsh', 'perl', 'ruby', 'php', 'go', 'dotnet', 'gcc', 'g++', 'clang', 'ffmpeg',
  'octave', 'sqlite3', 'psql', 'mysql', 'awk', 'xargs', 'source', '.',
])
const CLASS_RANK = {
  readonly: 0,
  'sanctioned-read': 1,
  neutral: 2,
  'sanctioned-compute': 3,
  external: 4,
}

//: A heredoc body is data, not a command line: drop it before splitting, or `cat > f <<EOF`
//: over a Python fragment reads as an interpreter run.
function withoutHeredocBodies(command) {
  const lines = command.split('\n')
  const kept = []
  for (let index = 0; index < lines.length; index += 1) {
    kept.push(lines[index])
    const marker = lines[index].match(/<<-?\s*['"]?([A-Za-z_][A-Za-z0-9_]*)['"]?/)
    if (!marker) continue
    const tag = marker[1]
    while (index + 1 < lines.length) {
      index += 1
      if (lines[index].trim() === tag) break
    }
  }
  return kept.join('\n')
}

function stripCommandPrefix(segment) {
  let rest = segment.trim()
  let changed = true
  while (changed && rest) {
    changed = false
    const assignment = rest.match(/^[A-Za-z_][A-Za-z0-9_]*=\S*\s+/)
    if (assignment) {
      rest = rest.slice(assignment[0].length)
      changed = true
      continue
    }
    const first = rest.split(/\s+/, 1)[0]
    if (['sudo', 'env', 'nohup', 'time', 'nice', 'command', 'exec'].includes(first)) {
      rest = rest.slice(first.length).trim()
      changed = true
      continue
    }
    if (first === 'timeout') {
      const duration = rest.match(/^timeout\s+(?:-\S+\s+)*\d+(?:\.\d+)?[smhd]?\s+/)
      if (duration) {
        rest = rest.slice(duration[0].length)
        changed = true
      }
    }
  }
  return rest
}

function classifySegment(segment) {
  const text = stripCommandPrefix(segment)
  if (!text) return 'readonly'
  const tokens = text.split(/\s+/)
  const head = tokens[0].toLowerCase()
  const args = tokens.slice(1)
  const subcommand = args.find((arg) => !arg.startsWith('-'))?.toLowerCase()
  if (head === 'azoth') {
    if (['catalogue', 'spec', 'version', 'help'].includes(subcommand)) return 'sanctioned-read'
    if (['run', 'review'].includes(subcommand)) return 'sanctioned-compute'
    return 'external'
  }
  if (head === 'python' || head === 'python3') {
    const module = args.indexOf('-m')
    if (module >= 0 && args[module + 1] === 'azoth.harness') {
      const sub = args.slice(module + 2).find((arg) => !arg.startsWith('-'))?.toLowerCase()
      if (['catalogue', 'spec', 'version', 'help'].includes(sub)) return 'sanctioned-read'
      if (['run', 'review'].includes(sub)) return 'sanctioned-compute'
    }
    return 'external'
  }
  if (head === 'find') {
    if (args.some((arg) => ['-exec', '-execdir', '-delete'].includes(arg))) return 'external'
    return 'readonly'
  }
  if (head === 'git') return GIT_READ.has(subcommand) ? 'readonly' : 'neutral'
  if (READONLY_COMMANDS.has(head)) return 'readonly'
  if (NEUTRAL_COMMANDS.has(head)) return 'neutral'
  if (EXTERNAL_COMMANDS.has(head)) return 'external'
  return 'external'
}

function classifyCommand(command) {
  const text = String(command ?? '')
  if (!text.trim()) return 'readonly'
  if (/\$\(|`/.test(text)) return 'external'
  let best = 'readonly'
  for (const segment of withoutHeredocBodies(text).split(/&&|\|\||[;|&\n]/)) {
    const kind = classifySegment(segment)
    if (CLASS_RANK[kind] > CLASS_RANK[best]) best = kind
  }
  return best
}

// ---------------------------------------------------------------------------------------
// state

function createState() {
  return {
    v: 1,
    projectRoot: '',
    problem: '',
    criteria: [],
    decisions: [],
    steps: [],
    trips: [],
    reviews: [],
    permits: [],
    externalLog: [],
    questions: [],
    basis: [],
    failures: [],
    targets: [],
    comparisons: [],
    jobs: [],
    dispensations: [],
    contracts: [],
    deliverables: [],
    risk: null,
    signoffs: [],
    riskRevisions: [],
    leadDelegations: 0,
    assistantSpawns: [],
    reportSignoffBypassed: false,
    activeStepId: null,
    ceremony: 'simple',
    reviewWindowStartedAt: Date.now(),
    calcCount: 0,
    calcSinceReview: 0,
    calcLog: [],
    createdAt: now(),
    updatedAt: now(),
  }
}

function createDecision(id, parent, question, candidates) {
  return {
    id,
    parent,
    question,
    candidates,
    choice: null,
    revisions: [],
    status: 'open',
  }
}

function findDecision(state, id) {
  return state.decisions.find((decision) => decision.id === id)
}

function findAssumption(state, id) {
  for (const decision of state.decisions) {
    for (const candidate of decision.candidates) {
      const assumption = candidate.assumptions.find((item) => item.id === id)
      if (assumption) return { decision, candidate, assumption }
    }
  }
  return null
}

function assumptionIds(state) {
  const ids = new Set()
  for (const decision of state.decisions) {
    for (const candidate of decision.candidates) {
      for (const assumption of candidate.assumptions) ids.add(assumption.id)
    }
  }
  return ids
}

function candidateIds(state) {
  const ids = new Set()
  for (const decision of state.decisions) {
    for (const candidate of decision.candidates) ids.add(candidate.id)
  }
  return ids
}

function nextId(items, prefix) {
  let maximum = 0
  for (const item of items) {
    const match = new RegExp(`^${prefix}(\\d+)$`).exec(String(item.id ?? ''))
    if (match) maximum = Math.max(maximum, Number(match[1]))
  }
  return `${prefix}${maximum + 1}`
}

function openTrips(state, includeNotes = false) {
  return state.trips.filter(
    (trip) =>
      (includeNotes || trip.severity === 'trip') &&
      (trip.status === 'open' || trip.status === 'reopened'),
  )
}

function tripsFor(state, decisionId) {
  return openTrips(state).filter((trip) => trip.decision === decisionId)
}

function chosenCandidate(decision) {
  if (!decision?.choice) return null
  return decision.candidates.find((candidate) => candidate.id === decision.choice.candidate) ?? null
}

// A reopened trip is history: it marks the assumption it names, but it does not hold a
// new choice. Only an open trip on the chosen candidate (or a decision-level trip) holds.
function holdingTrips(state) {
  const found = []
  for (const decision of state.decisions) {
    if (!decision.choice) continue
    const candidate = chosenCandidate(decision)
    for (const trip of state.trips) {
      if (trip.severity !== 'trip' || trip.status !== 'open') continue
      if (trip.decision !== decision.id) continue
      if (trip.assumption === null) {
        found.push(trip)
        continue
      }
      if (candidate?.assumptions.some((assumption) => assumption.id === trip.assumption)) {
        found.push(trip)
      }
    }
  }
  for (const trip of state.trips) {
    if (trip.severity !== 'trip' || trip.status !== 'open') continue
    if (trip.dispensation && !found.includes(trip)) found.push(trip)
  }
  return found
}

function assumptionStatus(state, id) {
  const trips = state.trips.filter(
    (trip) => trip.assumption === id && trip.severity === 'trip',
  )
  if (trips.some((trip) => trip.status === 'open' || trip.status === 'reopened')) {
    return 'falsified'
  }
  if (trips.length) return 'resolved'
  return 'open'
}

function findDispensation(state, id) {
  return state.dispensations.find((item) => item.id === id) ?? null
}

function admissibleLevels(category) {
  return DISPENSATION_MATRIX[category] ?? []
}

function dispensationStatus(state, id) {
  const dispensation = findDispensation(state, id)
  if (!dispensation) return 'missing'
  const trips = state.trips.filter(
    (trip) => trip.dispensation === id && trip.severity === 'trip',
  )
  if (trips.some((trip) => trip.status === 'open' || trip.status === 'reopened')) {
    return 'falsified'
  }
  return dispensation.status
}

// Questions a granted reduce/omit has dropped. The questions stay in the record;
// choose and recordStep skip them.
function dispensedQuestions(state) {
  const dropped = new Map()
  for (const dispensation of state.dispensations) {
    if (dispensation.status !== 'granted') continue
    for (const id of dispensation.questions ?? []) dropped.set(id, dispensation.id)
  }
  return dropped
}

// The granted dispensations the chosen candidate names, with a scope check for
// one calculation.
function chosenDispensations(state) {
  const active = activeDecision(state)
  const candidate = chosenCandidate(active)
  if (!candidate) return []
  return candidate.assumptions
    .map((assumption) => assumption.dispensation)
    .filter(Boolean)
    .map((id) => findDispensation(state, id))
    .filter((dispensation) => dispensation && dispensation.status === 'granted')
}

function activeDispensationsFor(state, calcId) {
  const step = activeStep(state)?.id ?? state.activeStepId
  return chosenDispensations(state).filter((dispensation) =>
    (dispensation.scope ?? []).some(
      (item) => item === '*' || (calcId && item === calcId) || (step && item === step),
    ),
  )
}

function dispensationBanner(grants) {
  return [
    'AZOTH DISPENSATION',
    ...grants.map(
      (dispensation) =>
        `${dispensation.id} (${dispensation.level}, ${dispensation.granted_by ?? 'granted'}): ` +
        `${dispensation.assumption ?? dispensation.gap}; scrutiny: ` +
        `${dispensation.scrutiny ?? '(none)'}`,
    ),
  ].join('\n')
}

function ancestorIds(state, decision) {
  const ids = []
  let current = decision
  while (current?.parent) {
    ids.push(current.parent)
    current = findDecision(state, current.parent)
  }
  return ids
}

function descendants(state, id) {
  const found = []
  const queue = [id]
  while (queue.length) {
    const parent = queue.shift()
    for (const decision of state.decisions) {
      if (decision.parent === parent && !found.includes(decision)) {
        found.push(decision)
        queue.push(decision.id)
      }
    }
  }
  return found
}

function decisionState(state, decision) {
  if (!decision) return 'empty'
  if (decision.status === 'closed') return 'closed'
  if (decision.status === 'stale') return 'stale'
  if (decision.parent) {
    const parent = findDecision(state, decision.parent)
    if (parent && ['stale', 'closed'].includes(decisionState(state, parent))) return 'stale'
  }
  if (decision.choice && holdingTrips(state).some((trip) => trip.decision === decision.id)) {
    return 'tripped'
  }
  if (decision.choice) return 'chosen'
  return 'open'
}

function activeDecision(state) {
  let current = state.decisions.find((decision) => decision.parent === null)
  let active = null
  const seen = new Set()
  while (current && !seen.has(current.id)) {
    seen.add(current.id)
    const status = decisionState(state, current)
    if (status !== 'chosen') break
    active = current
    const children = state.decisions.filter(
      (decision) => decision.parent === current.id && decisionState(state, decision) === 'chosen',
    )
    current = children[children.length - 1]
  }
  return active
}

function stepStale(state, step) {
  if (step.stale) return true
  for (const id of step.depends_on ?? []) {
    const decision = findDecision(state, id)
    if (decision) {
      if (['stale', 'closed'].includes(decisionState(state, decision))) return true
      continue
    }
    const found = findAssumption(state, id)
    if (found && assumptionStatus(state, id) === 'falsified') return true
  }
  return false
}

// ---------------------------------------------------------------------------------------
// validation

function text(value, field, limit) {
  if (typeof value !== 'string' || !value.trim()) {
    throw new Error(`azoth_plan: \`${field}\` must be a non-empty string`)
  }
  return value.trim().slice(0, limit)
}

function optionalText(value, field, limit) {
  if (value === undefined || value === null) return null
  return text(value, field, limit)
}

function stringList(value, field, minimum, maximum, limit) {
  if (!Array.isArray(value)) {
    throw new Error(`azoth_plan: \`${field}\` must be an array of strings`)
  }
  if (value.length < minimum || value.length > maximum) {
    throw new Error(`azoth_plan: \`${field}\` must have ${minimum}..${maximum} entries`)
  }
  return value.map((item, index) => text(item, `${field}[${index}]`, limit))
}

function category(value) {
  if (typeof value !== 'string' || !CATEGORIES.includes(value)) {
    throw new Error(`azoth_plan: \`category\` must be one of ${CATEGORIES.join(', ')}`)
  }
  return value
}

function parseEstimate(value, field) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error(`azoth_plan: \`${field}\` must be an object {minutes, compute, risk}`)
  }
  const minutes = Number(value.minutes)
  if (!Number.isFinite(minutes) || minutes <= 0) {
    throw new Error(`azoth_plan: \`${field}.minutes\` must be a positive number`)
  }
  return {
    minutes,
    compute: text(value.compute, `${field}.compute`, 300),
    risk: text(value.risk, `${field}.risk`, 300),
  }
}

function parseQuestions(state, raw, decisionId, candidates) {
  if (raw === undefined) return []
  if (!Array.isArray(raw)) throw new Error('azoth_plan: `questions` must be an array')
  if (raw.length > MAX_QUESTIONS) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_QUESTIONS} questions`)
  }
  const candidateIds = new Set(candidates.map((candidate) => candidate.id))
  let serial = Number(nextId(state.questions, 'Q').slice(1)) - 1
  return raw.map((item, index) => {
    if (!item || typeof item !== 'object' || Array.isArray(item)) {
      throw new Error(`azoth_plan: questions[${index}] must be an object`)
    }
    serial += 1
    const id = `Q${serial}`
    const body = text(item.text, `questions[${index}].text`, 500)
    if (!FIDELITIES.includes(item.fidelity)) {
      throw new Error(
        `azoth_plan: question ${id} needs fidelity (${FIDELITIES.join(', ')})`,
      )
    }
    const priority = item.priority === undefined ? 'primary' : item.priority
    if (!PRIORITIES.includes(priority)) {
      throw new Error(`azoth_plan: question ${id} needs priority (${PRIORITIES.join(', ')})`)
    }
    const answerBy = text(item.answer_by, `question ${id}.answer_by`, 80)
    if (!candidateIds.has(answerBy)) {
      throw new Error(`azoth_plan: question ${id} names unknown candidate "${answerBy}"`)
    }
    return {
      id,
      decision: decisionId,
      text: body,
      fidelity: item.fidelity,
      priority,
      answer_by: answerBy,
    }
  })
}

function attachQuestionAnswers(candidates, questions) {
  for (const question of questions) {
    const candidate = candidates.find((item) => item.id === question.answer_by)
    if (candidate && !candidate.answers.includes(question.id)) {
      candidate.answers.push(question.id)
    }
  }
}

function requireStudyFields(state, candidates, questions) {
  if (!questions.length && state.ceremony !== 'study') return
  if (questions.length) state.ceremony = 'study'
  const all = state.decisions.flatMap((decision) => decision.candidates).concat(candidates)
  for (const candidate of all) {
    if (!candidate.estimate) {
      throw new Error(
        `azoth_plan: study candidate "${candidate.id}" needs estimate {minutes, compute, risk}`,
      )
    }
    if (!candidate.fallback) {
      throw new Error(`azoth_plan: study candidate "${candidate.id}" needs a fallback`)
    }
    if (!candidate.fidelities.length) {
      throw new Error(
        `azoth_plan: study candidate "${candidate.id}" needs at least one fidelity ` +
          `(${FIDELITIES.join(', ')})`,
      )
    }
  }
}

function validateCandidates(
  state,
  raw,
  cfg,
  existingAssumptions,
  seedCandidates = candidateIds(state),
  band = null,
) {
  if (!Array.isArray(raw)) throw new Error('azoth_plan: `candidates` must be an array')
  if (raw.length < cfg.minimumCandidates || raw.length > MAX_CANDIDATES) {
    throw new Error(
      `azoth_plan: concept selection needs ${cfg.minimumCandidates}..${MAX_CANDIDATES} candidates`,
    )
  }
  const seenCandidates = new Set(seedCandidates)
  const seenAssumptions = new Set(existingAssumptions)
  const candidates = []
  let automatic = false
  let total = existingAssumptions.size
  for (const item of raw) {
    if (!item || typeof item !== 'object' || Array.isArray(item)) {
      throw new Error('azoth_plan: each candidate must be an object')
    }
    const id = text(item.id, 'candidate.id', 80)
    if (seenCandidates.has(id)) throw new Error(`azoth_plan: duplicate candidate id "${id}"`)
    seenCandidates.add(id)
    const path = text(item.path, `candidate ${id}.path`, 2000)
    const cost = text(item.cost, `candidate ${id}.cost`, 500)
    const estimate =
      item.estimate === undefined ? null : parseEstimate(item.estimate, `candidate ${id}.estimate`)
    const fallback =
      item.fallback === undefined ? null : text(item.fallback, `candidate ${id}.fallback`, 500)
    const answers =
      item.answers === undefined
        ? []
        : stringList(item.answers, `candidate ${id}.answers`, 0, MAX_QUESTIONS, 40)
    const fidelities =
      item.fidelities === undefined
        ? []
        : stringList(item.fidelities, `candidate ${id}.fidelities`, 0, FIDELITIES.length, 40)
    for (const fidelity of fidelities) {
      if (!FIDELITIES.includes(fidelity)) {
        throw new Error(
          `azoth_plan: candidate "${id}" has unknown fidelity "${fidelity}" ` +
            `(${FIDELITIES.join(', ')})`,
        )
      }
    }
    if (!Array.isArray(item.assumptions) || item.assumptions.length === 0) {
      throw new Error(`azoth_plan: candidate "${id}" needs at least one assumption`)
    }
    if (item.assumptions.length > MAX_ASSUMPTIONS) {
      throw new Error(`azoth_plan: candidate "${id}" has more than ${MAX_ASSUMPTIONS} assumptions`)
    }
    const assumptions = []
    for (const entry of item.assumptions) {
      if (!entry || typeof entry !== 'object' || Array.isArray(entry)) {
        throw new Error(`azoth_plan: each assumption of "${id}" must be an object`)
      }
      const assumptionId = text(entry.id, `candidate ${id}.assumption.id`, 80)
      if (seenAssumptions.has(assumptionId)) {
        throw new Error(`azoth_plan: duplicate assumption id "${assumptionId}"`)
      }
      seenAssumptions.add(assumptionId)
      total += 1
      if (total > MAX_TOTAL_ASSUMPTIONS) {
        throw new Error(`azoth_plan: a plan is limited to ${MAX_TOTAL_ASSUMPTIONS} assumptions`)
      }
      const body = text(entry.text, `assumption ${assumptionId}.text`, 2000)
      if (typeof entry.category !== 'string' || !CATEGORIES.includes(entry.category)) {
        throw new Error(
          `azoth_plan: assumption "${assumptionId}" needs category (${CATEGORIES.join(', ')})`,
        )
      }
      const falsifier = entry.falsifier
      if (typeof falsifier !== 'string' || !FALSIFIERS.includes(falsifier)) {
        throw new Error(
          `azoth_plan: assumption "${assumptionId}" needs falsifier (${FALSIFIERS.join(', ')})`,
        )
      }
      const headline = entry.headline === true
      if (band === 'high' && headline && falsifier === 'manual') {
        throw new Error(
          `azoth_plan: at band high a headline assumption cannot use a manual falsifier; ` +
            'bind an automatic falsifier to a calc id or intake',
        )
      }
      let calc = null
      if (falsifier !== 'manual') {
        calc = text(entry.calc, `assumption ${assumptionId}.calc`, 120)
        if (falsifier.startsWith('intake_') && calc !== 'intake') {
          throw new Error(
            `azoth_plan: assumption "${assumptionId}" is an intake falsifier; set calc to "intake"`,
          )
        }
        if (!falsifier.startsWith('intake_') && calc === 'intake') {
          throw new Error(
            `azoth_plan: assumption "${assumptionId}" binds intake but uses a calculation falsifier`,
          )
        }
        automatic = true
      }
      const dispensation =
        entry.dispensation === undefined
          ? null
          : text(entry.dispensation, `assumption ${assumptionId}.dispensation`, 40)
      assumptions.push({
        id: assumptionId,
        text: body,
        category: entry.category,
        falsifier,
        ...(calc ? { calc } : {}),
        ...(dispensation ? { dispensation } : {}),
        ...(headline ? { headline: true } : {}),
      })
    }
    candidates.push({
      id,
      path,
      cost,
      assumptions,
      ...(estimate ? { estimate } : {}),
      ...(fallback ? { fallback } : {}),
      answers,
      fidelities,
    })
  }
  if (!automatic) {
    throw new Error(
      'azoth_plan: at least one assumption must bind a calculation or intake to an automatic falsifier',
    )
  }
  return candidates
}

// ---------------------------------------------------------------------------------------
// scope risk and the planner assistant

function parseRisk(raw, cfg) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    throw new Error('azoth_plan: `risk` must be an object with the five scope factors')
  }
  const factors = {}
  for (const name of cfg.risk.factors) {
    const value = raw[name]
    if (!Number.isInteger(value) || value < 1 || value > 5) {
      throw new Error(`azoth_plan: risk factor \`${name}\` must be an integer 1-5`)
    }
    factors[name] = value
  }
  const unknown = Object.keys(raw).filter(
    (key) => key !== 'rationale' && !cfg.risk.factors.includes(key),
  )
  if (unknown.length) throw new Error(`azoth_plan: unknown risk factor \`${unknown[0]}\``)
  const highest = Math.max(...cfg.risk.factors.map((name) => factors[name]))
  const band =
    highest <= cfg.risk.lowMax ? 'low' : highest <= cfg.risk.mediumMax ? 'medium' : 'high'
  return {
    scored: true,
    band,
    factors,
    rationale:
      raw.rationale === undefined ? null : text(raw.rationale, 'risk.rationale', 1000),
    at: now(),
  }
}

function riskSummary(risk) {
  if (!risk?.scored) return 'risk unscored (fail-safe high)'
  const highest = Math.max(...Object.values(risk.factors))
  return `risk ${risk.band} (max ${highest}: ${Object.entries(risk.factors)
    .map(([name, value]) => `${name} ${value}`)
    .join(', ')})`
}

function recordRisk(state, args, context, cfg) {
  if (!state.decisions.length || state.closedAt) {
    throw new Error('azoth_plan: open a plan before scoring its risk')
  }
  const risk = parseRisk(args.risk, cfg)
  state.risk = risk
  state.riskRevisions = [
    ...(state.riskRevisions ?? []),
    { band: risk.band, factors: risk.factors, at: risk.at },
  ].slice(-20)
  for (const signoff of state.signoffs ?? []) signoff.stale = true
  state.updatedAt = now()
  return { message: `${riskSummary(risk)}; earlier sign-offs are stale` }
}

function parseSignoff(raw, state, cfg) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    throw new Error('azoth_plan: `signoff` must be an object')
  }
  const stage = String(raw.stage ?? '')
  if (!SIGNOFF_STAGES.includes(stage)) {
    throw new Error(`azoth_plan: signoff.stage must be ${SIGNOFF_STAGES.join(' or ')}`)
  }
  const verdict = String(raw.verdict ?? '')
  if (!SIGNOFF_VERDICTS.includes(verdict)) {
    throw new Error(`azoth_plan: signoff.verdict must be ${SIGNOFF_VERDICTS.join(' or ')}`)
  }
  const by = text(raw.by, 'signoff.by', 120)
  if (by !== cfg.risk.assistant) {
    throw new Error(`azoth_plan: signoff.by must be ${cfg.risk.assistant}`)
  }
  const spawn = text(raw.spawn, 'signoff.spawn', 120)
  const recorded = (state.assistantSpawns ?? []).find((item) => item.name === spawn)
  if (!recorded) {
    throw new Error(`azoth_plan: signoff.spawn ${spawn} is not a recorded assistant spawn`)
  }
  const rawFindings = Array.isArray(raw.findings) ? raw.findings : []
  if (rawFindings.length > MAX_FINDINGS) {
    throw new Error(`azoth_plan: a sign-off carries at most ${MAX_FINDINGS} findings`)
  }
  const findings = rawFindings.map((finding, index) => {
    if (!finding || typeof finding !== 'object') {
      throw new Error(`azoth_plan: finding ${index + 1} must be an object`)
    }
    const severity = String(finding.severity ?? '')
    if (!FINDING_SEVERITIES.includes(severity)) {
      throw new Error(`azoth_plan: finding ${index + 1} severity must be blocking or advisory`)
    }
    return {
      id: text(finding.id, `findings[${index}].id`, 20),
      location: text(finding.location, `findings[${index}].location`, 300),
      problem: text(finding.problem, `findings[${index}].problem`, 600),
      correction: text(finding.correction, `findings[${index}].correction`, 600),
      severity,
    }
  })
  const blocking = findings.filter((finding) => finding.severity === 'blocking')
  if (verdict === 'pass' && blocking.length) {
    throw new Error('azoth_plan: a pass cannot carry a blocking finding')
  }
  if (verdict === 'hold' && !blocking.length) {
    throw new Error('azoth_plan: a hold needs at least one blocking finding')
  }
  return { stage, verdict, by, spawn, findings, at: now(), stale: false }
}

function recordSignoff(state, args, context, cfg) {
  if (!state.decisions.length || state.closedAt) {
    throw new Error('azoth_plan: open a plan before recording a sign-off')
  }
  const signoff = parseSignoff(args.signoff, state, cfg)
  if (signoff.verdict === 'hold') {
    for (const item of state.signoffs ?? []) {
      if (item.stage === signoff.stage) item.stale = true
    }
  }
  state.signoffs = [...(state.signoffs ?? []), signoff].slice(-MAX_SIGNOFFS)
  state.updatedAt = now()
  return { message: `sign-off recorded: ${signoff.stage} ${signoff.verdict}` }
}

// ---------------------------------------------------------------------------------------
// delegation contracts

function findContract(state, key) {
  if (!key) return null
  return (
    (state.contracts ?? []).find((item) => item.id === key || item.subject === key) ?? null
  )
}

function requireContractLead(lead, cfg) {
  if (cfg.risk.plannerLeads.length && !cfg.risk.plannerLeads.includes(lead)) {
    throw new Error(
      `azoth_plan: AZOTH_CONTRACT_INVALID: lead "${lead}" is not a generated planner lead`,
    )
  }
  if (
    lead === 'planner' ||
    lead === 'azoth-planner' ||
    lead === 'reviewer' ||
    lead === 'azoth-reviewer' ||
    lead === cfg.risk.assistant
  ) {
    throw new Error(
      'azoth_plan: AZOTH_CONTRACT_INVALID: the planner, reviewer or assistant cannot own an ' +
        'engineering artefact; name a producing lead',
    )
  }
}

function resolveProjectRoot(raw, existing) {
  const current = typeof existing === 'string' ? existing : ''
  if (raw === undefined || raw === null) return current
  if (typeof raw !== 'string') {
    throw new Error('azoth_plan: AZOTH_PROJECT_ROOT: `project_root` must be a string')
  }
  let cleaned = raw.trim().replaceAll('\\', '/').replace(/^\.\//, '').replace(/\/+$/, '')
  if (cleaned === '.') cleaned = ''
  if (
    cleaned.startsWith('/') ||
    /^[A-Za-z]:\//.test(cleaned) ||
    cleaned.split('/').includes('..')
  ) {
    throw new Error(
      'azoth_plan: AZOTH_PROJECT_ROOT: `project_root` must be a relative path without ".."',
    )
  }
  if (current && cleaned && current !== cleaned) {
    throw new Error(
      `azoth_plan: AZOTH_PROJECT_ROOT: the plan is already rooted at "${current}"`,
    )
  }
  return cleaned || current
}

function parseContract(raw, state, cfg) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    throw new Error('azoth_plan: AZOTH_CONTRACT_INVALID: `contract` must be an object')
  }
  const subject = text(raw.subject, 'contract.subject', 300)
  const lead = text(raw.lead, 'contract.lead', 120)
  const question = text(raw.question, 'contract.question', 2000)
  requireContractLead(lead, cfg)
  if ((state.contracts ?? []).some((item) => item.subject === subject)) {
    throw new Error(
      `azoth_plan: AZOTH_CONTRACT_SUBJECT: a contract for "${subject}" already exists`,
    )
  }
  if (!Array.isArray(raw.inputs) || !raw.inputs.length) {
    throw new Error('azoth_plan: AZOTH_CONTRACT_INVALID: `contract.inputs` must be non-empty')
  }
  if (raw.inputs.length > MAX_FINDINGS) {
    throw new Error('azoth_plan: AZOTH_CONTRACT_INVALID: too many contract inputs')
  }
  const inputs = raw.inputs.map((item, index) => {
    const field = `contract.inputs[${index}]`
    if (!item || typeof item !== 'object' || Array.isArray(item)) {
      throw new Error(`azoth_plan: AZOTH_CONTRACT_INVALID: ${field} must be an object`)
    }
    const value = item.value
    const ok =
      (typeof value === 'string' && value.trim().length > 0) ||
      (typeof value === 'number' && Number.isFinite(value))
    if (!ok) {
      throw new Error(
        `azoth_plan: AZOTH_CONTRACT_INVALID: ${field}.value must be a string or finite number`,
      )
    }
    return {
      name: text(item.name, `${field}.name`, 120),
      value: typeof value === 'string' ? value.trim().slice(0, 4000) : value,
      unit: text(item.unit, `${field}.unit`, 120),
      source: text(item.source, `${field}.source`, 500),
    }
  })
  if (!Array.isArray(raw.artefacts) || !raw.artefacts.length) {
    throw new Error(
      'azoth_plan: AZOTH_CONTRACT_INVALID: `contract.artefacts` must be non-empty',
    )
  }
  if (raw.artefacts.length > MAX_FINDINGS) {
    throw new Error('azoth_plan: AZOTH_CONTRACT_INVALID: too many contract artefacts')
  }
  const artefacts = raw.artefacts.map((item, index) => {
    const field = `contract.artefacts[${index}]`
    if (!item || typeof item !== 'object' || Array.isArray(item)) {
      throw new Error(`azoth_plan: AZOTH_CONTRACT_INVALID: ${field} must be an object`)
    }
    const kind = text(item.kind, `${field}.kind`, 40)
    if (!CONTRACT_KINDS.includes(kind)) {
      throw new Error(
        `azoth_plan: AZOTH_CONTRACT_INVALID: ${field}.kind must be one of ` +
          CONTRACT_KINDS.join(', '),
      )
    }
    const workspace = cfg.workspaces ? workspaceForKind(cfg.workspaces, kind) : null
    if (cfg.workspaces && !workspace) {
      throw new Error(`azoth_plan: AZOTH_WORKSPACE_UNKNOWN: no workspace owns kind "${kind}"`)
    }
    const declared =
      item.workspace === undefined ? null : text(item.workspace, `${field}.workspace`, 80)
    if (declared && workspace && declared !== workspace.id) {
      throw new Error(
        `azoth_plan: AZOTH_WORKSPACE_UNKNOWN: ${field}.workspace "${declared}" does not own ` +
          `kind "${kind}" (expected "${workspace.id}")`,
      )
    }
    const path = cleanWorkspacePath(item.path, `${field}.path`)
    if (workspace) {
      const projectRoot = state.projectRoot ?? ''
      if (projectRoot && !path.startsWith(`${projectRoot}/`)) {
        throw new Error(
          `azoth_plan: AZOTH_WORKSPACE_PATH: ${path} is outside the study root "${projectRoot}"`,
        )
      }
      const relative = projectRoot ? path.slice(projectRoot.length + 1) : path
      if (workspace.root === '') {
        if (!workspace.files.includes(relative)) {
          throw new Error(
            `azoth_plan: AZOTH_WORKSPACE_PATH: ${path} is not one of the package files ` +
              workspace.files.join(', '),
          )
        }
      } else if (!relative.startsWith(workspace.root)) {
        throw new Error(
          `azoth_plan: AZOTH_WORKSPACE_PATH: ${path} is not under ${workspace.root}`,
        )
      }
      if (!workspaceNamingMatches(workspace, relative)) {
        throw new Error(
          `azoth_plan: AZOTH_WORKSPACE_PATH: ${relative} does not match ${workspace.id} ` +
            `naming ${workspace.naming}`,
        )
      }
    }
    let checker =
      item.checker === undefined ? (workspace?.checker ?? null) : text(item.checker, `${field}.checker`, 120)
    if (checker) {
      if (checker === lead) {
        throw new Error(
          `azoth_plan: AZOTH_CONTRACT_SELF_CHECK: ${field}.checker cannot be the producing lead`,
        )
      }
      if (!cfg.deliverableCheckers.includes(checker)) {
        throw new Error(
          `azoth_plan: AZOTH_CONTRACT_CHECKER: ${field}.checker "${checker}" is not a ` +
            'configured deliverable checker',
        )
      }
      if (workspace?.checker && checker !== workspace.checker) {
        throw new Error(
          `azoth_plan: AZOTH_WORKSPACE_CHECKER: ${field}.checker must be "${workspace.checker}" ` +
            `for the ${workspace.id} workspace`,
        )
      }
    }
    return { kind, path, checker, workspace: workspace?.id ?? null }
  })
  let acceptance
  let stopWhen
  try {
    acceptance = stringList(raw.acceptance, 'contract.acceptance', 1, 20, 600)
    stopWhen = stringList(raw.stop_when, 'contract.stop_when', 1, 20, 600)
  } catch (error) {
    throw new Error(`azoth_plan: AZOTH_CONTRACT_INVALID: ${error.message}`)
  }
  const checker = text(raw.checker, 'contract.checker', 120)
  if (checker === lead) {
    throw new Error(
      'azoth_plan: AZOTH_CONTRACT_SELF_CHECK: the checker must differ from the producing lead',
    )
  }
  if (!cfg.deliverableCheckers.includes(checker)) {
    throw new Error(
      `azoth_plan: AZOTH_CONTRACT_CHECKER: "${checker}" is not a configured deliverable checker`,
    )
  }
  const blockedBy =
    raw.blocked_by === undefined ? [] : stringList(raw.blocked_by, 'contract.blocked_by', 0, 20, 300)
  const budget = raw.budget
  if (!budget || typeof budget !== 'object' || Array.isArray(budget)) {
    throw new Error(
      'azoth_plan: AZOTH_CONTRACT_INVALID: `contract.budget` must be {minutes, calcs, ' +
        'external_commands}',
    )
  }
  const minutes = Number(budget.minutes)
  const calcs = Number(budget.calcs)
  const external = Number(budget.external_commands)
  if (!Number.isFinite(minutes) || minutes <= 0) {
    throw new Error('azoth_plan: AZOTH_CONTRACT_INVALID: `contract.budget.minutes` must be positive')
  }
  if (!Number.isInteger(calcs) || calcs < 0) {
    throw new Error(
      'azoth_plan: AZOTH_CONTRACT_INVALID: `contract.budget.calcs` must be a non-negative integer',
    )
  }
  if (!Number.isInteger(external) || external < 0) {
    throw new Error(
      'azoth_plan: AZOTH_CONTRACT_INVALID: `contract.budget.external_commands` must be a ' +
        'non-negative integer',
    )
  }
  return {
    subject,
    lead,
    question,
    inputs,
    artefacts,
    acceptance,
    checker,
    blocked_by: blockedBy,
    stop_when: stopWhen,
    budget: { minutes, calcs, external_commands: external },
  }
}

function recordContract(state, args, context, cfg) {
  if (!state.decisions.length || state.closedAt) {
    throw new Error('azoth_plan: open a plan before recording a delegation contract')
  }
  if ((state.contracts ?? []).length >= MAX_CONTRACTS) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_CONTRACTS} contracts`)
  }
  const projectRoot = resolveProjectRoot(args.project_root, state.projectRoot)
  const parsed = parseContract(args.contract, { ...state, projectRoot }, cfg)
  const contract = {
    id: `C${(state.contracts ?? []).length + 1}`,
    ...parsed,
    status: 'open',
    at: now(),
    startedAt: null,
    spawnedAt: null,
    deliveredAt: null,
  }
  state.projectRoot = projectRoot
  state.contracts = [...(state.contracts ?? []), contract]
  state.updatedAt = now()
  return {
    message:
      `contract ${contract.id} recorded for ${contract.lead}: ${contract.subject}; ` +
      `checker ${contract.checker}. Create the task with the same subject, then spawn the lead.`,
  }
}

function parseDeliverableArtefacts(raw, contract, cfg) {
  if (!Array.isArray(raw) || !raw.length) {
    throw new Error('azoth_plan: AZOTH_DELIVERABLE_INVALID: `artefacts` must be non-empty')
  }
  if (raw.length > MAX_FINDINGS) {
    throw new Error('azoth_plan: AZOTH_DELIVERABLE_INVALID: too many artefacts')
  }
  return raw.map((item, index) => {
    const field = `artefacts[${index}]`
    if (!item || typeof item !== 'object' || Array.isArray(item)) {
      throw new Error(`azoth_plan: AZOTH_DELIVERABLE_INVALID: ${field} must be an object`)
    }
    const kind = text(item.kind, `${field}.kind`, 40)
    if (!CONTRACT_KINDS.includes(kind)) {
      throw new Error(
        `azoth_plan: AZOTH_DELIVERABLE_INVALID: ${field}.kind must be one of ` +
          CONTRACT_KINDS.join(', '),
      )
    }
    const verdict = text(item.verdict, `${field}.verdict`, 20)
    if (!['pass', 'fail'].includes(verdict)) {
      throw new Error(
        `azoth_plan: AZOTH_DELIVERABLE_INVALID: ${field}.verdict must be pass or fail`,
      )
    }
    const checkedBy = text(item.checked_by, `${field}.checked_by`, 120)
    if (checkedBy === contract.lead) {
      throw new Error(
        `azoth_plan: AZOTH_SELF_CHECK: ${field} is signed by the producing lead ` +
          `"${contract.lead}"`,
      )
    }
    const required = contract.artefacts.find(
      (artefact) => artefact.kind === kind && artefact.path === item.path,
    )
    if (verdict === 'pass' && !required) {
      throw new Error(
        `azoth_plan: AZOTH_DELIVERABLE_INVALID: ${field} passes ${item.path}, which is not ` +
          'one of the contract artefacts',
      )
    }
    const expected = required?.checker ?? contract.checker
    if (checkedBy !== expected) {
      throw new Error(
        `azoth_plan: AZOTH_DELIVERABLE_INVALID: ${field}.checked_by must be "${expected}"`,
      )
    }
    return {
      kind,
      path: text(item.path, `${field}.path`, 500),
      checked_by: checkedBy,
      verdict,
      evidence: text(item.evidence, `${field}.evidence`, 500),
    }
  })
}

function recordDeliverable(state, args, context, cfg) {
  if (!state.decisions.length || state.closedAt) {
    throw new Error('azoth_plan: open a plan before recording a deliverable')
  }
  const contract = findContract(state, args.contract_id)
  if (!contract) {
    throw new Error(
      `azoth_plan: AZOTH_CONTRACT_REQUIRED: no contract "${args.contract_id ?? ''}"`,
    )
  }
  if ((state.deliverables ?? []).length >= MAX_DELIVERABLES) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_DELIVERABLES} deliverables`)
  }
  const status = text(args.deliverable_status, 'deliverable_status', 20)
  if (!DELIVERABLE_STATUSES.includes(status)) {
    throw new Error(
      `azoth_plan: AZOTH_DELIVERABLE_INVALID: deliverable_status must be one of ` +
        DELIVERABLE_STATUSES.join(', '),
    )
  }
  const artefacts = parseDeliverableArtefacts(args.artefacts, contract, cfg)
  const reason =
    status === 'carried'
      ? text(args.reason, 'reason', 2000)
      : optionalText(args.reason, 'reason', 2000)
  const record = { contract: contract.id, subject: contract.subject, status, artefacts, reason, at: now() }
  state.deliverables = [...(state.deliverables ?? []), record]

  const passed = new Set(
    (state.deliverables ?? [])
      .filter((item) => item.contract === contract.id)
      .flatMap((item) => item.artefacts.filter((artefact) => artefact.verdict === 'pass'))
      .map((artefact) => `${artefact.kind}:${artefact.path}`),
  )
  const missing = contract.artefacts.filter(
    (artefact) => !passed.has(`${artefact.kind}:${artefact.path}`),
  )
  if (status === 'carried') {
    contract.status = 'carried'
  } else if (!missing.length) {
    contract.status = 'delivered'
    contract.deliveredAt = now()
  } else {
    contract.status = 'partial'
  }
  state.updatedAt = now()
  const tail = missing.length
    ? `${missing.length} artefact(s) still unchecked: ` +
      missing.map((artefact) => artefact.path).join(', ')
    : 'every contract artefact is checked'
  return {
    message: `deliverable recorded for ${contract.id}: ${status}; ${tail}`,
  }
}

function contractHold(state) {
  if (!state) return null
  const open = (state.contracts ?? []).filter((item) =>
    ['open', 'started', 'partial'].includes(item.status),
  )
  if (!open.length) return null
  return {
    reason:
      `azoth_plan: ${open.length} delegation contract(s) are not delivered or carried: ` +
      open.map((item) => `${item.id} ${item.subject}`).join('; ') +
      '. Record each deliverable with its independent checker before the report or a close.',
    info: { name: 'AzothContractOpen', code: 'AZOTH_CONTRACT_OPEN' },
  }
}

function contractGate(exec, state, cfg) {
  if (!cfg.contracts || !state) return null
  if (exec.name === 'team_task_create') {
    if (!(state.contracts ?? []).length) {
      return {
        reason:
          'azoth_plan: AZOTH_CONTRACT_REQUIRED: record a delegation contract with ' +
          'azoth_plan contract before creating a Team task',
        info: { name: 'AzothContractRequired', code: 'AZOTH_CONTRACT_REQUIRED' },
      }
    }
    const subject = String(exec.arguments?.subject ?? '')
    const contract = (state.contracts ?? []).find(
      (item) =>
        item.subject === subject && !['delivered', 'carried'].includes(item.status),
    )
    if (!contract) {
      return {
        reason:
          `azoth_plan: AZOTH_CONTRACT_MISMATCH: no open contract has the subject ` +
          `"${subject}". Record the contract first; the task subject must equal it.`,
        info: { name: 'AzothContractMismatch', code: 'AZOTH_CONTRACT_MISMATCH' },
      }
    }
    if (contract.status === 'open') contract.status = 'started'
    if (!contract.startedAt) contract.startedAt = now()
    return null
  }
  if (exec.name === 'subagent') {
    const target = String(
      exec.arguments?.agent_preset ?? exec.arguments?.agentPreset ?? '',
    )
    if (!cfg.risk.plannerLeads.includes(target)) return null
    const contract = (state.contracts ?? []).find(
      (item) => item.lead === target && !['delivered', 'carried'].includes(item.status),
    )
    if (!contract) {
      return {
        reason:
          `azoth_plan: AZOTH_CONTRACT_REQUIRED: no open contract names ${target} as its lead`,
        info: { name: 'AzothContractRequired', code: 'AZOTH_CONTRACT_REQUIRED' },
      }
    }
    if (target.startsWith('azoth-lead-')) {
      const slug = target.slice('azoth-lead-'.length)
      const name = String(exec.arguments?.name ?? '')
      if (name && name !== slug) {
        return {
          reason:
            `azoth_plan: AZOTH_CONTRACT_MISMATCH: the lead spawn is named "${name}" but ` +
            `${target} is the ${slug} group`,
          info: { name: 'AzothContractMismatch', code: 'AZOTH_CONTRACT_MISMATCH' },
        }
      }
    }
    if (!contract.spawnedAt) contract.spawnedAt = now()
    return null
  }
  return null
}

function workspaceWriteTarget(session, projectRoot, raw, workspaces) {
  const path = relativeWritePath(session, projectRoot, raw)
  if (!path) return null
  const workspace = workspaceForPath(workspaces, projectRoot, path)
  const loose = workspace ? null : workspaceForPath(workspaces, '', path)
  return { path, workspace, loose }
}

function plannerProduceGate(exec, state, cfg, session) {
  if (!cfg.contracts || !state || !(state.contracts ?? []).length) return null
  if (!isRootSession(session)) return null
  const raw = pathOf(exec)
  if (!raw) return null
  if (cfg.workspaces) {
    const target = workspaceWriteTarget(session, state.projectRoot ?? '', raw, cfg.workspaces)
    const row = target?.workspace ?? target?.loose
    if (!row || !row.produces) return null
    if (!target.workspace) {
      return {
        reason:
          `azoth_plan: AZOTH_WORKSPACE_PATH: ${target.path} is a producer path outside the ` +
          `study root "${state.projectRoot || '.'}"`,
        info: { name: 'AzothWorkspacePath', code: 'AZOTH_WORKSPACE_PATH' },
      }
    }
    if (row.planner_may_write) return null
    return {
      reason:
        `azoth_plan: AZOTH_PLANNER_PRODUCES: the planner assembles; a delegated lead produces ` +
        `${row.root} artefacts. Give the contract to the owning lead.`,
      info: { name: 'AzothPlannerProduces', code: 'AZOTH_PLANNER_PRODUCES' },
    }
  }
  const path = raw.replace(/^\.\//, '').replaceAll('\\', '/')
  const folder = PRODUCER_FOLDERS.find((prefix) => path.startsWith(prefix))
  if (!folder) return null
  return {
    reason:
      `azoth_plan: AZOTH_PLANNER_PRODUCES: the planner assembles; a delegated lead produces ` +
      `${folder} artefacts. Give the contract to the owning lead.`,
    info: { name: 'AzothPlannerProduces', code: 'AZOTH_PLANNER_PRODUCES' },
  }
}

function workspaceWriteGate(exec, session, project, cfg, sessions) {
  if (!cfg.contracts || !cfg.workspaces || !session || isRootSession(session)) return null
  const raw = pathOf(exec)
  if (!raw) return null
  const projectRoot = project?.projectRoot ?? ''
  const target = workspaceWriteTarget(session, projectRoot, raw, cfg.workspaces)
  const row = target?.workspace ?? target?.loose
  if (!row || !row.produces) return null
  if (!target.workspace) {
    return {
      reason:
        `azoth_plan: AZOTH_WORKSPACE_PATH: ${target.path} is a producer path outside the ` +
        `study root "${projectRoot || '.'}"`,
      info: { name: 'AzothWorkspacePath', code: 'AZOTH_WORKSPACE_PATH' },
    }
  }
  const contract = ancestorContract(session, project, sessions)
  if (!contract) {
    return {
      reason:
        'azoth_plan: AZOTH_CONTRACT_REQUIRED: this session has no started contract for ' +
        `${row.id}; the planner must record the contract first`,
      info: { name: 'AzothContractRequired', code: 'AZOTH_CONTRACT_REQUIRED' },
    }
  }
  const covered = (contract.artefacts ?? []).some((artefact) => {
    const kindWorkspace = artefact.kind ? workspaceForKind(cfg.workspaces, artefact.kind) : null
    const workspaceId = artefact.workspace ?? kindWorkspace?.id ?? null
    return workspaceId === row.id && workspaceCovers(row, artefact, target.path)
  })
  if (!covered) {
    return {
      reason:
        `azoth_plan: AZOTH_CONTRACT_SCOPE: ${target.path} is not one of contract ` +
        `${contract.id}'s ${row.id} artefacts`,
      info: { name: 'AzothContractScope', code: 'AZOTH_CONTRACT_SCOPE' },
    }
  }
  return null
}

function signoffHold(state, cfg, stage) {
  if (!cfg.risk?.enabled || !state) return null
  const band = state.risk?.scored ? state.risk.band : cfg.risk.omittedBand
  const required =
    stage === 'pre-delegation'
      ? cfg.risk.preDelegationBands.includes(band)
      : cfg.risk.preReportBands.includes(band)
  if (!required) return null
  if (stage === 'pre-delegation' && state.risk?.scored !== true) {
    return {
      reason:
        'azoth_plan: this session is delegating to a lead with no risk record. Call ' +
        'azoth_plan open with the five-factor risk object (or azoth_plan risk if the plan is ' +
        `already open), then spawn ${cfg.risk.assistant} for the pre-delegation stage.`,
      info: { name: 'AzothRiskRequired', code: 'AZOTH_RISK_REQUIRED' },
    }
  }
  if (stage === 'pre-delegation' && cfg.risk.closureBands.includes(band)) {
    const closure = (state.basis ?? []).some(
      (item) => item.check === 'consistency' && item.verdict === 'pass',
    )
    if (!closure) {
      return {
        reason:
          `azoth_plan: band ${band} needs a consistency basis pass before delegation. Run the ` +
          'closure-feasibility calculation, record azoth_plan basis {check:"consistency", ' +
          'verdict:"pass", evidence:"<calc ids and residual>"}, then obtain the pre-delegation ' +
          'sign-off.',
        info: { name: 'AzothRiskClosure', code: 'AZOTH_RISK_CLOSURE_REQUIRED' },
      }
    }
  }
  if (stage === 'pre-report' && cfg.risk.preDelegationBands.includes(band)) {
    const pre = (state.signoffs ?? []).some(
      (item) => item.stage === 'pre-delegation' && item.verdict === 'pass' && !item.stale,
    )
    if (!pre) {
      return {
        reason:
          `azoth_plan: band ${band} report is held: the pre-delegation sign-off is missing or ` +
          `stale. Spawn ${cfg.risk.assistant} at pre-delegation and record azoth_plan signoff first.`,
        info: { name: 'AzothRiskReportSignoff', code: 'AZOTH_RISK_REPORT_SIGNOFF' },
      }
    }
  }
  const pass = (state.signoffs ?? []).some(
    (item) => item.stage === stage && item.verdict === 'pass' && !item.stale,
  )
  if (!pass) {
    return {
      reason:
        `azoth_plan: band ${band} ${stage === 'pre-delegation' ? 'delegation' : 'report'} is ` +
        `held: no passing ${stage} sign-off from ${cfg.risk.assistant}. Spawn it with the plan ` +
        'snapshot and the basis artefacts, apply every blocking finding, then record azoth_plan ' +
        `signoff {stage:"${stage}", verdict:"pass", ...}.`,
      info: {
        name: 'AzothRiskSignoff',
        code:
          stage === 'pre-delegation'
            ? 'AZOTH_RISK_DELEGATION_SIGNOFF'
            : 'AZOTH_RISK_REPORT_SIGNOFF',
      },
    }
  }
  return null
}

function delegationGate(exec, state, cfg) {
  if (!cfg.risk?.enabled || !state) return null
  const target =
    exec.name === 'subagent'
      ? String(exec.arguments?.agent_preset ?? exec.arguments?.agentPreset ?? '')
      : ''
  if (exec.name === 'subagent' && target === cfg.risk.assistant) return null
  const isLead = exec.name === 'subagent' && cfg.risk.plannerLeads.includes(target)
  const taskGate =
    exec.name === 'team_task_create' &&
    (state.risk?.scored === true || (state.leadDelegations ?? 0) > 0)
  if (!isLead && !taskGate) return null
  return signoffHold(state, cfg, 'pre-delegation')
}

function reportGate(state, cfg) {
  if (!state) return null
  if (cfg.contracts) {
    const contracts = contractHold(state)
    if (contracts) return contracts
  }
  if (!cfg.risk?.enabled) return null
  const engaged = state.risk?.scored === true || (state.leadDelegations ?? 0) > 0
  if (!engaged) return null
  return signoffHold(state, cfg, 'pre-report')
}

// ---------------------------------------------------------------------------------------
// trips

function addTrip(state, trip) {
  const duplicate = state.trips.find(
    (item) =>
      item.decision === trip.decision &&
      item.assumption === (trip.assumption ?? null) &&
      item.dispensation === (trip.dispensation ?? null) &&
      item.signal === trip.signal &&
      item.category === trip.category &&
      (item.status === 'open' || item.status === 'reopened'),
  )
  if (duplicate) {
    duplicate.evidence = trip.evidence ?? duplicate.evidence
    duplicate.calcId = trip.calcId ?? duplicate.calcId
    duplicate.callId = trip.callId ?? duplicate.callId
    duplicate.at = now()
    duplicate.severity = trip.severity ?? duplicate.severity
    return duplicate
  }
  const record = {
    id: nextId(state.trips, 'T'),
    decision: trip.decision,
    assumption: trip.assumption ?? null,
    dispensation: trip.dispensation ?? null,
    text: trip.text ?? '',
    category: trip.category,
    signal: trip.signal,
    evidence: trip.evidence ?? '',
    severity: trip.severity ?? 'trip',
    automatic: trip.automatic === true,
    calcId: trip.calcId ?? null,
    callId: trip.callId ?? null,
    codes: Array.isArray(trip.codes) ? trip.codes : [],
    detail: trip.detail ?? {},
    status: 'open',
    calcSeq: state.calcCount,
    at: now(),
    resolvedBy: null,
  }
  state.trips.push(record)
  if (state.trips.length > MAX_TRIPS) {
    const index = state.trips.findIndex((item) => item.status === 'resolved')
    state.trips.splice(index >= 0 ? index : 0, 1)
  }
  state.updatedAt = now()
  return record
}

function falsifierMatches(falsifier, signal) {
  if (!falsifier || falsifier === 'manual') return false
  if (signal.kind === 'error') return falsifier === 'error' || falsifier === 'hard_warning'
  if (signal.kind === 'non_finite') return falsifier === 'non_finite' || falsifier === 'hard_warning'
  if (signal.kind === 'converged_false') return falsifier === 'hard_warning'
  if (signal.kind === 'intake') {
    return falsifier === 'intake_refused' || falsifier === 'intake_hard_gap' || falsifier === 'any_warning'
  }
  if (signal.kind === 'code') {
    if (signal.hard) return falsifier === 'hard_warning' || falsifier === 'any_warning'
    if (falsifier === 'any_warning') return true
    if (falsifier === 'out_of_range') return signal.signal === 'OUT_OF_VALID_RANGE'
    return false
  }
  return false
}

function bound(assumption, signal, calcId) {
  if (signal.kind === 'intake') return assumption.calc === 'intake'
  if (assumption.calc === '*') return true
  return assumption.calc === calcId
}

function applySignals(state, signals, options) {
  if (!state || !signals.length) return { trips: [], falsified: [] }
  const { calcId, callId, cfg } = options
  const created = []
  const falsified = new Set()
  const openDecision = state.decisions.find((decision) => decisionState(state, decision) === 'open')
  const active = activeDecision(state)
  for (const signal of signals) {
    let matched = false
    for (const decision of state.decisions) {
      if (decision.status === 'closed') continue
      for (const candidate of decision.candidates) {
        for (const assumption of candidate.assumptions) {
          if (!bound(assumption, signal, calcId)) continue
          if (!falsifierMatches(assumption.falsifier, signal)) continue
          matched = true
          falsified.add(assumption.id)
          const trip = addTrip(state, {
            decision: decision.id,
            assumption: assumption.id,
            text: assumption.text,
            category: assumption.category,
            signal: signal.signal,
            evidence: signal.evidence ?? '',
            severity: 'trip',
            automatic: true,
            calcId,
            callId,
            codes: signal.codes ?? [],
            detail: signal.detail ?? {},
          })
          if (!created.includes(trip)) created.push(trip)
        }
      }
    }
    if (!matched && signal.hard && !openDecision && active) {
      const trip = addTrip(state, {
        decision: active.id,
        assumption: null,
        text: `the chosen path in ${active.id}`,
        category: signal.category ?? 'numerical',
        signal: signal.signal,
        evidence: signal.evidence ?? '',
        severity: 'trip',
        automatic: true,
        calcId,
        callId,
        codes: signal.codes ?? [],
        detail: signal.detail ?? {},
      })
      if (!created.includes(trip)) created.push(trip)
    }
    for (const dispensation of state.dispensations) {
      if (dispensation.status !== 'granted') continue
      if (!dispensation.falsifier || dispensation.falsifier === 'manual') continue
      if (!bound({ calc: dispensation.calc ?? '*' }, signal, calcId)) continue
      if (!falsifierMatches(dispensation.falsifier, signal)) continue
      const trip = addTrip(state, {
        decision: dispensation.decision,
        assumption: null,
        dispensation: dispensation.id,
        text: dispensation.assumption,
        category: dispensation.category ?? dispensation.case_category ?? 'applicability',
        signal: signal.signal,
        evidence: signal.evidence ?? '',
        severity: 'trip',
        automatic: true,
        calcId,
        callId,
        codes: signal.codes ?? [],
        detail: signal.detail ?? {},
      })
      if (!created.includes(trip)) created.push(trip)
    }
  }
  return { trips: created, falsified: [...falsified] }
}

function evaluateCalc(result, cfg) {
  if (!result || result.isError) {
    return [
      {
        kind: 'error',
        signal: 'error',
        category: 'numerical',
        hard: true,
        evidence: result?.error?.message ? String(result.error.message).slice(0, 500) : 'the calculation failed',
        detail: { type: result?.error?.type ?? 'error' },
      },
    ]
  }
  const document = result.value ?? {}
  const output = document.result ?? {}
  const codes = new Set()
  const provenance = output.provenance ?? {}
  if (Array.isArray(provenance.warning_codes)) {
    for (const code of provenance.warning_codes) if (typeof code === 'string') codes.add(code)
  }
  if (Array.isArray(output.warnings)) {
    for (const warning of output.warnings) {
      if (typeof warning?.code === 'string') codes.add(warning.code)
    }
  }
  const signals = []
  let nonFinite = false
  let convergedFalse = false
  const detail = {}
  walk(
    output,
    (node) => {
      if (
        has(node, 'magnitude') &&
        node.magnitude === null &&
        typeof node.unit === 'string' &&
        node.skipped !== true
      ) {
        nonFinite = true
      }
      if (has(node, 'converged') && node.converged === false) convergedFalse = true
      for (const key of ['converged', 'residual', 'iterations', 'skipped']) {
        if (detail[key] === undefined && has(node, key)) detail[key] = node[key]
      }
    },
    { depth: 0, nodes: 20_000 },
  )
  if (nonFinite) {
    signals.push({
      kind: 'non_finite',
      signal: 'non_finite',
      category: 'numerical',
      hard: true,
      evidence: 'a quantity serialised as a non-finite value',
      detail,
    })
  }
  if (convergedFalse) {
    signals.push({
      kind: 'converged_false',
      signal: 'converged_false',
      category: 'numerical',
      hard: true,
      evidence: 'the solver reported converged: false',
      detail,
    })
  }
  for (const code of codes) {
    const hard = cfg.hardCodes.has(code)
    signals.push({
      kind: 'code',
      signal: code,
      category: cfg.categories[code] ?? (hard ? 'numerical' : 'validity'),
      hard,
      evidence: `warning ${code}`,
      codes: [code],
      detail,
    })
  }
  const intake = document.intake
  if (intake) {
    const verdict = intake.verdict
    const hardGap =
      Array.isArray(intake.register) && intake.register.some((gap) => gap?.class === 'hard')
    if (verdict === 'refused' || hardGap) {
      signals.push({
        kind: 'intake',
        signal: verdict === 'refused' ? 'intake_refused' : 'intake_hard_gap',
        category: 'evidence',
        hard: true,
        evidence: `intake ${verdict ?? 'flagged'} for ${document.id ?? intake.target ?? 'the target'}`,
        codes: [],
        detail: {},
      })
    }
  }
  return signals
}

function evaluateIntake(result) {
  if (!result || result.isError) return []
  const value = result.value ?? {}
  const verdict = value.verdict ?? value.intake?.verdict
  const register = value.register ?? value.intake?.register ?? []
  const hardGap = Array.isArray(register) && register.some((gap) => gap?.class === 'hard')
  if (verdict !== 'refused' && !hardGap) return []
  return [
    {
      kind: 'intake',
      signal: verdict === 'refused' ? 'intake_refused' : 'intake_hard_gap',
      category: 'evidence',
      hard: true,
      evidence: `intake ${verdict ?? 'flagged'}${hardGap ? ' with a hard gap' : ''}`,
      codes: [],
      detail: {},
    },
  ]
}

function evaluateExtension(result, toolName) {
  if (!result || result.isError) {
    return [
      {
        kind: 'error',
        signal: 'error',
        category: 'evidence',
        hard: true,
        evidence: result?.error?.message
          ? String(result.error.message).slice(0, 500)
          : `${toolName} failed`,
        detail: { tool: toolName, type: result?.error?.type ?? 'error' },
      },
    ]
  }
  const value = result.value ?? {}
  const signals = []
  if (toolName === 'azoth_plant' && value.provenance?.kind === 'application-extension') {
    const registered = Array.isArray(value.provenance.registered_calculations)
      ? value.provenance.registered_calculations.join(', ')
      : ''
    signals.push({
      kind: 'code',
      signal: 'APPLICATION_EXTENSION',
      category: 'evidence',
      hard: false,
      evidence:
        `azoth_plant result is an application extension (${value.provenance.port_status ?? 'not a NeqSim port'})` +
        `${registered ? `; registered calculations used: ${registered}` : ''}`,
      codes: ['APPLICATION_EXTENSION'],
      detail: { tool: toolName, kind: value.kind ?? null, registered: registered || null },
    })
  }
  if (toolName === 'azoth_pid' && value.kind === 'check' && value.ok === false) {
    signals.push({
      kind: 'code',
      signal: 'DESIGN_CHECK_ERRORS',
      category: 'evidence',
      hard: false,
      evidence: `P&ID check reported ${value.errors ?? 0} error(s)`,
      codes: ['DESIGN_CHECK_ERRORS'],
      detail: { tool: toolName, kind: value.kind, errors: value.errors ?? null },
    })
  }
  return signals
}

function walk(value, visit, state) {
  if (state.nodes <= 0 || state.depth > 32) return
  state.nodes -= 1
  if (value === null || typeof value !== 'object') return
  if (Array.isArray(value)) {
    for (const item of value) {
      state.depth += 1
      walk(item, visit, state)
      state.depth -= 1
    }
    return
  }
  visit(value)
  for (const child of Object.values(value)) {
    state.depth += 1
    walk(child, visit, state)
    state.depth -= 1
  }
}

// ---------------------------------------------------------------------------------------
// holds

function holdReason(state, cfg, calcId = null) {
  if (!state) return undefined
  const active = state.decisions.filter((decision) => decision.status !== 'closed')
  if (!active.length) {
    if (state.calcCount >= cfg.requirePlanAfter) {
      return {
        reason:
          `azoth_calc is held: ${state.calcCount} calculation(s) have run without an active ` +
          `plan. Call azoth_plan open with the problem, the criteria and at least ` +
          `${cfg.minimumCandidates} candidate paths (each with cost, assumptions, categories ` +
          'and falsifiers), then azoth_plan choose. A single lookup is free.',
        info: { name: 'AzothPlanRequired', code: 'AZOTH_PLAN_REQUIRED' },
      }
    }
    return undefined
  }
  const proposed = state.dispensations.filter((item) => item.status === 'proposed')
  if (proposed.length) {
    const first = proposed[0]
    const more = proposed.length > 1 ? ` (and ${proposed.length - 1} more)` : ''
    return {
      reason: [
        `azoth_calc is held: dispensation ${first.id} is proposed${more} and the user has not decided.`,
        'Present this case and ask for "grant X" or "decline X":',
        '',
        renderDispensationCase(first),
      ].join('\n'),
      info: { name: 'AzothDispensationProposed', code: 'AZOTH_DISPENSATION_PROPOSED' },
    }
  }
  const trips = holdingTrips(state)
  if (trips.length) {
    const lines = trips.slice(0, 6).map((trip) => {
      const subject = trip.assumption
        ? `assumption "${trip.assumption}"${trip.text ? ` (${trip.text})` : ''}`
        : trip.dispensation
          ? `dispensation "${trip.dispensation}"${trip.text ? ` (${trip.text})` : ''}`
          : `the chosen path in ${trip.decision}`
      return `- ${trip.id} ${trip.category}: ${subject} was falsified by ${trip.signal}${
        trip.calcId ? ` in ${trip.calcId}` : ''
      }.`
    })
    const decision = trips[0].decision
    const assumption = trips.find((trip) => trip.assumption)?.assumption
    const dispensation = trips.find((trip) => trip.dispensation)?.dispensation
    const recovery = dispensation
      ? `Call azoth_plan dispense {"dispensation":{"stage":"close","id":"${dispensation}",` +
        `"disposition":"falsified","closure":...}}, then reopen the decision and choose again.`
      : assumption
        ? `Call azoth_plan reopen {"decision":"${decision}","reason":...,"evidence":...} and choose ` +
          `again, or azoth_plan resolve {"assumption":"${assumption}","evidence":...} if it survived.`
        : `Call azoth_plan reopen {"decision":"${decision}","reason":...,"evidence":...} and choose again.`
    return {
      reason: [
        `azoth_calc is held: decision "${decision}" is tripped.`,
        ...lines,
        recovery,
        'Further calculations are refused until the decision is re-chosen or the trip is resolved.',
      ].join('\n'),
      info: { name: 'AzothPlanHeld', code: 'AZOTH_PLAN_HELD' },
    }
  }
  const scopeHold = dispensationScopeHold(state, calcId)
  if (scopeHold) return scopeHold
  const overrun = stepOverrun(state)
  if (overrun) {
    return {
      reason:
        `azoth_calc is held: step ${overrun.step.id} "${overrun.step.description}" has run ` +
        `${overrun.elapsedMinutes.toFixed(0)} min against a ${overrun.step.time_box_minutes}-` +
        `minute box. Call azoth_plan review with extend_minutes to extend it, or ` +
        `fallback_started: true and the fallback${
          overrun.step.fallback ? ` (${overrun.step.fallback})` : ''
        }.`,
      info: { name: 'AzothPlanOverrun', code: 'AZOTH_STEP_OVERRUN' },
    }
  }
  const current = activeDecision(state)
  const due = reviewDue(state, cfg)
  if (current && current.choice && due) {
    const detail =
      due.kind === 'calculations'
        ? `${due.count} calculations since the last review`
        : `${due.minutes.toFixed(0)} minutes since the last review`
    return {
      reason:
        `azoth_calc is held for a checkpoint: ${detail} of decision "${current.id}". Call ` +
        `azoth_plan review {"decision":"${current.id}","verdict":"confirm",...} with at_risk, ` +
        'remaining_minutes and evidence, or verdict "reconsider" to reopen it.',
      info: { name: 'AzothPlanCheckpoint', code: 'AZOTH_PLAN_CHECKPOINT' },
    }
  }
  return undefined
}

function dispensationScopeHold(state, calcId) {
  const grants = chosenDispensations(state)
  if (!grants.length) return null
  const step = activeStep(state)?.id ?? state.activeStepId
  const inScope = grants.some((dispensation) =>
    (dispensation.scope ?? []).some(
      (item) => item === '*' || (calcId && item === calcId) || (step && item === step),
    ),
  )
  if (inScope) return null
  const scopes = grants
    .map((dispensation) => `${dispensation.id}: ${(dispensation.scope ?? []).join(', ') || '(none)'}`)
    .join('; ')
  return {
    reason:
      `azoth_calc is held: ${calcId ?? 'this calculation'} is outside the scope of the ` +
      `granted dispensation (${scopes}). Record a step inside the scope, run the calculation ` +
      'the grant covers, or close the grant.',
    info: { name: 'AzothDispensationScope', code: 'AZOTH_DISPENSATION_SCOPE' },
  }
}

function activeStep(state) {
  if (!state.activeStepId) return null
  const step = state.steps.find((item) => item.id === state.activeStepId)
  return step && step.status === 'active' ? step : null
}

function stepOverrun(state) {
  const step = activeStep(state)
  if (!step || !step.time_box_minutes || step.fallback_started) return null
  const elapsedMinutes = (Date.now() - (step.startedAt ?? Date.now())) / 60_000
  if (elapsedMinutes < step.time_box_minutes) return null
  return { step, elapsedMinutes }
}

function reviewDue(state, cfg) {
  const current = activeDecision(state)
  if (!current || !current.choice) return null
  if (cfg.reviewAfterCalcs > 0 && state.calcSinceReview >= cfg.reviewAfterCalcs) {
    return { kind: 'calculations', count: state.calcSinceReview }
  }
  if (cfg.reviewAfterMinutes > 0) {
    const elapsed = (Date.now() - (state.reviewWindowStartedAt ?? Date.now())) / 60_000
    if (elapsed >= cfg.reviewAfterMinutes) return { kind: 'minutes', minutes: elapsed }
  }
  return null
}

// ---------------------------------------------------------------------------------------
// external computation
//
// A bash command that runs an interpreter is a calculation outside azoth. It runs only
// under a permit whose command matches and whose purpose and verification the user has
// approved; the result is logged and bannered so the report can say where the number came
// from.

function activeChoice(state) {
  const decision = activeDecision(state)
  return decision?.choice ? decision : null
}

function numberOrNull(value) {
  const number = Number(value)
  return Number.isFinite(number) && number >= 0 ? number : null
}

function findPermit(state, id) {
  return state.permits.find((permit) => permit.id === id)
}

function permitMatches(permit, command, stepId) {
  if (!permit || (permit.status !== 'requested' && permit.status !== 'approved')) return false
  const target = String(command ?? '').trim()
  const wanted = String(permit.command ?? '').trim()
  if (!target || !wanted) return false
  if (permit.prefix ? !target.startsWith(wanted) : target !== wanted) return false
  if (permit.scope === 'step') return Boolean(permit.step) && permit.step === stepId
  return true
}

function matchingPermit(state, command, callId) {
  const stepId = state.activeStepId ?? null
  const found = state.permits.filter((permit) => {
    if (!permitMatches(permit, command, stepId)) return false
    if (
      permit.scope === 'once' &&
      permit.status === 'approved' &&
      permit.approvedCallId !== callId
    ) {
      return false
    }
    return true
  })
  return found.find((permit) => permit.status === 'approved') ?? found[0] ?? null
}

function markPermitApproved(state, permitId, callId, by) {
  const permit = findPermit(state, permitId)
  if (!permit || permit.status !== 'requested') return
  permit.status = 'approved'
  permit.approvedAt = now()
  permit.approvedBy = by
  permit.approvedCallId = callId ?? null
  state.updatedAt = now()
}

function consumePermit(state, permit, callId) {
  if (!permit) return
  permit.usedCallId = callId ?? null
  permit.uses = (permit.uses ?? 0) + 1
  if (permit.scope === 'once') permit.status = 'consumed'
}

function externalOutcome(result) {
  if (result?.isError) {
    return { exitCode: null, timedOut: false, kind: 'error', failed: true }
  }
  const value = result?.value ?? {}
  const kind = typeof value.kind === 'string' ? value.kind : 'foreground'
  const exitCode = Number.isInteger(value.exitCode) ? value.exitCode : null
  const timedOut = value.timedOut === true
  return {
    exitCode,
    timedOut,
    kind,
    failed: timedOut || (exitCode !== null && exitCode !== 0),
  }
}

function externalBanner(permit, command, outcome) {
  const who = permit?.approvedBy ? `approved by ${permit.approvedBy}` : 'not approved'
  const exit = outcome.exitCode === null ? '' : `; exit: ${outcome.exitCode}`
  const job = outcome.kind === 'promoted' ? '; promoted to a background job' : ''
  const failed = outcome.failed ? ' — FAILED; record the failure' : ''
  return (
    `EXTERNAL — not an azoth result; permit ${permit?.id ?? '?'} ` +
    `(${permit?.scope ?? '?'}, ${who}); verification: ${permit?.verification ?? 'not recorded'}` +
    `${exit}${job}${failed}\ncommand: ${String(command).slice(0, 200)}`
  )
}

function bashGate(exec, cfg) {
  const session = exec.agent?.session
  if (!session) return null
  const command = String(exec.arguments?.command ?? '')
  const kind = classifyCommand(command)
  if (kind === 'readonly' || kind === 'neutral' || kind === 'sanctioned-read') return null
  const state = planFor(session)
  const hold = holdReason(state, cfg, null)
  if (kind === 'sanctioned-compute') {
    if (cfg.gateSanctionedBridge && !state.decisions.length) {
      return {
        kind: 'deny',
        reason:
          'azoth is being called through bash. Open a plan with azoth_plan (or use azoth_calc) ' +
          'so the decision and its assumptions are recorded.',
        info: { name: 'AzothPlanRequired', code: 'AZOTH_PLAN_REQUIRED' },
      }
    }
    return hold ? { kind: 'deny', ...hold } : null
  }
  if (!state.decisions.length) {
    return {
      kind: 'deny',
      reason:
        'External computation is refused: no plan with a chosen path. Call azoth_plan open and ' +
        'choose first, then azoth_plan permit with the command, purpose and verification.',
      info: { name: 'AzothExternalPlanRequired', code: 'AZOTH_EXTERNAL_PLAN_REQUIRED' },
    }
  }
  if (hold) return { kind: 'deny', ...hold }
  if (!activeChoice(state)) {
    return {
      kind: 'deny',
      reason:
        'External computation is refused: the plan has no chosen path. Call azoth_plan choose ' +
        'first, then azoth_plan permit with the command, purpose and verification.',
      info: { name: 'AzothExternalPlanRequired', code: 'AZOTH_EXTERNAL_PLAN_REQUIRED' },
    }
  }
  const permit = matchingPermit(state, command, exec.callId)
  if (!permit) {
    return {
      kind: 'deny',
      reason:
        `External computation is refused: \`${command.slice(0, 200)}\` has no permit. Call ` +
        'azoth_plan permit {"command":...,"scope":"once|step|session","purpose":...,' +
        '"verification":...}; a matching command then asks the user to approve it. Use azoth_calc ' +
        'for any number azoth can calculate.',
      info: { name: 'AzothExternalPermitRequired', code: 'AZOTH_EXTERNAL_PERMIT_REQUIRED' },
    }
  }
  if (permit.status === 'approved') {
    externalRuns.set(exec, { permitId: permit.id, command, mode: 'approved' })
    return null
  }
  if (cfg.externalCompute === 'allow') {
    externalRuns.set(exec, { permitId: permit.id, command, mode: 'launcher' })
    return null
  }
  if (cfg.externalCompute !== 'ask') {
    return {
      kind: 'deny',
      reason:
        `External computation is refused by [plan].external_compute = "${cfg.externalCompute}". ` +
        `Permit ${permit.id} covers \`${command.slice(0, 120)}\`; relaunch with ` +
        '--allow-external-compute to approve it for this session.',
      info: {
        name: 'AzothExternalApprovalUnavailable',
        code: 'AZOTH_EXTERNAL_APPROVAL_UNAVAILABLE',
      },
    }
  }
  externalRuns.set(exec, { permitId: permit.id, command, mode: 'user' })
  return {
    kind: 'ask',
    reason: `azoth-plan: external computation ${permit.id}: ${command.slice(0, 300)}`,
    displayReason: {
      en:
        `Run an external calculation? ${permit.purpose} ` +
        `Verification: ${permit.verification}. Command: ${command.slice(0, 160)}`,
    },
  }
}

// ---------------------------------------------------------------------------------------
// actions

function reduce(state, args, context) {
  const cfg = context.cfg
  const action = args?.action
  switch (action) {
    case 'open':
      return openPlan(state, args, context, cfg)
    case 'risk':
      return recordRisk(state, args, context, cfg)
    case 'signoff':
      return recordSignoff(state, args, context, cfg)
    case 'add':
      return addDecision(state, args, context, cfg)
    case 'choose':
      return choose(state, args, context)
    case 'step':
      return recordStep(state, args, context)
    case 'basis':
      return recordBasis(state, args, context)
    case 'feasibility':
      return recordFeasibility(state, args)
    case 'fail':
      return recordFailure(state, args, context)
    case 'target':
      return recordTarget(state, args)
    case 'compare':
      return recordComparison(state, args)
    case 'job':
      return recordJob(state, args)
    case 'trip':
      return recordTrip(state, args, context)
    case 'reopen':
      return reopen(state, args, context)
    case 'resolve':
      return resolve(state, args, context, cfg)
    case 'review':
      return review(state, args, context, cfg)
    case 'permit':
      return recordPermit(state, args, context)
    case 'dispense':
      return dispense(state, args, context, cfg)
    case 'contract':
      return recordContract(state, args, context, cfg)
    case 'deliverable':
      return recordDeliverable(state, args, context, cfg)
    case 'close':
      return closePlan(state, args, context, cfg)
    case 'status':
      return { message: renderState(state) }
    default:
      throw new Error(
        'azoth_plan: `action` must be open, risk, signoff, add, choose, step, basis, ' +
          'feasibility, fail, target, compare, job, trip, reopen, resolve, review, permit, ' +
          'dispense, contract, deliverable, close or status',
      )
  }
}

function openPlan(state, args, context, cfg) {
  if (state.decisions.some((decision) => decision.status !== 'closed')) {
    throw new Error('azoth_plan: a plan is already active; close it before opening another')
  }
  const problem = text(args.problem, 'problem', 2000)
  const criteria = stringList(args.criteria, 'criteria', 1, 10, 500)
  state.projectRoot = ''
  state.questions = []
  const risk = cfg.risk.enabled && args.risk !== undefined ? parseRisk(args.risk, cfg) : null
  const band = cfg.risk.enabled ? (risk ? risk.band : cfg.risk.omittedBand) : null
  const candidates = validateCandidates(state, args.candidates, cfg, new Set(), new Set(), band)
  const questions = parseQuestions(state, args.questions, 'D1', candidates)
  attachQuestionAnswers(candidates, questions)
  requireStudyFields(state, candidates, questions)
  state.problem = problem
  state.criteria = criteria
  state.decisions = [createDecision('D1', null, 'concept selection', candidates)]
  state.steps = []
  state.trips = []
  state.reviews = []
  state.permits = []
  state.externalLog = []
  state.questions = questions
  state.basis = []
  state.failures = []
  state.targets = []
  state.comparisons = []
  state.jobs = []
  state.dispensations = []
  state.contracts = []
  state.deliverables = []
  state.risk = risk
  state.signoffs = []
  state.riskRevisions = risk ? [{ band: risk.band, factors: risk.factors, at: risk.at }] : []
  state.leadDelegations = 0
  state.assistantSpawns = []
  state.reportSignoffBypassed = false
  state.activeStepId = null
  state.ceremony = questions.length ? 'study' : 'simple'
  state.reviewWindowStartedAt = Date.now()
  state.calcSinceReview = 0
  state.closedAt = null
  state.closeReason = null
  state.updatedAt = now()
  return {
    message:
      `opened D1 (concept selection) with ${candidates.length} candidates; ` +
      'call azoth_plan choose with the best path and why',
  }
}

function addDecision(state, args, context, cfg) {
  if (!state.decisions.length || state.decisions.every((decision) => decision.status === 'closed')) {
    throw new Error('azoth_plan: open a plan before adding a decision')
  }
  if (state.decisions.length >= MAX_DECISIONS) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_DECISIONS} decisions`)
  }
  const parentId = args.parent ? text(args.parent, 'parent', 40) : state.decisions[0].id
  const parent = findDecision(state, parentId)
  if (!parent) throw new Error(`azoth_plan: no decision "${parentId}"`)
  const parentState = decisionState(state, parent)
  if (parentState !== 'chosen') {
    throw new Error(`azoth_plan: choose the parent decision "${parentId}" first; it is ${parentState}`)
  }
  const question = text(args.question, 'question', 2000)
  const decisionId = nextId(state.decisions, 'D')
  const candidates = validateCandidates(
    state,
    args.candidates,
    cfg,
    assumptionIds(state),
    candidateIds(state),
    cfg.risk.enabled ? (state.risk?.band ?? cfg.risk.omittedBand) : null,
  )
  const questions = parseQuestions(state, args.questions, decisionId, candidates)
  attachQuestionAnswers(candidates, questions)
  requireStudyFields(state, candidates, questions)
  const decision = createDecision(decisionId, parentId, question, candidates)
  state.decisions.push(decision)
  state.questions.push(...questions)
  state.updatedAt = now()
  return {
    message: `added ${decision.id} under ${parentId} with ${candidates.length} candidates; call azoth_plan choose`,
  }
}

function choose(state, args, context) {
  const id = text(args.decision, 'decision', 40)
  const decision = findDecision(state, id)
  if (!decision) throw new Error(`azoth_plan: no decision "${id}"`)
  const stateName = decisionState(state, decision)
  if (stateName !== 'open' && stateName !== 'stale') {
    throw new Error(`azoth_plan: decision "${id}" is ${stateName}; only an open decision can be chosen`)
  }
  if (decision.parent) {
    const parent = findDecision(state, decision.parent)
    const parentState = decisionState(state, parent)
    if (parentState !== 'chosen') {
      throw new Error(`azoth_plan: choose the parent decision "${parent.id}" first; it is ${parentState}`)
    }
  }
  const candidateId = text(args.candidate, 'candidate', 80)
  const candidate = decision.candidates.find((item) => item.id === candidateId)
  if (!candidate) {
    throw new Error(
      `azoth_plan: decision "${id}" has no candidate "${candidateId}" (${decision.candidates
        .map((item) => item.id)
        .join(', ')})`,
    )
  }
  const bad = candidate.assumptions.find(
    (assumption) => assumptionStatus(state, assumption.id) === 'falsified',
  )
  if (bad) {
    throw new Error(
      `azoth_plan: candidate "${candidateId}" depends on falsified assumption "${bad.id}"; ` +
        `choose another path or resolve "${bad.id}" with evidence`,
    )
  }
  const references = candidate.assumptions
    .map((assumption) => assumption.dispensation)
    .filter(Boolean)
  for (const reference of references) {
    const dispensation = findDispensation(state, reference)
    if (!dispensation) {
      throw new Error(
        `azoth_plan: candidate "${candidateId}" names unknown dispensation "${reference}"`,
      )
    }
    if (dispensation.status !== 'granted') {
      throw new Error(
        `azoth_plan: candidate "${candidateId}" names dispensation "${reference}", which is ` +
          `${dispensation.status}; only a granted dispensation can be chosen`,
      )
    }
  }
  if (references.length) {
    const automatic =
      candidate.assumptions.some((assumption) => AUTOMATIC.has(assumption.falsifier)) ||
      references.some((reference) => {
        const dispensation = findDispensation(state, reference)
        return dispensation && dispensation.falsifier && dispensation.falsifier !== 'manual'
      })
    if (!automatic) {
      throw new Error(
        `azoth_plan: candidate "${candidateId}" rests on a dispensation but carries no ` +
          'automatic falsifier; add one or name a grant whose falsifier is automatic',
      )
    }
  }
  const dropped = dispensedQuestions(state)
  const questions = state.questions.filter(
    (item) => item.decision === id && item.priority === 'primary',
  )
  for (const item of questions) {
    if (dropped.has(item.id)) continue
    if (item.answer_by !== candidateId) {
      throw new Error(
        `azoth_plan: candidate "${candidateId}" does not answer ${item.id} ("${item.text}"); ` +
          `choose "${item.answer_by}" or change the question's answer_by`,
      )
    }
    if (!candidate.fidelities.includes(item.fidelity)) {
      throw new Error(
        `azoth_plan: candidate "${candidateId}" does not provide ${item.fidelity} for ${item.id}`,
      )
    }
  }
  const rationale = text(args.rationale, 'rationale', 4000)
  const revision = decision.revisions.filter((item) => item.event === 'choose').length + 1
  decision.choice = {
    candidate: candidateId,
    rationale,
    revision,
    at: now(),
    callId: context.callId ?? null,
  }
  decision.revisions.push({ ...decision.choice, event: 'choose' })
  decision.status = 'chosen'
  state.calcSinceReview = 0
  state.reviewWindowStartedAt = Date.now()
  state.updatedAt = now()
  return { message: `chose ${candidateId} for ${id} (revision ${revision})` }
}

function latestBasis(state) {
  const latest = new Map()
  for (const item of state.basis) latest.set(item.check, item)
  return latest
}

function missingBasis(state, kind) {
  const required = REQUIRED_BASIS[kind] ?? []
  const latest = latestBasis(state)
  return required.filter((check) => {
    const item = latest.get(check)
    return !item || item.verdict === 'fail'
  })
}

const KIND_FIDELITY = {
  thermo: ['thermo'],
  steady: ['steady'],
  transport: ['steady'],
  transient: ['transient', 'field', 'olga'],
  field: ['field'],
  solver: ['steady', 'transient', 'field', 'olga'],
}

function parseFeasibility(value, field) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error(
      `azoth_plan: \`${field}\` must be {dt_s, cost_per_step_ms, inversion_conditioning, ` +
        'singular_closures, estimated_minutes, fallback, success_test}',
    )
  }
  const dt = Number(value.dt_s)
  const cost = Number(value.cost_per_step_ms)
  const estimated = Number(value.estimated_minutes)
  if (!Number.isFinite(dt) || dt <= 0) {
    throw new Error(`azoth_plan: \`${field}.dt_s\` must be a positive number`)
  }
  if (!Number.isFinite(cost) || cost <= 0) {
    throw new Error(`azoth_plan: \`${field}.cost_per_step_ms\` must be a positive number`)
  }
  if (!Number.isFinite(estimated) || estimated <= 0) {
    throw new Error(`azoth_plan: \`${field}.estimated_minutes\` must be a positive number`)
  }
  return {
    dt_s: dt,
    cost_per_step_ms: cost,
    inversion_conditioning: text(
      value.inversion_conditioning,
      `${field}.inversion_conditioning`,
      500,
    ),
    singular_closures: text(value.singular_closures, `${field}.singular_closures`, 500),
    estimated_minutes: estimated,
    fallback: text(value.fallback, `${field}.fallback`, 500),
    success_test: text(value.success_test, `${field}.success_test`, 500),
  }
}

function updateStep(state, args) {
  const id = text(args.step, 'step', 40)
  const step = state.steps.find((item) => item.id === id)
  if (!step) throw new Error(`azoth_plan: no step "${id}"`)
  const status = args.status
  if (!STEP_STATUSES.includes(status)) {
    throw new Error(`azoth_plan: step status must be one of ${STEP_STATUSES.join(', ')}`)
  }
  step.status = status
  if (status !== 'active') step.finishedAt = Date.now()
  if (status === 'done' || status === 'failed') {
    for (const permit of state.permits) {
      if (permit.step === id && permit.status !== 'revoked') permit.status = 'revoked'
    }
    if (state.activeStepId === id) state.activeStepId = null
  }
  state.updatedAt = now()
  return { message: `step ${id} is ${status}` }
}

function recordStep(state, args, context) {
  if (args.step !== undefined && args.status !== undefined) return updateStep(state, args)
  const active = activeDecision(state)
  if (!active) throw new Error('azoth_plan: choose a decision before recording a step')
  if (state.steps.length >= MAX_STEPS) throw new Error(`azoth_plan: a plan is limited to ${MAX_STEPS} steps`)
  const description = text(args.description, 'description', 2000)
  const kind = args.kind === undefined ? 'check' : args.kind
  if (!STEP_KINDS.includes(kind)) {
    throw new Error(`azoth_plan: step kind must be one of ${STEP_KINDS.join(', ')}`)
  }
  const depends = args.depends_on === undefined
    ? []
    : stringList(args.depends_on, 'depends_on', 0, 20, 40)
  for (const id of depends) {
    if (!findDecision(state, id) && !findAssumption(state, id)) {
      throw new Error(`azoth_plan: step depends on unknown id "${id}"`)
    }
  }
  const timeBox = args.time_box_minutes === undefined
    ? kind === 'solver'
      ? 40
      : 0
    : Number(args.time_box_minutes)
  if (!Number.isFinite(timeBox) || timeBox < 0) {
    throw new Error('azoth_plan: `time_box_minutes` must be a non-negative number')
  }
  const estimated = args.estimated_minutes === undefined ? null : Number(args.estimated_minutes)
  if (estimated !== null && (!Number.isFinite(estimated) || estimated <= 0)) {
    throw new Error('azoth_plan: `estimated_minutes` must be a positive number')
  }
  if (estimated !== null && timeBox > 0 && estimated > timeBox && args.accept_overrun !== true) {
    throw new Error(
      `azoth_plan: the estimate (${estimated} min) exceeds the ${timeBox}-minute box; ` +
        'shorten it or pass accept_overrun: true to record the overrun',
    )
  }
  const overrunAccepted = estimated !== null && timeBox > 0 && estimated > timeBox
  if (state.ceremony === 'study' && REQUIRED_BASIS[kind]) {
    const missing = missingBasis(state, kind)
    if (missing.length) {
      throw new Error(
        `azoth_plan: a ${kind} step needs basis checks first (${missing.join(', ')}); ` +
          'call azoth_plan basis with the check, verdict and evidence',
      )
    }
    if (KIND_FIDELITY[kind]) {
      const questionId = text(args.question, 'question', 40)
      const question = state.questions.find(
        (item) => item.id === questionId && item.decision === active.id,
      )
      if (!question) {
        throw new Error(
          `azoth_plan: a ${kind} step needs a question of ${active.id} that it answers`,
        )
      }
      if (!dispensedQuestions(state).has(question.id)) {
        if (!KIND_FIDELITY[kind].includes(question.fidelity)) {
          throw new Error(
            `azoth_plan: ${question.id} is a ${question.fidelity} question; a ${kind} step ` +
              `answers ${KIND_FIDELITY[kind].join(', ')}`,
          )
        }
        if (question.answer_by !== active.choice.candidate) {
          throw new Error(
            `azoth_plan: the chosen candidate "${active.choice.candidate}" does not answer ` +
              `${question.id} (${question.answer_by} does)`,
          )
        }
      }
    }
  }
  let feasibility = null
  if (kind === 'solver') {
    if (args.feasibility === undefined) {
      throw new Error(
        'azoth_plan: a solver step needs feasibility {dt_s, cost_per_step_ms, ' +
          'inversion_conditioning, singular_closures, estimated_minutes, fallback, success_test}',
      )
    }
    feasibility = parseFeasibility(args.feasibility, 'feasibility')
  } else if (args.feasibility !== undefined) {
    feasibility = parseFeasibility(args.feasibility, 'feasibility')
  }
  const step = {
    id: nextId(state.steps, 'S'),
    description,
    kind,
    depends_on: depends,
    time_box_minutes: timeBox,
    success_test: optionalText(args.success_test, 'success_test', 500),
    fallback: optionalText(args.fallback, 'fallback', 500),
    estimated_minutes: estimated,
    budget_note: overrunAccepted
      ? `accepted overrun: estimate ${estimated} min against a ${timeBox}-minute box`
      : null,
    feasibility,
    startedAt: Date.now(),
    finishedAt: null,
    status: 'active',
    fallback_started: false,
    at: now(),
    callId: context.callId ?? null,
    stale: false,
  }
  state.steps.push(step)
  state.activeStepId = step.id
  state.updatedAt = now()
  return {
    message:
      `recorded ${step.id} (${kind}${timeBox ? `, ${timeBox} min box` : ''}): ${description}`,
  }
}

function recordFeasibility(state, args) {
  const id = text(args.step, 'step', 40)
  const step = state.steps.find((item) => item.id === id)
  if (!step) throw new Error(`azoth_plan: no step "${id}"`)
  if (!['solver', 'transport', 'transient'].includes(step.kind)) {
    throw new Error(`azoth_plan: ${id} is a ${step.kind} step; feasibility is for a solver`)
  }
  step.feasibility = parseFeasibility(args, 'feasibility')
  state.updatedAt = now()
  return { message: `recorded feasibility for ${id}` }
}

function recordBasis(state, args, context) {
  const decision = activeDecision(state)
  if (!decision) throw new Error('azoth_plan: open a plan before a basis check')
  const check = args.check
  if (!BASIS_CHECKS.includes(check)) {
    throw new Error(`azoth_plan: basis check must be one of ${BASIS_CHECKS.join(', ')}`)
  }
  const verdict = args.verdict
  if (!BASIS_VERDICTS.includes(verdict)) {
    throw new Error(`azoth_plan: basis verdict must be one of ${BASIS_VERDICTS.join(', ')}`)
  }
  const evidence = text(args.evidence, 'evidence', 4000)
  if (state.basis.length >= MAX_BASIS) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_BASIS} basis checks`)
  }
  const step = args.step !== undefined ? text(args.step, 'step', 40) : state.activeStepId
  const record = {
    id: nextId(state.basis, 'B'),
    check,
    verdict,
    evidence,
    decision: decision.id,
    step: step ?? null,
    at: now(),
  }
  state.basis.push(record)
  if (verdict === 'fail') {
    addTrip(state, {
      decision: decision.id,
      assumption: null,
      text: `basis check ${check} failed`,
      category: check === 'consistency' ? 'consistency' : 'validity',
      signal: 'basis',
      evidence,
      severity: 'trip',
      automatic: false,
      callId: context.callId ?? null,
    })
  }
  state.updatedAt = now()
  return { message: `recorded ${record.id}: ${check} ${verdict}` }
}

// ---------------------------------------------------------------------------------------
// failures, targets and jobs

function failureSignature(value) {
  return String(value ?? '')
    .toLowerCase()
    .replace(/\d+(?:\.\d+)?/g, '#')
    .replace(/[^a-z#_ ]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 120)
}

function externalFailure(result) {
  if (result?.isError) {
    const message = String(result.error?.message ?? 'external command failed')
    return { symptom: message.slice(0, 500), evidence: message.slice(0, 4000) }
  }
  const value = result?.value ?? {}
  const tail = `${value.stderr?.text ?? ''}\n${value.stdout?.text ?? ''}`.trim()
  const lines = tail.split('\n').map((line) => line.trim()).filter(Boolean)
  const symptom = (lines[lines.length - 1] ?? `exit ${value.exitCode ?? 'error'}`).slice(0, 500)
  return { symptom, evidence: (tail || symptom).slice(0, 4000) }
}

function failureStreak(state, failure, context) {
  if (!context.cfg.failureTripAfter) return null
  const matches = state.failures.filter(
    (item) =>
      item.signature === failure.signature &&
      (item.step === failure.step || item.candidate === failure.candidate),
  )
  if (matches.length < context.cfg.failureTripAfter) return null
  const evidence =
    `${matches.length} failures with signature "${failure.signature}": ` +
    matches
      .slice(-5)
      .map((item) => `${item.id} ${item.symptom}`)
      .join('; ')
  let trip = state.trips.find(
    (item) =>
      item.signal === 'failure_streak' &&
      item.decision === failure.decision &&
      item.detail?.signature === failure.signature,
  )
  if (trip) {
    trip.status = 'open'
    trip.evidence = evidence
    trip.detail = { ...trip.detail, failureIds: matches.map((item) => item.id) }
    trip.at = now()
    trip.calcSeq = state.calcCount
  } else {
    trip = addTrip(state, {
      decision: failure.decision,
      assumption: null,
      text: `repeated failure: ${failure.signature}`,
      category: 'feasibility',
      signal: 'failure_streak',
      evidence,
      severity: 'trip',
      automatic: true,
      callId: context.callId ?? null,
      detail: {
        signature: failure.signature,
        failureIds: matches.map((item) => item.id),
      },
    })
  }
  return { count: matches.length, trip }
}

function recordFailure(state, args, context, source = 'manual') {
  const decision = activeChoice(state) ?? activeDecision(state)
  if (!decision) throw new Error('azoth_plan: record a failure under an open plan')
  const symptom = text(args.symptom, 'symptom', 500)
  const evidence = text(args.evidence, 'evidence', 4000)
  const signature =
    args.signature === undefined
      ? failureSignature(symptom)
      : text(args.signature, 'signature', 120)
  if (state.failures.length >= MAX_FAILURES) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_FAILURES} failures`)
  }
  const failure = {
    id: nextId(state.failures, 'F'),
    decision: decision.id,
    candidate: decision.choice?.candidate ?? null,
    step:
      args.step !== undefined ? text(args.step, 'step', 40) : (state.activeStepId ?? null),
    symptom,
    signature,
    diagnosis: optionalText(args.diagnosis, 'diagnosis', 2000),
    evidence,
    artefact: optionalText(args.artefact, 'artefact', 500),
    category: args.category === undefined ? 'consistency' : category(args.category),
    source,
    at: now(),
  }
  state.failures.push(failure)
  const streak = failureStreak(state, failure, context)
  state.updatedAt = now()
  return {
    message: streak
      ? `recorded ${failure.id}; ${streak.count} failures with this signature — tripped ` +
        `${decision.id} (${streak.trip.id})`
      : `recorded ${failure.id} (${source}): ${signature}`,
  }
}

function parseBand(value, field) {
  if (typeof value === 'number') {
    if (!Number.isFinite(value) || value < 0) {
      throw new Error(`azoth_plan: \`${field}\` must be a non-negative number`)
    }
    return { plus_minus: value }
  }
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    if (value.plus_minus !== undefined) {
      const plusMinus = Number(value.plus_minus)
      if (!Number.isFinite(plusMinus) || plusMinus < 0) {
        throw new Error(`azoth_plan: \`${field}.plus_minus\` must be a non-negative number`)
      }
      return { plus_minus: plusMinus }
    }
    const low = Number(value.low)
    const high = Number(value.high)
    if (!Number.isFinite(low) || !Number.isFinite(high) || low > high) {
      throw new Error(`azoth_plan: \`${field}\` must be {low, high} with low <= high`)
    }
    return { low, high }
  }
  throw new Error(`azoth_plan: \`${field}\` must be a number or {low, high}`)
}

function bandContains(target, value) {
  if (target.band.plus_minus !== undefined) {
    return Math.abs(value - target.value) <= target.band.plus_minus + 1e-9
  }
  return value >= target.band.low - 1e-9 && value <= target.band.high + 1e-9
}

function recordTarget(state, args) {
  const decision = activeChoice(state) ?? activeDecision(state)
  if (!decision) throw new Error('azoth_plan: record a target under an open plan')
  const value = Number(args.value)
  if (!Number.isFinite(value)) throw new Error('azoth_plan: `value` must be a finite number')
  if (state.targets.length >= MAX_TARGETS) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_TARGETS} targets`)
  }
  const target = {
    id: nextId(state.targets, 'T'),
    value,
    unit: text(args.unit, 'unit', 80),
    band: parseBand(args.band, 'band'),
    source: text(args.source, 'source', 500),
    decision: decision.id,
    at: now(),
  }
  state.targets.push(target)
  state.updatedAt = now()
  return {
    message:
      `recorded ${target.id}: ${value} ${target.unit} against ${target.source}; compare at ` +
      'least two models, one inside the band and one outside, before confirming',
  }
}

function recordComparison(state, args) {
  const targetId = text(args.target, 'target', 40)
  const target = state.targets.find((item) => item.id === targetId)
  if (!target) throw new Error(`azoth_plan: no target "${targetId}"`)
  const model = text(args.model, 'model', 200)
  const value = Number(args.value)
  if (!Number.isFinite(value)) throw new Error('azoth_plan: `value` must be a finite number')
  const verdict = args.verdict
  if (verdict !== 'agree' && verdict !== 'disagree') {
    throw new Error('azoth_plan: `verdict` must be "agree" or "disagree"')
  }
  const inside = bandContains(target, value)
  if (verdict === 'agree' && !inside) {
    throw new Error(`azoth_plan: ${value} is outside the band; record verdict "disagree"`)
  }
  if (verdict === 'disagree' && inside) {
    throw new Error(`azoth_plan: ${value} is inside the band; record verdict "agree"`)
  }
  if (state.comparisons.length >= MAX_COMPARISONS) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_COMPARISONS} comparisons`)
  }
  const comparison = {
    id: nextId(state.comparisons, 'M'),
    target: targetId,
    model,
    value,
    unit: optionalText(args.unit, 'unit', 80),
    deviation: value - target.value,
    verdict,
    evidence: optionalText(args.evidence, 'evidence', 4000),
    at: now(),
  }
  state.comparisons.push(comparison)
  state.updatedAt = now()
  const models = new Set(
    state.comparisons.filter((item) => item.target === targetId).map((item) => item.model),
  )
  return { message: `recorded ${comparison.id}: ${model} ${value} (${verdict}); ${models.size} model(s)` }
}

function targetGate(state, decisionId) {
  const targets = state.targets.filter((target) => target.decision === decisionId)
  for (const target of targets) {
    const comparisons = state.comparisons.filter((item) => item.target === target.id)
    const models = new Set(comparisons.map((item) => item.model))
    const agree = comparisons.filter((item) => item.verdict === 'agree').length
    const disagree = comparisons.filter((item) => item.verdict === 'disagree').length
    if (models.size < 2 || agree === 0 || disagree === 0) {
      return (
        `target ${target.id} (${target.value} ${target.unit}) needs two models and both an ` +
        `agreeing and a disagreeing comparison; it has ${models.size} model(s), ${agree} ` +
        `agree and ${disagree} disagree`
      )
    }
  }
  return null
}

function targetSummary(state, decisionId) {
  return state.targets
    .filter((target) => target.decision === decisionId)
    .map((target) => {
      const comparisons = state.comparisons.filter((item) => item.target === target.id)
      const values = comparisons.map((item) => item.value)
      return {
        target: target.id,
        models: [...new Set(comparisons.map((item) => item.model))],
        min: values.length ? Math.min(...values) : null,
        max: values.length ? Math.max(...values) : null,
        spread: values.length ? Math.max(...values) - Math.min(...values) : null,
        agree: comparisons.filter((item) => item.verdict === 'agree').length,
        disagree: comparisons.filter((item) => item.verdict === 'disagree').length,
      }
    })
}

function recordJob(state, args) {
  if (!state.decisions.length) throw new Error('azoth_plan: open a plan before a job')
  const jobId = text(args.job_id, 'job_id', 120)
  const purpose = text(args.purpose, 'purpose', 500)
  if (state.jobs.some((job) => job.job_id === jobId)) {
    return { message: `job ${jobId} is already recorded` }
  }
  if (state.jobs.length >= MAX_JOBS) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_JOBS} jobs`)
  }
  const job = {
    id: nextId(state.jobs, 'J'),
    job_id: jobId,
    purpose,
    step: args.step === undefined ? (state.activeStepId ?? null) : text(args.step, 'step', 40),
    label: optionalText(args.label, 'label', 300),
    status: 'running',
    startedAt: Date.now(),
    finishedAt: null,
    at: now(),
  }
  state.jobs.push(job)
  state.updatedAt = now()
  return { message: `recorded ${job.id} for job ${jobId}` }
}

function recordPermit(state, args, context) {
  if (!state.decisions.length) throw new Error('azoth_plan: open a plan before a permit')
  if (!activeChoice(state)) throw new Error('azoth_plan: choose a decision before a permit')
  const command = text(args.command, 'command', 500)
  const purpose = text(args.purpose, 'purpose', 500)
  const verification = text(args.verification, 'verification', 500)
  const scope = PERMIT_SCOPES.includes(args.scope) ? args.scope : 'step'
  const step =
    args.step !== undefined ? text(args.step, 'step', 40) : (state.activeStepId ?? null)
  if (scope === 'step' && !step) {
    throw new Error('azoth_plan: scope "step" needs an active step; record one with step first')
  }
  if (state.permits.length >= MAX_PERMITS) {
    throw new Error(`azoth_plan: at most ${MAX_PERMITS} permits per plan`)
  }
  const existing = state.permits.find(
    (permit) => permit.command === command && permit.scope === scope && permit.status !== 'revoked',
  )
  if (existing) {
    return { message: `permit ${existing.id} already covers \`${command}\` (${existing.status})` }
  }
  const permit = {
    id: nextId(state.permits, 'P'),
    command,
    prefix: args.prefix === true,
    scope,
    step,
    purpose,
    verification,
    expected_minutes: numberOrNull(args.expected_minutes),
    status: 'requested',
    requestedAt: now(),
    approvedAt: null,
    approvedBy: null,
    approvedCallId: null,
    usedCallId: null,
    uses: 0,
  }
  state.permits.push(permit)
  state.updatedAt = now()
  return {
    message:
      `requested ${permit.id} for \`${command}\` (${scope}); purpose: ${purpose}; ` +
      `verification: ${verification}. The next matching command asks the user to approve it.`,
  }
}

function recordTrip(state, args, context) {
  const categoryName = category(args.category)
  const evidence = text(args.evidence, 'evidence', 4000)
  const severity = args.severity === 'note' ? 'note' : 'trip'
  let decision
  let assumption = null
  let body = ''
  if (args.assumption !== undefined) {
    const found = findAssumption(state, text(args.assumption, 'assumption', 80))
    if (!found) throw new Error(`azoth_plan: no assumption "${args.assumption}"`)
    decision = found.decision
    assumption = found.assumption.id
    body = found.assumption.text
  } else {
    const id = text(args.decision, 'decision', 40)
    decision = findDecision(state, id)
    if (!decision) throw new Error(`azoth_plan: trip needs an assumption or a decision`)
  }
  if (decision.status === 'closed') {
    throw new Error(`azoth_plan: decision "${decision.id}" is closed`)
  }
  if (severity === 'trip' && !decision.choice && !assumption) {
    throw new Error('azoth_plan: a decision-level trip needs a chosen decision')
  }
  const trip = addTrip(state, {
    decision: decision.id,
    assumption,
    text: body,
    category: categoryName,
    signal: 'manual',
    evidence,
    severity,
    automatic: false,
    callId: context.callId ?? null,
  })
  state.updatedAt = now()
  return {
    message: `${severity === 'trip' ? 'tripped' : 'noted'} ${trip.id} (${categoryName}) on ${decision.id}${
      assumption ? `/${assumption}` : ''
    }`,
  }
}

function reopen(state, args, context) {
  const id = text(args.decision, 'decision', 40)
  const decision = findDecision(state, id)
  if (!decision) throw new Error(`azoth_plan: no decision "${id}"`)
  const stateName = decisionState(state, decision)
  if (stateName !== 'tripped' && stateName !== 'chosen') {
    throw new Error(`azoth_plan: reopen is for a chosen or tripped decision; "${id}" is ${stateName}`)
  }
  const reason = text(args.reason, 'reason', 4000)
  const evidence = text(args.evidence, 'evidence', 4000)
  for (const trip of state.trips) {
    if (
      trip.decision === id &&
      (trip.status === 'open' || trip.status === 'reopened') &&
      trip.severity === 'trip'
    ) {
      trip.status = 'reopened'
    }
  }
  decision.revisions.push({
    candidate: null,
    rationale: `reopened: ${reason}`,
    revision: decision.revisions.length + 1,
    at: now(),
    callId: context.callId ?? null,
    event: 'reopen',
    evidence,
  })
  decision.choice = null
  decision.status = 'open'
  const staleIds = new Set([id, ...descendants(state, id).map((child) => child.id)])
  for (const child of descendants(state, id)) child.status = 'stale'
  for (const step of state.steps) {
    const touches = (step.depends_on ?? []).some((item) => {
      if (staleIds.has(item)) return true
      const found = findAssumption(state, item)
      return found ? staleIds.has(found.decision.id) : false
    })
    if (touches) step.stale = true
  }
  state.calcSinceReview = 0
  state.reviewWindowStartedAt = Date.now()
  state.updatedAt = now()
  return { message: `reopened ${id}; call azoth_plan choose with a new path` }
}

function resolve(state, args, context, cfg) {
  const id = text(args.assumption, 'assumption', 80)
  const found = findAssumption(state, id)
  if (!found) throw new Error(`azoth_plan: no assumption "${id}"`)
  const open = state.trips.filter(
    (trip) => trip.assumption === id && (trip.status === 'open' || trip.status === 'reopened'),
  )
  if (!open.length) throw new Error(`azoth_plan: assumption "${id}" has no open trip`)
  const evidence = text(args.evidence, 'evidence', 4000)
  const grants = state.dispensations.filter((item) => item.status === 'granted')
  if (
    open.some((trip) => trip.automatic) &&
    grants.some((grant) => new RegExp(`\\b${grant.id}\\b`).test(evidence))
  ) {
    throw new Error(
      'azoth_plan: a dispensation is not a clean calculation; an automatic trip needs a later ' +
        'clean calc_call, or reopen the decision and choose again',
    )
  }
  if (cfg.resolveRequiresCleanCalc) {
    const callId = text(args.calc_call, 'calc_call', 80)
    const latest = Math.max(...open.map((trip) => trip.calcSeq))
    const entry = state.calcLog.find((item) => item.callId === callId)
    if (
      !entry ||
      entry.isError ||
      entry.calcSeq <= latest ||
      entry.falsified.includes(id)
    ) {
      throw new Error(
        'azoth_plan: resolve needs a later clean calculation that did not falsify the assumption',
      )
    }
  }
  const at = now()
  for (const trip of open) {
    trip.status = 'resolved'
    trip.resolvedBy = {
      evidence,
      calcCall: args.calc_call ?? null,
      at,
      manualOverride: args.calc_call === undefined,
    }
  }
  state.calcSinceReview = 0
  state.reviewWindowStartedAt = Date.now()
  state.updatedAt = at
  return { message: `resolved ${id}; ${open.length} trip(s) closed with evidence` }
}

function review(state, args, context, cfg) {
  const id = text(args.decision, 'decision', 40)
  const decision = findDecision(state, id)
  if (!decision) throw new Error(`azoth_plan: no decision "${id}"`)
  const stateName = decisionState(state, decision)
  if (stateName !== 'chosen') {
    throw new Error(`azoth_plan: review is for a chosen decision; "${id}" is ${stateName}`)
  }
  if (args.verdict !== 'confirm' && args.verdict !== 'reconsider') {
    throw new Error('azoth_plan: review needs verdict "confirm" or "reconsider"')
  }
  const evidence = text(args.evidence, 'evidence', 4000)
  const atRisk =
    args.at_risk === undefined ? [] : stringList(args.at_risk, 'at_risk', 0, 10, 300)
  const remaining =
    args.remaining_minutes === undefined ? null : Number(args.remaining_minutes)
  if (remaining !== null && (!Number.isFinite(remaining) || remaining < 0)) {
    throw new Error('azoth_plan: `remaining_minutes` must be a non-negative number')
  }
  const fallbackStarted = args.fallback_started === true
  const extend = args.extend_minutes === undefined ? 0 : Number(args.extend_minutes)
  if (!Number.isFinite(extend) || extend < 0) {
    throw new Error('azoth_plan: `extend_minutes` must be a non-negative number')
  }
  let ranking = null
  if (args.ranking !== undefined) {
    ranking = stringList(args.ranking, 'ranking', 1, MAX_CANDIDATES, 80)
    for (const candidateId of ranking) {
      if (!decision.candidates.some((candidate) => candidate.id === candidateId)) {
        throw new Error(`azoth_plan: ranking names unknown candidate "${candidateId}"`)
      }
    }
    if (args.verdict === 'confirm' && ranking[0] !== decision.choice.candidate) {
      throw new Error(
        `azoth_plan: the ranking puts "${ranking[0]}" first, not the chosen ` +
          `"${decision.choice.candidate}"; record verdict "reconsider" and reopen`,
      )
    }
  }
  const step = activeStep(state)
  const overrun = stepOverrun(state)
  if (overrun && args.verdict === 'confirm' && extend <= 0 && !fallbackStarted) {
    throw new Error(
      `azoth_plan: step ${overrun.step.id} is over its ${overrun.step.time_box_minutes}-minute ` +
        'box; pass extend_minutes to extend it or fallback_started: true',
    )
  }
  if (extend > 0) {
    if (!step) throw new Error('azoth_plan: extend_minutes needs an active step')
    step.time_box_minutes += extend
    step.extended_by = (step.extended_by ?? 0) + extend
  }
  if (fallbackStarted) {
    if (!step) throw new Error('azoth_plan: fallback_started needs an active step')
    step.fallback_started = true
  }
  if (args.verdict === 'confirm') {
    const gate = targetGate(state, id)
    if (gate) throw new Error(`azoth_plan: ${gate}`)
  }
  state.reviews.push({
    decision: id,
    verdict: args.verdict,
    evidence,
    ranking,
    at_risk: atRisk,
    remaining_minutes: remaining,
    fallback_started: fallbackStarted,
    extended_minutes: extend || null,
    targets: targetSummary(state, id),
    at: now(),
    callId: context.callId ?? null,
  })
  state.calcSinceReview = 0
  state.reviewWindowStartedAt = Date.now()
  if (args.verdict === 'reconsider') {
    const categoryName = args.category === undefined ? 'judgment' : category(args.category)
    addTrip(state, {
      decision: id,
      assumption: null,
      text: `review reconsidered ${id}`,
      category: categoryName,
      signal: 'review',
      evidence,
      severity: 'trip',
      automatic: false,
      callId: context.callId ?? null,
    })
    state.updatedAt = now()
    return {
      message: `review reconsidered ${id} (${categoryName}); call azoth_plan reopen`,
    }
  }
  state.updatedAt = now()
  return { message: `review confirmed ${id}; checkpoint reset` }
}

// ---------------------------------------------------------------------------------------
// dispensations

const ASSUME_WORDS = new Set(['assume', 'assumed', 'guess', 'typical', 'none', 'n/a', 'na'])

function dispense(state, args, context, cfg) {
  const payload = args?.dispensation
  if (!payload || typeof payload !== 'object' || Array.isArray(payload)) {
    throw new Error('azoth_plan: dispense needs a `dispensation` object with a stage')
  }
  const stage = payload.stage
  if (!DISPENSATION_STAGES.includes(stage)) {
    throw new Error(
      `azoth_plan: dispensation stage must be one of ${DISPENSATION_STAGES.join(', ')}`,
    )
  }
  if (stage === 'propose') return proposeDispensation(state, payload, context, cfg)
  if (stage === 'grant') return grantDispensation(state, payload, context, cfg)
  if (stage === 'decline') return declineDispensation(state, payload, context, cfg)
  return closeDispensation(state, payload)
}

function dispensationQuestions(state, ids, field, decisionId) {
  const list = stringList(ids, field, 1, MAX_QUESTIONS, 40)
  for (const id of list) {
    const question = state.questions.find(
      (item) => item.id === id && item.decision === decisionId,
    )
    if (!question) throw new Error(`azoth_plan: ${field} names unknown question "${id}"`)
  }
  return list
}

function parseDispensationOptions(state, raw, decisionId, caseCategory) {
  if (!Array.isArray(raw)) throw new Error('azoth_plan: `dispensation.options` must be an array')
  if (raw.length < 2 || raw.length > DISPENSATION_LEVELS.length) {
    throw new Error(
      `azoth_plan: a dispensation case needs 2..${DISPENSATION_LEVELS.length} options`,
    )
  }
  const seenIds = new Set()
  const seenLevels = new Set()
  const options = []
  for (const item of raw) {
    if (!item || typeof item !== 'object' || Array.isArray(item)) {
      throw new Error('azoth_plan: each dispensation option must be an object')
    }
    const id = text(item.id, 'dispensation.option.id', 40)
    if (seenIds.has(id)) throw new Error(`azoth_plan: duplicate dispensation option "${id}"`)
    seenIds.add(id)
    if (!DISPENSATION_LEVELS.includes(item.level)) {
      throw new Error(
        `azoth_plan: option "${id}" needs level (${DISPENSATION_LEVELS.join(', ')})`,
      )
    }
    if (seenLevels.has(item.level)) {
      throw new Error(`azoth_plan: option "${id}" repeats level "${item.level}"`)
    }
    seenLevels.add(item.level)
    if (!admissibleLevels(caseCategory).includes(item.level)) {
      throw new Error(
        `azoth_plan: option "${id}" is ${item.level}, which a ${caseCategory} case does not ` +
          `admit (allowed: ${admissibleLevels(caseCategory).join(', ')})`,
      )
    }
    const path = text(item.path, `option ${id}.path`, 1000)
    const answers =
      item.answers === undefined
        ? []
        : dispensationQuestions(state, item.answers, `option ${id}.answers`, decisionId)
    const whyNot = optionalText(item.why_not, `option ${id}.why_not`, 1000)
    const evidence = item.evidence
    if (!evidence || typeof evidence !== 'object' || Array.isArray(evidence)) {
      throw new Error(`azoth_plan: option "${id}" needs an evidence object`)
    }
    let parsed = {}
    if (item.level === 'input') {
      if (!SOURCE_KINDS.includes(evidence.source_kind)) {
        throw new Error(
          `azoth_plan: option "${id}" needs source_kind (${SOURCE_KINDS.join(', ')})`,
        )
      }
      const source = text(evidence.source, `option ${id}.evidence.source`, 600)
      if (ASSUME_WORDS.has(source.trim().toLowerCase())) {
        throw new Error(`azoth_plan: option "${id}" needs a real source, not "${source}"`)
      }
      parsed = { source_kind: evidence.source_kind, source }
      if (evidence.source_kind === 'judgment') {
        const band = Number(evidence.band)
        if (!Number.isFinite(band) || band <= 0) {
          throw new Error(`azoth_plan: option "${id}" is a judgment and needs a positive band`)
        }
        parsed.band = band
        parsed.sensitivity = text(evidence.sensitivity, `option ${id}.evidence.sensitivity`, 600)
      }
      if (evidence.keycard !== undefined) {
        parsed.keycard = text(evidence.keycard, `option ${id}.evidence.keycard`, 300)
      }
    } else if (item.level === 'route') {
      const calcIds =
        evidence.calc_ids === undefined
          ? []
          : stringList(evidence.calc_ids, `option ${id}.evidence.calc_ids`, 0, 20, 120)
      const permit = optionalText(evidence.permit, `option ${id}.evidence.permit`, 40)
      if (!calcIds.length && !permit) {
        throw new Error(`azoth_plan: option "${id}" needs calc_ids or a permit`)
      }
      parsed = {
        ...(calcIds.length ? { calc_ids: calcIds } : {}),
        ...(permit ? { permit } : {}),
        difference: text(evidence.difference, `option ${id}.evidence.difference`, 1000),
      }
      if (evidence.bound !== undefined) {
        parsed.bound = text(evidence.bound, `option ${id}.evidence.bound`, 600)
      }
      if (evidence.branch !== undefined) {
        parsed.branch = text(evidence.branch, `option ${id}.evidence.branch`, 600)
      }
      if (caseCategory === 'applicability' && !parsed.branch && !parsed.bound) {
        throw new Error(
          `azoth_plan: option "${id}" is a route in an applicability case and needs ` +
            'evidence.branch or evidence.bound',
        )
      }
    } else if (item.level === 'reduce') {
      parsed = {
        questions: dispensationQuestions(
          state,
          evidence.questions,
          `option ${id}.evidence.questions`,
          decisionId,
        ),
        fidelity: evidence.fidelity,
      }
      if (!FIDELITIES.includes(parsed.fidelity)) {
        throw new Error(
          `azoth_plan: option "${id}" needs fidelity (${FIDELITIES.join(', ')})`,
        )
      }
    } else {
      parsed = {
        questions: dispensationQuestions(
          state,
          evidence.questions,
          `option ${id}.evidence.questions`,
          decisionId,
        ),
        impact: text(evidence.impact, `option ${id}.evidence.impact`, 1000),
      }
    }
    const assumption = optionalText(item.assumption, `option ${id}.assumption`, 1000)
    const impact = optionalText(item.impact, `option ${id}.impact`, 1000)
    const falsifier = item.falsifier
    let calc = null
    if (falsifier !== undefined) {
      if (!FALSIFIERS.includes(falsifier)) {
        throw new Error(`azoth_plan: option "${id}" falsifier must be ${FALSIFIERS.join(', ')}`)
      }
      if (falsifier !== 'manual') {
        calc = text(item.calc, `option ${id}.calc`, 120)
        if (falsifier.startsWith('intake_') && calc !== 'intake') {
          throw new Error(`azoth_plan: option "${id}" is an intake falsifier; set calc to "intake"`)
        }
      }
    }
    if (parsed.permit && falsifier !== 'manual') {
      throw new Error(
        `azoth_plan: option "${id}" rests on an external permit and needs a manual falsifier`,
      )
    }
    const scrutiny = optionalText(item.scrutiny, `option ${id}.scrutiny`, 600)
    const scope =
      item.scope === undefined
        ? []
        : stringList(item.scope, `option ${id}.scope`, 0, 30, 120)
    let category = caseCategory
    if (item.category !== undefined) {
      if (!CATEGORIES.includes(item.category)) {
        throw new Error(`azoth_plan: option "${id}" category must be ${CATEGORIES.join(', ')}`)
      }
      category = item.category
    }
    options.push({
      id,
      level: item.level,
      path,
      answers,
      ...(whyNot ? { why_not: whyNot } : {}),
      evidence: parsed,
      ...(assumption ? { assumption } : {}),
      ...(impact ? { impact } : {}),
      ...(falsifier ? { falsifier } : {}),
      ...(calc ? { calc } : {}),
      ...(scrutiny ? { scrutiny } : {}),
      scope,
      category,
    })
  }
  return options
}

function copyOption(record, option) {
  record.level = option.level
  record.path = option.path
  record.assumption = option.assumption ?? null
  record.impact = option.impact ?? null
  record.falsifier = option.falsifier ?? 'manual'
  record.calc = option.calc ?? null
  record.scrutiny = option.scrutiny ?? null
  record.scope = option.scope ?? []
  record.category = option.category ?? record.case_category ?? 'applicability'
  record.questions = option.evidence.questions ?? []
  record.source_kind = option.evidence.source_kind ?? null
  record.source = option.evidence.source ?? null
  record.band = option.evidence.band ?? null
  record.sensitivity = option.evidence.sensitivity ?? null
  record.keycard = option.evidence.keycard ?? null
  record.calc_ids = option.evidence.calc_ids ?? []
  record.permit = option.evidence.permit ?? null
  record.difference = option.evidence.difference ?? null
  record.bound = option.evidence.bound ?? null
  record.branch = option.evidence.branch ?? null
  record.fidelity = option.evidence.fidelity ?? null
}

function proposeDispensation(state, payload, context, cfg) {
  if (!state.decisions.some((decision) => decision.status !== 'closed')) {
    throw new Error('azoth_plan: open a plan before proposing a dispensation')
  }
  const active = activeDecision(state)
  const fallback = state.decisions.find((decision) => decision.status !== 'closed')
  const decisionId =
    payload.decision === undefined
      ? (active ?? fallback)?.id
      : text(payload.decision, 'dispensation.decision', 40)
  const decision = findDecision(state, decisionId)
  if (!decision || decision.status === 'closed') {
    throw new Error(`azoth_plan: no open decision "${decisionId}"`)
  }
  if (state.dispensations.length >= MAX_DISPENSATIONS) {
    throw new Error(`azoth_plan: a plan is limited to ${MAX_DISPENSATIONS} dispensations`)
  }
  if (!CATEGORIES.includes(payload.category)) {
    throw new Error(
      `azoth_plan: dispensation case needs category (${CATEGORIES.join(', ')})`,
    )
  }
  const caseCategory = payload.category
  const gap = text(payload.gap, 'dispensation.gap', 2000)
  const evidence = text(payload.evidence, 'dispensation.evidence', 4000)
  const blocks = stringList(payload.blocks, 'dispensation.blocks', 1, 20, 80)
  for (const block of blocks) {
    if (
      !state.steps.some((step) => step.id === block) &&
      !state.questions.some((question) => question.id === block)
    ) {
      throw new Error(`azoth_plan: dispensation blocks unknown step or question "${block}"`)
    }
  }
  if (
    state.dispensations.some(
      (item) =>
        (item.status === 'proposed' || item.status === 'granted') && item.gap === gap,
    )
  ) {
    throw new Error('azoth_plan: a dispensation with that gap is already open')
  }
  const options = parseDispensationOptions(state, payload.options, decisionId, caseCategory)
  const recommended = options.find((option) => option.id === payload.recommended)
  if (!recommended) {
    throw new Error('azoth_plan: `recommended` must name one of the options')
  }
  for (const [field, label] of [
    ['assumption', 'assumption'],
    ['impact', 'impact'],
    ['falsifier', 'falsifier'],
    ['scrutiny', 'scrutiny'],
  ]) {
    if (!recommended[field]) {
      throw new Error(`azoth_plan: the recommended option needs a ${label}`)
    }
  }
  if (!(recommended.scope ?? []).length) {
    throw new Error('azoth_plan: the recommended option needs a scope')
  }
  const primary = new Set(
    state.questions
      .filter((question) => question.decision === decisionId && question.priority === 'primary')
      .map((question) => question.id),
  )
  const levelIndex = (level) => DISPENSATION_LEVELS.indexOf(level)
  if (!primary.size) {
    // A simple plan has no questions: the blocked step is the test.
    const covers = (option) =>
      (option.scope ?? []).some((item) => item === '*' || blocks.includes(item))
    if (!covers(recommended)) {
      throw new Error(
        `azoth_plan: option "${recommended.id}" does not cover a blocked step; ` +
          'name one in scope or use "*"',
      )
    }
  } else {
    const resolves = (option) => {
      const ids = new Set([...(option.answers ?? []), ...(option.evidence.questions ?? [])])
      return [...ids].some((id) => primary.has(id))
    }
    const resolving = options.filter(resolves)
    if (resolving.length) {
      if (!resolving.includes(recommended)) {
        throw new Error(
          'azoth_plan: the recommended option must resolve a primary question; ' +
            'name the option that does',
        )
      }
      const lowest = Math.min(...resolving.map((option) => levelIndex(option.level)))
      if (levelIndex(recommended.level) !== lowest) {
        throw new Error(
          `azoth_plan: option "${recommended.id}" is not the minimum level; ` +
            'a lower option resolves a primary question',
        )
      }
      for (const option of resolving) {
        if (levelIndex(option.level) < levelIndex(recommended.level) && !option.why_not) {
          throw new Error(
            `azoth_plan: option "${option.id}" is below the recommendation and resolves a ` +
              'primary question; record why_not',
          )
        }
      }
    } else {
      if (!['reduce', 'omit'].includes(recommended.level)) {
        throw new Error(
          'azoth_plan: no option resolves a primary question; the recommendation must be a ' +
            'reduce or omit that drops the blocked one',
        )
      }
      if (!(recommended.evidence.questions ?? []).length) {
        throw new Error('azoth_plan: a reduce or omit recommendation needs the questions it drops')
      }
    }
  }
  const record = {
    id: nextId(state.dispensations, 'X'),
    status: 'proposed',
    decision: decisionId,
    case_category: caseCategory,
    gap,
    evidence,
    blocks,
    options,
    recommended: recommended.id,
    proposedAt: now(),
    approval: null,
    granted_by: null,
    granted_at: null,
    denied_by: null,
    denied_at: null,
    disposition: null,
    closure: null,
    report: null,
  }
  copyOption(record, recommended)
  if (cfg.dispensation === 'deny') {
    record.status = 'declined'
    record.denied_by = 'policy'
    record.denied_at = now()
  }
  state.dispensations.push(record)
  state.updatedAt = now()
  return {
    message:
      renderDispensationCase(record) +
      (record.status === 'declined'
        ? '\n\nNo grant is available in this session: the case is recorded and must be carried ' +
          'into the report.'
        : ''),
  }
}

function grantDispensation(state, payload, context, cfg) {
  const id = text(payload.id, 'dispensation.id', 40)
  const record = findDispensation(state, id)
  if (!record) throw new Error(`azoth_plan: no dispensation "${id}"`)
  if (record.status !== 'proposed') {
    throw new Error(`azoth_plan: dispensation "${id}" is ${record.status}; only a proposed one can be granted`)
  }
  if (cfg.dispensation === 'deny') {
    throw new Error('azoth_plan: grants are disabled for this session ([plan].dispensation = "deny")')
  }
  const optionId =
    payload.option === undefined
      ? record.recommended
      : text(payload.option, 'dispensation.option', 40)
  const option = record.options.find((item) => item.id === optionId)
  if (!option) throw new Error(`azoth_plan: dispensation "${id}" has no option "${optionId}"`)
  copyOption(record, option)
  const channel = context.exec && dispensationAsks.has(context.exec) ? 'user-card' : null
  let approval = null
  if (channel === 'user-card') {
    approval = optionalText(payload.approval, 'dispensation.approval', 2000) ?? 'approved on the host card'
  } else {
    const found = findUserGrant(
      context.session,
      id,
      Date.parse(record.proposedAt) || 0,
      'grant',
    )
    if (!found) {
      throw new Error(
        `azoth_plan: no user message naming "${id}" and granting it after the proposal. ` +
          `Present the case and ask the user to reply "grant ${id}" or "decline ${id}".`,
      )
    }
    approval = found.text
  }
  record.status = 'granted'
  record.granted_by = channel ?? 'user-chat'
  record.granted_at = now()
  record.approval = approval
  state.updatedAt = now()
  return {
    message:
      `granted ${id} (${record.level}${option.id !== record.recommended ? `, option ${option.id}` : ''}). ` +
      `Reopen ${record.decision} and choose a candidate that names "${id}". ` +
      `Scope: ${(record.scope ?? []).join(', ') || '(none)'}. Scrutiny: ${record.scrutiny ?? '(none)'}.`,
  }
}

function declineDispensation(state, payload, context, cfg) {
  const id = text(payload.id, 'dispensation.id', 40)
  const record = findDispensation(state, id)
  if (!record) throw new Error(`azoth_plan: no dispensation "${id}"`)
  if (record.status !== 'proposed') {
    throw new Error(`azoth_plan: dispensation "${id}" is ${record.status}; only a proposed one can be declined`)
  }
  let approval = optionalText(payload.approval, 'dispensation.approval', 2000)
  let channel = 'user-chat'
  if (context.exec && dispensationAsks.has(context.exec)) {
    channel = 'user-card'
    approval = approval ?? 'rejected on the host card'
  } else if (cfg.dispensation === 'deny') {
    channel = 'policy'
    approval = approval ?? 'no approval channel in this session'
  } else {
    const found = findUserGrant(
      context.session,
      id,
      Date.parse(record.proposedAt) || 0,
      'decline',
    )
    if (!found) {
      throw new Error(
        `azoth_plan: no user message naming "${id}" and declining it after the proposal. ` +
          `Ask the user to reply "grant ${id}" or "decline ${id}".`,
      )
    }
    approval = found.text
  }
  record.status = 'declined'
  record.denied_by = channel
  record.denied_at = now()
  record.approval = approval
  state.updatedAt = now()
  return { message: `declined ${id}; the case stays in the record for the report` }
}

function closeDispensation(state, payload) {
  const id = text(payload.id, 'dispensation.id', 40)
  const record = findDispensation(state, id)
  if (!record) throw new Error(`azoth_plan: no dispensation "${id}"`)
  if (record.status !== 'granted') {
    throw new Error(`azoth_plan: dispensation "${id}" is ${record.status}; only a granted one can be closed`)
  }
  if (!DISPENSATION_DISPOSITIONS.includes(payload.disposition)) {
    throw new Error(
      `azoth_plan: dispensation disposition must be ${DISPENSATION_DISPOSITIONS.join(', ')}`,
    )
  }
  if (payload.disposition === 'carried') {
    record.disposition = 'carried'
    record.report = text(payload.report, 'dispensation.report', 500)
    record.scrutiny = optionalText(payload.scrutiny, 'dispensation.scrutiny', 600) ?? record.scrutiny
  } else {
    const closure = text(payload.closure, 'dispensation.closure', 2000)
    record.closure = closure
    if (payload.disposition === 'falsified') {
      record.disposition = 'falsified'
      record.status = 'falsified'
      addTrip(state, {
        decision: record.decision,
        assumption: null,
        dispensation: record.id,
        text: record.assumption,
        category: record.category ?? record.case_category ?? 'applicability',
        signal: 'dispensation_falsified',
        evidence: closure,
        severity: 'trip',
        automatic: false,
      })
    } else {
      record.disposition = 'closed'
      record.status = 'closed'
    }
  }
  state.updatedAt = now()
  return { message: `dispensation ${id}: ${record.disposition}` }
}

function contentText(content) {
  if (typeof content === 'string') return content
  if (Array.isArray(content)) {
    return content
      .map((part) => (typeof part === 'string' ? part : part?.text ?? ''))
      .filter(Boolean)
      .join('\n')
  }
  if (content && typeof content === 'object' && typeof content.text === 'string') {
    return content.text
  }
  return ''
}

function findUserGrant(session, id, since, verb) {
  if (typeof session?.snapshotEvents !== 'function') return null
  const events = session.snapshotEvents()
  if (!Array.isArray(events)) return null
  const name = new RegExp(`\\b${id}\\b`, 'i')
  const word = verb === 'grant' ? /\bgrant\b/i : /\b(decline|reject|no)\b/i
  let found = null
  for (const event of events) {
    walk(
      event,
      (node) => {
        if (found) return
        if (node?.role !== 'user') return
        const body = contentText(node.content)
        if (!body || !name.test(body) || !word.test(body)) return
        const stamp = Date.parse(node.timestamp ?? event?.timestamp ?? '')
        if (Number.isFinite(since) && Number.isFinite(stamp) && stamp <= since) return
        found = { text: body.slice(0, 2000), at: Number.isFinite(stamp) ? node.timestamp : null }
      },
      { depth: 0, nodes: 20_000 },
    )
    if (found) break
  }
  return found
}

function grantTarget(args) {
  if (args?.action !== 'dispense') return null
  const payload = args.dispensation
  if (!payload || payload.stage !== 'grant') return null
  return typeof payload.id === 'string' ? payload.id : null
}

function renderDispensationCase(record) {
  const caseCategory = record.case_category ?? record.category ?? '?'
  const lines = [
    `DISPENSATION ${record.id} — ${record.status} [${caseCategory}]`,
    `Gap: ${record.gap}`,
    `Evidence: ${record.evidence}`,
    `Blocks: ${record.blocks.join(', ')}`,
    `Allowed: ${admissibleLevels(caseCategory).join(', ')}`,
    'Options (least waiver first):',
  ]
  for (const option of record.options) {
    lines.push(
      `  ${option.id} ${option.level} — ${option.path}` +
        (option.why_not ? ` (not: ${option.why_not})` : ''),
    )
  }
  lines.push(`Recommended: ${record.recommended} (${record.level})`)
  lines.push(`Assumption: ${record.assumption ?? '(none)'}`)
  if (record.source) lines.push(`Source: ${record.source_kind}: ${record.source}`)
  if (record.band != null) lines.push(`Band: ${record.band}% (sensitivity: ${record.sensitivity ?? 'not stated'})`)
  if (record.branch) lines.push(`Branch: ${record.branch}`)
  lines.push(`Impact: ${record.impact ?? '(not stated)'}`)
  lines.push(`Later check: ${record.falsifier ?? 'manual'}${record.calc ? ` on ${record.calc}` : ''}`)
  lines.push(`Scrutiny: ${record.scrutiny ?? '(not stated)'}`)
  if (record.status === 'proposed') {
    lines.push(`Reply "grant ${record.id}" or "decline ${record.id}" (or name another option).`)
  }
  return lines.join('\n')
}

function pathOf(exec) {
  const args = exec?.arguments ?? {}
  const value = args.file_path ?? args.path ?? args.filePath
  return typeof value === 'string' && value.trim() ? value.trim() : null
}

function fileWriteGate(exec, state, cfg) {
  if (!state || state.closedAt) return null
  const raw = pathOf(exec)
  if (raw) {
    const path = raw.replace(/^\.\//, '').replaceAll('\\', '/')
    const finalReport =
      (path.startsWith(REPORT_WRITE_PREFIX) || path.includes(`/${REPORT_WRITE_PREFIX}`)) &&
      !path.includes('.draft.')
    if (finalReport) {
      const hold = reportGate(state, cfg)
      if (hold) return { reason: hold.reason, info: hold.info }
    }
  }
  if (!state.dispensations.some((item) => item.status === 'granted')) return null
  if (!raw) {
    const patch = String(exec?.arguments?.patch ?? exec?.arguments?.diff ?? '')
    if (PROTECTED_WRITE_PREFIXES.some((prefix) => patch.includes(prefix))) {
      return {
        reason:
          'a dispensation does not authorise a library change; the patch reaches a protected ' +
          'path. File the port as a separate tranche.',
        info: { name: 'AzothDispensationWrite', code: 'AZOTH_DISPENSATION_WRITE' },
      }
    }
    return null
  }
  const path = raw.replace(/^\.\//, '').replaceAll('\\', '/')
  if (PROTECTED_WRITE_PREFIXES.some((prefix) => path.startsWith(prefix))) {
    return {
      reason:
        `a dispensation does not authorise a library change: ${path} is protected. ` +
        'File the port as a separate tranche; the grant only covers the study calculation.',
      info: { name: 'AzothDispensationWrite', code: 'AZOTH_DISPENSATION_WRITE' },
    }
  }
  return null
}

function tomlValue(value) {
  if (Array.isArray(value)) return `[${value.map(tomlValue).join(', ')}]`
  if (typeof value === 'string') return JSON.stringify(value)
  if (typeof value === 'number' && Number.isFinite(value)) return String(value)
  if (typeof value === 'boolean') return String(value)
  return JSON.stringify(String(value))
}

function renderRegister(state) {
  if (!state.dispensations.length) return ''
  const lines = [
    '# Dispensations granted in this study. Each is a user-approved departure from the',
    '# requested method or scope, with the check that would show it wrong.',
    'schema_version = 1',
  ]
  for (const record of state.dispensations) {
    lines.push('', '[[dispensation]]')
    const fields = {
      id: record.id,
      status: record.status,
      category: record.case_category ?? record.category,
      level: record.level,
      gap: record.gap,
      evidence: record.evidence,
      assumption: record.assumption,
      source_kind: record.source_kind,
      source: record.source,
      impact: record.impact,
      falsifier: record.falsifier,
      calc: record.calc,
      scrutiny: record.scrutiny,
      approval: record.approval,
      granted_by: record.granted_by,
      granted_at: record.granted_at,
      denied_by: record.denied_by,
      disposition: record.disposition,
      closure: record.closure,
      report: record.report,
    }
    for (const [key, value] of Object.entries(fields)) {
      if (value !== null && value !== undefined) lines.push(`${key} = ${tomlValue(value)}`)
    }
    for (const key of ['blocks', 'scope', 'questions', 'calc_ids']) {
      const value = record[key] ?? []
      if (value.length) lines.push(`${key} = ${tomlValue(value)}`)
    }
    if (record.band != null) lines.push(`band = ${tomlValue(record.band)}`)
    if (
      record.case_category &&
      record.category &&
      record.category !== record.case_category
    ) {
      lines.push(`assumption_category = ${tomlValue(record.category)}`)
    }
    if (record.branch) lines.push(`branch = ${tomlValue(record.branch)}`)
  }
  return lines.join('\n') + '\n'
}

function closePlan(state, args, context, cfg) {
  const reason = text(args.reason, 'reason', 4000)
  const open = holdingTrips(state)
  if (open.length && args.force !== true) {
    throw new Error(
      `azoth_plan: ${open.length} trip(s) hold the plan; resolve or reopen first, or pass ` +
        'force: true with a reason to abandon it',
    )
  }
  const proposed = state.dispensations.filter((item) => item.status === 'proposed')
  const undispositioned = state.dispensations.filter(
    (item) => item.status === 'granted' && !item.disposition,
  )
  if ((proposed.length || undispositioned.length) && args.force !== true) {
    throw new Error(
      `azoth_plan: ${proposed.length} proposed and ${undispositioned.length} granted ` +
        'dispensation(s) need a decision or disposition; close them first, or pass force: true ' +
        'with a reason to abandon the plan',
    )
  }
  const reportHold = reportGate(state, cfg)
  if (reportHold) {
    if (args.force !== true) throw new Error(`azoth_plan: ${reportHold.reason}`)
    state.reportSignoffBypassed = true
  }
  if (args.force !== true) {
    for (const decision of state.decisions) {
      const gate = targetGate(state, decision.id)
      if (gate) {
        throw new Error(`azoth_plan: ${gate}; pass force: true with a reason to abandon`)
      }
    }
  }
  if (args.force === true) {
    for (const record of proposed) {
      record.status = 'declined'
      record.denied_by = 'force'
      record.denied_at = now()
      record.approval = reason
    }
    for (const record of undispositioned) {
      record.disposition = 'forced'
      record.closure = reason
    }
  }
  for (const trip of open) trip.status = 'superseded'
  for (const decision of state.decisions) decision.status = 'closed'
  state.closedAt = now()
  state.closeReason = reason
  state.updatedAt = now()
  const register = renderRegister(state)
  return {
    message: [
      'plan closed; a later azoth_plan open starts a new record',
      renderRiskRecord(state),
      register
        ? `write this register under the study and cite it in the report:\n\n${register}`
        : '',
    ]
      .filter(Boolean)
      .join('\n\n'),
  }
}

// ---------------------------------------------------------------------------------------
// rendering

function projectView(state) {
  if (!state) {
    return {
      schema: 'azoth.project/1',
      projectRoot: '',
      plan: null,
      contracts: [],
      deliverables: [],
      signoffs: [],
      risk: null,
      updatedAt: null,
    }
  }
  const risk = state.risk ?? null
  return {
    schema: 'azoth.project/1',
    projectRoot: state.projectRoot ?? '',
    plan: {
      problem: state.problem ?? '',
      criteria: state.criteria ?? [],
      closedAt: state.closedAt ?? null,
      riskBand: risk?.band ?? null,
      decisions: (state.decisions ?? []).map((decision) => ({
        id: decision.id,
        question: decision.question,
        status: decisionState(state, decision),
        choice: decision.choice ? decision.choice.candidate : null,
      })),
    },
    contracts: (state.contracts ?? []).slice(-MAX_CONTRACTS),
    deliverables: (state.deliverables ?? []).slice(-MAX_DELIVERABLES),
    signoffs: (state.signoffs ?? []).slice(-MAX_SIGNOFFS),
    risk,
    updatedAt: state.updatedAt ?? null,
  }
}

function serialize(state) {
  return {
    v: state.v,
    projectRoot: state.projectRoot ?? '',
    closedAt: state.closedAt ?? null,
    updatedAt: state.updatedAt ?? null,
    risk: state.risk,
    signoffs: (state.signoffs ?? []).slice(-MAX_SIGNOFFS),
    contracts: (state.contracts ?? []).slice(-MAX_CONTRACTS),
    deliverables: (state.deliverables ?? []).slice(-MAX_DELIVERABLES),
    leadDelegations: state.leadDelegations ?? 0,
    assistantSpawns: (state.assistantSpawns ?? []).slice(-20),
    reportSignoffBypassed: state.reportSignoffBypassed === true,
    problem: state.problem,
    criteria: state.criteria,
    decisions: state.decisions.map((decision) => ({
      id: decision.id,
      parent: decision.parent,
      question: decision.question,
      status: decisionState(state, decision),
      choice: decision.choice
        ? {
            candidate: decision.choice.candidate,
            rationale: decision.choice.rationale,
            revision: decision.choice.revision,
          }
        : null,
      revisions: decision.revisions.slice(-20),
      candidates: decision.candidates.map((candidate) => ({
        id: candidate.id,
        path: candidate.path,
        cost: candidate.cost,
        assumptions: candidate.assumptions.map((assumption) => ({
          id: assumption.id,
          text: assumption.text,
          category: assumption.category,
          falsifier: assumption.falsifier,
          ...(assumption.calc ? { calc: assumption.calc } : {}),
          ...(assumption.dispensation ? { dispensation: assumption.dispensation } : {}),
          status: assumptionStatus(state, assumption.id),
        })),
      })),
    })),
    steps: state.steps.slice(-MAX_STEPS).map((step) => ({
      id: step.id,
      description: step.description,
      depends_on: step.depends_on,
      status: stepStale(state, step) ? 'stale' : 'open',
    })),
    trips: state.trips.slice(-MAX_TRIPS).map((trip) => ({
      id: trip.id,
      decision: trip.decision,
      assumption: trip.assumption,
      ...(trip.dispensation ? { dispensation: trip.dispensation } : {}),
      category: trip.category,
      signal: trip.signal,
      evidence: trip.evidence,
      severity: trip.severity,
      status: trip.status,
      calcId: trip.calcId,
      at: trip.at,
    })),
    reviews: state.reviews.slice(-20),
    permits: state.permits.slice(-MAX_PERMITS),
    externalLog: state.externalLog.slice(-20),
    questions: state.questions,
    basis: state.basis.slice(-MAX_BASIS),
    failures: state.failures.slice(-MAX_FAILURES),
    targets: state.targets,
    comparisons: state.comparisons.slice(-MAX_COMPARISONS),
    jobs: state.jobs,
    dispensations: state.dispensations.slice(-MAX_DISPENSATIONS).map((record) => ({
      id: record.id,
      status: record.status,
      category: record.case_category ?? record.category ?? null,
      level: record.level,
      gap: record.gap,
      assumption: record.assumption,
      scope: record.scope,
      questions: record.questions,
      scrutiny: record.scrutiny,
      disposition: record.disposition,
    })),
    ceremony: state.ceremony,
    activeStepId: state.activeStepId,
    calcCount: state.calcCount,
    calcSinceReview: state.calcSinceReview,
  }
}

function compactState(state) {
  return {
    ...state,
    risk: state.risk
      ? {
          ...state.risk,
          rationale: state.risk.rationale ? state.risk.rationale.slice(0, 400) : null,
        }
      : null,
    signoffs: (state.signoffs ?? []).slice(-MAX_SIGNOFFS),
    assistantSpawns: (state.assistantSpawns ?? []).slice(-20),
    calcLog: state.calcLog.slice(-10),
    reviews: state.reviews.slice(-5),
    steps: state.steps.slice(-50).map((step) => ({
      ...step,
      description: step.description.slice(0, 300),
      success_test: step.success_test ? step.success_test.slice(0, 200) : null,
      fallback: step.fallback ? step.fallback.slice(0, 200) : null,
    })),
    trips: state.trips.slice(-100),
    permits: state.permits.slice(-8).map((permit) => ({
      ...permit,
      command: permit.command.slice(0, 200),
      purpose: permit.purpose.slice(0, 200),
      verification: permit.verification.slice(0, 300),
    })),
    externalLog: state.externalLog.slice(-10).map((entry) => ({
      ...entry,
      command: entry.command.slice(0, 200),
    })),
    basis: state.basis.slice(-10),
    failures: state.failures.slice(-15).map((failure) => ({
      ...failure,
      symptom: failure.symptom.slice(0, 200),
      evidence: failure.evidence.slice(0, 600),
      diagnosis: failure.diagnosis ? failure.diagnosis.slice(0, 300) : null,
    })),
    comparisons: state.comparisons.slice(-10),
    jobs: state.jobs.slice(-10),
    dispensations: state.dispensations.slice(-MAX_DISPENSATIONS).map((record) => ({
      ...record,
      gap: record.gap.slice(0, 400),
      evidence: record.evidence.slice(0, 600),
      assumption: record.assumption ? record.assumption.slice(0, 300) : null,
      impact: record.impact ? record.impact.slice(0, 300) : null,
      scrutiny: record.scrutiny ? record.scrutiny.slice(0, 300) : null,
      closure: record.closure ? record.closure.slice(0, 300) : null,
      approval: record.approval ? record.approval.slice(0, 300) : null,
      difference: record.difference ? record.difference.slice(0, 300) : null,
      options: record.options.map((option) => ({
        id: option.id,
        level: option.level,
        path: option.path.slice(0, 200),
        ...(option.why_not ? { why_not: option.why_not.slice(0, 200) } : {}),
      })),
    })),
    decisions: state.decisions.map((decision) => ({
      ...decision,
      revisions: decision.revisions.slice(-5),
      candidates: decision.candidates.map((candidate) => ({
        ...candidate,
        path: candidate.path.slice(0, 300),
        cost: candidate.cost.slice(0, 100),
        assumptions: candidate.assumptions.map((assumption) => ({
          ...assumption,
          text: assumption.text.slice(0, 300),
        })),
      })),
    })),
  }
}

function snapshotLine(state) {
  let body = ''
  try {
    body = JSON.stringify(state)
  } catch {
    body = JSON.stringify({ v: 1, decisions: [], error: 'state not serialisable' })
  }
  if (body.length > 40_000) {
    try {
      body = JSON.stringify(compactState(state))
    } catch {
      body = JSON.stringify({ v: 1, decisions: [], error: 'state not serialisable' })
    }
  }
  return `${SNAPSHOT_MARKER} ${body}`
}

function renderRiskRecord(state) {
  if (!state.risk?.scored) return 'Assurance: risk unscored (fail-safe high).'
  const factors = Object.entries(state.risk.factors)
    .map(([name, value]) => `${name} ${value}`)
    .join(', ')
  const signs = (state.signoffs ?? [])
    .map((item) => `${item.stage} ${item.verdict}${item.stale ? ' (stale)' : ''}`)
    .join('; ')
  return `Assurance: risk ${state.risk.band} (${factors}); sign-offs: ${signs || 'none'}.`
}

function renderState(state) {
  if (!state.decisions.length) return 'azoth plan: no plan is open'
  const lines = [`azoth plan: ${state.problem || '(no problem stated)'}`]
  if (state.criteria.length) lines.push(`criteria: ${state.criteria.join(', ')}`)
  if (state.risk?.scored) lines.push(riskSummary(state.risk))
  const signoffs = (state.signoffs ?? []).filter((item) => !item.stale)
  if (signoffs.length) {
    lines.push(`sign-offs: ${signoffs.map((item) => `${item.stage} ${item.verdict}`).join('; ')}`)
  }
  if ((state.contracts ?? []).length) {
    lines.push('contracts:')
    for (const contract of state.contracts) {
      lines.push(
        `  ${contract.id} ${contract.subject} [${contract.status}] lead ${contract.lead}; ` +
          `checker ${contract.checker}`,
      )
    }
  }
  for (const decision of state.decisions) {
    const depth = ancestorIds(state, decision).length
    const indent = '  '.repeat(depth)
    const status = decisionState(state, decision)
    const choice = decision.choice
      ? ` — chosen: ${decision.choice.candidate} (revision ${decision.choice.revision})`
      : ''
    lines.push(`${indent}${decision.id} ${decision.question} [${status}]${choice}`)
    for (const candidate of decision.candidates) {
      lines.push(`${indent}  ${candidate.id} ${candidate.path} (${candidate.cost})`)
      for (const assumption of candidate.assumptions) {
        const binding = assumption.calc ? ` on ${assumption.calc}` : ''
        const grant = assumption.dispensation ? ` via ${assumption.dispensation}` : ''
        lines.push(
          `${indent}    ${assumption.id} ${assumption.text} ` +
            `(${assumption.category}/${assumption.falsifier}${binding}${grant}: ${assumptionStatus(
              state,
              assumption.id,
            )})`,
        )
      }
    }
  }
  if (state.steps.length) {
    lines.push('steps:')
    for (const step of state.steps) {
      const status = stepStale(state, step) ? 'stale' : (step.status ?? 'open')
      const depends = step.depends_on.length ? ` — depends on ${step.depends_on.join(', ')}` : ''
      const kind = step.kind ? ` ${step.kind}` : ''
      const box = step.time_box_minutes ? `, ${step.time_box_minutes}m box` : ''
      lines.push(`  ${step.id}${kind} ${step.description}${depends} [${status}${box}]`)
    }
  }
  const trips = state.trips.filter((trip) => trip.status !== 'resolved').slice(-20)
  if (trips.length) {
    lines.push('trips:')
    for (const trip of trips) {
      const subject = trip.assumption ?? (trip.dispensation ? `dispensation ${trip.dispensation}` : trip.decision)
      lines.push(
        `  ${trip.id} ${trip.decision}/${subject} ${trip.category} ${trip.signal} ` +
          `[${trip.status}/${trip.severity}] ${trip.evidence}`,
      )
    }
  }
  if (state.dispensations.length) {
    lines.push('dispensations:')
    for (const record of state.dispensations) {
      const disposition = record.disposition ? `; disposition: ${record.disposition}` : ''
      lines.push(
        `  ${record.id} ${record.status} ${record.case_category ?? record.category ?? '?'} ` +
          `${record.level} [${record.blocks.join(', ')}] — ` +
          `${record.gap}; scrutiny: ${record.scrutiny ?? '(none)'}${disposition}`,
      )
    }
  }
  if (state.questions.length) {
    const dropped = dispensedQuestions(state)
    lines.push('questions:')
    for (const question of state.questions) {
      const by = dropped.has(question.id) ? ` [dropped by ${dropped.get(question.id)}]` : ''
      lines.push(
        `  ${question.id} ${question.text} ` +
          `(${question.fidelity}/${question.priority} -> ${question.answer_by})${by}`,
      )
    }
  }
  if (state.basis.length) {
    const latest = [...latestBasis(state).values()]
    lines.push(`basis: ${latest.map((item) => `${item.check} ${item.verdict}`).join(', ')}`)
  }
  if (state.permits.length) {
    lines.push('external permits:')
    for (const permit of state.permits.slice(-10)) {
      lines.push(
        `  ${permit.id} ${permit.status} ${permit.scope} \`${permit.command}\` — ` +
          `${permit.purpose}; verification: ${permit.verification}`,
      )
    }
  }
  if (state.externalLog.length) {
    const recent = state.externalLog.slice(-5)
    lines.push(
      `external runs: ${state.externalLog.length} (` +
        recent.map((entry) => `${entry.permit}:${entry.exitCode ?? entry.kind}`).join(', ') +
        ')',
    )
  }
  if (state.failures.length) {
    const groups = new Map()
    for (const failure of state.failures) {
      const key = `${failure.candidate ?? '-'}/${failure.step ?? '-'}/${failure.signature}`
      const group = groups.get(key) ?? { count: 0, last: failure }
      group.count += 1
      group.last = failure
      groups.set(key, group)
    }
    lines.push('failures:')
    for (const [key, group] of [...groups.entries()].slice(-10)) {
      lines.push(`  ${group.count}x ${key} latest ${group.last.id}: ${group.last.symptom}`)
    }
  }
  if (state.targets.length) {
    lines.push('targets:')
    for (const target of state.targets) {
      const count = state.comparisons.filter((item) => item.target === target.id).length
      lines.push(
        `  ${target.id} ${target.value} ${target.unit} from ${target.source}; ` +
          `${count} comparison(s)`,
      )
    }
  }
  if (state.jobs.length) {
    const running = state.jobs.filter((job) => job.status === 'running')
    const names = running.slice(-3).map((job) => job.job_id)
    lines.push(`jobs: ${running.length} running${names.length ? ` (${names.join(', ')})` : ''}`)
  }
  if (state.calcSinceReview) {
    lines.push(`checkpoint: ${state.calcSinceReview} calculations since the last review`)
  }
  return lines.join('\n')
}

function statusFor(session) {
  const state = session ? planFor(session) : null
  if (!state || !state.decisions.length) return 'No plan is open.'
  const proposed = state.dispensations.find((item) => item.status === 'proposed')
  if (proposed) {
    return `PLAN HELD: dispensation ${proposed.id} is proposed — present the case, then call azoth_plan dispense with stage grant or decline.`
  }
  const trips = holdingTrips(state)
  if (trips.length) {
    const trip = trips[0]
    const subject =
      trip.assumption ?? (trip.dispensation ? `dispensation ${trip.dispensation}` : 'the chosen path')
    return `PLAN HELD: ${trip.decision} ${trip.category} — ${subject} (${trip.signal}). Call azoth_plan status, then reopen or resolve.`
  }
  const active = activeDecision(state)
  const current = state.decisions.find((decision) => decisionState(state, decision) === 'open')
  if (current) return `Plan: ${current.id} ${current.question} is open; call azoth_plan choose.`
  if (active) {
    const choice = active.choice?.candidate ?? '?'
    const grants = state.dispensations.filter((item) => item.status === 'granted').length
    const grantText = grants ? `; ${grants} dispensation(s) granted` : ''
    return `Plan: ${active.id} chose ${choice}; ${state.calcSinceReview} calculations since the last review${grantText}.`
  }
  return 'Plan: no decision is chosen; call azoth_plan status.'
}

function renderPlan(_args, value) {
  const text = [value?.message ?? '', value?.record ?? ''].filter(Boolean).join('\n\n')
  return content(text)
}

// ---------------------------------------------------------------------------------------
// per-session state

function stateKey(session) {
  return session?.id ?? session?.header?.id ?? null
}

function normalizeState(value) {
  const state = createState()
  if (!value || typeof value !== 'object') return state
  Object.assign(state, value)
  state.v = 1
  for (const key of [
    'decisions',
    'steps',
    'trips',
    'reviews',
    'calcLog',
    'permits',
    'externalLog',
    'questions',
    'basis',
    'failures',
    'targets',
    'comparisons',
    'jobs',
    'dispensations',
    'contracts',
    'deliverables',
    'signoffs',
    'riskRevisions',
    'assistantSpawns',
  ]) {
    if (!Array.isArray(state[key])) state[key] = []
  }
  state.criteria = Array.isArray(state.criteria) ? state.criteria : []
  state.leadDelegations = Number.isInteger(state.leadDelegations) ? state.leadDelegations : 0
  state.reportSignoffBypassed = state.reportSignoffBypassed === true
  if (!state.risk || typeof state.risk !== 'object' || !RISK_BANDS.includes(state.risk.band)) {
    state.risk = null
  }
  state.activeStepId = typeof state.activeStepId === 'string' ? state.activeStepId : null
  state.ceremony = state.ceremony === 'study' ? 'study' : 'simple'
  state.reviewWindowStartedAt = Number.isFinite(state.reviewWindowStartedAt)
    ? state.reviewWindowStartedAt
    : Date.now()
  state.calcCount = Number.isInteger(state.calcCount) ? state.calcCount : 0
  state.calcSinceReview = Number.isInteger(state.calcSinceReview) ? state.calcSinceReview : 0
  return state
}

function hydrate(session) {
  try {
    if (typeof session?.snapshotEvents !== 'function') return null
    const events = session.snapshotEvents()
    if (!Array.isArray(events)) return null
    for (let index = events.length - 1; index >= 0; index -= 1) {
      const line = findRecord(events[index], { depth: 0, nodes: 5000 })
      if (!line) continue
      const parsed = JSON.parse(line)
      if (parsed && parsed.v === 1 && Array.isArray(parsed.decisions)) {
        return normalizeState(parsed)
      }
    }
  } catch {
    return null
  }
  return null
}

function findRecord(value, state) {
  if (state.nodes <= 0 || state.depth > 12) return null
  state.nodes -= 1
  if (typeof value === 'string') {
    const at = value.indexOf(SNAPSHOT_MARKER)
    if (at < 0) return null
    const rest = value.slice(at + SNAPSHOT_MARKER.length)
    const newline = rest.indexOf('\n')
    return (newline < 0 ? rest : rest.slice(0, newline)).trim()
  }
  if (value === null || typeof value !== 'object') return null
  for (const child of Object.values(value)) {
    state.depth += 1
    const found = findRecord(child, state)
    state.depth -= 1
    if (found) return found
  }
  return null
}

function planFor(session) {
  const key = stateKey(session)
  if (key === null) return null
  let state = plans.get(key)
  if (state) return state
  state = hydrate(session) ?? createState()
  plans.set(key, state)
  return state
}

// ---------------------------------------------------------------------------------------
// plugin

function noticeMessage(text) {
  return {
    role: 'user',
    id: uuid(),
    content: [{ type: 'text', text }],
    source: {
      kind: 'azoth-plan',
      form: 'notice',
      summary: 'azoth plan tripped',
    },
  }
}

function prepend(decision, result, text) {
  if (decision.kind === 'block') {
    return { ...decision, feedback: [{ type: 'text', text }, ...(decision.feedback ?? [])] }
  }
  if (has(decision, 'value')) {
    return {
      ...decision,
      additionalContexts: [noticeMessage(text), ...(decision.additionalContexts ?? [])],
    }
  }
  return {
    kind: 'accept',
    content: [{ type: 'text', text }, ...(decision.content ?? result.content ?? [])],
    ...(decision.additionalContexts ? { additionalContexts: decision.additionalContexts } : {}),
  }
}

function tripBanner(trips) {
  const lines = ['AZOTH PLAN TRIPPED']
  for (const trip of trips.slice(0, 6)) {
    const subject = trip.assumption
      ? `assumption ${trip.assumption}${trip.text ? ` (${trip.text})` : ''}`
      : trip.dispensation
        ? `dispensation ${trip.dispensation}${trip.text ? ` (${trip.text})` : ''}`
        : `the chosen path in ${trip.decision}`
    lines.push(
      `- ${trip.category}: ${subject} was falsified by ${trip.signal}${
        trip.calcId ? ` in ${trip.calcId}` : ''
      }`,
    )
    if (trip.evidence) lines.push(`  ${trip.evidence}`)
  }
  const assumption = trips.find((trip) => trip.assumption)?.assumption
  const dispensation = trips.find((trip) => trip.dispensation)?.dispensation
  lines.push(
    dispensation
      ? `Call azoth_plan dispense with stage close, id "${dispensation}" and disposition ` +
          '"falsified", then reopen the decision and choose again.'
      : assumption
        ? `Call azoth_plan status, then azoth_plan reopen with the decision, or azoth_plan resolve ` +
            `{"assumption":"${assumption}","evidence":...} if it survived.`
        : 'Call azoth_plan status, then azoth_plan reopen with the decision.',
  )
  lines.push('Further azoth_calc calls are held until the decision is re-chosen.')
  return lines.join('\n')
}

function checkpointBanner(state, cfg) {
  if (cfg.reviewAfterCalcs <= 0 || state.calcSinceReview < cfg.reviewAfterCalcs) return ''
  const active = activeDecision(state)
  if (!active) return ''
  return [
    'AZOTH PLAN CHECKPOINT',
    `${state.calcSinceReview} calculations since the last review of ${active.id}.`,
    `Call azoth_plan review {"decision":"${active.id}","verdict":"confirm","evidence":...} to ` +
      'reaffirm the choice, or verdict "reconsider" with evidence to reopen it.',
    'The next azoth_calc is held until the review is recorded.',
  ].join('\n')
}

export function apply(ctx, config = {}) {
  const cfg = normalizeConfig(config)
  const bodyRan = new WeakSet()

  const watched = (toolName) =>
    toolName === 'azoth_calc' ||
    toolName === 'azoth_intake' ||
    toolName === 'azoth_plant' ||
    toolName === 'azoth_pid'

  ctx.tools.register({
    name: 'azoth_plan',
    description:
      'Record a multi-step calculation plan as a decision tree. open the concept decision with ' +
      'at least two candidate paths and the assumptions each rests on; choose one; add a ' +
      'subordinate decision when a later choice matters; step records ordered work. Automatic ' +
      'checks watch azoth_calc, azoth_intake, azoth_plant and azoth_pid for numerical, validity, ' +
      'evidence failures and application-extension provenance. ' +
      'For any other reason — a model outside its physical basis, a balance that does not close, ' +
      'a changed requirement, a budget overrun, judgement — call trip with the category and ' +
      'evidence. When a missing capability or a limit blocks a primary question, call dispense ' +
      'with the minimum case (input, route, reduce or omit); it holds calculations until the ' +
      'user grants or declines. A trip holds azoth_calc and reopens its decision. permit records ' +
      'an external bash calculation (command, scope, purpose, verification); an interpreter run ' +
      'outside azoth is refused until its permit is approved. review is the periodic checkpoint; ' +
      'status returns the record.',
    parameters: {
      type: 'object',
      additionalProperties: false,
      properties: {
        action: {
          type: 'string',
          enum: [
            'open',
            'risk',
            'signoff',
            'add',
            'choose',
            'step',
            'basis',
            'feasibility',
            'fail',
            'target',
            'compare',
            'job',
            'trip',
            'reopen',
            'resolve',
            'review',
            'permit',
            'dispense',
            'contract',
            'deliverable',
            'close',
            'status',
          ],
        },
        problem: { type: 'string' },
        project_root: { type: 'string', description: 'the study root relative to the session workspace' },
        criteria: { type: 'array', items: { type: 'string' } },
        subject: { type: 'string', description: 'the Team task subject a contract binds' },
        lead: { type: 'string', description: 'the generated planner lead preset id' },
        checker: { type: 'string', description: 'the independent deliverable checker' },
        acceptance: { type: 'array', items: { type: 'string' } },
        stop_when: { type: 'array', items: { type: 'string' } },
        blocked_by: { type: 'array', items: { type: 'string' } },
        inputs: {
          type: 'array',
          items: {
            type: 'object',
            additionalProperties: false,
            properties: {
              name: { type: 'string' },
              value: { type: ['string', 'number'] },
              unit: { type: 'string' },
              source: { type: 'string' },
            },
            required: ['name', 'value', 'unit', 'source'],
          },
        },
        artefacts: {
          type: 'array',
          items: {
            type: 'object',
            additionalProperties: false,
            properties: {
              kind: { type: 'string', enum: CONTRACT_KINDS },
              workspace: { type: 'string', description: 'workspace id; derived from kind when omitted' },
              path: { type: 'string' },
              checker: { type: 'string' },
            },
            required: ['kind', 'path'],
          },
        },
        contract: {
          type: 'object',
          additionalProperties: false,
          properties: {
            subject: { type: 'string' },
            lead: { type: 'string' },
            question: { type: 'string' },
            inputs: {
              type: 'array',
              items: {
                type: 'object',
                additionalProperties: false,
                properties: {
                  name: { type: 'string' },
                  value: { type: ['string', 'number'] },
                  unit: { type: 'string' },
                  source: { type: 'string' },
                },
                required: ['name', 'value', 'unit', 'source'],
              },
            },
            artefacts: {
              type: 'array',
              items: {
                type: 'object',
                additionalProperties: false,
                properties: {
                  kind: { type: 'string', enum: CONTRACT_KINDS },
                  workspace: { type: 'string', description: 'workspace id; derived from kind when omitted' },
                  path: { type: 'string' },
                  checker: { type: 'string' },
                },
                required: ['kind', 'path'],
              },
            },
            acceptance: { type: 'array', items: { type: 'string' } },
            checker: { type: 'string' },
            blocked_by: { type: 'array', items: { type: 'string' } },
            stop_when: { type: 'array', items: { type: 'string' } },
            budget: {
              type: 'object',
              additionalProperties: false,
              properties: {
                minutes: { type: 'number' },
                calcs: { type: 'integer' },
                external_commands: { type: 'integer' },
              },
              required: ['minutes', 'calcs', 'external_commands'],
            },
          },
          required: [
            'subject',
            'lead',
            'question',
            'inputs',
            'artefacts',
            'acceptance',
            'checker',
            'stop_when',
            'budget',
          ],
        },
        contract_id: { type: 'string' },
        deliverable_status: { type: 'string', enum: DELIVERABLE_STATUSES },
        candidates: {
          type: 'array',
          items: {
            type: 'object',
            additionalProperties: false,
            properties: {
              id: { type: 'string' },
              path: { type: 'string' },
              cost: { type: 'string', description: 'relative effort, risk and accuracy estimate' },
              estimate: {
                type: 'object',
                additionalProperties: false,
                properties: {
                  minutes: { type: 'number' },
                  compute: { type: 'string' },
                  risk: { type: 'string' },
                },
                required: ['minutes', 'compute', 'risk'],
              },
              fallback: { type: 'string' },
              answers: { type: 'array', items: { type: 'string' } },
              fidelities: { type: 'array', items: { type: 'string', enum: FIDELITIES } },
              assumptions: {
                type: 'array',
                items: {
                  type: 'object',
                  additionalProperties: false,
                  properties: {
                    id: { type: 'string' },
                    text: { type: 'string' },
                    category: { type: 'string', enum: CATEGORIES },
                    falsifier: { type: 'string', enum: FALSIFIERS },
                    calc: {
                      type: 'string',
                      description: 'an azoth_calc id, "*" for any calculation, or "intake"',
                    },
                    dispensation: {
                      type: 'string',
                      description: 'the id of a granted dispensation this assumption rests on',
                    },
                    headline: {
                      type: 'boolean',
                      description: 'a report headline depends on this assumption',
                    },
                  },
                  required: ['id', 'text', 'category', 'falsifier'],
                },
              },
            },
            required: ['id', 'path', 'cost', 'assumptions'],
          },
        },
        parent: { type: 'string' },
        question: { type: 'string' },
        decision: { type: 'string' },
        candidate: { type: 'string' },
        rationale: { type: 'string' },
        description: { type: 'string' },
        depends_on: { type: 'array', items: { type: 'string' } },
        assumption: { type: 'string' },
        category: { type: 'string', enum: CATEGORIES },
        evidence: { type: 'string' },
        severity: { type: 'string', enum: ['trip', 'note'] },
        verdict: {
          type: 'string',
          enum: ['confirm', 'reconsider', 'agree', 'disagree', 'pass', 'warn', 'fail'],
        },
        ranking: { type: 'array', items: { type: 'string' } },
        calc_call: { type: 'string' },
        reason: { type: 'string' },
        force: { type: 'boolean', description: 'close a held plan with a reason' },
        command: { type: 'string', description: 'the external bash command a permit covers' },
        prefix: { type: 'boolean', description: 'match command prefixes rather than exact text' },
        scope: { type: 'string', enum: PERMIT_SCOPES },
        purpose: { type: 'string', description: 'why the calculation is not an azoth call' },
        verification: { type: 'string', description: 'how the result is checked' },
        expected_minutes: { type: 'number' },
        step: { type: 'string' },
        questions: {
          type: 'array',
          items: {
            type: 'object',
            additionalProperties: false,
            properties: {
              text: { type: 'string' },
              fidelity: { type: 'string', enum: FIDELITIES },
              priority: { type: 'string', enum: PRIORITIES },
              answer_by: { type: 'string' },
            },
            required: ['text', 'fidelity', 'answer_by'],
          },
        },
        dispensation: {
          type: 'object',
          additionalProperties: false,
          properties: {
            stage: { type: 'string', enum: DISPENSATION_STAGES },
            id: { type: 'string' },
            decision: { type: 'string' },
            category: {
              type: 'string',
              enum: CATEGORIES,
              description: 'the class of the block; it gates the admissible levels',
            },
            gap: { type: 'string' },
            evidence: { type: 'string' },
            blocks: { type: 'array', items: { type: 'string' } },
            options: {
              type: 'array',
              minItems: 2,
              maxItems: 4,
              items: {
                type: 'object',
                additionalProperties: false,
                properties: {
                  id: { type: 'string' },
                  level: { type: 'string', enum: DISPENSATION_LEVELS },
                  path: { type: 'string' },
                  answers: { type: 'array', items: { type: 'string' } },
                  why_not: { type: 'string' },
                  evidence: {
                    type: 'object',
                    additionalProperties: true,
                    description:
                      'level-specific: source for input, calc_ids/permit/difference and ' +
                      'branch or bound for route, questions for reduce and omit',
                  },
                  assumption: { type: 'string' },
                  impact: { type: 'string' },
                  falsifier: { type: 'string', enum: FALSIFIERS },
                  calc: { type: 'string' },
                  scrutiny: { type: 'string' },
                  scope: { type: 'array', items: { type: 'string' } },
                  category: { type: 'string', enum: CATEGORIES },
                },
                required: ['id', 'level', 'path', 'evidence'],
              },
            },
            recommended: { type: 'string' },
            option: { type: 'string' },
            approval: { type: 'string' },
            disposition: { type: 'string', enum: DISPENSATION_DISPOSITIONS },
            closure: { type: 'string' },
            report: { type: 'string' },
          },
          required: ['stage'],
        },
        kind: { type: 'string', enum: STEP_KINDS },
        time_box_minutes: { type: 'number' },
        success_test: { type: 'string' },
        fallback: { type: 'string' },
        estimated_minutes: { type: 'number' },
        accept_overrun: { type: 'boolean' },
        feasibility: {
          type: 'object',
          additionalProperties: false,
          properties: {
            dt_s: { type: 'number' },
            cost_per_step_ms: { type: 'number' },
            inversion_conditioning: { type: 'string' },
            singular_closures: { type: 'string' },
            estimated_minutes: { type: 'number' },
            fallback: { type: 'string' },
            success_test: { type: 'string' },
          },
          required: [
            'dt_s',
            'cost_per_step_ms',
            'inversion_conditioning',
            'singular_closures',
            'estimated_minutes',
            'fallback',
            'success_test',
          ],
        },
        status: { type: 'string', enum: STEP_STATUSES },
        check: { type: 'string', enum: BASIS_CHECKS },
        symptom: { type: 'string' },
        diagnosis: { type: 'string' },
        artefact: { type: 'string' },
        signature: { type: 'string' },
        source: { type: 'string' },
        value: { type: 'number' },
        unit: { type: 'string' },
        band: {
          type: 'object',
          additionalProperties: false,
          properties: {
            plus_minus: { type: 'number' },
            low: { type: 'number' },
            high: { type: 'number' },
          },
        },
        model: { type: 'string' },
        target: { type: 'string' },
        job_id: { type: 'string' },
        label: { type: 'string' },
        dt_s: { type: 'number' },
        cost_per_step_ms: { type: 'number' },
        inversion_conditioning: { type: 'string' },
        singular_closures: { type: 'string' },
        at_risk: { type: 'array', items: { type: 'string' } },
        remaining_minutes: { type: 'number' },
        fallback_started: { type: 'boolean' },
        extend_minutes: { type: 'number' },
        risk: {
          type: 'object',
          additionalProperties: false,
          properties: {
            closed_balances: { type: 'integer', minimum: 1, maximum: 5 },
            cross_domain_coupling: { type: 'integer', minimum: 1, maximum: 5 },
            unverified_models: { type: 'integer', minimum: 1, maximum: 5 },
            contractual_traceability: { type: 'integer', minimum: 1, maximum: 5 },
            basis_feasibility: { type: 'integer', minimum: 1, maximum: 5 },
            rationale: { type: 'string' },
          },
        },
        signoff: {
          type: 'object',
          additionalProperties: false,
          properties: {
            stage: { type: 'string', enum: SIGNOFF_STAGES },
            verdict: { type: 'string', enum: SIGNOFF_VERDICTS },
            by: { type: 'string' },
            spawn: { type: 'string' },
            findings: {
              type: 'array',
              items: {
                type: 'object',
                additionalProperties: false,
                properties: {
                  id: { type: 'string' },
                  location: { type: 'string' },
                  problem: { type: 'string' },
                  correction: { type: 'string' },
                  severity: { type: 'string', enum: FINDING_SEVERITIES },
                },
                required: ['id', 'location', 'problem', 'correction', 'severity'],
              },
            },
          },
          required: ['stage', 'verdict', 'by', 'spawn'],
        },
      },
      required: ['action'],
    },
    output: {
      schema: OUTPUT_SCHEMA,
      render: renderPlan,
      presentationMeta: (_args, value) => ({ azothProject: projectView(value.state) }),
    },
    async execute(args, exec) {
      const session = exec?.agent?.session
      if (!session) throw new Error('azoth_plan: no calling session')
      const state = planFor(session)
      if (!state) throw new Error('azoth_plan: no calling session')
      const result = reduce(state, args ?? {}, {
        cfg,
        callId: exec?.callId,
        exec,
        session,
      })
      return {
        ok: true,
        action: args?.action,
        message: result.message,
        record: snapshotLine(state),
        state: serialize(state),
      }
    },
  })

  const gate = (exec) => {
    if (exec.name !== 'azoth_calc') return undefined
    const session = exec.agent?.session
    if (!session) return undefined
    try {
      return holdReason(planFor(session), cfg, exec.arguments?.id ?? null)
    } catch (error) {
      ctx.logger?.warn?.(`azoth-plan: cannot read state: ${String(error)}`)
      return {
        reason:
          'azoth_calc is held: the plan guard could not read its state; call azoth_plan status.',
        info: { name: 'AzothPlanState', code: 'AZOTH_PLAN_STATE' },
      }
    }
  }
  if (typeof ctx.tools.guard === 'function') {
    ctx.tools.guard(gate)
  }
  if (typeof ctx.on === 'function') {
    ctx.on('tools/pre-execute', async (exec, next) => {
      if (exec.name === 'team_task_create' || exec.name === 'subagent') {
        const state = planFor(exec.agent?.session)
        const denial = delegationGate(exec, state, cfg)
        if (denial) return { kind: 'deny', ...denial }
        const contract = contractGate(exec, state, cfg)
        if (contract) return { kind: 'deny', ...contract }
        if (state && exec.name === 'subagent') {
          const target = String(
            exec.arguments?.agent_preset ?? exec.arguments?.agentPreset ?? '',
          )
          if (target === cfg.risk.assistant) {
            state.assistantSpawns = [
              ...(state.assistantSpawns ?? []),
              { name: String(exec.arguments?.name ?? ''), at: now() },
            ].slice(-20)
          }
          if (cfg.risk.plannerLeads.includes(target)) {
            state.leadDelegations = (state.leadDelegations ?? 0) + 1
          }
        }
        return next()
      }
      if (exec.name === 'bash') {
        const decision = bashGate(exec, cfg)
        return decision ?? next()
      }
      if (exec.name === 'azoth_calc' && typeof ctx.tools.guard !== 'function') {
        const denial = gate(exec)
        return denial ? { kind: 'deny', ...denial } : next()
      }
      if (exec.name === 'azoth_feed' && cfg.contracts) {
        const state = planFor(exec.agent?.session)
        const action = String(exec.arguments?.action ?? '')
        const command = String(exec.arguments?.command ?? '')
        if (action === 'package' && ['seal', 'issue'].includes(command)) {
          const hold = contractHold(state)
          if (hold) return { kind: 'deny', ...hold }
        }
      }
      if (FILE_WRITE_TOOLS.has(exec.name)) {
        const session = exec.agent?.session
        const state = planFor(session)
        const sessions = typeof ctx.get === 'function' ? ctx.get('sessions') : undefined
        const project = projectPlanFor(session, sessions, planFor)
        const produced = plannerProduceGate(exec, project, cfg, session)
        if (produced) return { kind: 'deny', ...produced }
        const scoped = workspaceWriteGate(exec, session, project, cfg, sessions)
        if (scoped) return { kind: 'deny', ...scoped }
        const denial = fileWriteGate(exec, state, cfg)
        return denial ? { kind: 'deny', ...denial } : next()
      }
      if (exec.name === 'azoth_plan' && cfg.dispensation === 'ask') {
        const id = grantTarget(exec.arguments)
        if (id) {
          const state = planFor(exec.agent?.session)
          const record = state ? findDispensation(state, id) : null
          if (record && record.status === 'proposed') {
            dispensationAsks.set(exec, { id })
            return {
              kind: 'ask',
              reason: renderDispensationCase(record),
              displayReason: {
                en: `Grant dispensation ${record.id}? ${record.assumption ?? record.gap}`,
              },
            }
          }
        }
      }
      return next()
    })
  }

  if (typeof ctx.on === 'function') {
    ctx.on('tools/execute', async (exec, next) => {
      const external = exec.name === 'bash' ? externalRuns.get(exec) : null
      if (!watched(exec.name) && !external) return next()
      let result
      try {
        result = await next()
      } finally {
        bodyRan.add(exec)
        if (external) {
          const state = planFor(exec.agent?.session)
          if (state) {
            const permit = findPermit(state, external.permitId)
            if (permit && permit.status === 'requested') {
              markPermitApproved(
                state,
                permit.id,
                exec.callId ?? null,
                external.mode === 'launcher' ? 'launcher' : 'user',
              )
            }
            consumePermit(state, permit, exec.callId ?? null)
            state.calcSinceReview += 1
          }
        }
        if (exec.name === 'azoth_calc') {
          const state = planFor(exec.agent?.session)
          if (state) {
            state.calcCount += 1
            state.calcSinceReview += 1
          }
        }
      }
      return result
    })

    ctx.on('tools/post-execute', async (exec, result, next) => {
      const decision = await next()
      if (exec.name === 'azoth_plan') {
        const ask = dispensationAsks.get(exec)
        if (ask) {
          const state = planFor(exec.agent?.session)
          if (state && result?.isError) {
            try {
              declineDispensation(
                state,
                { id: ask.id },
                { exec, session: exec.agent?.session },
                cfg,
              )
            } catch (error) {
              ctx.logger?.warn?.(`azoth-plan: cannot record the rejected card: ${String(error)}`)
            }
          }
          dispensationAsks.delete(exec)
        }
        return decision
      }
      if (exec.name === 'bash') {
        const external = externalRuns.get(exec)
        if (!external || !bodyRan.has(exec)) return decision
        const state = planFor(exec.agent?.session)
        const permit = state ? findPermit(state, external.permitId) : null
        const outcome = externalOutcome(result)
        if (state) {
          state.externalLog.push({
            callId: exec.callId ?? null,
            permit: permit?.id ?? external.permitId,
            command: external.command.slice(0, 300),
            exitCode: outcome.exitCode,
            timedOut: outcome.timedOut,
            kind: outcome.kind,
            failed: outcome.failed,
            at: now(),
            step: state.activeStepId,
          })
          if (state.externalLog.length > MAX_EXTERNAL_LOG) {
            state.externalLog = state.externalLog.slice(-MAX_EXTERNAL_LOG)
          }
          if (outcome.failed) {
            const detail = externalFailure(result)
            try {
              recordFailure(
                state,
                {
                  symptom: detail.symptom,
                  evidence: detail.evidence,
                  artefact: external.command.slice(0, 500),
                },
                { cfg, callId: exec.callId ?? null },
                'external',
              )
            } catch (error) {
              ctx.logger?.warn?.(`azoth-plan: cannot record external failure: ${String(error)}`)
            }
          }
          const jobId = result?.value?.jobId
          if (jobId && (outcome.kind === 'promoted' || outcome.kind === 'background')) {
            try {
              recordJob(state, {
                job_id: jobId,
                purpose: permit?.purpose ?? external.command,
                label: external.command.slice(0, 300),
              })
            } catch (error) {
              ctx.logger?.warn?.(`azoth-plan: cannot record job: ${String(error)}`)
            }
          }
        }
        const sections = [externalBanner(permit, external.command, outcome)]
        if (state) sections.push(snapshotLine(state))
        return prepend(decision, result ?? {}, sections.join('\n\n'))
      }
      if (!watched(exec.name) || !bodyRan.has(exec)) return decision
      const state = planFor(exec.agent?.session)
      if (!state) return decision
      let signals = []
      try {
        signals =
          exec.name === 'azoth_calc'
            ? evaluateCalc(result, cfg)
            : exec.name === 'azoth_intake'
              ? evaluateIntake(result)
              : evaluateExtension(result, exec.name)
      } catch (error) {
        ctx.logger?.warn?.(`azoth-plan: cannot evaluate result: ${String(error)}`)
        return decision
      }
      const calcId =
        exec.name === 'azoth_calc'
          ? (result?.value?.id ?? exec.arguments?.id ?? null)
          : exec.name === 'azoth_intake'
            ? null
            : exec.name
      const outcome = applySignals(state, signals, {
        calcId,
        callId: exec.callId ?? null,
        cfg,
      })
      const active =
        exec.name === 'azoth_calc' ? activeDispensationsFor(state, calcId) : []
      if (exec.name === 'azoth_calc') {
        state.calcLog.push({
          callId: exec.callId ?? null,
          id: calcId,
          at: now(),
          calcSeq: state.calcCount,
          isError: result?.isError === true,
          falsified: outcome.falsified,
          dispensations: active.map((dispensation) => dispensation.id),
        })
        if (state.calcLog.length > 100) state.calcLog = state.calcLog.slice(-100)
      }
      const sections = []
      const notices = signals
        .filter((signal) => signal.signal === 'APPLICATION_EXTENSION' || signal.signal === 'DESIGN_CHECK_ERRORS')
        .map((signal) => signal.evidence)
      if (outcome.trips.length) sections.push(tripBanner(outcome.trips))
      if (notices.length) sections.push(`PLAN NOTE: ${notices.join('; ')}`)
      if (active.length) sections.push(dispensationBanner(active))
      const checkpoint = exec.name === 'azoth_calc' ? checkpointBanner(state, cfg) : ''
      if (checkpoint) sections.push(checkpoint)
      if (!sections.length) return decision
      sections.push(snapshotLine(state))
      return prepend(decision, result ?? {}, sections.join('\n\n'))
    })

    ctx.on('session/disposed', (session) => {
      const key = stateKey(session?.session ?? session)
      if (key !== null) plans.delete(key)
    })
    ctx.on('agent/disposed', (event) => {
      const key = stateKey(event?.agent?.session ?? event?.session)
      if (key !== null) plans.delete(key)
    })
  }

  ctx.inject?.(['sessionProjections'], (scoped) => {
    if (typeof scoped.effect !== 'function') return
    scoped.effect(async () => {
      const handle = await scoped.sessionProjections.register({
        key: 'azothProject',
        stateVersion: 1,
        stateSchema: PASSTHROUGH_SCHEMA,
        init: () => projectView(null),
        apply: (state, event) =>
          event.type === 'tool/result' && event.data?.meta?.azothProject
            ? event.data.meta.azothProject
            : state,
        wire: { viewSchema: PASSTHROUGH_SCHEMA, view: (state) => state },
      })
      return () => handle.dispose()
    }, 'azoth:project-projection')
  })

  if (typeof ctx.provide === 'function') {
    ctx.provide('azothPlan', {
      config: () => cfg,
      hasPlan: (agent) => {
        const state = planFor(agent?.session)
        return Boolean(state && state.decisions.length > 0 && !state.closedAt)
      },
      isRoot: (agent) => isRootSession(agent?.session),
      recordDelegation: (agent, contract, projectRoot) => {
        const session = agent?.session
        const state = planFor(session)
        if (!state) throw new Error('azoth_plan: no calling session')
        if (!isRootSession(session)) {
          throw new Error('azoth_plan: only the root planner can delegate')
        }
        const result = reduce(
          state,
          { action: 'contract', contract, project_root: projectRoot },
          { cfg, exec: null, session },
        )
        const record = state.contracts[state.contracts.length - 1]
        return { id: record?.id ?? null, message: result.message, state: serialize(state) }
      },
      markStarted: (agent, contractId, name) => {
        const state = planFor(agent?.session)
        const contract = findContract(state, contractId)
        if (!contract) throw new Error(`azoth_plan: no contract "${contractId}"`)
        if (contract.status === 'open') contract.status = 'started'
        if (!contract.startedAt) contract.startedAt = now()
        if (name) {
          contract.spawnedAt = contract.spawnedAt ?? now()
          contract.spawnName = String(name)
        }
        state.updatedAt = now()
        return { id: contract.id, status: contract.status }
      },
      projectOf: (agent) => projectView(planFor(agent?.session)),
    })
  }

  ctx.inject?.(['systemPrompt'], (scoped) => {
    let order = 510
    try {
      order = scoped.systemPrompt.getSectionOrder('PLAN_POLICY') + 10
    } catch {
      order = 510
    }
    scoped.systemPrompt.section({
      name: 'azoth:plan-guard',
      order,
      text: (assembly) => `${cfg.policy.trimEnd()}\n\n${statusFor(assembly?.agent?.session)}`,
    })
  })
}

export const internals = {
  CATEGORIES,
  FALSIFIERS,
  AUTOMATIC,
  PERMIT_SCOPES,
  DISPENSATION_LEVELS,
  DISPENSATION_MATRIX,
  admissibleLevels,
  DISPENSATION_STAGES,
  SOURCE_KINDS,
  dispense,
  findDispensation,
  dispensedQuestions,
  findUserGrant,
  fileWriteGate,
  findContract,
  recordContract,
  recordDeliverable,
  contractHold,
  contractGate,
  plannerProduceGate,
  parseRisk,
  recordRisk,
  parseSignoff,
  recordSignoff,
  signoffHold,
  delegationGate,
  reportGate,
  renderRiskRecord,
  renderRegister,
  normalizeConfig,
  projectView,
  normalizeWorkspaces,
  workspaceForKind,
  workspaceForPath,
  workspaceCovers,
  workspaceWriteGate,
  resolveProjectRoot,
  rootSessionOf,
  ancestorContract,
  projectPlanFor,
  relativeWritePath,
  isRootSession,
  classifyCommand,
  bashGate,
  findPermit,
  matchingPermit,
  recordPermit,
  externalOutcome,
  createState,
  createDecision,
  reduce,
  evaluateCalc,
  evaluateIntake,
  evaluateExtension,
  applySignals,
  falsifierMatches,
  holdReason,
  serialize,
  snapshotLine,
  renderState,
  statusFor,
  planFor,
  decisionState,
  activeDecision,
  assumptionStatus,
  openTrips,
  holdingTrips,
  chosenCandidate,
  findAssumption,
  normalizeState,
  compactState,
}
