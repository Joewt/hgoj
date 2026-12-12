import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import AutoImport from 'unplugin-auto-import/vite'
import Components from 'unplugin-vue-components/vite'
import { ElementPlusResolver } from 'unplugin-vue-components/resolvers'
import { cloudflare } from '@cloudflare/vite-plugin'
import { fileURLToPath, URL } from 'node:url'

const enableCloudflare =
  process.env.CLOUDFLARE_VITE_FORCE_BUILD_OUTPUT === 'true' || process.env.CF_BUILD === '1'

export default defineConfig({
  plugins: [
    vue(),
    AutoImport({
      resolvers: [ElementPlusResolver({ importStyle: 'css' })],
      dts: false,
    }),
    Components({
      resolvers: [ElementPlusResolver({ importStyle: 'css' })],
      dts: false,
    }),
    ...(enableCloudflare ? cloudflare() : []),
  ],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            {
              name: 'vue-core',
              test: /node_modules\/(vue|vue-router|pinia|vue-i18n|@vue|@intlify)\//,
              priority: 30,
            },
            {
              name: 'codemirror',
              test: /node_modules\/(@codemirror|codemirror|@lezer|style-mod|w3c-keyname|crelt)\//,
              priority: 25,
            },
            {
              name: 'markdown',
              test: /node_modules\/(markdown-it|katex|dompurify|entities|linkify-it|mdurl|uc\.micro)\//,
              priority: 20,
            },
            {
              name: 'element-plus',
              test: /node_modules\/(element-plus|@element-plus|@popperjs|async-validator|dayjs|lodash-es)\//,
              priority: 15,
            },
          ],
        },
      },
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
