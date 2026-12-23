import assert from 'node:assert/strict'
import test from 'node:test'

import { apply, internals } from '../guard.js'

let callId = 0
let sessionId = 0

function session(id = `session-${++sessionId}`, events = []) {
  return { id, snapshotEvents: () => events }
}

function harness(config = {}) {
  const tools = new Map()
  const guards = []
  const handlers = new Map()
  const sections = []
  const ctx = {
    tools: {
      register: (tool) => tools.set(tool.name, tool),
      guard: (fn) => guards.push(fn),
    },
    on: (name, fn) => {
      const list = handlers.get(name) ?? []
      list.push(fn)
      handlers.set(name, list)
      return () => {}
    },
    inject: (_services, fn) => fn(ctx),
    systemPrompt: { section: (section) => sections.push(section), getSectionOrder: () => 500 },
    logger: { warn() {} },
  }
  apply(ctx, {
    policy: 'PLAN POLICY',
    requirePlanAfter: 1,
    reviewAfterCalcs: 6,
    ...config,
  })
  return { ctx, tools, guards, handlers, sections }
}

function candidates() {
  return [
    {
      id: 'C1',
      path: 'PR flash at the separator conditions',
      cost: 'low',
      assumptions: [
        {
          id: 'A1',
          text: 'the PR flash converges for this mixture',
          category: 'numerical',
          falsifier: 'hard_warning',
          calc: 'eos.pt_flash',
        },
      ],
    },
    {
      id: 'C2',
      path: 'SRK flash with a volume translation',
      cost: 'medium',
      assumptions: [
        {
          id: 'A2',
          text: 'SRK is applicable to the polar fraction',
          category: 'applicability',
          falsifier: 'manual',
        },
      ],
    },
  ]
}

function plan(tools, s, args) {
  return tools.get('azoth_plan').execute(args, {
    agent: { session: s },
    callId: `plan-${++callId}`,
  })
}

async function openAndChoose(h, s, candidate = 'C1') {
  await plan(h.tools, s, {
    action: 'open',
    problem: 'choose a flash model',
    criteria: ['accuracy', 'cost'],
    candidates: candidates(),
  })
  return plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate,
    rationale: 'the cheapest path that still covers the mixture',
  })
}

function studyCandidates() {
  const base = candidates()
  return [
    {
      ...base[0],
      estimate: { minutes: 30, compute: 'a few flashes', risk: 'low' },
      fallback: 'thermodynamics only',
      fidelities: ['thermo', 'steady'],
    },
    {
      ...base[1],
      estimate: { minutes: 240, compute: '26M flashes', risk: 'high' },
      fallback: 'the steady map',
      fidelities: ['transient'],
    },
  ]
}

async function openStudy(h, s) {
  await plan(h.tools, s, {
    action: 'open',
    problem: 'when and where does liquid form',
    criteria: ['accuracy'],
    candidates: studyCandidates(),
    questions: [
      { text: 'where and how much liquid', fidelity: 'steady', answer_by: 'C1' },
    ],
  })
  return plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the cheapest path that answers the steady question',
  })
}

async function calc(h, s, { id = 'eos.pt_flash', value, isError = false } = {}) {
  const exec = {
    name: 'azoth_calc',
    arguments: { id },
    callId: `calc-${++callId}`,
    agent: { session: s },
  }
  const result = isError
    ? {
        isError: true,
        error: { type: 'SolverNotConvergedError', message: 'the solver did not converge' },
        content: [{ type: 'text', text: 'Error: the solver did not converge' }],
      }
    : {
        isError: false,
        value: value ?? {
          id,
          result: { provenance: { warning_codes: [] }, warnings: [] },
        },
        content: [{ type: 'text', text: 'original result' }],
      }
  const execute = h.handlers.get('tools/execute')[0]
  await execute(exec, async () => result)
  const post = h.handlers.get('tools/post-execute')[0]
  const decision = await post(exec, result, async () => ({
    kind: 'accept',
    content: result.content,
  }))
  return { exec, result, decision }
}

async function intake(h, s, verdict = 'refused') {
  const exec = {
    name: 'azoth_intake',
    arguments: {},
    callId: `intake-${++callId}`,
    agent: { session: s },
  }
  const result = {
    isError: false,
    value: {
      kind: 'review',
      verdict,
      register: verdict === 'refused' ? [{ class: 'hard', code: 'NO_SOURCE' }] : [],
    },
    content: [{ type: 'text', text: 'intake result' }],
  }
  const execute = h.handlers.get('tools/execute')[0]
  await execute(exec, async () => result)
  const post = h.handlers.get('tools/post-execute')[0]
  const decision = await post(exec, result, async () => ({
    kind: 'accept',
    content: result.content,
  }))
  return { exec, result, decision }
}

async function runBash(h, s, command, { approve = true, result } = {}) {
  const exec = {
    name: 'bash',
    arguments: { command },
    callId: `bash-${++callId}`,
    agent: { session: s },
  }
  const pre = h.handlers.get('tools/pre-execute')?.[0]
  const gate = pre ? await pre(exec, async () => ({ kind: 'allow' })) : { kind: 'allow' }
  if (gate.kind === 'deny') return { exec, gate, result: null, decision: null }
  if (gate.kind === 'ask' && !approve) return { exec, gate, result: null, decision: null }
  const outcome = result ?? {
    isError: false,
    value: { kind: 'foreground', exitCode: 0, timedOut: false },
    content: [{ type: 'text', text: 'external output' }],
  }
  const execute = h.handlers.get('tools/execute')?.[0]
  if (execute) await execute(exec, async () => outcome)
  const post = h.handlers.get('tools/post-execute')?.[0]
  const decision = post
    ? await post(exec, outcome, async () => ({ kind: 'accept', content: outcome.content }))
    : { kind: 'accept', content: outcome.content }
  return { exec, gate, result: outcome, decision }
}

async function runPlanTool(h, s, args, { approve = true } = {}) {
  const exec = {
    name: 'azoth_plan',
    arguments: args,
    callId: `plan-${++callId}`,
    agent: { session: s },
  }
  const pre = h.handlers.get('tools/pre-execute')?.[0]
  const gate = pre ? await pre(exec, async () => ({ kind: 'allow' })) : { kind: 'allow' }
  if (gate.kind === 'deny') return { exec, gate, result: null, decision: null }
  if (gate.kind === 'ask' && !approve) {
    const rejected = {
      isError: true,
      error: { type: 'ApprovalRejected', message: 'the user rejected the tool call' },
      content: [],
    }
    const post = h.handlers.get('tools/post-execute')?.[0]
    const decision = post
      ? await post(exec, rejected, async () => ({ kind: 'accept', content: [] }))
      : { kind: 'accept', content: [] }
    return { exec, gate, result: rejected, decision }
  }
  const result = await h.tools.get('azoth_plan').execute(args, exec)
  const post = h.handlers.get('tools/post-execute')?.[0]
  const decision = post
    ? await post(exec, result, async () => ({ kind: 'accept', content: [] }))
    : { kind: 'accept', content: [] }
  return { exec, gate, result, decision }
}

function userEvent(text, offset = 60_000) {
  return {
    role: 'user',
    timestamp: new Date(Date.now() + offset).toISOString(),
    content: [{ type: 'text', text }],
  }
}

function dispensationCase(overrides = {}) {
  return {
    action: 'dispense',
    dispensation: {
      stage: 'propose',
      decision: 'D1',
      category: 'requirement',
      gap: 'no closure for the requested quantity is exposed to a caller',
      evidence: 'azoth_catalogue returns no id; the direct call raises AttributeError',
      blocks: ['Q1'],
      options: [
        {
          id: 'O1',
          level: 'input',
          path: 'supply the missing coefficients from a published table',
          answers: ['Q1'],
          evidence: { source_kind: 'published', source: 'a published coefficient table' },
          assumption: 'coefficients from a published table',
          impact: 'the requested quantity',
          falsifier: 'hard_warning',
          calc: 'eos.pt_flash',
          scrutiny: 'at close-out; re-run when a closure lands',
          scope: ['*'],
        },
        {
          id: 'O2',
          level: 'omit',
          path: 'omit the requested quantity',
          evidence: { questions: ['Q1'], impact: 'the quantity is not delivered' },
          assumption: 'the quantity is not delivered',
          impact: 'Q1 is unanswered',
          falsifier: 'manual',
          scrutiny: 'at close-out',
          scope: ['*'],
        },
      ],
      recommended: 'O1',
      ...overrides,
    },
  }
}

function dispensationOption(id, level, extra = {}) {
  const base = {
    id,
    level,
    path: `the ${level} path`,
    evidence: {},
    assumption: 'an assumption',
    impact: 'the requested quantity',
    falsifier: 'manual',
    scrutiny: 'at close-out',
    scope: ['*'],
  }
  if (level === 'input') {
    base.evidence = { source_kind: 'published', source: 'a published table' }
  } else if (level === 'route') {
    base.evidence = { calc_ids: ['eos.pt_flash'], difference: 'a direct route' }
  } else if (level === 'reduce') {
    base.evidence = { questions: ['Q1'], fidelity: 'steady' }
  } else {
    base.evidence = { questions: ['Q1'], impact: 'the quantity is not delivered' }
  }
  return {
    ...base,
    ...extra,
    evidence: { ...base.evidence, ...(extra.evidence ?? {}) },
  }
}

function dispensationFor(category, options, recommended) {
  return {
    action: 'dispense',
    dispensation: {
      stage: 'propose',
      decision: 'D1',
      category,
      gap: 'a blocked calculation',
      evidence: 'the calculation reports the block',
      blocks: ['Q1'],
      options,
      recommended,
    },
  }
}

function studyCandidatesNaming(grant = 'X1') {
  const base = studyCandidates()
  return [
    {
      ...base[0],
      assumptions: base[0].assumptions.map((assumption) => ({
        ...assumption,
        dispensation: grant,
      })),
    },
    base[1],
  ]
}

async function openStudyNaming(h, s, grant = 'X1') {
  await plan(h.tools, s, {
    action: 'open',
    problem: 'when and where does liquid form',
    criteria: ['accuracy'],
    candidates: studyCandidatesNaming(grant),
    questions: [
      { text: 'where and how much liquid', fidelity: 'steady', answer_by: 'C1' },
    ],
  })
}

test('concept selection needs two candidates and a chosen path', async () => {
  const h = harness()
  const s = session()
  await assert.rejects(
    plan(h.tools, s, {
      action: 'open',
      problem: 'x',
      criteria: ['accuracy'],
      candidates: [candidates()[0]],
    }),
    /needs 2/,
  )
  const opened = await openAndChoose(h, s)
  assert.match(opened.message, /chose C1/)
  const state = internals.planFor(s)
  assert.equal(internals.decisionState(state, state.decisions[0]), 'chosen')
  assert.equal(state.decisions[0].choice.candidate, 'C1')
  assert.equal(state.decisions[0].choice.revision, 1)
})

