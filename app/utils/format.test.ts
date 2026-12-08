import { test } from 'node:test'
import assert from 'node:assert/strict'
import { formatWhen, formatNum, normalizeFa } from './format.ts'

test('Persian dates are Jalali with Persian digits', () => {
  const when = formatWhen('2026-12-07T12:00:00Z', 'fa')
  assert.match(when, /[۰-۹]/, when)
  assert.match(when, /۱۴۰۵/, when)
})

test('English dates are Gregorian', () => {
  const when = formatWhen('2026-12-07T12:00:00Z', 'en')
  assert.match(when, /2026/, when)
})

test('Persian numbers use Persian digits and separators', () => {
  assert.equal(formatNum(1234, 'fa'), '۱٬۲۳۴')
  assert.equal(formatNum(1234, 'en'), '1,234')
})

test('Arabic letters and digits normalize to the Persian forms', () => {
  assert.equal(normalizeFa('علي ١٢'), 'علی 12')
  assert.equal(normalizeFa('كتاب ۳'), 'کتاب 3')
})
