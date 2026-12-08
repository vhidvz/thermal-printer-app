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
const { t } = useT()
const shell = useShell()

const routes = [
  { path: 'GET /api/v1/health', what: 'State and printers' },
  { path: 'POST /api/v1/print', what: 'Print a PNG' },
  { path: 'POST /api/v1/test', what: 'The test page' },
  { path: 'GET /api/v1/printers', what: 'Printers on this machine' },
  { path: 'GET /api/v1/printers/status', what: 'State of the configured printers' },
  { path: 'GET /api/v1/jobs', what: 'The job history' },
]

const sections = {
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
}
</script>
