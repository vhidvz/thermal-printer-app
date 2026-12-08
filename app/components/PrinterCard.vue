<template>
  <div class="glass p-5">
    <div class="flex items-start justify-between gap-3">
      <div class="min-w-0">
        <p class="truncate text-base font-medium text-paper" dir="auto">{{ printer.label || printer.id }}</p>
        <p class="mt-1 flex flex-wrap items-center gap-x-2 text-xs text-paper-mute">
          <span class="font-mono ltr">{{ printer.id }}</span>
          <span aria-hidden="true">·</span>
          <span>{{ t(printer.kind) }}</span>
          <span aria-hidden="true">·</span>
          <span class="tabular">{{ printer.width_dots }} {{ t('width').toLowerCase() }}</span>
        </p>
      </div>
      <StatusPill
        v-if="status"
        :tone="statusTone"
        :label="t(status)"
      />
    </div>

    <div class="mt-4 flex flex-wrap gap-2">
      <button type="button" class="btn-primary text-xs" :disabled="busy" @click="$emit('test')">
        {{ busy ? t('testRunning') : t('testPage') }}
      </button>
      <button type="button" class="btn-ghost text-xs" :disabled="busy" @click="$emit('sample')">
        {{ busy ? t('sampleRunning') : t('sample') }}
      </button>
      <button type="button" class="btn-ghost text-xs" :disabled="busy" @click="$emit('check')">
        {{ t('checkConnection') }}
      </button>
      <button type="button" class="btn-ghost text-xs" @click="$emit('edit')">{{ t('edit') }}</button>
      <button
        v-if="!isDefault"
        type="button"
        class="btn-ghost text-xs"
        @click="$emit('makeDefault')"
      >
        {{ t('makeDefault') }}
      </button>
      <button type="button" class="btn-danger text-xs" @click="$emit('remove')">
        {{ t('remove') }}
      </button>
    </div>

    <p v-if="message" class="mt-3 text-xs text-paper-mute" role="status">{{ message }}</p>
  </div>
</template>

<script setup lang="ts">
import type { NamedPrinter, PrinterStatus } from '~/composables/useApi'

const props = withDefaults(
  defineProps<{
    printer: NamedPrinter
    status?: PrinterStatus
    isDefault?: boolean
    busy?: boolean
    message?: string
  }>(),
  { status: 'unknown', isDefault: false, busy: false, message: '' },
)

defineEmits<{
  test: []
  sample: []
  check: []
  edit: []
  makeDefault: []
  remove: []
}>()

const { t } = useT()
const statusTone = computed(() => {
  switch (props.status) {
    case 'ready':
      return 'ok' as const
    case 'paper-out':
    case 'cover-open':
    case 'offline':
      return 'danger' as const
    default:
      return 'muted' as const
  }
})
</script>