test('a step needs a chosen decision', async () => {
  const h = harness()
  const s = session()
  await plan(h.tools, s, {
    action: 'open',
    problem: 'x',
    criteria: ['accuracy'],
    candidates: candidates(),
  })
  await assert.rejects(
    plan(h.tools, s, { action: 'step', description: 'run the flash' }),
    /choose a decision/,
  )
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'best',
  })
  const step = await plan(h.tools, s, {
    action: 'step',
    description: 'run the flash',
    depends_on: ['D1', 'A1'],
  })
  assert.match(step.message, /recorded S1/)
})

test('a hard warning trips the chosen path and holds azoth_calc', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  const { decision } = await calc(h, s, {
    value: {
      id: 'eos.pt_flash',
      result: {
        warnings: [{ code: 'SOLVER_NOT_CONVERGED', message: 'no convergence' }],
        provenance: { warning_codes: ['SOLVER_NOT_CONVERGED'] },
      },
    },
  })
  const banner = decision.content.map((block) => block.text).join('\n')
  assert.match(banner, /AZOTH PLAN TRIPPED/)
  assert.match(banner, /SOLVER_NOT_CONVERGED/)
  assert.match(banner, /original result/)
  const state = internals.planFor(s)
  assert.equal(internals.decisionState(state, state.decisions[0]), 'tripped')
  assert.equal(internals.holdingTrips(state).length, 1)
  const denial = h.guards[0]({ name: 'azoth_calc', agent: { session: s } })
  assert.match(denial.reason, /decision "D1" is tripped/)
  assert.equal(denial.info.code, 'AZOTH_PLAN_HELD')
  assert.equal(h.guards[0]({ name: 'azoth_plan', agent: { session: s } }), undefined)
})

test('reopen keeps the record, refuses the falsified path and allows a new choice', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await calc(h, s, {
    value: {
      id: 'eos.pt_flash',
      result: { warnings: [], provenance: { warning_codes: ['SOLVER_NOT_CONVERGED'] } },
    },
  })
  await plan(h.tools, s, {
    action: 'reopen',
    decision: 'D1',
    reason: 'the flash does not converge',
    evidence: 'SOLVER_NOT_CONVERGED on eos.pt_flash',
  })
  const state = internals.planFor(s)
  assert.equal(internals.decisionState(state, state.decisions[0]), 'open')
  assert.equal(internals.holdingTrips(state).length, 0)
  await assert.rejects(
    plan(h.tools, s, {
      action: 'choose',
      decision: 'D1',
      candidate: 'C1',
      rationale: 'try again',
    }),
    /falsified assumption "A1"/,
  )
  await plan(h.tools, s, {
    action: 'resolve',
    assumption: 'A1',
    evidence: 'a corrected PR flash converged in the rerun',
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the corrected flash converged',
  })
  assert.equal(state.decisions[0].choice.revision, 2)
  assert.equal(internals.decisionState(state, state.decisions[0]), 'chosen')
})

test('an error result trips the path even when no assumption is bound', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  const { decision } = await calc(h, s, {
    id: 'eos.other_flash',
    isError: true,
  })
  assert.match(decision.content.map((block) => block.text).join('\n'), /AZOTH PLAN TRIPPED/)
  const state = internals.planFor(s)
  const trips = internals.holdingTrips(state)
  assert.equal(trips.length, 1)
  assert.equal(trips[0].assumption, null)
  assert.equal(trips[0].category, 'numerical')
})

test('soft warnings do not trip a hard_warning assumption but do trip any_warning', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  const soft = await calc(h, s, {
    value: {
      id: 'eos.pt_flash',
      result: { warnings: [], provenance: { warning_codes: ['OUT_OF_VALID_RANGE'] } },
    },
  })
  assert.equal(
    soft.decision.content.map((block) => block.text).join('\n'),
    'original result',
  )
  assert.equal(internals.holdingTrips(internals.planFor(s)).length, 0)

  const candidatesAny = candidates()
  candidatesAny[0].assumptions[0].falsifier = 'any_warning'
  const s2 = session('s2')
  await plan(h.tools, s2, {
    action: 'open',
    problem: 'x',
    criteria: ['accuracy'],
    candidates: candidatesAny,
  })
  await plan(h.tools, s2, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'best',
  })
  const { decision } = await calc(h, s2, {
    value: {
      id: 'eos.pt_flash',
      result: { warnings: [], provenance: { warning_codes: ['OUT_OF_VALID_RANGE'] } },
    },
  })
  assert.match(decision.content.map((block) => block.text).join('\n'), /AZOTH PLAN TRIPPED/)
})

test('non-finite and converged:false are numerical signals, a declared skip is not', () => {
  const cfg = internals.normalizeConfig({})
  const nonFinite = internals.evaluateCalc(
    {
      isError: false,
      value: { result: { rho: { magnitude: null, unit: 'kg/m**3' } } },
    },
    cfg,
  )
  assert.deepEqual(nonFinite.map((signal) => signal.signal), ['non_finite'])
  const skipped = internals.evaluateCalc(
    {
      isError: false,
      value: { result: { rho: { magnitude: null, unit: 'kg/m**3', skipped: true } } },
    },
    cfg,
  )
  assert.equal(skipped.length, 0)
  const converged = internals.evaluateCalc(
    { isError: false, value: { result: { iterations: 200, converged: false } } },
    cfg,
  )
  assert.deepEqual(converged.map((signal) => signal.signal), ['converged_false'])
  const failed = internals.evaluateCalc({ isError: true, error: { message: 'boom' } }, cfg)
  assert.deepEqual(failed.map((signal) => signal.signal), ['error'])
})

test('plant extension provenance and design check errors are guarded signals', async () => {
  const ext = internals.evaluateExtension(
    {
      isError: false,
      value: {
        kind: 'run',
        provenance: {
          kind: 'application-extension',
          port_status: 'not a NeqSim port; not a registered azoth calculation',
          registered_calculations: ['eos.water_phase'],
        },
      },
    },
    'azoth_plant',
  )
  assert.equal(ext.length, 1)
  assert.equal(ext[0].signal, 'APPLICATION_EXTENSION')
  assert.equal(ext[0].category, 'evidence')
  assert.match(ext[0].evidence, /application extension/)
  const failed = internals.evaluateExtension(
    { isError: true, error: { message: 'boom' } },
    'azoth_plant',
  )
  assert.equal(failed[0].kind, 'error')
  assert.equal(failed[0].category, 'evidence')
  const design = internals.evaluateExtension(
    { isError: false, value: { kind: 'check', ok: false, errors: 2 } },
    'azoth_pid',
  )
  assert.equal(design[0].signal, 'DESIGN_CHECK_ERRORS')
  assert.equal(design[0].category, 'evidence')
})

test('a plant extension result is noted and falsifies an any_warning assumption', async () => {
  const h = harness()
  const s = session()
  await plan(h.tools, s, {
    action: 'open',
    problem: 'reconcile a historian mass balance',
    criteria: ['accuracy'],
    candidates: [
      {
        id: 'C1',
        path: 'run the plant-data extension',
        cost: 'low',
        assumptions: [
          {
            id: 'A1',
            text: 'the plant-data result is a ported azoth calculation',
            category: 'evidence',
            falsifier: 'any_warning',
            calc: '*',
          },
        ],
      },
      {
        id: 'C2',
        path: 'do nothing',
        cost: 'none',
        assumptions: [
          {
            id: 'A2',
            text: 'no reconciliation is needed',
            category: 'requirement',
            falsifier: 'manual',
          },
        ],
      },
    ],
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the plant-data extension is the available route',
  })
  const exec = {
    name: 'azoth_plant',
    arguments: { action: 'run' },
    callId: `plant-${++callId}`,
    agent: { session: s },
  }
  const result = {
    isError: false,
    value: {
      kind: 'run',
      provenance: {
        kind: 'application-extension',
        port_status: 'not a NeqSim port; not a registered azoth calculation',
        registered_calculations: ['eos.water_phase'],
      },
    },
    content: [{ type: 'text', text: 'plant result' }],
  }
  const execute = h.handlers.get('tools/execute')[0]
  await execute(exec, async () => result)
  const post = h.handlers.get('tools/post-execute')[0]
  const decision = await post(exec, result, async () => ({
    kind: 'accept',
    content: result.content,
  }))
  const text = decision.content.map((block) => block.text).join('\n')
  assert.match(text, /application extension/)
  const trips = internals.holdingTrips(internals.planFor(s))
  assert.equal(trips.length, 1)
  assert.equal(trips[0].signal, 'APPLICATION_EXTENSION')
  assert.equal(trips[0].category, 'evidence')
})

test('an intake refusal is an evidence signal on either tool', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  const { decision } = await intake(h, s, 'refused')
  assert.match(decision.content.map((block) => block.text).join('\n'), /AZOTH PLAN TRIPPED/)
  const trips = internals.holdingTrips(internals.planFor(s))
  assert.equal(trips.length, 1)
  assert.equal(trips[0].category, 'evidence')
  assert.equal(trips[0].signal, 'intake_refused')
})

test('an explicit trip covers a non-numerical reason, and a note does not hold', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  const noted = await plan(h.tools, s, {
    action: 'trip',
    assumption: 'A1',
    category: 'applicability',
    severity: 'note',
    evidence: 'the pressure is above the correlation basis',
  })
  assert.match(noted.message, /noted/)
  assert.equal(internals.holdingTrips(internals.planFor(s)).length, 0)
  await plan(h.tools, s, {
    action: 'reopen',
    decision: 'D1',
    reason: 'recheck the note',
    evidence: 'the note alone does not falsify the assumption',
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the note was informational',
  })
  await plan(h.tools, s, {
    action: 'trip',
    assumption: 'A1',
    category: 'applicability',
    evidence: 'the model is outside its basis',
  })
  assert.equal(internals.holdingTrips(internals.planFor(s)).length, 1)
  assert.match(
    h.guards[0]({ name: 'azoth_calc', agent: { session: s } }).reason,
    /applicability/,
  )
})

test('a checkpoint holds calculations until review', async () => {
  const h = harness({ reviewAfterCalcs: 2 })
  const s = session()
  await openAndChoose(h, s)
  await calc(h, s)
  const second = await calc(h, s)
  assert.match(
    second.decision.content.map((block) => block.text).join('\n'),
    /AZOTH PLAN CHECKPOINT/,
  )
  const denial = h.guards[0]({ name: 'azoth_calc', agent: { session: s } })
  assert.match(denial.reason, /checkpoint/)
  assert.equal(denial.info.code, 'AZOTH_PLAN_CHECKPOINT')
  await assert.rejects(
    plan(h.tools, s, {
      action: 'review',
      decision: 'D1',
      verdict: 'confirm',
      evidence: 'the second flash agreed',
      ranking: ['C2', 'C1'],
    }),
    /ranking puts "C2" first/,
  )
  await plan(h.tools, s, {
    action: 'review',
    decision: 'D1',
    verdict: 'confirm',
    evidence: 'both flashes agree',
  })
  assert.equal(h.guards[0]({ name: 'azoth_calc', agent: { session: s } }), undefined)
})

