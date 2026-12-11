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

test('the host half injects the manual URL beside the provider table', () => {
  const handlers = {}
  const manualUrl = 'https://example.test/manual.html'
  apply(
    {
      on(name, handler) {
        handlers[name] = handler
      },
    },
    { providers: [{ id: 'openai' }], manualUrl },
  )
  const table = []
  handlers['webserver/index-inject'](table)
  assert.deepEqual(table, [
    { kind: 'global', name: '__AZOTH_PROVIDERS__', value: [{ id: 'openai' }] },
    { kind: 'global', name: '__AZOTH_MANUAL_URL__', value: manualUrl },
  ])
})

test('the host half injects the manual URL without a provider table', () => {
  const handlers = {}
  const manualUrl = 'https://example.test/manual.html'
  apply(
    {
      on(name, handler) {
        handlers[name] = handler
      },
    },
    { manualUrl },
  )
  const table = []
  handlers['webserver/index-inject'](table)
  assert.deepEqual(table, [
    { kind: 'global', name: '__AZOTH_MANUAL_URL__', value: manualUrl },
  ])
})

test('the host half injects the workspace, roster and brand tables', () => {
  const handlers = {}
  const workspaces = { drawings: { root: 'drawings/' } }
  const roster = { leads: [{ id: 'azoth-lead-draughting' }] }
  const brand = { product: 'Azoth', tagline: 'Process engineering', icon: '<svg/>' }
  apply(
    {
      on(name, handler) {
        handlers[name] = handler
      },
    },
    { workspaces, roster, brand },
  )
  const table = []
  handlers['webserver/index-inject'](table)
  assert.deepEqual(table, [
    { kind: 'global', name: '__AZOTH_WORKSPACES__', value: workspaces },
    { kind: 'global', name: '__AZOTH_ROSTER__', value: roster },
    { kind: 'global', name: '__AZOTH_BRAND__', value: brand },
  ])
})

test('the host half injects nothing when neither is configured', () => {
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
