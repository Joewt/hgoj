import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { cloudflare } from '@cloudflare/vite-plugin'
import { fileURLToPath, URL } from 'node:url'

const enableCloudflare =
  process.env.CLOUDFLARE_VITE_FORCE_BUILD_OUTPUT === 'true' || process.env.CF_BUILD === '1'

export default defineConfig({
  plugins: [vue(), ...(enableCloudflare ? cloudflare() : [])],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  server: {
    port: 5173,
    proxy: enableCloudflare
      ? undefined
      : {
          '/api': {
            target: process.env.API_UPSTREAM || 'http://127.0.0.1:8080',
            changeOrigin: false,
          },
        },
  },
})