test('review reconsider reopens the decision, and a root reopen stales a child', async () => {
  const h = harness({ reviewAfterCalcs: 1 })
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'add',
    parent: 'D1',
    question: 'which optional model',
    candidates: [
      {
        id: 'N1',
        path: 'no optional model',
        cost: 'low',
        assumptions: [
          {
            id: 'B1',
            text: 'the base model is enough',
            category: 'applicability',
            falsifier: 'manual',
          },
        ],
      },
      {
        id: 'N2',
        path: 'add a viscosity model',
        cost: 'high',
        assumptions: [
          {
            id: 'B2',
            text: 'the viscosity model converges',
            category: 'numerical',
            falsifier: 'hard_warning',
            calc: 'eos.viscosity',
          },
        ],
      },
    ],
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D2',
    candidate: 'N2',
    rationale: 'the viscosity matters here',
  })
  await plan(h.tools, s, {
    action: 'step',
    description: 'run the viscosity model',
    depends_on: ['D2', 'B2'],
  })
  const state = internals.planFor(s)
  assert.equal(state.decisions.length, 2)
  assert.equal(state.decisions[1].parent, 'D1')
  await plan(h.tools, s, {
    action: 'review',
    decision: 'D2',
    verdict: 'reconsider',
    evidence: 'a simpler check is enough',
    category: 'budget',
  })
  assert.match(
    h.guards[0]({ name: 'azoth_calc', agent: { session: s } }).reason,
    /budget/,
  )
  await plan(h.tools, s, {
    action: 'reopen',
    decision: 'D2',
    reason: 'drop the optional model',
    evidence: 'the budget is exhausted',
  })
  assert.equal(internals.decisionState(state, state.decisions[1]), 'open')
  assert.equal(internals.decisionState(state, state.decisions[0]), 'chosen')
  await plan(h.tools, s, {
    action: 'reopen',
    decision: 'D1',
    reason: 'the concept itself is wrong',
    evidence: 'the simpler concept is cheaper',
  })
  assert.equal(internals.decisionState(state, state.decisions[1]), 'stale')
  assert.equal(state.steps[0].stale, true)
})

test('a plan is required from the second calculation', async () => {
  const h = harness()
  const s = session()
  assert.equal(h.guards[0]({ name: 'azoth_calc', agent: { session: s } }), undefined)
  await calc(h, s)
  const denial = h.guards[0]({ name: 'azoth_calc', agent: { session: s } })
  assert.match(denial.reason, /without an active plan/)
  assert.equal(denial.info.code, 'AZOTH_PLAN_REQUIRED')
  await plan(h.tools, s, {
    action: 'open',
    problem: 'x',
    criteria: ['accuracy'],
    candidates: candidates(),
  })
  assert.equal(h.guards[0]({ name: 'azoth_calc', agent: { session: s } }), undefined)
})

test('sessions do not share a plan', async () => {
  const h = harness()
  const first = session('first')
  const second = session('second')
  await openAndChoose(h, first)
  assert.equal(internals.planFor(first).problem, 'choose a flash model')
  assert.equal(internals.planFor(second).decisions.length, 0)
  await calc(h, second)
  assert.match(
    h.guards[0]({ name: 'azoth_calc', agent: { session: second } }).reason,
    /without an active plan/,
  )
})

test('close refuses a held plan until forced, and a new plan can reuse ids', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await calc(h, s, {
    value: {
      id: 'eos.pt_flash',
      result: { warnings: [], provenance: { warning_codes: ['SOLVER_NOT_CONVERGED'] } },
    },
  })
  await assert.rejects(
    plan(h.tools, s, { action: 'close', reason: 'abandon' }),
    /resolve or reopen first/,
  )
  await plan(h.tools, s, { action: 'close', reason: 'abandon', force: true })
  await plan(h.tools, s, {
    action: 'open',
    problem: 'a different problem',
    criteria: ['accuracy'],
    candidates: candidates(),
  })
  const state = internals.planFor(s)
  assert.equal(state.problem, 'a different problem')
  assert.equal(state.decisions[0].candidates[0].id, 'C1')
})

test('a plan record restores the decision tree in a new session object', async () => {
  const h = harness()
  const original = session('original')
  await openAndChoose(h, original)
  const record = internals.snapshotLine(internals.planFor(original))
  const restored = session('restored', [
    { type: 'tool/result', data: { content: [{ type: 'text', text: `prefix\n${record}\n` }] } },
  ])
  const state = internals.planFor(restored)
  assert.equal(state.problem, 'choose a flash model')
  assert.equal(state.decisions[0].choice.candidate, 'C1')
  assert.equal(internals.decisionState(state, state.decisions[0]), 'chosen')
})

test('the command classifier separates sanctioned, read-only and external work', () => {
  const classify = internals.classifyCommand
  assert.equal(classify(''), 'readonly')
  assert.equal(classify('ls -la'), 'readonly')
  assert.equal(classify('cat out/report.csv | grep liquid'), 'readonly')
  assert.equal(classify('git status --short'), 'readonly')
  assert.equal(classify('mkdir -p out && cp a.csv out/'), 'neutral')
  assert.equal(classify('git commit -m "a note"'), 'neutral')
  assert.equal(classify('azoth catalogue --query darcy'), 'sanctioned-read')
  assert.equal(classify('python -m azoth.harness catalogue --query cricondenbar'), 'sanctioned-read')
  assert.equal(
    classify('python3 -m azoth.harness run eos.pt_flash --inputs-json "{}"'),
    'sanctioned-compute',
  )
  assert.equal(classify('python3 src/thermo.py'), 'external')
  assert.equal(classify('timeout 240 python3 src/pipeline.py'), 'external')
  assert.equal(classify('nohup python3 src/study.py > out/log.txt 2>&1 &'), 'external')
  assert.equal(classify('bash -c "ls"'), 'external')
  assert.equal(classify('python3 -c "import azoth"'), 'external')
  assert.equal(classify("python3 - <<'PY'\nprint(1)\nPY"), 'external')
  assert.equal(classify("cat > out/notes.txt <<'EOF'\nhello\nEOF"), 'readonly')
  assert.equal(classify('find . -name "*.py"'), 'readonly')
  assert.equal(classify('find . -name "*.py" -delete'), 'external')
  assert.equal(classify('echo $(python3 -c "print(1)")'), 'external')
  assert.equal(classify('mkdir out && python3 src/study.py'), 'external')
})

test('the prompt section carries the policy and the live hold', async () => {
  const h = harness()
  const s = session()
  assert.equal(h.sections.length, 1)
  assert.equal(h.sections[0].name, 'azoth:plan-guard')
  assert.equal(h.sections[0].order, 510)
  assert.match(h.sections[0].text({ agent: { session: s } }), /PLAN POLICY/)
  assert.match(h.sections[0].text({ agent: { session: s } }), /No plan is open/)
  await openAndChoose(h, s)
  assert.match(h.sections[0].text({ agent: { session: s } }), /chose C1/)
  await calc(h, s, {
    value: {
      id: 'eos.pt_flash',
      result: { warnings: [], provenance: { warning_codes: ['SOLVER_NOT_CONVERGED'] } },
    },
  })
  assert.match(h.sections[0].text({ agent: { session: s } }), /PLAN HELD/)
})

test('read-only and sanctioned commands pass, a bridge run needs a plan', async () => {
  const h = harness()
  const s = session()
  assert.equal((await runBash(h, s, 'ls -la')).gate.kind, 'allow')
  assert.equal(
    (await runBash(h, s, 'python -m azoth.harness catalogue --query cricondenbar')).gate.kind,
    'allow',
  )
  const refused = await runBash(
    h,
    s,
    'python -m azoth.harness run eos.pt_flash --inputs-json "{}"',
  )
  assert.equal(refused.gate.kind, 'deny')
  assert.equal(refused.gate.info.code, 'AZOTH_PLAN_REQUIRED')
  await openAndChoose(h, s)
  const run = await runBash(h, s, 'python -m azoth.harness run eos.pt_flash --inputs-json "{}"')
  assert.equal(run.gate.kind, 'allow')
})

test('an external computation without a plan is refused', async () => {
  const h = harness()
  const s = session()
  const run = await runBash(h, s, 'python3 src/thermo.py')
  assert.equal(run.gate.kind, 'deny')
  assert.equal(run.gate.info.code, 'AZOTH_EXTERNAL_PLAN_REQUIRED')
})

test('a permit asks the user, records approval and banners the run', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, { action: 'step', description: 'build a custom solver' })
  const denied = await runBash(h, s, 'python3 src/pipeline.py')
  assert.equal(denied.gate.kind, 'deny')
  assert.equal(denied.gate.info.code, 'AZOTH_EXTERNAL_PERMIT_REQUIRED')
  const requested = await plan(h.tools, s, {
    action: 'permit',
    command: 'python3 src/pipeline.py',
    scope: 'step',
    purpose: 'a finite-volume solver azoth does not provide',
    verification: 'compare v and h with eos.molar_enthalpy_entropy at 17 states',
  })
  assert.match(requested.message, /requested P1/)
  const asked = await runBash(h, s, 'python3 src/pipeline.py', { approve: false })
  assert.equal(asked.gate.kind, 'ask')
  assert.match(asked.gate.displayReason.en, /finite-volume solver/)
  const state = internals.planFor(s)
  assert.equal(internals.findPermit(state, 'P1').status, 'requested')
  const run = await runBash(h, s, 'python3 src/pipeline.py')
  assert.equal(run.gate.kind, 'ask')
  assert.equal(internals.findPermit(state, 'P1').status, 'approved')
  assert.equal(internals.findPermit(state, 'P1').approvedBy, 'user')
  assert.match(run.decision.content[0].text, /EXTERNAL/)
  assert.match(run.decision.content[0].text, /P1/)
  assert.match(run.decision.content[0].text, /verification/)
  assert.equal(state.externalLog.length, 1)
  const again = await runBash(h, s, 'python3 src/pipeline.py')
  assert.equal(again.gate.kind, 'allow')
  assert.equal(state.externalLog.length, 2)
})

test('a once permit covers one call', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'permit',
    command: 'python3 src/one.py',
    scope: 'once',
    purpose: 'one verification run',
    verification: 'compare with the azoth enthalpy at the same state',
  })
  const first = await runBash(h, s, 'python3 src/one.py')
  assert.equal(first.gate.kind, 'ask')
  const state = internals.planFor(s)
  assert.equal(internals.findPermit(state, 'P1').status, 'consumed')
  const second = await runBash(h, s, 'python3 src/one.py')
  assert.equal(second.gate.kind, 'deny')
  assert.equal(second.gate.info.code, 'AZOTH_EXTERNAL_PERMIT_REQUIRED')
})

test('the launcher mode decides whether a requested permit runs', async () => {
  const deny = harness({ externalCompute: 'deny' })
  const s = session()
  await openAndChoose(deny, s)
  await plan(deny.tools, s, {
    action: 'permit',
    command: 'python3 src/x.py',
    scope: 'session',
    purpose: 'a custom verification',
    verification: 'against the azoth result',
  })
  const refused = await runBash(deny, s, 'python3 src/x.py')
  assert.equal(refused.gate.kind, 'deny')
  assert.equal(refused.gate.info.code, 'AZOTH_EXTERNAL_APPROVAL_UNAVAILABLE')

  const allow = harness({ externalCompute: 'allow' })
  const other = session()
  await openAndChoose(allow, other)
  await plan(allow.tools, other, {
    action: 'permit',
    command: 'python3 src/x.py',
    scope: 'session',
    purpose: 'a custom verification',
    verification: 'against the azoth result',
  })
  const run = await runBash(allow, other, 'python3 src/x.py')
  assert.equal(run.gate.kind, 'allow')
  assert.equal(internals.findPermit(internals.planFor(other), 'P1').approvedBy, 'launcher')
  assert.match(run.decision.content[0].text, /approved by launcher/)
})

