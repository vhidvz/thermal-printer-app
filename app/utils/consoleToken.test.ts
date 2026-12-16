import { test } from 'node:test'
import assert from 'node:assert/strict'
import { consoleToken } from './consoleToken.ts'

test('the token in the address wins', () => {
  assert.equal(consoleToken('?api=http://127.0.0.1:14380&token=abc123', 'kept'), 'abc123')
})

test('a page reached without it uses the one the tab kept', () => {
  assert.equal(consoleToken('', 'kept'), 'kept')
  assert.equal(consoleToken('?api=http://127.0.0.1:14380', 'kept'), 'kept')
})

test('an empty or missing token is no token', () => {
  assert.equal(consoleToken('?token=', null), null)
  assert.equal(consoleToken('?token=%20', ''), null)
  assert.equal(consoleToken('', null), null)
})
