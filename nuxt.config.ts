import tailwindcss from '@tailwindcss/vite'

// Tauri expects a fully static frontend: SSR is off and `nuxt generate` writes .output/public,
// which tauri.conf.json's frontendDist points at.
export default defineNuxtConfig({
  compatibilityDate: '2026-08-01',
  ssr: false,
  devtools: { enabled: false },
  css: [
    '@fontsource-variable/vazirmatn',
    '@fontsource-variable/fraunces',
    '@fontsource-variable/space-grotesk',
    '@fontsource-variable/jetbrains-mono',
    '~/assets/css/main.css',
  ],
  vite: {
    plugins: [tailwindcss()],
    clearScreen: false,
    server: { strictPort: true },
    envPrefix: ['VITE_', 'TAURI_'],
  },
  devServer: { host: '127.0.0.1', port: 14381 },
  app: {
    head: {
      title: 'Thermal Printer',
      htmlAttrs: { lang: 'fa', dir: 'rtl' },
      meta: [{ name: 'viewport', content: 'width=device-width, initial-scale=1' }],
    },
  },
  telemetry: false,
})
