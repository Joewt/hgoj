import { bindings, defineConfig, defineWorker, type InferEnv, type UnwrapConfig } from 'cf/config'

const DEFAULT_WORKER_NAME = 'hgoj-web'
const DEFAULT_DOMAINS = ['hgoj.ac', 'www.hgoj.ac']
const DEFAULT_API_UPSTREAM = 'https://api.hgoj.ac'

const workerName = process.env.CLOUDFLARE_WORKER_NAME?.trim() || DEFAULT_WORKER_NAME

const customDomainsRaw = process.env.CLOUDFLARE_CUSTOM_DOMAIN?.trim()
const domains = customDomainsRaw
  ? customDomainsRaw
      .split(',')
      .map((d) => d.trim())
      .filter(Boolean)
  : DEFAULT_DOMAINS

const apiUpstream = process.env.API_UPSTREAM?.trim() || DEFAULT_API_UPSTREAM

export const worker = defineWorker({
  name: workerName,
  compatibilityDate: '2026-11-29',
  compatibilityFlags: ['nodejs_compat'],
  entrypoint: './worker/index.ts',
  workersDev: true,
  domains,
  assets: {
    notFoundHandling: 'single-page-application',
    runWorkerFirst: ['/api/*'],
  },
  observability: {
    enabled: true,
    headSamplingRate: 1,
    logs: {
      enabled: true,
      headSamplingRate: 1,
      invocationLogs: true,
    },
    traces: {
      enabled: true,
      headSamplingRate: 0.1,
    },
  },
  env: {
    ASSETS: bindings.assets(),
    API_UPSTREAM: bindings.text(apiUpstream),
  },
})

export type WorkerEnv = InferEnv<UnwrapConfig<typeof worker>>

export default defineConfig({
  worker,
})
