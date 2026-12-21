import assert from 'node:assert/strict'
import { chmodSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'

import {
  buildFeedInvocation,
  buildInvocation,
  buildPidInvocation,
  buildPlantInvocation,
  parseBridgeStdout,
  runBridge,
  runProcess,
} from '../bridge.js'

function fakeScript(body) {
  const directory = mkdtempSync(join(tmpdir(), 'azoth-bridge-'))
  const path = join(directory, 'fake.sh')
  writeFileSync(path, `#!/bin/sh\n${body}\n`)
  chmodSync(path, 0o755)
  return path
}

const CONFIG = {
  python: '/usr/bin/python3',
  pythonpath: ['/repo/python/src'],
  cwd: process.cwd(),
}

test('run puts the inputs on stdin and names the id', () => {
  const invocation = buildInvocation(
    'run',
    { id: 'hydraulics.darcy_weisbach', inputs: { f: 0.02 }, backend: 'rust' },
    CONFIG,
  )
  assert.equal(invocation.command, '/usr/bin/python3')
  assert.deepEqual(invocation.args, [
    '-B',
    '-m',
    'azoth.harness',
    'run',
    'hydraulics.darcy_weisbach',
    '--inputs-json',
    '-',
    '--backend',
    'rust',
  ])
  assert.deepEqual(JSON.parse(invocation.stdin), { f: 0.02 })
  assert.ok(invocation.env.PYTHONPATH.startsWith('/repo/python/src'))
  assert.equal(invocation.env.PYTHONDONTWRITEBYTECODE, '1')
})

test('run sends an inline dossier on stdin and a path as a flag', () => {
  const inline = buildInvocation(
    'run',
    { id: 'eos.pt_flash', dossier: { id: 'd', sources: [], claims: [], targets: [] } },
    CONFIG,
  )
  assert.deepEqual(inline.args, [
    '-B',
    '-m',
    'azoth.harness',
    'run',
    'eos.pt_flash',
    '--dossier-json',
    '-',
  ])
  assert.equal(JSON.parse(inline.stdin).id, 'd')

  const byPath = buildInvocation(
    'run',
    { id: 'eos.pt_flash', dossier_path: 'dossier.toml' },
    CONFIG,
  )
  assert.deepEqual(byPath.args.slice(-2), ['--dossier-file', 'dossier.toml'])
  assert.equal(byPath.stdin, undefined)

  const strict = buildInvocation(
    'run',
    { id: 'eos.pt_flash', dossier_path: 'dossier.toml' },
    { ...CONFIG, requireDossier: true },
  )
  assert.ok(strict.args.includes('--require-dossier'))
})

test('intake reviews a dossier through the bridge', () => {
  const inline = buildInvocation(
    'intake',
    { dossier: { id: 'd' }, id: 'eos.pt_flash' },
    CONFIG,
  )
  assert.deepEqual(inline.args, [
    '-B',
    '-m',
    'azoth.harness',
    'review',
    '--id',
    'eos.pt_flash',
    '--dossier-json',
    '-',
  ])
  assert.equal(JSON.parse(inline.stdin).id, 'd')
  const byPath = buildInvocation('intake', { dossier_path: 'd.toml' }, CONFIG)
  assert.deepEqual(byPath.args.slice(-2), ['--dossier-file', 'd.toml'])
  assert.equal(byPath.stdin, undefined)
})

test('catalogue and spec use flags, not stdin', () => {
  const listing = buildInvocation('catalogue', { query: 'darcy', limit: 5 }, CONFIG)
  assert.deepEqual(listing.args.slice(-4), ['--query', 'darcy', '--limit', '5'])
  assert.equal(listing.stdin, undefined)
  const filtered = buildInvocation(
    'catalogue',
    { namespace: 'eos', group: 'core' },
    CONFIG,
  )
  assert.deepEqual(filtered.args.slice(-4), ['--namespace', 'eos', '--group', 'core'])
  const one = buildInvocation('spec', { id: 'eos.pt_flash', full: true }, CONFIG)
  assert.deepEqual(one.args.slice(-2), ['eos.pt_flash', '--full'])
})

test('an error envelope becomes a typed engineering refusal', () => {
  assert.throws(
    () =>
      parseBridgeStdout(
        '{"kind":"error","error":{"type":"UnknownId","field":"id","message":"nope"}}',
      ),
    (error) =>
      error.type === 'UnknownId' &&
      error.field === 'id' &&
      error.detail === 'nope' &&
      /azoth_catalogue/.test(error.message),
  )
})

test('runProcess returns the parsed envelope', async () => {
  const python = fakeScript('cat >/dev/null; printf \'{"kind":"result","id":"x"}\'')
  const document = await runBridge('run', { id: 'x', inputs: {} }, { ...CONFIG, python })
  assert.deepEqual(document, { kind: 'result', id: 'x' })
})

test('runProcess refuses a bridge that writes non-JSON', async () => {
  const python = fakeScript('printf "not json"')
  await assert.rejects(
    runBridge('version', {}, { ...CONFIG, python }),
    /non-JSON/,
  )
})

test('runProcess refuses a non-zero exit with no stdout', async () => {
  const python = fakeScript('echo failed >&2; exit 3')
  await assert.rejects(
    runBridge('version', {}, { ...CONFIG, python }),
    /calculation bridge failed \(exit 3\): failed/,
  )
})

test('runProcess enforces the timeout', async () => {
  const python = fakeScript('sleep 5')
  await assert.rejects(
    runBridge('version', {}, { ...CONFIG, python, timeoutMs: 100 }),
    /took longer than 1 s/,
  )
})

test('runProcess enforces the output cap', async () => {
  const python = fakeScript('printf "0123456789abcdef"')
  await assert.rejects(
    runBridge('version', {}, { ...CONFIG, python, maxOutputBytes: 4 }),
    /too large to display/,
  )
})

test('runProcess propagates an abort', async () => {
  const python = fakeScript('sleep 5')
  const controller = new AbortController()
  const running = runProcess(
    buildInvocation('version', {}, { ...CONFIG, python }),
    { timeoutMs: 5_000, signal: controller.signal },
  )
  controller.abort()
  await assert.rejects(running, /aborted/)
})

test('the feed bridge builds the sheet, risk, economics and package commands', () => {
  const sheet = buildFeedInvocation(
    { action: 'sheet', records: 'model/records', out: 'calculations', execute: true },
    CONFIG,
  )
  assert.deepEqual(sheet.args.slice(0, 4), ['-B', '-m', 'azoth.feed', 'sheet'])
  assert.ok(sheet.args.includes('--records'))
  assert.ok(sheet.args.includes('--execute'))
  assert.ok(sheet.args.includes('--json'))

  const risk = buildFeedInvocation(
    { action: 'risk', worksheet: 'hazop/worksheet.json', out: 'risks/risk_register.toml' },
    CONFIG,
  )
  assert.deepEqual(risk.args.slice(0, 4), ['-B', '-m', 'azoth.feed', 'risk'])
  assert.ok(risk.args.includes('--worksheet'))

  const economics = buildFeedInvocation(
    { action: 'economics', basis: 'economics/basis.toml', risks: 'risks/risk_register.toml' },
    CONFIG,
  )
  assert.deepEqual(economics.args.slice(0, 4), ['-B', '-m', 'azoth.feed', 'economics'])

  const seal = buildFeedInvocation(
    { action: 'package', command: 'seal', path: 'study', pdf: true },
    CONFIG,
  )
  assert.deepEqual(seal.args.slice(0, 5), ['-B', '-m', 'azoth.feed', 'package', 'seal'])
  assert.ok(seal.args.includes('study'))
  assert.ok(seal.args.includes('--pdf'))
})

test('the feed bridge passes the workspace registry to the package check', () => {
  const invocation = buildFeedInvocation(
    { action: 'package', command: 'check', path: 'study' },
    { ...CONFIG, workspaces: '/repo/agents/deepseek/workspaces.toml' },
  )
  assert.deepEqual(invocation.args.slice(0, 6), [
    '-B',
    '-m',
    'azoth.feed',
    'package',
    'check',
    'study',
  ])
  const index = invocation.args.indexOf('--workspaces')
  assert.notEqual(index, -1)
  assert.equal(invocation.args[index + 1], '/repo/agents/deepseek/workspaces.toml')
})

test('the feed bridge refuses an unknown action', () => {
  assert.throws(
    () => buildFeedInvocation({ action: 'publish' }, CONFIG),
    /action must be/,
  )
})

test('the pid bridge names the action and sends the arguments on stdin', () => {
  const invocation = buildPidInvocation(
    { action: 'check', model: 'process.design.toml', basis: true },
    CONFIG,
  )
  assert.equal(invocation.command, '/usr/bin/python3')
  assert.deepEqual(invocation.args, [
    '-B',
    '-m',
    'azoth.pnid.design.bridge',
    '--action',
    'check',
    '--args-json',
    '-',
  ])
  assert.deepEqual(JSON.parse(invocation.stdin), {
    model: 'process.design.toml',
    basis: true,
  })
  assert.throws(() => buildPidInvocation({}, CONFIG), /`action` is required/)
})

test('a pid error envelope becomes a refusal with install guidance', () => {
  assert.throws(
    () =>
      parseBridgeStdout(
        JSON.stringify({
          schema: 'azoth.pid/1',
          kind: 'error',
          error: { type: 'MissingExtra', message: 'pydantic missing' },
        }),
      ),
    /optional extra/,
  )
})


test('the plant bridge names the action and sends the arguments on stdin', () => {
  const invocation = buildPlantInvocation(
    { action: 'kg-query', kg: 'kg', command: 'downstream', args: ['TK-100'] },
    CONFIG,
  )
  assert.equal(invocation.command, '/usr/bin/python3')
  assert.deepEqual(invocation.args, [
    '-B',
    '-m',
    'azoth.plant_data.bridge',
    '--action',
    'kg-query',
    '--args-json',
    '-',
  ])
  assert.deepEqual(JSON.parse(invocation.stdin), {
    kg: 'kg',
    command: 'downstream',
    args: ['TK-100'],
  })
  assert.throws(() => buildPlantInvocation({}, CONFIG), /`action` is required/)
})
