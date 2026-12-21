// The DSH plugin: seven tools over `python -m azoth.harness`, `python -m azoth.feed`
// and `python -m azoth.pnid.design.bridge`.
//
// It imports nothing from @deepseek-ai/*. `ToolsService.register` accepts a plain
// ToolDefinition (`output.schema`, `output.render`, `execute`), so the plugin mounts by
// absolute path without a node_modules tree and without the author-schema DSL that
// `defineTool` compiles. All engineering logic lives in the Python bridge; this file only
// validates the model's arguments and renders the envelope.

import { runBridge, runFeedBridge, runPidBridge } from './bridge.js'

export const name = 'azoth-calc'
export const inject = ['tools']

const MAX_RENDER_BYTES = 65_536
const OUTPUT_SCHEMA = { type: 'object', additionalProperties: true }

const HELP = {
  what:
    'azoth is a chemical-engineering calculation library: thermodynamics, hydraulics, ' +
    'heat transfer, unit operations and process safety. It is not a web project.',
  terms: {
    FEED: 'Front-End Engineering Design; not a browser front end.',
    model: 'a thermodynamic, property or equipment model; not an AI model.',
    catalogue: "azoth's list of calculations and models; use azoth_catalogue.",
    namespace:
      'the spec tree an id belongs to: eos, hydraulics, thermal, reactions, process, pvt, ' +
      'characterization or standards.',
    group: 'the DSH lead that owns an id: core, pvt, process, safety, flow, field or data.',
    verification:
      'how far a result is checked: verified, partially_verified, unverified or source_needed.',
    index:
      'the complete joined index of every id, its purpose and covering skill is ' +
      'agents/index.toml; the readable form is docs/src/agentic/calculation-index.md.',
    keycard: 'an optional data-entitlement card; omit it unless the user has one.',
    screening:
      'a value for study; not a design deliverable unless its verification says verified.',
    dossier:
      'a review of the supplied inputs: sources, claims, and how each input is bound.',
    'hard gap': 'an input that cannot be constructed from the evidence; the target is refused.',
    'soft gap': 'an input constructed by a licensed inference or a lower source rung; flagged.',
    dispensation:
      'a user-granted, recorded departure from the requested method or scope; not a waiver of a failed result.',
    'p&id design':
      'the P&ID design engine (azoth_pid): a TOML design model checked against a practice rulebook and projected to native editable sheets; conceptual, advisory, not a construction issue.',
  },
  order: [
    'azoth_catalogue finds a calculation from plant words, an id, a namespace or a group.',
    'Read the item summary and verification before choosing: a purpose line beats an id guess.',
    'azoth_spec reads its inputs, units, valid range, assumptions, verification and skills.',
    'azoth_intake reviews the supplied evidence before a calculation runs.',
    'azoth_calc runs it and returns warnings, provenance and any intake block.',
    'azoth_pid designs, checks and projects a P&ID model: rules, symbol, check, elaborate, expand, project, lists.',
  ],
  choose: {
    procedure:
      'Restate the question, find candidates by plant word or group, read the summary and ' +
      'verification, read azoth_spec, then run. Prefer an azoth id over a screening skill; ' +
      'if no id exists, say so instead of inventing a number.',
    // Query words, not ids: the id set moves, and `azoth_catalogue` is the authority.
    families: {
      pump: 'pump, head, npsh, power',
      compressor: 'compressor, surge, recycle',
      separator: 'separator, scrubber, capacity',
      'heat transfer': 'heat exchanger, heater, cooler, lmtd, duty',
      'pressure drop': 'pressure drop, velocity, friction, pipe',
      'flash and phase': 'flash, vapour fraction, bubble, dew, envelope',
      relief: 'relief, psv, blowdown, depressurization',
      fire: 'fire, jet, dispersion, radiation, flare',
      'flow assurance': 'hydrate, wax, scale',
    },
  },
  examples: [
    'Size a pump for 100 m³/h of water at 8 bar discharge.',
    'What is the pressure drop in 100 m of 0.1 m pipe at 1.5 m/s?',
    'Check the demo separator at its current conditions.',
    'What can azoth calculate for relief and fire cases?',
    'Design a P&ID for the demo separator and check it against the rulebook.',
  ],
  flowsheet:
    'The flowsheet tools hold one document in memory and never write it. Export ' +
    'azoth://document and save the TOML if the user wants the edit kept.',
}