test('a failed external run is logged with its exit code', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'permit',
    command: 'python3 src/x.py',
    scope: 'session',
    purpose: 'a custom verification',
    verification: 'against the azoth result',
  })
  const run = await runBash(h, s, 'python3 src/x.py', {
    result: {
      isError: false,
      value: { kind: 'foreground', exitCode: 2, timedOut: false },
      content: [{ type: 'text', text: 'failed' }],
    },
  })
  const state = internals.planFor(s)
  assert.equal(state.externalLog[0].exitCode, 2)
  assert.equal(state.externalLog[0].failed, true)
  assert.match(run.decision.content[0].text, /FAILED/)
})

test('a tripped plan refuses external computation', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'trip',
    decision: 'D1',
    category: 'judgment',
    evidence: 'the model is outside its basis',
  })
  const run = await runBash(h, s, 'python3 src/x.py')
  assert.equal(run.gate.kind, 'deny')
  assert.equal(run.gate.info.code, 'AZOTH_PLAN_HELD')
})

test('a study needs a costed candidate with a fallback and a mapped question', async () => {
  const h = harness()
  const s = session()
  await assert.rejects(
    plan(h.tools, s, {
      action: 'open',
      problem: 'x',
      criteria: ['accuracy'],
      candidates: candidates(),
      questions: [{ text: 'where does liquid form', fidelity: 'steady', answer_by: 'C1' }],
    }),
    /estimate/,
  )
  const mismatch = session()
  await plan(h.tools, mismatch, {
    action: 'open',
    problem: 'when and where does liquid form',
    criteria: ['accuracy'],
    candidates: studyCandidates(),
    questions: [{ text: 'where and how much liquid', fidelity: 'steady', answer_by: 'C1' }],
  })
  await assert.rejects(
    plan(h.tools, mismatch, {
      action: 'choose',
      decision: 'D1',
      candidate: 'C2',
      rationale: 'the transient',
    }),
    /does not answer Q1/,
  )
  await plan(h.tools, mismatch, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the steady path',
  })
  const state = internals.planFor(mismatch)
  assert.equal(state.ceremony, 'study')
  assert.equal(state.questions[0].answer_by, 'C1')
  assert.deepEqual(state.decisions[0].candidates[0].answers, ['Q1'])
})

test('a solver step needs basis checks and a feasibility record', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  const feasibility = {
    dt_s: 45,
    cost_per_step_ms: 4.2,
    inversion_conditioning: 'the Jacobian determinant is 5e-10 at 180 bara',
    singular_closures: 'the flux gain tends to infinity as dP tends to zero',
    estimated_minutes: 30,
    fallback: 'the steady map',
    success_test: 'mass balance below 1e-5 on the settle stage',
  }
  await assert.rejects(
    plan(h.tools, s, { action: 'step', description: 'solve', kind: 'solver', question: 'Q1', feasibility }),
    /basis checks first/,
  )
  for (const check of ['flow', 'diameter', 'pressure_drop', 'composition', 'consistency']) {
    await plan(h.tools, s, {
      action: 'basis',
      check,
      verdict: 'pass',
      evidence: `${check} is consistent with the basis`,
    })
  }
  await assert.rejects(
    plan(h.tools, s, { action: 'step', description: 'solve', kind: 'solver', question: 'Q1' }),
    /needs feasibility/,
  )
  const step = await plan(h.tools, s, {
    action: 'step',
    description: 'solve',
    kind: 'solver',
    question: 'Q1',
    time_box_minutes: 40,
    feasibility,
  })
  assert.match(step.message, /solver/)
  const state = internals.planFor(s)
  assert.equal(state.steps[0].kind, 'solver')
  assert.equal(state.steps[0].feasibility.dt_s, 45)
})

test('a failed basis check trips the chosen path', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await plan(h.tools, s, {
    action: 'basis',
    check: 'consistency',
    verdict: 'fail',
    evidence: 'the flow does not satisfy the pressure drop over the stated diameter',
  })
  const state = internals.planFor(s)
  assert.equal(internals.holdingTrips(state).length, 1)
  assert.equal(state.trips[0].signal, 'basis')
})

test('a step over its time box holds until it is extended or abandoned', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'step',
    description: 'try the solver',
    kind: 'check',
    time_box_minutes: 1,
  })
  const state = internals.planFor(s)
  state.steps[0].startedAt = Date.now() - 120_000
  const cfg = internals.normalizeConfig({ reviewAfterCalcs: 0, reviewAfterMinutes: 0 })
  assert.equal(internals.holdReason(state, cfg).info.code, 'AZOTH_STEP_OVERRUN')
  await assert.rejects(
    plan(h.tools, s, {
      action: 'review',
      decision: 'D1',
      verdict: 'confirm',
      evidence: 'still working',
    }),
    /over its/,
  )
  await plan(h.tools, s, {
    action: 'review',
    decision: 'D1',
    verdict: 'confirm',
    evidence: 'extend the box',
    at_risk: ['the solver has not passed the conservation test'],
    remaining_minutes: 20,
    extend_minutes: 10,
  })
  assert.equal(internals.holdReason(state, cfg), undefined)
})

test('fallback_started clears an overrun', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'step',
    description: 'try the solver',
    kind: 'check',
    time_box_minutes: 1,
    fallback: 'the steady map',
  })
  const state = internals.planFor(s)
  state.steps[0].startedAt = Date.now() - 120_000
  const cfg = internals.normalizeConfig({ reviewAfterCalcs: 0, reviewAfterMinutes: 0 })
  await plan(h.tools, s, {
    action: 'review',
    decision: 'D1',
    verdict: 'confirm',
    evidence: 'the solver is not converging',
    fallback_started: true,
  })
  assert.equal(state.steps[0].fallback_started, true)
  assert.equal(internals.holdReason(state, cfg), undefined)
})

test('a minute-based checkpoint holds the next calculation', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  const state = internals.planFor(s)
  state.reviewWindowStartedAt = Date.now() - 120_000
  const cfg = internals.normalizeConfig({ reviewAfterCalcs: 0, reviewAfterMinutes: 1 })
  assert.equal(internals.holdReason(state, cfg).info.code, 'AZOTH_PLAN_CHECKPOINT')
  await plan(h.tools, s, {
    action: 'review',
    decision: 'D1',
    verdict: 'confirm',
    evidence: 'still on the path',
    at_risk: ['the heavy-end assay is missing'],
    remaining_minutes: 30,
  })
  assert.equal(internals.holdReason(state, cfg), undefined)
})

test('three failures with one signature trip the path', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, { action: 'step', description: 'solve', kind: 'check' })
  for (const symptom of ['cell 0 emptied', 'cell 7 emptied', 'cell 24 emptied']) {
    await plan(h.tools, s, {
      action: 'fail',
      symptom,
      evidence: 'the run stopped',
      diagnosis: 'a cell lost its mass',
    })
  }
  const state = internals.planFor(s)
  assert.equal(state.failures.length, 3)
  assert.equal(state.trips.filter((trip) => trip.signal === 'failure_streak').length, 1)
  assert.equal(internals.holdingTrips(state).length, 1)
  assert.match(internals.renderState(state), /3x/)
})

test('two failures of each of two signatures do not trip', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, { action: 'step', description: 'solve', kind: 'check' })
  for (const symptom of ['cell 0 emptied', 'cell 7 emptied', 'pressure hit the clamp', 'pressure hit the clamp']) {
    await plan(h.tools, s, { action: 'fail', symptom, evidence: 'the run stopped' })
  }
  const state = internals.planFor(s)
  assert.equal(state.failures.length, 4)
  assert.equal(state.trips.filter((trip) => trip.signal === 'failure_streak').length, 0)
})

test('a repeated failure after reopening holds again', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, { action: 'step', description: 'solve', kind: 'check' })
  for (const symptom of ['cell 0 emptied', 'cell 7 emptied', 'cell 24 emptied']) {
    await plan(h.tools, s, { action: 'fail', symptom, evidence: 'the run stopped' })
  }
  await plan(h.tools, s, {
    action: 'reopen',
    decision: 'D1',
    reason: 'three failures say the formulation is wrong',
    evidence: 'the cells empty at every stage',
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the same path with a corrected source term',
  })
  await plan(h.tools, s, {
    action: 'fail',
    symptom: 'cell 31 emptied',
    evidence: 'the correction did not hold',
  })
  const state = internals.planFor(s)
  assert.equal(internals.holdingTrips(state).length, 1)
})

test('an external command failure enters the ledger and a streak trips', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, { action: 'step', description: 'run the solver' })
  await plan(h.tools, s, {
    action: 'permit',
    command: 'python3 src/pipeline.py',
    scope: 'session',
    purpose: 'the custom solver',
    verification: 'mass balance against the steady map',
  })
  const failing = (line) => ({
    isError: false,
    value: {
      kind: 'foreground',
      exitCode: 1,
      timedOut: false,
      stderr: { text: `RuntimeError: ${line}` },
      stdout: { text: '' },
    },
    content: [{ type: 'text', text: 'failed' }],
  })
  await runBash(h, s, 'python3 src/pipeline.py', { result: failing('cell 0 emptied') })
  await runBash(h, s, 'python3 src/pipeline.py', { result: failing('cell 7 emptied') })
  await runBash(h, s, 'python3 src/pipeline.py', { result: failing('cell 24 emptied') })
  const state = internals.planFor(s)
  assert.equal(state.failures.length, 3)
  assert.equal(state.trips.filter((trip) => trip.signal === 'failure_streak').length, 1)
  assert.equal(internals.holdingTrips(state).length, 1)
})

test('a promoted bash result records a job', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, { action: 'step', description: 'run the case matrix' })
  await plan(h.tools, s, {
    action: 'permit',
    command: 'python3 src/study.py',
    scope: 'session',
    purpose: 'the case matrix',
    verification: 'the conservation table',
  })
  const run = await runBash(h, s, 'python3 src/study.py', {
    result: {
      isError: false,
      value: { kind: 'promoted', jobId: 'job-1', timeoutMs: 120000 },
      content: [{ type: 'text', text: 'moved to background' }],
    },
  })
  const state = internals.planFor(s)
  assert.equal(state.jobs.length, 1)
  assert.equal(state.jobs[0].job_id, 'job-1')
  assert.match(run.decision.content[0].text, /background/)
  assert.match(internals.renderState(state), /1 running/)
})

