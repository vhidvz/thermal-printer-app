<template>
  <div>
    <PageHeader :kicker="t('guide')" :title="t('guide')" :lede="sections.lede" />

    <div class="space-y-6">
      <GlassCard v-for="section in sections.items" :key="section.title">
        <SectionHead :title="section.title" />
        <div class="space-y-2 text-sm leading-relaxed text-paper-dim">
          <p v-for="(paragraph, index) in section.body" :key="index">{{ paragraph }}</p>
        </div>
        <ul v-if="section.list" class="mt-3 list-disc space-y-1 ps-5 text-sm text-paper-dim">
          <li v-for="(line, index) in section.list" :key="index">{{ line }}</li>
        </ul>
        <div v-if="section.table" class="mt-4 overflow-x-auto">
          <table class="w-full text-start text-xs">
            <thead>
              <tr class="border-b hairline text-paper-mute">
                <th v-for="head in section.table.head" :key="head" class="pb-2 pe-4 text-start font-medium">{{ head }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(row, index) in section.table.rows" :key="index" class="border-b border-white/[0.04]">
                <td v-for="(cell, cellIndex) in row" :key="cellIndex" class="py-2 pe-4" :class="cellIndex === 1 || cellIndex === 2 ? 'font-mono ltr' : ''">
                  {{ cell }}
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <div v-if="section.code" class="mt-4">
          <CommandBox :command="section.code" />
        </div>
      </GlassCard>

      <GlassCard>
        <SectionHead :title="t('api')" :note="shell.host.value" />
        <div class="overflow-x-auto">
          <table class="w-full text-start text-xs">
            <thead>
              <tr class="border-b hairline text-paper-mute">
                <th class="pb-2 pe-4 text-start font-medium">{{ t('api') }}</th>
                <th class="pb-2 text-start font-medium">{{ t('about') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="route in routes" :key="route.path" class="border-b border-white/[0.04]">
                <td class="py-2 pe-4 font-mono ltr">{{ route.path }}</td>
                <td class="py-2">{{ route.what }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </GlassCard>
    </div>
  </div>
</template>

<script setup lang="ts">
const { t, lang } = useT()
const shell = useShell()

const routes = computed(() =>
  lang.value === 'fa'
    ? [
        { path: 'GET /api/v1/health', what: 'وضعیت و چاپگرها' },
        { path: 'POST /api/v1/print', what: 'چاپ یک PNG' },
        { path: 'POST /api/v1/test', what: 'صفحهٔ آزمایشی' },
        { path: 'GET /api/v1/printers', what: 'چاپگرهای این دستگاه' },
        { path: 'GET /api/v1/printers/status', what: 'وضعیت چاپگرهای تنظیم‌شده' },
        { path: 'GET /api/v1/jobs', what: 'تاریخچهٔ کارها' },
      ]
    : [
        { path: 'GET /api/v1/health', what: 'State and printers' },
        { path: 'POST /api/v1/print', what: 'Print a PNG' },
        { path: 'POST /api/v1/test', what: 'The test page' },
        { path: 'GET /api/v1/printers', what: 'Printers on this machine' },
        { path: 'GET /api/v1/printers/status', what: 'State of the configured printers' },
        { path: 'GET /api/v1/jobs', what: 'The job history' },
      ],
)

const sections = computed(() =>
  lang.value === 'fa'
    ? {
        lede: 'نصب، اتصال، عیب‌یابی و به‌روزرسانی — با نشانی واقعی همین دستگاه.',
        items: [
          {
            title: 'نصب',
            body: [
              'ویندوز: فایل NSIS را از صفحهٔ انتشارها بگیرید و نصب کنید؛ برنامه با ورود کاربر بالا می‌آید و در سینی می‌ماند.',
              'لینوکس: AppImage پیشنهادی است. آن را اجرا کنید و از تنظیمات، «نصب در منوی برنامه‌ها» را بزنید. بستهٔ deb و rpm هم ساخته می‌شود و مدیر بسته خودش میان‌بر می‌سازد.',
            ],
          },
          {
            title: 'اتصال',
            body: ['نوع اتصال را از جدول زیر انتخاب کنید. عرض کاغذ ۵۸ میلی‌متر ۳۸۴ نقطه و ۸۰ میلی‌متر ۵۷۶ نقطه است.'],
            table: {
              head: ['اتصال', 'نامی که وارد می‌کنید', 'پاسخ'],
              rows: [
                ['چاپگر نصب‌شده در ویندوز', 'نام چاپگر', 'SPOOLED'],
                ['صف CUPS', 'نام صف', 'SPOOLED'],
                ['فایل دستگاه', '/dev/usb/lp0', 'SENT'],
                ['سریال', 'COM3 یا /dev/ttyUSB0', 'SENT'],
                ['شبکه', '192.168.1.50:9100', 'SENT'],
                ['پوشهٔ آزمایشی', 'یک پوشه', 'SANDBOXED'],
              ],
            },
          },
          {
            title: 'کارها و وضعیت',
            body: [
              'SPOOLED یعنی صف پذیرفت؛ SENT یعنی همهٔ بایت‌ها رفت؛ SANDBOXED یعنی در پوشه ماند؛ FAILED یعنی چاپ نشد و دلیلش در کار آمده.',
              'وضعیت کاغذ و درپوش فقط روی شبکه و سریال خوانده می‌شود؛ spooler و CUPS و فایل دستگاه «نامعلوم» می‌مانند و هرگز «آماده» گفته نمی‌شود.',
            ],
          },
          {
            title: 'دسترسی سایت‌ها',
            body: [
              'فقط نشانی‌های فهرست «دسترسی سایت‌ها» می‌توانند چاپ کنند؛ بقیه با ۴۰۳ رد می‌شوند.',
              'بار اول کروم برای دسترسی به دستگاه محلی اجازه می‌پرسد؛ Allow را بزنید.',
            ],
          },
          {
            title: 'به‌روزرسانی',
            body: [
              'به‌روزرسانی امضاشده است و از GitHub می‌آید. پیش از نصب، صف چاپ باید خالی شود؛ نسخهٔ قبلی AppImage کنار فایل با پسوند .previous می‌ماند.',
              'برای بستهٔ deb یا rpm، خودتان با مدیر بسته به‌روزرسانی کنید؛ برنامه فقط نسخهٔ تازه را اعلام می‌کند.',
            ],
          },
          {
            title: 'بازیابی و عیب‌یابی',
            list: [
              'درگاه اشغال است: در تنظیمات درگاه دیگری بگذارید و «اکنون اعمال کن» را بزنید.',
              'فایل تنظیمات خراب است: نسخهٔ .broken کنارش می‌ماند و تنظیمات پیش‌فرض موقتاً به کار می‌رود.',
              'رمز را فراموش کرده‌اید: بخش auth را در settings.json بردارید (راهنما همین را می‌گوید).',
              'کاغذ تمام یا درپوش باز: وضعیت چاپگر را ببینید؛ اگر «نامعلوم» است چاپگر پاسخ نمی‌دهد.',
              'USB پس از خواب وصل نمی‌شود: چاپگر را دوباره وصل یا ویندوز را ری‌استارت کنید.',
            ],
          },
          {
            title: 'حالت بی‌پنجره',
            body: ['printd همان API است بدون پنجره؛ برای سرویس کاربری systemd یا ترمینال.'],
            code: 'printd --settings /path/to/settings.json',
          },
        ],
      }
    : {
        lede: 'Install, connect, troubleshoot and update — with this machine’s real addresses.',
        items: [
          {
            title: 'Install',
            body: [
              'Windows: download the NSIS installer from Releases; the app starts with the user and waits in the tray.',
              'Linux: the AppImage is recommended. Run it, then use Settings → Add to the applications menu. deb and rpm are also built; the package manager writes the launcher.',
            ],
          },
          {
            title: 'Connections',
            body: ['Pick the connection below. 58 mm paper is 384 dots; 80 mm is 576.'],
            table: {
              head: ['Connection', 'Name to enter', 'Answer'],
              rows: [
                ['Printer installed in Windows', 'its Windows name', 'SPOOLED'],
                ['CUPS queue', 'the queue name', 'SPOOLED'],
                ['Device file', '/dev/usb/lp0', 'SENT'],
                ['Serial', 'COM3 or /dev/ttyUSB0', 'SENT'],
                ['Network', '192.168.1.50:9100', 'SENT'],
                ['Sandbox folder', 'a folder', 'SANDBOXED'],
              ],
            },
          },
          {
            title: 'Jobs and state',
            body: [
              'SPOOLED means the spooler accepted it; SENT means every byte went; SANDBOXED means it stayed in the folder; FAILED carries its reason.',
              'Paper and cover state are read over network and serial only; spooler, CUPS and a device file report unknown — never ready.',
            ],
          },
          {
            title: 'Allowed sites',
            body: [
              'Only the addresses on the Allowed sites screen may print; everything else is refused with 403.',
              'The first time, Chrome asks whether the page may reach a local device — choose Allow.',
            ],
          },
          {
            title: 'Updating',
            body: [
              'Updates are signed and come from GitHub. The queue must be quiet; the previous AppImage stays beside the file as .previous.',
              'For deb or rpm, update with the package manager; the app only announces the version.',
            ],
          },
          {
            title: 'Recovery',
            list: [
              'Port in use: set another port and press Apply now.',
              'Corrupt settings: a .broken copy is kept and defaults are used until you save.',
              'Forgotten password: remove the auth block from settings.json (the Guide says so).',
              'Out of paper or cover open: check the printer state; unknown means it does not answer.',
              'USB after sleep: reconnect the printer or restart Windows.',
            ],
          },
          {
            title: 'Headless',
            body: ['printd is the same API without a window, for a systemd user service or a terminal.'],
            code: 'printd --settings /path/to/settings.json',
          },
        ],
      },
)
</script>