function content(text) {
  const value = String(text)
  if (Buffer.byteLength(value) <= MAX_RENDER_BYTES) {
    return [{ type: 'text', text: value }]
  }
  return [
    {
      type: 'text',
      text: `${value.slice(0, MAX_RENDER_BYTES)}\n... truncated; narrow the query`,
    },
  ]
}

function renderJson(_args, value) {
  try {
    return content(JSON.stringify(value, null, 2))
  } catch {
    return content(String(value))
  }
}

function show(value) {
  if (typeof value === 'string') return JSON.stringify(value)
  if (typeof value === 'number' || typeof value === 'boolean') return String(value)
  if (value === null || value === undefined) return 'null'
  return JSON.stringify(value)
}

function shortHash(value) {
  return typeof value === 'string' ? value.slice(0, 12) : 'unknown'
}

function verificationNote(value) {
  switch (value) {
    case 'verified':
      return 'externally checked against its validation cases'
    case 'partially_verified':
      return 'partly externally checked; screening value, not a design deliverable'
    case 'unverified':
      return 'not externally checked; screening value, not a design deliverable'
    case 'source_needed':
      return 'no external source found; do not use it as a design value'
    default:
      return 'verification not stated; treat it as screening'
  }
}

function renderResult(_args, value) {
  try {
    const result = value?.result ?? {}
    const lines = [`${value?.id ?? '?'} (${value?.backend ?? '?'})`]
    for (const [key, field] of Object.entries(result)) {
      if (key === 'provenance' || key === 'warnings') continue
      lines.push(`${key} = ${show(field)}`)
    }
    const warnings = Array.isArray(result.warnings) ? result.warnings : []
    const codes = warnings.map((warning) => warning?.code ?? String(warning))
    lines.push(`warnings: ${warnings.length}${codes.length ? ` (${codes.join(', ')})` : ''}`)
    const provenance = result.provenance ?? {}
    const verification = provenance.verification ?? 'unknown'
    lines.push(`verification: ${verification} — ${verificationNote(verification)}`)
    lines.push(
      `provenance: spec ${shortHash(provenance.spec_sha256)}, ` +
        `rust ${shortHash(provenance.rust_sha256)}`,
    )
    if (value?.intake) {
      lines.push(
        '',
        `intake: ${value.intake.enforcement ?? 'advisory'} for ` +
          `${value.intake.target ?? value.id ?? '?'}`,
      )
      lines.push(...intakeLines(value.intake))
    }
    return content(lines.join('\n'))
  } catch {
    return renderJson(_args, value)
  }
}

function intakeLines(value) {
  const register = Array.isArray(value?.register) ? value.register : []
  const requests = Array.isArray(value?.requests) ? value.requests : []
  const hard = register.filter((gap) => gap.class === 'hard').length
  const soft = register.filter((gap) => gap.class === 'soft').length
  const lines = [`verdict: ${value?.verdict ?? 'unknown'} (${hard} hard, ${soft} soft)`]
  for (const gap of register) {
    lines.push(
      `  ${gap.gap} ${gap.class} ${gap.code} ${gap.input}: ${gap.detail}`,
    )
  }
  for (const request of requests) {
    lines.push(
      `  ${request.request}${request.blocking ? ' (blocking)' : ''} ${request.ask}`,
    )
  }
  return lines
}

function renderIntake(_args, value) {
  const dossier = value?.dossier
  const name = typeof dossier === 'string' ? dossier : (dossier?.id ?? '?')
  const lines = [`intake review: ${name}`, ...intakeLines(value)]
  return content(lines.join('\n'))
}