test('a supplied target needs two models and both verdicts', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'target',
    value: 103,
    unit: 'bara',
    band: { plus_minus: 2 },
    source: 'the 102 barg reference',
  })
  await assert.rejects(
    plan(h.tools, s, { action: 'close', reason: 'done' }),
    /needs two models/,
  )
  await plan(h.tools, s, {
    action: 'compare',
    target: 'T1',
    model: 'PR',
    value: 102.07,
    unit: 'bara',
    verdict: 'agree',
  })
  await assert.rejects(
    plan(h.tools, s, {
      action: 'review',
      decision: 'D1',
      verdict: 'confirm',
      evidence: 'one model',
    }),
    /needs two models/,
  )
  await assert.rejects(
    plan(h.tools, s, {
      action: 'compare',
      target: 'T1',
      model: 'SRK',
      value: 105.4,
      unit: 'bara',
      verdict: 'agree',
    }),
    /outside the band/,
  )
  await plan(h.tools, s, {
    action: 'compare',
    target: 'T1',
    model: 'SRK',
    value: 105.4,
    unit: 'bara',
    verdict: 'disagree',
  })
  await plan(h.tools, s, {
    action: 'review',
    decision: 'D1',
    verdict: 'confirm',
    evidence: 'PR agrees and SRK does not',
  })
  const state = internals.planFor(s)
  assert.equal(state.reviews[0].targets[0].agree, 1)
  assert.equal(state.reviews[0].targets[0].disagree, 1)
  assert.ok(Math.abs(state.reviews[0].targets[0].spread - 3.33) < 0.01)
  await plan(h.tools, s, { action: 'close', reason: 'the spread is reported' })
})

test('two agreeing models do not satisfy a target', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'target',
    value: 103,
    unit: 'bara',
    band: { plus_minus: 2 },
    source: 'the 102 barg reference',
  })
  await plan(h.tools, s, { action: 'compare', target: 'T1', model: 'PR', value: 102.07, verdict: 'agree' })
  await plan(h.tools, s, { action: 'compare', target: 'T1', model: 'SRK', value: 101.9, verdict: 'agree' })
  await assert.rejects(
    plan(h.tools, s, {
      action: 'review',
      decision: 'D1',
      verdict: 'confirm',
      evidence: 'both agree',
    }),
    /disagreeing/,
  )
})

test('a finished step revokes its permits', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, { action: 'step', description: 'try the solver' })
  await plan(h.tools, s, {
    action: 'permit',
    command: 'python3 src/x.py',
    scope: 'step',
    purpose: 'the custom solver',
    verification: 'against the steady map',
  })
  await runBash(h, s, 'python3 src/x.py')
  const state = internals.planFor(s)
  assert.equal(state.permits[0].status, 'approved')
  await plan(h.tools, s, { action: 'step', step: 'S1', status: 'done' })
  assert.equal(state.permits[0].status, 'revoked')
  const again = await runBash(h, s, 'python3 src/x.py')
  assert.equal(again.gate.kind, 'deny')
  assert.equal(again.gate.info.code, 'AZOTH_EXTERNAL_PERMIT_REQUIRED')
})

test('an estimate over the time box is refused unless accepted', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await assert.rejects(
    plan(h.tools, s, {
      action: 'step',
      description: 'try the solver',
      kind: 'check',
      time_box_minutes: 10,
      estimated_minutes: 30,
    }),
    /exceeds/,
  )
  await plan(h.tools, s, {
    action: 'step',
    description: 'try the solver',
    kind: 'check',
    time_box_minutes: 10,
    estimated_minutes: 30,
    accept_overrun: true,
  })
  const state = internals.planFor(s)
  assert.match(state.steps[0].budget_note, /accepted overrun/)
})

test('a dispensation case recommends the minimum level and holds calculations', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await assert.rejects(
    plan(h.tools, s, dispensationCase({ recommended: 'O2' })),
    /minimum level/,
  )
  const { result } = await runPlanTool(h, s, dispensationCase())
  assert.match(result.message, /DISPENSATION X1/)
  const state = internals.planFor(s)
  assert.equal(state.dispensations[0].status, 'proposed')
  const gate = h.guards[0]({
    name: 'azoth_calc',
    arguments: { id: 'eos.pt_flash' },
    agent: { session: s },
  })
  assert.equal(gate.info.code, 'AZOTH_DISPENSATION_PROPOSED')
})

test('a host card grants and a rejected card declines', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await plan(h.tools, s, dispensationCase())
  const grant = { action: 'dispense', dispensation: { stage: 'grant', id: 'X1' } }
  const approved = await runPlanTool(h, s, grant)
  assert.equal(approved.gate.kind, 'ask')
  assert.match(approved.result.message, /granted X1/)
  const state = internals.planFor(s)
  assert.equal(state.dispensations[0].granted_by, 'user-card')

  await plan(
    h.tools,
    s,
    dispensationCase({ gap: 'a second gap', blocks: ['Q1'] }),
  )
  const rejected = await runPlanTool(
    h,
    s,
    { action: 'dispense', dispensation: { stage: 'grant', id: 'X2' } },
    { approve: false },
  )
  assert.equal(rejected.gate.kind, 'ask')
  assert.equal(state.dispensations[1].status, 'declined')
  assert.equal(state.dispensations[1].denied_by, 'user-card')
})

test('a typed grant needs a user message naming the dispensation', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await plan(h.tools, s, dispensationCase())
  const grant = { action: 'dispense', dispensation: { stage: 'grant', id: 'X1' } }
  await assert.rejects(plan(h.tools, s, grant), /no user message/)
  const typed = session(s.id, [userEvent('grant X1')])
  const result = await plan(h.tools, typed, grant)
  assert.match(result.message, /granted X1/)
  assert.equal(internals.planFor(s).dispensations[0].granted_by, 'user-chat')
})

test('a granted omit drops a primary question for choose', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  const args = dispensationCase({
    options: [
      {
        id: 'O1',
        level: 'route',
        path: 'direct flashes',
        evidence: {
          calc_ids: ['eos.pt_flash'],
          difference: 'a direct route instead of the tracer',
        },
        assumption: 'the direct route',
        impact: 'the boundary',
        falsifier: 'manual',
        scrutiny: 'at close-out',
        scope: ['*'],
      },
      {
        id: 'O2',
        level: 'omit',
        path: 'omit Q1',
        evidence: { questions: ['Q1'], impact: 'Q1 is unanswered' },
        assumption: 'Q1 is omitted',
        impact: 'Q1 is unanswered',
        falsifier: 'manual',
        scrutiny: 'at close-out',
        scope: ['*'],
      },
    ],
    recommended: 'O2',
  })
  await plan(h.tools, s, args)
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  await plan(h.tools, s, {
    action: 'reopen',
    decision: 'D1',
    reason: 'Q1 is dropped',
    evidence: 'X1',
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C2',
    rationale: 'Q1 is dropped by the grant',
  })
  assert.equal(internals.planFor(s).decisions[0].choice.candidate, 'C2')
})

test('a candidate cannot be chosen on an ungranted dispensation', async () => {
  const h = harness()
  const s = session()
  await openStudyNaming(h, s)
  await assert.rejects(
    plan(h.tools, s, {
      action: 'choose',
      decision: 'D1',
      candidate: 'C1',
      rationale: 'the labelled path',
    }),
    /unknown dispensation/,
  )
})

test('a granted dispensation holds calculations outside its scope', async () => {
  const h = harness()
  const s = session()
  await openStudyNaming(h, s)
  const scoped = dispensationCase()
  scoped.dispensation.options[0].scope = ['S1']
  await plan(h.tools, s, scoped)
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the granted path',
  })
  const gate = h.guards[0]({
    name: 'azoth_calc',
    arguments: { id: 'eos.pt_flash' },
    agent: { session: s },
  })
  assert.equal(gate.info.code, 'AZOTH_DISPENSATION_SCOPE')
})

test('a calculation under a grant is marked and logged', async () => {
  const h = harness()
  const s = session()
  await openStudyNaming(h, s)
  await plan(h.tools, s, dispensationCase())
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the granted path',
  })
  const { decision } = await calc(h, s, { id: 'eos.pt_flash' })
  const banner =
    decision.additionalContexts?.[0]?.content?.[0]?.text ??
    decision.content?.[0]?.text ??
    ''
  assert.match(banner, /AZOTH DISPENSATION/)
  const state = internals.planFor(s)
  assert.deepEqual(state.calcLog.at(-1).dispensations, ['X1'])
})

test('a grant whose falsifier fires trips and holds', async () => {
  const h = harness()
  const s = session()
  await openStudyNaming(h, s)
  await plan(h.tools, s, dispensationCase())
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  await plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the granted path',
  })
  await calc(h, s, {
    id: 'eos.pt_flash',
    value: {
      id: 'eos.pt_flash',
      result: { provenance: { warning_codes: ['SOLVER_NOT_CONVERGED'] }, warnings: [] },
    },
  })
  const state = internals.planFor(s)
  assert.ok(state.trips.some((trip) => trip.dispensation === 'X1'))
  const gate = h.guards[0]({
    name: 'azoth_calc',
    arguments: { id: 'eos.pt_flash' },
    agent: { session: s },
  })
  assert.match(gate.reason, /dispensation "X1"/)
})

test('a grant is not evidence for an automatic trip', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await calc(h, s, {
    id: 'eos.pt_flash',
    value: {
      id: 'eos.pt_flash',
      result: { provenance: { warning_codes: ['SOLVER_NOT_CONVERGED'] }, warnings: [] },
    },
  })
  await plan(h.tools, s, dispensationCase())
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  await assert.rejects(
    plan(h.tools, s, {
      action: 'resolve',
      assumption: 'A1',
      evidence: 'X1 says the assumption is fine',
    }),
    /not a clean calculation/,
  )
})

test('close refuses a silent grant and emits a TOML register', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await plan(
    h.tools,
    s,
    dispensationCase({ gap: 'a "quoted" gap\nsecond line' }),
  )
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  await assert.rejects(
    plan(h.tools, s, { action: 'close', reason: 'done' }),
    /need a decision or disposition/,
  )
  await plan(h.tools, s, {
    action: 'dispense',
    dispensation: {
      stage: 'close',
      id: 'X1',
      disposition: 'carried',
      report: 'report/screening_report.md §7',
    },
  })
  const { message } = await plan(h.tools, s, { action: 'close', reason: 'done' })
  assert.match(message, /\[\[dispensation\]\]/)
  assert.match(message, /id = "X1"/)
  assert.match(message, /disposition = "carried"/)
  assert.match(message, /\\"/)
  assert.match(message, /\\n/)
  const state = internals.planFor(s)
  assert.equal(state.dispensations.length, 1)
  await plan(h.tools, s, {
    action: 'open',
    problem: 'a new plan',
    criteria: ['a new criterion'],
    candidates: studyCandidates(),
  })
  assert.equal(state.dispensations.length, 0)
})

test('a headless session records a policy decline and closes', async () => {
  const h = harness({ dispensation: 'deny' })
  const s = session()
  await openStudy(h, s)
  await plan(h.tools, s, dispensationCase())
  const state = internals.planFor(s)
  assert.equal(state.dispensations[0].status, 'declined')
  assert.equal(state.dispensations[0].denied_by, 'policy')
  const gate = h.guards[0]({
    name: 'azoth_calc',
    arguments: { id: 'eos.pt_flash' },
    agent: { session: s },
  })
  assert.equal(gate, undefined)
  await plan(h.tools, s, { action: 'close', reason: 'done' })
})

