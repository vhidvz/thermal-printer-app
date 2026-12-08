import { test } from 'node:test'
import assert from 'node:assert/strict'
import { formatWhen, formatNum, normalizeFa } from './format.ts'

test('dates are Gregorian', () => {
  const when = formatWhen('2026-12-07T12:00:00Z')
  assert.match(when, /2026/, when)
})

test('numbers use Latin digits and separators', () => {
  assert.equal(formatNum(1234), '1,234')
})

test('Arabic letters and digits normalize to the Persian forms', () => {
  assert.equal(normalizeFa('علي ١٢'), 'علی 12')
  assert.equal(normalizeFa('كتاب ۳'), 'کتاب 3')
})