function renderHelp(_args, value) {
  try {
    const lines = [value?.what ?? 'azoth is a chemical-engineering calculation library.']
    lines.push('', 'Terms:')
    for (const [term, meaning] of Object.entries(value?.terms ?? {})) {
      lines.push(`${term}: ${meaning}`)
    }
    lines.push('', 'How to get a number:')
    for (const step of value?.order ?? []) lines.push(`- ${step}`)
    lines.push('', 'Example questions:')
    for (const example of value?.examples ?? []) lines.push(`- ${example}`)
    if (value?.flowsheet) lines.push('', value.flowsheet)
    return content(lines.join('\n'))
  } catch {
    return renderJson(_args, value)
  }
}

function tool({ name: toolName, description, parameters, execute, render = renderJson, timeoutMs }) {
  return {
    name: toolName,
    description,
    parameters,
    output: { schema: OUTPUT_SCHEMA, render },
    timeoutMs,
    async execute(args, exec) {
      return execute(args, exec)
    },
  }
}

function requireId(args) {
  if (typeof args?.id !== 'string' || args.id.length === 0) {
    throw new Error('azoth: `id` must be a calculation id from azoth_catalogue')
  }
}

function requireInputs(args) {
  if (args?.inputs === null || typeof args?.inputs !== 'object' || Array.isArray(args.inputs)) {
    throw new Error("azoth: `inputs` must be an object of the calculation's inputs")
  }
}

function dossierChoice(args) {
  const dossier = args?.dossier
  const path = args?.dossier_path
  if (dossier !== undefined && path !== undefined) {
    throw new Error('azoth: pass `dossier` or `dossier_path`, not both')
  }
  if (
    dossier !== undefined &&
    (dossier === null || typeof dossier !== 'object' || Array.isArray(dossier))
  ) {
    throw new Error('azoth: `dossier` must be an object')
  }
  if (path !== undefined && (typeof path !== 'string' || path.length === 0)) {
    throw new Error('azoth: `dossier_path` must be a path')
  }
  return { dossier, path }
}

