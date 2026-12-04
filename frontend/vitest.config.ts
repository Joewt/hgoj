import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath, URL } from 'node:url'

export default defineConfig({
  plugins: [vue()],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  test: {
    environment: 'jsdom',
    globals: false,
    setupFiles: ['./tests/setup.ts'],
    include: ['tests/**/*.test.ts'],
    coverage: {
      provider: 'v8',
      reporter: ['text', 'json-summary'],
      include: [
        'worker/**/*.ts',
        'src/api/client.ts',
        'src/utils/**/*.ts',
        'src/constants/**/*.ts',
        'src/i18n/*.ts',
        'src/stores/**/*.ts',
        'src/composables/**/*.ts',
        'src/router/**/*.ts',
        'src/views/profile/menu.ts',
        'src/views/profile/usePointsProgress.ts',
        'src/components/**/*.vue',
      ],
      exclude: ['src/api/schema.d.ts', 'src/env.d.ts'],
    },
  },
})
