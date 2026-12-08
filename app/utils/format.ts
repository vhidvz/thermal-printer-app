/** Dates, numbers and letters as the reader's locale shows them. Pure; no Nuxt state. */

export type Lang = 'fa' | 'en'

export function formatWhen(iso: string, lang: Lang): string {
  return new Intl.DateTimeFormat(lang === 'fa' ? 'fa-IR-u-ca-persian' : 'en-GB', {
    dateStyle: 'medium',
    timeStyle: 'short',
    timeZone: 'Asia/Tehran',
  }).format(new Date(iso))
}

export function formatNum(n: number, lang: Lang): string {
  return new Intl.NumberFormat(lang === 'fa' ? 'fa-IR' : 'en-US').format(n)
}

const PERSIAN_DIGITS = '۰۱۲۳۴۵۶۷۸۹'
const ARABIC_DIGITS = '٠١٢٣٤٥٦٧٨٩'

/**
 * Arabic ي/ك and Arabic-Indic digits become the Persian forms, so a name typed on one keyboard
 * matches the same name typed on another.
 */
export function normalizeFa(text: string): string {
  return text
    .replace(/[يى]/g, 'ی')
    .replace(/ك/g, 'ک')
    .replace(/[۰-۹]/g, (digit) => String(PERSIAN_DIGITS.indexOf(digit)))
    .replace(/[٠-٩]/g, (digit) => String(ARABIC_DIGITS.indexOf(digit)))
}

/** Attributes for a Latin value (address, port, id, JSON) inside an RTL page. */
export function ltr(): { dir: 'ltr' } {
  return { dir: 'ltr' }
}