export function apply(ctx, config = {}) {
  if (!config.python) throw new Error('azoth-calc: config.python is required')
  const cfg = {
    python: config.python,
    pythonpath: config.pythonpath ?? [],
    cwd: config.cwd,
    timeoutMs: config.timeoutMs ?? 120_000,
    maxOutputBytes: config.maxOutputBytes ?? 4_194_304,
    requireDossier: config.requireDossier === true,
  }

  ctx.tools.register(
    tool({
      name: 'azoth_help',
      description:
        'Read this first when the user asks what azoth can do, or uses FEED, model, ' +
        'catalogue, keycard or screening. It explains those terms and the order to call ' +
        'the calculation tools.',
      parameters: {
        type: 'object',
        properties: {},
        additionalProperties: false,
      },
      execute: () => HELP,
      render: renderHelp,
    }),
  )

  ctx.tools.register(
    tool({
      name: 'azoth_catalogue',
      description:
        'Find azoth calculations and models from plant words, an id fragment, a namespace ' +
        'or a group: pump, PSV, hydrate, process, core. Each item carries a purpose ' +
        'summary, a verification status, its owning group and the skills that cover it. ' +
        'Read the summary and verification, then call azoth_spec before azoth_calc.',
      parameters: {
        type: 'object',
        properties: {
          query: {
            type: 'string',
            description: 'plant words or an id fragment, e.g. pump, PSV, hydrate',
          },
          kind: { type: 'string', enum: ['calc', 'model'] },
          namespace: {
            type: 'string',
            description: 'eos, hydraulics, thermal, reactions, process, pvt, characterization or standards',
          },
          group: {
            type: 'string',
            description: 'core, pvt, process, safety, flow, field or data',
          },
          limit: { type: 'number', description: 'page size, 1..500' },
          offset: { type: 'number', description: 'page offset' },
        },
        additionalProperties: false,
      },
      timeoutMs: cfg.timeoutMs,
      execute: (args, exec) => runBridge('catalogue', args ?? {}, cfg, exec),
    }),
  )

  ctx.tools.register(
    tool({
      name: 'azoth_spec',
      description:
        "Read one calculation's engineering declaration: its purpose summary and " +
        'verification status, each input with its unit and valid range, the outputs, ' +
        'assumptions, source, owning group and covering skills. Call this before ' +
        'azoth_calc so the inputs are in the units it asks for.',
      parameters: {
        type: 'object',
        properties: {
          id: {
            type: 'string',
            description: 'a calculation id from azoth_catalogue',
          },
          full: { type: 'boolean', description: 'include the worked example and test cases' },
        },
        required: ['id'],
        additionalProperties: false,
      },
      timeoutMs: cfg.timeoutMs,
      execute: (args, exec) => {
        requireId(args)
        return runBridge('spec', args, cfg, exec)
      },
    }),
  )

  ctx.tools.register(
    tool({
      name: 'azoth_intake',
      description:
        'Review the supplied evidence before a calculation runs: the sources and claims, ' +
        'and how each input of a target is bound. Returns hard gaps (the target is ' +
        'refused), soft gaps (a licensed inference, a lower source rung) and the data ' +
        'requests. It does not calculate the target.',
      parameters: {
        type: 'object',
        properties: {
          dossier: {
            type: 'object',
            additionalProperties: true,
            description: 'the authored dossier: sources, claims and targets',
          },
          dossier_path: {
            type: 'string',
            description: 'a .toml or .json dossier under the working directory',
          },
          id: {
            type: 'string',
            description: 'review only this target id',
          },
        },
        additionalProperties: false,
      },
      timeoutMs: cfg.timeoutMs,
      execute: (args, exec) => {
        const { dossier, path } = dossierChoice(args ?? {})
        if (dossier === undefined && path === undefined) {
          throw new Error('azoth: `dossier` or `dossier_path` is required')
        }
        return runBridge('intake', args ?? {}, cfg, exec)
      },
      render: renderIntake,
    }),
  )

  ctx.tools.register(
    tool({
      name: 'azoth_calc',
      description:
        'Run an azoth calculation. `id` comes from azoth_catalogue and `inputs` are the ' +
        'values azoth_spec asks for, as numbers in its units or {value, unit} pairs. A ' +
        '`dossier` replaces `inputs` and adds an intake block to the result; a refused ' +
        'dossier must not be presented as a constructible basis. The result carries ' +
        'warnings and the source and verification of the number. Treat unverified results ' +
        'as screening, not design deliverables.',
      parameters: {
        type: 'object',
        properties: {
          id: { type: 'string', description: 'a calculation id from azoth_catalogue' },
          inputs: {
            type: 'object',
            additionalProperties: true,
            description: "the calculation's inputs, in the units azoth_spec shows",
          },
          dossier: {
            type: 'object',
            additionalProperties: true,
            description: 'a reviewed dossier; it replaces `inputs`',
          },
          dossier_path: {
            type: 'string',
            description: 'a .toml or .json dossier under the working directory; replaces `inputs`',
          },
          keycard: {
            type: 'string',
            description:
              'optional path to a data-entitlement card under the working directory; ' +
              'omit unless the user has one',
          },
          backend: {
            type: 'string',
            enum: ['auto', 'python', 'rust'],
            description:
              'leave auto unless the user asks to compare the Python and Rust implementations',
          },
        },
        required: ['id'],
        additionalProperties: false,
      },
      timeoutMs: cfg.timeoutMs,
      execute: (args, exec) => {
        requireId(args)
        const { dossier, path } = dossierChoice(args)
        const hasDossier = dossier !== undefined || path !== undefined
        if (hasDossier && args.inputs !== undefined) {
          throw new Error('azoth: a dossier replaces `inputs`; pass one or the other')
        }
        if (!hasDossier) {
          if (cfg.requireDossier) {
            throw new Error(
              'azoth: this session requires an intake dossier; call azoth_intake first',
            )
          }
          requireInputs(args)
        }
        return runBridge('run', args, cfg, exec)
      },
      render: renderResult,
    }),
  )

  ctx.tools.register(
    tool({
      name: 'azoth_feed',
      description:
        'The FEED deliverable tools. `sheet` renders calculation sheets and executed ' +
        'notebooks from harness run records. `risk` joins the HAZOP worksheet and the ' +
        'authored open items into the risk register and checks it. `economics` applies ' +
        'the AACE class band, the coherent low/high corners and the open-risk gate. ' +
        '`package` scaffolds, checks or seals the FEED folder and its manifest. A check ' +
        'or seal that fails is the finding; do not present the folder as issued.',
      parameters: {
        type: 'object',
        properties: {
          action: { type: 'string', enum: ['sheet', 'risk', 'economics', 'package'] },
          record: { type: 'string', description: 'one run-record JSON' },
          records: { type: 'string', description: 'a directory of run records' },
          out: { type: 'string', description: 'the output directory or file' },
          name: { type: 'string', description: 'the sheet file stem' },
          execute: { type: 'boolean', description: 'execute the sheet notebook' },
          worksheet: { type: 'string', description: 'the HAZOP worksheet JSON' },
          open_items: { type: 'string', description: 'the authored open-items TOML' },
          basis: { type: 'string', description: 'the economics basis TOML' },
          risks: { type: 'string', description: 'the risk register TOML' },
          command: { type: 'string', enum: ['init', 'check', 'seal'] },
          path: { type: 'string', description: 'the FEED package folder' },
          case: { type: 'string', description: 'the case name for package init' },
          revision: { type: 'string', description: 'the revision for package init' },
          pdf: { type: 'boolean', description: 'require a PDF for every drawing' },
          zip: { type: 'string', description: 'write the sealed package zip here' },
        },
        required: ['action'],
        additionalProperties: false,
      },
      timeoutMs: cfg.timeoutMs,
      execute: (args, exec) => runFeedBridge(args ?? {}, cfg, exec),
    }),
  )

  ctx.tools.register(
    tool({
      name: 'azoth_pid',
      description:
        'The P&ID design engine. `rules` lists the practice rulebook or prints one rule; ' +
        '`symbol` maps an item kind/type/role to its semantic symbol; `check` checks a design ' +
        'TOML against the rulebook and returns findings and the assumptions register; ' +
        '`elaborate` applies the mechanical practice fixes; `expand` expands template calls; ' +
        '`project` writes the native editable sheet (or `set: true` projects every sheet ' +
        'with a legend, set.toml, lists and paired off-page connectors into `out`); `lists` ' +
        'writes the equipment, line, instrument, valve and connector lists. Inputs are TOML ' +
        'design models. This is a conceptual advisory design; the projected sheet still goes ' +
        'through the native `azoth pnid check`/render/DEXPI commands.',
      parameters: {
        type: 'object',
        properties: {
          action: {
            type: 'string',
            enum: ['rules', 'symbol', 'check', 'elaborate', 'expand', 'project', 'lists'],
          },
          model: { type: 'string', description: 'path to a design TOML under the working directory' },
          out: { type: 'string', description: 'write the output here (directory for set projection)' },
          sheet: { type: 'string', description: 'sheet number for a multi-sheet design' },
          set: { type: 'boolean', description: 'project every sheet as a set with legend and lists' },
          profile: { type: 'string', description: 'drawing-standard profile name or path' },
          rule_id: { type: 'string', description: 'one practice rule id, e.g. CV-02' },
          topic: { type: 'string', description: 'one practice topic file' },
          list: { type: 'boolean', description: 'list every rule or symbol' },
          kind: { type: 'string', description: 'item kind for symbol lookup' },
          type: { type: 'string', description: 'item type for symbol lookup' },
          role: { type: 'string', description: 'item role for symbol lookup' },
          csv: { type: 'string', description: 'also write the lists CSV tables in this directory' },
        },
        required: ['action'],
        additionalProperties: false,
      },
      timeoutMs: cfg.timeoutMs,
      execute: (args, exec) => {
        const action = args?.action
        if (!action) throw new Error('azoth_pid: `action` is required')
        if (
          ['check', 'elaborate', 'expand', 'project', 'lists'].includes(action) &&
          (typeof args.model !== 'string' || args.model.length === 0)
        ) {
          throw new Error(`azoth_pid: \`model\` is required for ${action}`)
        }
        if (args.model !== undefined && (typeof args.model !== 'string' || !args.model)) {
          throw new Error('azoth_pid: `model` must be a path')
        }
        if (args.out !== undefined && (typeof args.out !== 'string' || !args.out)) {
          throw new Error('azoth_pid: `out` must be a path')
        }
        return runPidBridge(args ?? {}, cfg, exec)
      },
      render: renderJson,
    }),
  )
}
