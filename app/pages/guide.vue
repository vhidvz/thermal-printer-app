<script setup lang="ts">
const { t, lang } = useT()
const api = useApi()
const base = ref('http://127.0.0.1:14380')
onMounted(async () => (base.value = await api.base()))
const example = computed(
  () => `const res = await fetch('${base.value}/api/v1/print', {
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify({
    image: canvas.toDataURL('image/png'), // the receipt, drawn at the paper's width
    job_id: 'C-140509-7F3K',              // a repeat within 10 minutes prints nothing
    drawer: true,                         // optional: open the cash drawer
  }),
})
const job = await res.json() // { state: 'SPOOLED' | 'SENT' | 'SANDBOXED' | 'FAILED', error }`,
)
</script>

<template>
  <article class="max-w-3xl leading-8">
    <h1 class="mb-6 text-2xl font-bold">{{ t('guide') }}</h1>
    <template v-if="lang === 'fa'">
      <p>این برنامه چاپگر حرارتی فروشگاه را به صفحه‌های وب، مثل لاندا، وصل می‌کند. صفحه رسید را خودش به شکل یک تصویر می‌کشد و برای این برنامه می‌فرستد؛ برنامه همان تصویر را با فرمان‌های ESC/POS چاپ می‌کند، پس حروف فارسی دقیقاً همان‌طور چاپ می‌شوند که مرورگر کشیده است.</p>
      <h2 class="mt-6 font-semibold">راه‌اندازی</h2>
      <ol class="list-decimal ps-6">
        <li>چاپگر USB را وصل کنید و درایور آن را در ویندوز نصب کنید.</li>
        <li>در «چاپگرها» آن را پیدا و انتخاب کنید و عرض کاغذ را (۵۸ یا ۸۰ میلی‌متر) تعیین کنید.</li>
        <li>«چاپ صفحهٔ آزمایشی» و «چاپ نمونهٔ فارسی» را امتحان کنید.</li>
        <li>نخستین بار که لاندا رسید چاپ می‌کند، مرورگر کروم ممکن است بپرسد آیا اجازهٔ دسترسی به دستگاه‌های شبکهٔ محلی داده شود؛ «اجازه دادن» را بزنید.</li>
      </ol>
      <h2 class="mt-6 font-semibold">برای برنامه‌نویس‌ها</h2>
    </template>
    <template v-else>
      <p>This app connects the shop's thermal printer to web pages such as Landau. The page draws the receipt as an image and sends it here; the app prints that image with ESC/POS commands, so Persian text prints exactly as the browser drew it.</p>
      <h2 class="mt-6 font-semibold">Setup</h2>
      <ol class="list-decimal ps-6">
        <li>Connect the USB printer and install its driver in Windows.</li>
        <li>Find and choose it under Printers, and set the paper width (58 or 80 mm).</li>
        <li>Try the test page and the Persian sample.</li>
        <li>The first time Landau prints, Chrome may ask whether the site may reach devices on the local network: choose Allow.</li>
      </ol>
      <h2 class="mt-6 font-semibold">For developers</h2>
    </template>
    <pre class="panel mt-3 overflow-x-auto text-xs leading-6" dir="ltr"><code>{{ example }}</code></pre>
    <p class="mt-3 text-sm" dir="ltr"><a class="underline" :href="`${base}/api/docs`" target="_blank">{{ base }}/api/docs</a> — OpenAPI</p>
  </article>
</template>