test('a simple plan tests the blocked step, not a question', async () => {
  const h = harness()
  const s = session()
  await openAndChoose(h, s)
  await plan(h.tools, s, {
    action: 'step',
    description: 'try the direct route',
    kind: 'check',
    depends_on: ['D1'],
  })
  const simple = (scope) => ({
    action: 'dispense',
    dispensation: {
      stage: 'propose',
      decision: 'D1',
      category: 'requirement',
      gap: 'no closure for the requested quantity',
      evidence: 'the direct call raises AttributeError',
      blocks: ['S1'],
      options: [
        {
          id: 'O1',
          level: 'input',
          path: 'coefficients from a published table',
          evidence: { source_kind: 'published', source: 'a published table' },
          assumption: 'coefficients from a published table',
          impact: 'the requested quantity',
          falsifier: 'manual',
          scrutiny: 'at close-out',
          scope,
        },
        {
          id: 'O2',
          level: 'route',
          path: 'a direct route',
          evidence: { calc_ids: ['eos.pt_flash'], difference: 'a direct route' },
          assumption: 'the direct route',
          impact: 'the requested quantity',
          falsifier: 'manual',
          scrutiny: 'at close-out',
          scope: ['S1'],
        },
      ],
      recommended: 'O1',
    },
  })
  await assert.rejects(plan(h.tools, s, simple(['S2'])), /does not cover a blocked step/)
  const { result } = await runPlanTool(h, s, simple(['S1']))
  assert.match(result.message, /DISPENSATION X1/)
})

test('a forced close records the grant as forced', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await plan(h.tools, s, dispensationCase())
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  const { message } = await plan(h.tools, s, {
    action: 'close',
    reason: 'abandon the plan',
    force: true,
  })
  assert.match(message, /disposition = "forced"/)
})

test('a granted dispensation survives the plan record', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await plan(h.tools, s, dispensationCase())
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  const line = internals.snapshotLine(internals.planFor(s))
  const restored = internals.planFor(session('restored-session', [line]))
  assert.equal(restored.dispensations[0].status, 'granted')
  assert.equal(restored.dispensations[0].granted_by, 'user-card')
})

test('a grant blocks a write to a protected path but not a study file', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await plan(h.tools, s, dispensationCase())
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  const pre = h.handlers.get('tools/pre-execute')[0]
  const write = (path) => ({
    name: 'write',
    arguments: { file_path: path },
    callId: `write-${++callId}`,
    agent: { session: s },
  })
  const denied = await pre(write('crates/azoth-eos/src/pt_flash.rs'), async () => ({
    kind: 'allow',
  }))
  assert.equal(denied.kind, 'deny')
  assert.equal(denied.info.code, 'AZOTH_DISPENSATION_WRITE')
  const allowed = await pre(write('study/dispensations.toml'), async () => ({
    kind: 'allow',
  }))
  assert.equal(allowed.kind, 'allow')
})

test('a numerical block refuses an input rescue', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await assert.rejects(
    plan(
      h.tools,
      s,
      dispensationFor(
        'numerical',
        [
          dispensationOption('O1', 'input', { answers: ['Q1'] }),
          dispensationOption('O2', 'route', { answers: ['Q1'] }),
        ],
        'O2',
      ),
    ),
    /does not admit/,
  )
  const { result } = await runPlanTool(
    h,
    s,
    dispensationFor(
      'numerical',
      [
        dispensationOption('O1', 'route', { answers: ['Q1'] }),
        dispensationOption('O2', 'omit'),
      ],
      'O1',
    ),
  )
  assert.match(result.message, /\[numerical\]/)
  assert.match(result.message, /Allowed: route, reduce, omit/)
})

test('a hydraulics capability gap takes a published input', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  const { result } = await runPlanTool(
    h,
    s,
    dispensationFor(
      'evidence',
      [
        dispensationOption('O1', 'input', {
          answers: ['Q1'],
          evidence: {
            source_kind: 'published',
            source: 'Crane TP-410 fitting losses',
          },
        }),
        dispensationOption('O2', 'omit'),
      ],
      'O1',
    ),
  )
  assert.match(result.message, /DISPENSATION X1/)
  assert.match(result.message, /\[evidence\]/)
})

test('an applicability route names its branch or gives a bound', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await assert.rejects(
    plan(
      h.tools,
      s,
      dispensationFor(
        'applicability',
        [
          dispensationOption('O1', 'route', { answers: ['Q1'] }),
          dispensationOption('O2', 'omit'),
        ],
        'O1',
      ),
    ),
    /evidence.branch or evidence.bound/,
  )
  const branch = await runPlanTool(
    h,
    s,
    dispensationFor(
      'applicability',
      [
        dispensationOption('O1', 'route', {
          answers: ['Q1'],
          evidence: { branch: 'turbulent, Gnielinski' },
        }),
        dispensationOption('O2', 'omit'),
      ],
      'O1',
    ),
  )
  assert.match(branch.result.message, /Branch: turbulent, Gnielinski/)
  const boundCase = dispensationFor(
    'applicability',
    [
      dispensationOption('O1', 'route', {
        answers: ['Q1'],
        evidence: { bound: 'a lower bound on the duty' },
      }),
      dispensationOption('O2', 'omit'),
    ],
    'O1',
  )
  boundCase.dispensation.gap = 'a second blocked calculation'
  const bound = await runPlanTool(h, s, boundCase)
  assert.match(bound.result.message, /DISPENSATION X2/)
})

test('a validity block refuses an input and admits a reduce', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await assert.rejects(
    plan(
      h.tools,
      s,
      dispensationFor(
        'validity',
        [
          dispensationOption('O1', 'input', { answers: ['Q1'] }),
          dispensationOption('O2', 'reduce'),
        ],
        'O2',
      ),
    ),
    /does not admit/,
  )
  const { result } = await runPlanTool(
    h,
    s,
    dispensationFor(
      'validity',
      [dispensationOption('O1', 'reduce'), dispensationOption('O2', 'omit')],
      'O1',
    ),
  )
  assert.match(result.message, /\[validity\]/)
  assert.match(result.message, /Allowed: route, reduce, omit/)
})

test('a budget block refuses an input and admits a reduce', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await assert.rejects(
    plan(
      h.tools,
      s,
      dispensationFor(
        'budget',
        [
          dispensationOption('O1', 'input', { answers: ['Q1'] }),
          dispensationOption('O2', 'reduce'),
        ],
        'O2',
      ),
    ),
    /does not admit/,
  )
  const { result } = await runPlanTool(
    h,
    s,
    dispensationFor(
      'budget',
      [dispensationOption('O1', 'reduce'), dispensationOption('O2', 'omit')],
      'O1',
    ),
  )
  assert.match(result.message, /\[budget\]/)
})

test('an evidence judgment needs a band and a sensitivity', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await assert.rejects(
    plan(
      h.tools,
      s,
      dispensationFor(
        'evidence',
        [
          dispensationOption('O1', 'input', {
            answers: ['Q1'],
            evidence: { source_kind: 'judgment', source: 'an engineering estimate' },
          }),
          dispensationOption('O2', 'omit'),
        ],
        'O1',
      ),
    ),
    /positive band/,
  )
  const { result } = await runPlanTool(
    h,
    s,
    dispensationFor(
      'evidence',
      [
        dispensationOption('O1', 'input', {
          answers: ['Q1'],
          evidence: {
            source_kind: 'judgment',
            source: 'an engineering estimate',
            band: 10,
            sensitivity: 'S1',
          },
        }),
        dispensationOption('O2', 'omit'),
      ],
      'O1',
    ),
  )
  assert.match(result.message, /Band: 10%/)
})

test('the dispensation matrix covers every category and level', () => {
  const matrix = internals.DISPENSATION_MATRIX
  assert.deepEqual(Object.keys(matrix).sort(), [...internals.CATEGORIES].sort())
  for (const [category, levels] of Object.entries(matrix)) {
    assert.ok(levels.length >= 2, `${category} needs at least two levels`)
    for (const level of levels) {
      assert.ok(
        internals.DISPENSATION_LEVELS.includes(level),
        `${category} names unknown level ${level}`,
      )
    }
  }
})

test('the case class survives the register and a snapshot', async () => {
  const h = harness()
  const s = session()
  await openStudy(h, s)
  await plan(h.tools, s, dispensationCase())
  await runPlanTool(h, s, {
    action: 'dispense',
    dispensation: { stage: 'grant', id: 'X1' },
  })
  await plan(h.tools, s, {
    action: 'dispense',
    dispensation: {
      stage: 'close',
      id: 'X1',
      disposition: 'carried',
      report: 'report/x.md',
    },
  })
  const { message } = await plan(h.tools, s, { action: 'close', reason: 'done' })
  assert.match(message, /category = "requirement"/)
  const line = internals.snapshotLine(internals.planFor(s))
  const restored = internals.planFor(session('case-class-session', [line]))
  assert.equal(restored.dispensations[0].case_category, 'requirement')
})

// --- scope risk and the planner assistant ---------------------------------------------

const RISK_LOW = {
  closed_balances: 1,
  cross_domain_coupling: 1,
  unverified_models: 1,
  contractual_traceability: 1,
  basis_feasibility: 1,
}
const RISK_MEDIUM = { ...RISK_LOW, basis_feasibility: 3 }
const RISK_HIGH = { ...RISK_LOW, basis_feasibility: 5 }

function riskConfig(overrides = {}) {
  return {
    risk: {
      enabled: true,
      factors: [
        'closed_balances',
        'cross_domain_coupling',
        'unverified_models',
        'contractual_traceability',
        'basis_feasibility',
      ],
      assistant: 'azoth-planner-assistant',
      lowMax: 2,
      mediumMax: 3,
      omittedBand: 'high',
      preDelegationBands: ['low', 'medium', 'high'],
      coValidationBands: ['high'],
      preReportBands: ['medium', 'high'],
      closureBands: ['high'],
      plannerLeads: ['azoth-lead-core'],
      ...overrides,
    },
  }
}

async function openRisk(h, s, scores, list = candidates()) {
  await plan(h.tools, s, {
    action: 'open',
    problem: 'a coupled basis check',
    criteria: ['closure'],
    candidates: list,
    risk: scores,
  })
  return plan(h.tools, s, {
    action: 'choose',
    decision: 'D1',
    candidate: 'C1',
    rationale: 'the cheapest closed path',
  })
}

function basisPass(h, s) {
  return plan(h.tools, s, {
    action: 'basis',
    check: 'consistency',
    verdict: 'pass',
    evidence: 'demand equals budget at the converged rate',
  })
}

function signoff(h, s, stage, verdict, spawn, findings = []) {
  return plan(h.tools, s, {
    action: 'signoff',
    signoff: {
      stage,
      verdict,
      by: 'azoth-planner-assistant',
      spawn,
      findings,
    },
  })
}

