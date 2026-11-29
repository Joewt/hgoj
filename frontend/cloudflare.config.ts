import { bindings, defineConfig, defineWorker, type InferEnv, type UnwrapConfig } from 'cf/config'

export const worker = defineWorker({
  name: 'hgoj-web',
  compatibilityDate: '2026-11-29',
  compatibilityFlags: ['nodejs_compat'],
  entrypoint: './worker/index.ts',
  workersDev: true,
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
    API_UPSTREAM: bindings.text(process.env.API_UPSTREAM ?? ''),
  },
})

export type WorkerEnv = InferEnv<UnwrapConfig<typeof worker>>

export default defineConfig({
  worker,
})
