/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_SITE_BEIAN?: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}

interface HgojDesktopBridge {
  readonly version: string
}

interface TauriInternalsBridge {
  invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>
}

interface Window {
  __HGOJ_DESKTOP__?: HgojDesktopBridge
  __TAURI_INTERNALS__?: TauriInternalsBridge
}