async function preExec(h, exec) {
  const handler = h.handlers.get('tools/pre-execute')[0]
  let passed = false
  const decision = await handler(exec, () => {
    passed = true
  })
  return { decision, passed }
}

function subagent(s, preset, name = 'lead') {
  return {
    name: 'subagent',
    arguments: { agent_preset: preset, name },
    agent: { session: s },
  }
}

function teamTask(s) {
  return {
    name: 'team_task_create',
    arguments: { subject: 'a question' },
    agent: { session: s },
  }
}

function writeReport(s, path) {
  return { name: 'write', arguments: { file_path: path }, agent: { session: s } }
}

function headlineManualCandidates() {
  const list = candidates()
  list[1].assumptions[0].headline = true
  list[1].assumptions[0].falsifier = 'manual'
  return list
}

test('the risk band is the highest factor and never an average', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, { ...RISK_LOW, basis_feasibility: 5 })
  assert.equal(internals.planFor(s).risk.band, 'high')
})

test('a missing or out-of-range risk factor is refused', async () => {
  const h = harness(riskConfig())
  const s = session()
  await assert.rejects(
    openRisk(h, s, { ...RISK_LOW, basis_feasibility: 6 }),
    /must be an integer 1-5/,
  )
  const missing = { ...RISK_LOW }
  delete missing.closed_balances
  await assert.rejects(openRisk(h, s, missing), /must be an integer 1-5/)
})

test('an omitted risk is fail-safe high and holds a lead spawn', async () => {
  const h = harness(riskConfig())
  const s = session()
  await plan(h.tools, s, {
    action: 'open',
    problem: 'a coupled basis check',
    criteria: ['closure'],
    candidates: candidates(),
  })
  const denied = await preExec(h, subagent(s, 'azoth-lead-core'))
  assert.equal(denied.passed, false)
  assert.equal(denied.decision.info.code, 'AZOTH_RISK_REQUIRED')
})

test('the assistant may spawn before its sign-off but a lead may not', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_HIGH)
  const assistant = await preExec(
    h,
    subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'),
  )
  assert.equal(assistant.passed, true)
  const lead = await preExec(h, subagent(s, 'azoth-lead-core'))
  assert.equal(lead.passed, false)
  assert.equal(lead.decision.info.code, 'AZOTH_RISK_CLOSURE_REQUIRED')
})

test('a high-risk plan needs the closure basis before delegation', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_HIGH)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  const closure = await preExec(h, subagent(s, 'azoth-lead-core'))
  assert.equal(closure.passed, false)
  assert.equal(closure.decision.info.code, 'AZOTH_RISK_CLOSURE_REQUIRED')
  await basisPass(h, s)
  const released = await preExec(h, subagent(s, 'azoth-lead-core'))
  assert.equal(released.passed, true)
})

test('a pass refuses a blocking finding and a hold requires one', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_HIGH)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  const blocking = [
    {
      id: 'A-01',
      location: 'basis',
      problem: 'the basis does not close',
      correction: 'solve the gas rate',
      severity: 'blocking',
    },
  ]
  await assert.rejects(
    signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation', blocking),
    /pass cannot carry a blocking finding/,
  )
  await assert.rejects(
    signoff(h, s, 'pre-delegation', 'hold', 'risk-pre-delegation', []),
    /hold needs at least one blocking finding/,
  )
  await signoff(h, s, 'pre-delegation', 'hold', 'risk-pre-delegation', blocking)
})

test('a manual falsifier on a headline assumption is refused at high risk', async () => {
  const h = harness(riskConfig())
  const s = session()
  await assert.rejects(
    openRisk(h, s, RISK_HIGH, headlineManualCandidates()),
    /manual falsifier/,
  )
  const low = session()
  await openRisk(h, low, RISK_LOW, headlineManualCandidates())
  assert.equal(internals.planFor(low).risk.band, 'low')
})

test('low risk delegates after one pass and closes without a pre-report pass', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_LOW)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  const lead = await preExec(h, subagent(s, 'azoth-lead-core'))
  assert.equal(lead.passed, true)
  await plan(h.tools, s, { action: 'close', reason: 'done' })
})

test('medium risk holds close and a final report write without a pre-report pass', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_MEDIUM)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  await assert.rejects(
    plan(h.tools, s, { action: 'close', reason: 'done' }),
    /pre-report sign-off/,
  )
  const final = await preExec(h, writeReport(s, 'report/study.md'))
  assert.equal(final.passed, false)
  const draft = await preExec(h, writeReport(s, 'report/study.draft.md'))
  assert.equal(draft.passed, true)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-report'))
  await signoff(h, s, 'pre-report', 'pass', 'risk-pre-report')
  await plan(h.tools, s, { action: 'close', reason: 'done' })
})

test('high risk needs both stages and the closure', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_HIGH)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await basisPass(h, s)
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  await assert.rejects(
    plan(h.tools, s, { action: 'close', reason: 'done' }),
    /pre-report sign-off/,
  )
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-report'))
  await signoff(h, s, 'pre-report', 'pass', 'risk-pre-report')
  await plan(h.tools, s, { action: 'close', reason: 'done' })
})

test('a risk revision invalidates an earlier pass', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_MEDIUM)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  await plan(h.tools, s, { action: 'risk', risk: RISK_HIGH })
  const lead = await preExec(h, subagent(s, 'azoth-lead-core'))
  assert.equal(lead.passed, false)
})

test('the risk and sign-offs survive a snapshot', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_MEDIUM)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  const restored = internals.normalizeState(
    JSON.parse(JSON.stringify(internals.serialize(internals.planFor(s)))),
  )
  assert.equal(restored.risk.band, 'medium')
  assert.equal(restored.signoffs.length, 1)
  assert.equal(restored.leadDelegations, 0)
})

test('team_task_create is held after the score until the pass', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_LOW)
  const held = await preExec(h, teamTask(s))
  assert.equal(held.passed, false)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  const released = await preExec(h, teamTask(s))
  assert.equal(released.passed, true)
})

test('a force close records the report sign-off bypass', async () => {
  const h = harness(riskConfig())
  const s = session()
  await openRisk(h, s, RISK_HIGH)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await basisPass(h, s)
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  const result = await plan(h.tools, s, {
    action: 'close',
    reason: 'abandon',
    force: true,
  })
  assert.match(result.message, /Assurance:/)
  assert.equal(internals.planFor(s).reportSignoffBypassed, true)
})

test('a lead can still spawn a specialist with no risk record', async () => {
  const h = harness(riskConfig())
  const s = session()
  const result = await preExec(h, subagent(s, 'azoth-specialist-example', 'spec'))
  assert.equal(result.passed, true)
})

// ---------------------------------------------------------------------------------------
// delegation contracts

function contractFixture(overrides = {}) {
  return {
    subject: 'a question',
    lead: 'azoth-lead-core',
    question: 'what does the calculation answer',
    inputs: [
      { name: 'feed', value: '0.3', unit: 'dimensionless', source: 'the frozen basis' },
    ],
    artefacts: [{ kind: 'calculation-sheet', path: 'calculations/C1.md' }],
    acceptance: ['the sheet re-executes to the recorded output'],
    checker: 'azoth-calculation-checker',
    blocked_by: [],
    stop_when: ['the calculation refuses the input'],
    budget: { minutes: 30, calcs: 2, external_commands: 0 },
    ...overrides,
  }
}

async function contractPlan(h, s, overrides = {}) {
  await openAndChoose(h, s)
  return plan(h.tools, s, { action: 'contract', contract: contractFixture(overrides) })
}

function deliverable(s, overrides = {}) {
  return {
    action: 'deliverable',
    contract_id: 'C1',
    deliverable_status: 'delivered',
    artefacts: [
      {
        kind: 'calculation-sheet',
        path: 'calculations/C1.md',
        checked_by: 'azoth-calculation-checker',
        verdict: 'pass',
        evidence: 'calculations/C1.check.json',
      },
    ],
    ...overrides,
  }
}

test('a contract needs artefacts, acceptance and an independent checker', async () => {
  const h = harness({ contracts: true })
  const s = session()
  await openAndChoose(h, s)
  await assert.rejects(
    plan(h.tools, s, { action: 'contract', contract: contractFixture({ artefacts: [] }) }),
    /AZOTH_CONTRACT_INVALID/,
  )
  await assert.rejects(
    plan(h.tools, s, { action: 'contract', contract: contractFixture({ acceptance: [] }) }),
    /AZOTH_CONTRACT_INVALID/,
  )
  await assert.rejects(
    plan(h.tools, s, {
      action: 'contract',
      contract: contractFixture({ checker: 'azoth-lead-core' }),
    }),
    /AZOTH_CONTRACT_SELF_CHECK/,
  )
  await assert.rejects(
    plan(h.tools, s, {
      action: 'contract',
      contract: contractFixture({ checker: 'not-a-checker' }),
    }),
    /AZOTH_CONTRACT_CHECKER/,
  )
})

test('a Team task needs a contract with the same subject', async () => {
  const h = harness({ contracts: true })
  const s = session()
  await openAndChoose(h, s)
  const refused = await preExec(h, teamTask(s))
  assert.equal(refused.passed, false)
  assert.equal(refused.decision.info.code, 'AZOTH_CONTRACT_REQUIRED')
  await plan(h.tools, s, { action: 'contract', contract: contractFixture() })
  const mismatch = await preExec(h, {
    name: 'team_task_create',
    arguments: { subject: 'another question' },
    agent: { session: s },
  })
  assert.equal(mismatch.passed, false)
  assert.equal(mismatch.decision.info.code, 'AZOTH_CONTRACT_MISMATCH')
  const accepted = await preExec(h, teamTask(s))
  assert.equal(accepted.passed, true)
})

test('a lead spawn needs a contract that names it, with the group slug', async () => {
  const h = harness({ ...riskConfig(), contracts: true })
  const s = session()
  await openRisk(h, s, RISK_LOW)
  await preExec(h, subagent(s, 'azoth-planner-assistant', 'risk-pre-delegation'))
  await signoff(h, s, 'pre-delegation', 'pass', 'risk-pre-delegation')
  const refused = await preExec(h, subagent(s, 'azoth-lead-core', 'core'))
  assert.equal(refused.passed, false)
  assert.equal(refused.decision.info.code, 'AZOTH_CONTRACT_REQUIRED')
  await plan(h.tools, s, { action: 'contract', contract: contractFixture() })
  const wrongName = await preExec(h, subagent(s, 'azoth-lead-core', 'lead'))
  assert.equal(wrongName.passed, false)
  assert.equal(wrongName.decision.info.code, 'AZOTH_CONTRACT_MISMATCH')
  const accepted = await preExec(h, subagent(s, 'azoth-lead-core', 'core'))
  assert.equal(accepted.passed, true)
})

