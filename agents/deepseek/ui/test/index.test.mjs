import assert from 'node:assert/strict'
import test from 'node:test'
import { apply } from '../index.js'

test('the host half injects the launcher provider table', () => {
  const handlers = {}
  apply(
    {
      on(name, handler) {
        handlers[name] = handler
      },
    },
    { providers: [{ id: 'openai' }] },
  )
  const table = []
  handlers['webserver/index-inject'](table)
  assert.deepEqual(table, [
    { kind: 'global', name: '__AZOTH_PROVIDERS__', value: [{ id: 'openai' }] },
  ])
})

test('the host half injects nothing without a provider table', () => {
  const handlers = {}
  apply(
    {
      on(name, handler) {
        handlers[name] = handler
      },
    },
    {},
  )
  assert.equal(handlers['webserver/index-inject'], undefined)
})
