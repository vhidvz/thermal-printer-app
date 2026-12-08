<template>
  <div>
    <PageHeader :kicker="t('access')" :title="t('origins')" :lede="t('accessLede')">
      <template #actions>
        <button type="button" class="btn-ghost" @click="openDocs">{{ t('apiDocs') }}</button>
      </template>
    </PageHeader>

    <GlassCard class="mb-6">
      <SectionHead :title="t('origins')" :note="`${origins.length}`" />
      <p class="mb-4 text-xs leading-relaxed text-paper-mute">{{ t('originsHelp') }}</p>

      <ul v-if="origins.length" class="mb-4 divide-y divide-white/5">
        <li v-for="origin in origins" :key="origin" class="flex items-center justify-between gap-3 py-2.5">
          <span class="font-mono text-sm text-paper ltr">{{ origin }}</span>
          <button type="button" class="btn-danger text-xs" @click="removeOrigin(origin)">{{ t('remove') }}</button>
        </li>
      </ul>

      <form class="flex flex-wrap items-end gap-3" @submit.prevent="addOrigin">
        <label class="min-w-[240px] flex-1">
          <span class="data-label mb-1 block">{{ t('addOrigin') }}</span>
          <input
            v-model.trim="draft"
            class="field ltr"
            dir="ltr"
            :placeholder="t('originPlaceholder')"
            autocomplete="off"
          />
        </label>
        <button type="submit" class="btn-primary" :disabled="!draft">{{ t('add') }}</button>
      </form>
      <p v-if="error" class="mt-3 text-xs text-danger" role="alert">{{ error }}</p>
    </GlassCard>

    <GlassCard class="mb-6">
      <SectionHead :title="t('snippet')" />
      <p class="mb-4 text-xs leading-relaxed text-paper-mute">{{ t('snippetHelp') }}</p>
      <CommandBox :command="fetchSnippet" label="JavaScript" />
      <div class="mt-4">
        <CommandBox :command="curlSnippet" label="curl" />
      </div>
    </GlassCard>

    <GlassCard>
      <SectionHead :title="t('guide')" />
      <p class="text-sm leading-relaxed text-paper-dim">{{ t('chromeNote') }}</p>
      <button type="button" class="btn-ghost mt-4 text-xs" @click="openDocs">{{ t('openDocs') }}</button>
    </GlassCard>
  </div>
</template>

<script setup lang="ts">
const { t } = useT()
const shell = useShell()
const store = useSettings()

const draft = ref('')
const error = ref('')

const origins = computed(() => store.settings.value?.allowed_origins ?? [])

const fetchSnippet = computed(
  () => `const res = await fetch('${shell.apiBase.value}/api/v1/print', {
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify({
    image: canvas.toDataURL('image/png'), // the receipt, drawn at the paper's width
    job_id: 'C-140509-7F3K',
  }),
})
const job = await res.json()`,
)

const curlSnippet = computed(
  () => `curl -H 'content-type: application/json' \\
  -d "{\\"image\\":\\"$(base64 -w0 receipt.png)\\"}" \\
  ${shell.apiBase.value}/api/v1/print`,
)

function valid(origin: string) {
  return /^https?:\/\/[^/\s]+$/.test(origin)
}

async function addOrigin() {
  error.value = ''
  const origin = draft.value.replace(/\/+$/, '')
  if (!valid(origin)) {
    error.value = t('invalidOrigin')
    return
  }
  const input = store.input()
  if (!input) return
  if (!input.allowed_origins.includes(origin)) input.allowed_origins.push(origin)
  try {
    await store.save(input)
    draft.value = ''
    toast('ok', t('saved'))
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  }
}

async function removeOrigin(origin: string) {
  const input = store.input()
  if (!input) return
  input.allowed_origins = input.allowed_origins.filter((item) => item !== origin)
  try {
    await store.save(input)
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  }
}

async function openDocs() {
  await openExternal(`${shell.apiBase.value}/api/docs`)
}

onMounted(() => store.refresh())
</script>