test('a deliverable needs every artefact checked and not by the lead', async () => {
  const h = harness({ contracts: true })
  const s = session()
  await contractPlan(h, s)
  await assert.rejects(
    plan(h.tools, s, deliverable(s, {
      artefacts: [
        {
          kind: 'calculation-sheet',
          path: 'calculations/other.md',
          checked_by: 'azoth-calculation-checker',
          verdict: 'pass',
          evidence: 'calculations/other.check.json',
        },
      ],
    })),
    /AZOTH_DELIVERABLE_INVALID/,
  )
  await assert.rejects(
    plan(h.tools, s, deliverable(s, {
      artefacts: [
        {
          kind: 'calculation-sheet',
          path: 'calculations/C1.md',
          checked_by: 'azoth-lead-core',
          verdict: 'pass',
          evidence: 'calculations/C1.check.json',
        },
      ],
    })),
    /AZOTH_SELF_CHECK/,
  )
  await plan(h.tools, s, deliverable(s, {
    deliverable_status: 'partial',
    artefacts: [
      {
        kind: 'calculation-sheet',
        path: 'calculations/C1.md',
        checked_by: 'azoth-calculation-checker',
        verdict: 'fail',
        evidence: 'calculations/C1.check.json',
      },
    ],
  }))
  const closed = await plan(h.tools, s, deliverable(s))
  assert.match(closed.message, /every contract artefact is checked/)
  assert.equal(internals.planFor(s).contracts[0].status, 'delivered')
})

test('an open contract holds the report and a close', async () => {
  const h = harness({ contracts: true })
  const s = session()
  await contractPlan(h, s)
  const report = await preExec(h, writeReport(s, 'report/study.md'))
  assert.equal(report.passed, false)
  assert.equal(report.decision.info.code, 'AZOTH_CONTRACT_OPEN')
  await assert.rejects(
    plan(h.tools, s, { action: 'close', reason: 'done' }),
    /AZOTH_CONTRACT_OPEN|contract/i,
  )
  await plan(h.tools, s, deliverable(s))
  const released = await preExec(h, writeReport(s, 'report/study.md'))
  assert.equal(released.passed, true)
})

test('the planner cannot write a producer folder', async () => {
  const h = harness({ contracts: true })
  const s = session()
  await contractPlan(h, s)
  const denied = await preExec(h, writeReport(s, 'drawings/AZ-PFD-001.svg'))
  assert.equal(denied.passed, false)
  assert.equal(denied.decision.info.code, 'AZOTH_PLANNER_PRODUCES')
})

test('contracts and deliverables survive a snapshot', async () => {
  const h = harness({ contracts: true })
  const s = session()
  await contractPlan(h, s)
  await plan(h.tools, s, deliverable(s))
  const restored = internals.normalizeState(
    JSON.parse(JSON.stringify(internals.serialize(internals.planFor(s)))),
  )
  assert.equal(restored.contracts.length, 1)
  assert.equal(restored.contracts[0].status, 'delivered')
  assert.equal(restored.deliverables.length, 1)
})

function workspaceRegistry() {
  return {
    drawings: {
      root: 'drawings/',
      kinds: ['drawing'],
      stem: true,
      naming: '^[A-Z0-9][A-Z0-9-]{2,}$',
      required: ['svg', 'xml'],
      checker: 'azoth-drawing-checker',
      produces: true,
      planner_may_write: false,
    },
    calculations: {
      root: 'calculations/',
      kinds: ['calculation-sheet'],
      stem: true,
      naming: '^[A-Z0-9][A-Z0-9-]{2,}$',
      required: ['md'],
      checker: 'azoth-calculation-checker',
      produces: true,
      planner_may_write: false,
    },
    figures: {
      root: 'report/figures/',
      kinds: ['figure'],
      stem: true,
      naming: '^[a-z0-9][a-z0-9-]*$',
      required: ['svg'],
      checker: 'azoth-data-visualiser',
      produces: true,
      planner_may_write: false,
    },
    data: {
      root: 'data/',
      kinds: ['data-analysis'],
      stem: true,
      naming: '^[a-z0-9][a-z0-9-]*$',
      required: ['ipynb'],
      checker: 'azoth-data-scientist',
      produces: true,
      planner_may_write: false,
    },
    economics: {
      root: 'economics/',
      kinds: ['economics-table'],
      naming: '^[a-z0-9][a-z0-9_-]*\\.toml$',
      required: [],
      checker: 'azoth-calculation-checker',
      produces: true,
      planner_may_write: false,
    },
    risks: {
      root: 'risks/',
      kinds: ['risk-row'],
      naming: '^[a-z0-9][a-z0-9_-]*\\.toml$',
      required: [],
      checker: 'azoth-calculation-checker',
      produces: true,
      planner_may_write: false,
    },
    report: {
      root: 'report/',
      kinds: ['report'],
      naming: '^[a-z0-9][a-z0-9-]*\\.md$',
      required: [],
      checker: 'azoth-report-editor',
      produces: true,
      planner_may_write: true,
    },
    package: {
      root: '',
      files: ['manifest.toml'],
      kinds: ['package'],
      naming: '^manifest\\.toml$',
      required: [],
      checker: 'azoth-planner-assistant',
      produces: true,
      planner_may_write: true,
    },
  }
}

function workspaceConfig() {
  return internals.normalizeConfig({ contracts: true, workspaces: workspaceRegistry() })
}

function drawingContract(overrides = {}) {
  return {
    subject: 'PFD-001',
    lead: 'azoth-lead-draughting',
    question: 'Draw the PFD',
    inputs: [{ name: 'flow', value: 10, unit: 'm3/h', source: 'basis' }],
    artefacts: [{ kind: 'drawing', path: 'study/drawings/AZ-FEED-10-PFD-001' }],
    acceptance: ['tags reconcile'],
    checker: 'azoth-drawing-checker',
    stop_when: ['DEXPI validation fails'],
    budget: { minutes: 60, calcs: 0, external_commands: 0 },
    ...overrides,
  }
}

function workspaceState() {
  const state = internals.createState()
  state.decisions = [{ id: 'D1' }]
  return state
}

test('a contract artefact must sit in the workspace its kind owns', () => {
  const cfg = workspaceConfig()
  const state = workspaceState()
  internals.recordContract(
    state,
    { contract: drawingContract(), project_root: 'study' },
    {},
    cfg,
  )
  assert.equal(state.projectRoot, 'study')
  assert.equal(state.contracts[0].artefacts[0].workspace, 'drawings')
  assert.equal(state.contracts[0].artefacts[0].checker, 'azoth-drawing-checker')
})

test('a path outside the study root or the workspace is refused', () => {
  const cfg = workspaceConfig()
  assert.throws(
    () =>
      internals.recordContract(
        workspaceState(),
        {
          contract: drawingContract({
            artefacts: [{ kind: 'drawing', path: 'drawings/AZ-FEED-10-PFD-001' }],
          }),
          project_root: 'study',
        },
        {},
        cfg,
      ),
    /AZOTH_WORKSPACE_PATH/,
  )
  assert.throws(
    () =>
      internals.recordContract(
        workspaceState(),
        {
          contract: drawingContract({
            artefacts: [{ kind: 'drawing', path: 'study/calculations/AZ-FEED-10-PFD-001' }],
          }),
          project_root: 'study',
        },
        {},
        cfg,
      ),
    /AZOTH_WORKSPACE_PATH/,
  )
})

test('a bad stem and the wrong workspace checker are refused', () => {
  const cfg = workspaceConfig()
  assert.throws(
    () =>
      internals.recordContract(
        workspaceState(),
        {
          contract: drawingContract({
            artefacts: [{ kind: 'drawing', path: 'study/drawings/pfd-001' }],
          }),
          project_root: 'study',
        },
        {},
        cfg,
      ),
    /AZOTH_WORKSPACE_PATH/,
  )
  assert.throws(
    () =>
      internals.recordContract(
        workspaceState(),
        {
          contract: drawingContract({
            artefacts: [
              {
                kind: 'drawing',
                path: 'study/drawings/AZ-FEED-10-PFD-001',
                checker: 'azoth-calculation-checker',
              },
            ],
          }),
          project_root: 'study',
        },
        {},
        cfg,
      ),
    /AZOTH_WORKSPACE_CHECKER/,
  )
})

test('a plan keeps one project root', () => {
  const cfg = workspaceConfig()
  const state = workspaceState()
  internals.recordContract(state, { contract: drawingContract(), project_root: 'study' }, {}, cfg)
  assert.throws(
    () =>
      internals.recordContract(
        state,
        {
          contract: drawingContract({ subject: 'PFD-002' }),
          project_root: 'other',
        },
        {},
        cfg,
      ),
    /AZOTH_PROJECT_ROOT/,
  )
})

test('a lead writes only its contracted stem and the planner only its own folders', () => {
  const cfg = workspaceConfig()
  const root = { id: 'root', header: { agentPreset: 'azoth-planner' } }
  const lead = {
    id: 'lead',
    header: { agentPreset: 'azoth-lead-draughting', parentSession: 'root' },
  }
  const other = {
    id: 'other',
    header: { agentPreset: 'azoth-lead-process', parentSession: 'root' },
  }
  const sessions = {
    get: (id) => ({ root, lead, other })[id],
  }
  const project = {
    projectRoot: 'study',
    contracts: [
      {
        id: 'C1',
        lead: 'azoth-lead-draughting',
        status: 'started',
        artefacts: [
          {
            kind: 'drawing',
            path: 'study/drawings/AZ-FEED-10-PFD-001',
            workspace: 'drawings',
          },
        ],
      },
    ],
  }
  const gate = (path, s = lead) =>
    internals.workspaceWriteGate(
      { name: 'write', arguments: { file_path: path } },
      s,
      project,
      cfg,
      sessions,
    )
  assert.equal(gate('study/drawings/AZ-FEED-10-PFD-001.svg'), null)
  assert.equal(gate('study/drawings/AZ-FEED-10-PFD-001.xml'), null)
  assert.equal(gate('study/drawings/AZ-FEED-10-PFD-001.png').info.code, 'AZOTH_CONTRACT_SCOPE')
  assert.equal(gate('study/drawings/AZ-FEED-10-PFD-002.svg').info.code, 'AZOTH_CONTRACT_SCOPE')
  assert.equal(gate('study/calculations/CALC-001.md', other).info.code, 'AZOTH_CONTRACT_REQUIRED')
  assert.equal(gate('drawings/AZ-FEED-10-PFD-001.svg').info.code, 'AZOTH_WORKSPACE_PATH')
  assert.equal(
    internals.plannerProduceGate(
      { name: 'write', arguments: { file_path: 'study/drawings/AZ-FEED-10-PFD-001.svg' } },
      project,
      cfg,
      root,
    ).info.code,
    'AZOTH_PLANNER_PRODUCES',
  )
  assert.equal(
    internals.plannerProduceGate(
      { name: 'write', arguments: { file_path: 'study/report/report.md' } },
      project,
      cfg,
      root,
    ),
    null,
  )
})

test('the project view carries the root, contracts and deliverables', () => {
  const cfg = workspaceConfig()
  const state = workspaceState()
  internals.recordContract(state, { contract: drawingContract(), project_root: 'study' }, {}, cfg)
  const view = internals.projectView(state)
  assert.equal(view.schema, 'azoth.project/1')
  assert.equal(view.projectRoot, 'study')
  assert.equal(view.contracts.length, 1)
  assert.equal(view.contracts[0].id, 'C1')
  assert.equal(view.plan.decisions[0].id, 'D1')
})
