// Two languages, Persian first. The choice is kept in the settings and mirrored in localStorage so
// the first paint is already in the right language.

const fa = {
  app: 'چاپگر حرارتی',
  overview: 'وضعیت',
  printers: 'چاپگرها',
  jobs: 'کارها',
  settings: 'تنظیمات',
  guide: 'راهنما',
  listening: 'آمادهٔ دریافت در',
  notReady: 'هنوز چاپگری انتخاب نشده است',
  chooseOne: 'یک چاپگر انتخاب کنید',
  printer: 'چاپگر',
  width: 'عرض کاغذ',
  mm58: '۵۸ میلی‌متر (۳۸۴ نقطه)',
  mm80: '۸۰ میلی‌متر (۵۷۶ نقطه)',
  testPage: 'چاپ صفحهٔ آزمایشی',
  persianSample: 'چاپ نمونهٔ فارسی',
  find: 'جست‌وجوی چاپگرها',
  noneFound: 'چاپگری پیدا نشد. چاپگر USB را وصل و در ویندوز نصب کنید، یا نشانی شبکه را دستی وارد کنید.',
  manual: 'یا دستی وارد کنید',
  kind: 'نوع اتصال',
  name: 'نام یا نشانی',
  use: 'استفاده از این چاپگر',
  default: 'پیش‌فرض سیستم',
  mode: 'روش سیاه‌وسفید',
  modeText: 'متن (لبه‌های تیز)',
  modePhoto: 'تصویر (سایه‌روشن)',
  threshold: 'آستانهٔ تیرگی',
  cut: 'برش کاغذ',
  cutPartial: 'نیمه',
  cutFull: 'کامل',
  cutNone: 'بدون برش',
  feed: 'خط‌های خالی پیش از برش',
  save: 'ذخیره',
  saved: 'ذخیره شد',
  origins: 'سایت‌هایی که اجازهٔ چاپ دارند',
  originsHelp: 'هر سطر یک نشانی، مثل https://landau.ir — بدون مسیر.',
  port: 'درگاه محلی',
  portHelp: 'تغییر درگاه پس از راه‌اندازی دوبارهٔ برنامه اعمال می‌شود.',
  autostart: 'اجرا هنگام ورود به ویندوز',
  language: 'زبان',
  when: 'زمان',
  state: 'وضعیت',
  rows: 'ارتفاع (نقطه)',
  error: 'خطا',
  noJobs: 'هنوز کاری چاپ نشده است.',
  SPOOLED: 'به صف چاپ ویندوز رسید',
  SENT: 'به چاپگر فرستاده شد',
  SANDBOXED: 'در پوشهٔ آزمایشی ذخیره شد',
  FAILED: 'چاپ نشد',
  'windows-spooler': 'چاپگر نصب‌شده در ویندوز',
  'cups-raw': 'صف CUPS',
  device: 'فایل دستگاه',
  network: 'شبکه (درگاه ۹۱۰۰)',
  sandbox: 'پوشهٔ آزمایشی (بدون چاپگر)',
  problem: 'مشکل',
  lastJobs: 'آخرین کارها',
  retry: 'دوباره',
}

type Key = keyof typeof fa

const en: Record<Key, string> = {
  app: 'Thermal Printer',
  overview: 'Overview',
  printers: 'Printers',
  jobs: 'Jobs',
  settings: 'Settings',
  guide: 'Guide',
  listening: 'Listening at',
  notReady: 'No printer is chosen yet',
  chooseOne: 'Choose a printer',
  printer: 'Printer',
  width: 'Paper width',
  mm58: '58 mm (384 dots)',
  mm80: '80 mm (576 dots)',
  testPage: 'Print the test page',
  persianSample: 'Print a Persian sample',
  find: 'Find printers',
  noneFound: 'No printer found. Connect the USB printer and install it in Windows, or enter a network address by hand.',
  manual: 'Or enter one by hand',
  kind: 'Connection',
  name: 'Name or address',
  use: 'Use this printer',
  default: 'System default',
  mode: 'Black and white',
  modeText: 'Text (sharp edges)',
  modePhoto: 'Photo (shades)',
  threshold: 'Darkness threshold',
  cut: 'Paper cut',
  cutPartial: 'Partial',
  cutFull: 'Full',
  cutNone: 'No cut',
  feed: 'Blank lines before the cut',
  save: 'Save',
  saved: 'Saved',
  origins: 'Sites allowed to print',
  originsHelp: 'One per line, like https://landau.ir — no path.',
  port: 'Local port',
  portHelp: 'A port change applies after the app restarts.',
  autostart: 'Start at login',
  language: 'Language',
  when: 'When',
  state: 'State',
  rows: 'Height (dots)',
  error: 'Error',
  noJobs: 'Nothing has printed yet.',
  SPOOLED: 'Accepted by the Windows print queue',
  SENT: 'Sent to the printer',
  SANDBOXED: 'Saved to the sandbox folder',
  FAILED: 'Not printed',
  'windows-spooler': 'Printer installed in Windows',
  'cups-raw': 'CUPS queue',
  device: 'Device file',
  network: 'Network (port 9100)',
  sandbox: 'Sandbox folder (no printer)',
  problem: 'Problem',
  lastJobs: 'Latest jobs',
  retry: 'Retry',
}

const lang = ref<'fa' | 'en'>('fa')

export function useT() {
  const setLang = (next: 'fa' | 'en') => {
    lang.value = next
    localStorage.setItem('tp-lang', next)
    document.documentElement.lang = next
    document.documentElement.dir = next === 'fa' ? 'rtl' : 'ltr'
  }
  if (import.meta.client && !document.documentElement.dataset.langInit) {
    document.documentElement.dataset.langInit = '1'
    setLang((localStorage.getItem('tp-lang') as 'fa' | 'en') ?? 'fa')
  }
  const t = (key: Key) => (lang.value === 'fa' ? fa : en)[key] ?? key
  // Times in the reader's calendar: Jalali with Persian digits, or Gregorian in English.
  const when = (iso: string) =>
    new Intl.DateTimeFormat(lang.value === 'fa' ? 'fa-IR-u-ca-persian' : 'en-GB', {
      dateStyle: 'medium',
      timeStyle: 'medium',
      timeZone: 'Asia/Tehran',
    }).format(new Date(iso))
  const num = (n: number) => new Intl.NumberFormat(lang.value === 'fa' ? 'fa-IR' : 'en-US').format(n)
  return { t, lang, setLang, when, num }
}
