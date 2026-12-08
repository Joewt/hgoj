import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { ElMessageBox } from 'element-plus'
import { i18n } from '@/i18n'
import { api } from '@/api/client'
import appRouter from '@/router'
import { useAuthStore } from '@/stores/auth'
import { detectLocalIncludesClient, diffOutputs } from '@/utils/desktop'
import WorkbenchView from '@/views/workbench/WorkbenchView.vue'
import WorkbenchTerminal from '@/views/workbench/WorkbenchTerminal.vue'

const stubs = {
  'el-select': {
    props: ['modelValue'],
    emits: ['update:modelValue'],
    template: '<select class="stub-select" :value="modelValue"><slot /></select>',
  },
  'el-option': {
    props: ['label', 'value'],
    template: '<option :value="value">{{ label }}</option>',
  },
  'el-button': {
    props: ['disabled', 'loading', 'type'],
    emits: ['click'],
    template: '<button :disabled="disabled" @click="$emit(\'click\', $event)"><slot /></button>',
  },
  'el-button-group': { template: '<div><slot /></div>' },
  'el-input': {
    props: ['modelValue', 'type'],
    emits: ['update:modelValue'],
    template:
      '<textarea :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
  },
  'el-tag': { template: '<span class="stub-tag"><slot /></span>' },
  'el-alert': {
    props: ['title', 'description'],
    template: '<div class="stub-alert">{{ title }} {{ description }}<slot /></div>',
  },
  'el-icon': { template: '<i><slot /></i>' },
  'el-dialog': {
    props: ['modelValue'],
    template: '<div v-if="modelValue" class="stub-dialog"><slot /></div>',
  },
  'el-table': { template: '<table><slot /></table>' },
  'el-table-column': { template: '<col />' },
  MarkdownView: { props: ['content'], template: '<div class="stub-md">{{ content }}</div>' },
  ResultBadge: { props: ['status', 'result'], template: '<span class="stub-badge">{{ status }}</span>' },
  TestcaseGrid: { template: '<div class="stub-tc-grid" />' },
  SkeletonBlock: { template: '<div class="stub-skeleton" />' },
  WorkbenchEditor: {
    props: ['modelValue', 'languageCode', 'workspaceId', 'fileName', 'breakpoints'],
    emits: ['update:modelValue', 'toggle-breakpoint', 'lsp-status', 'lsp-diagnostics', 'save'],
    template: '<div class="stub-editor">{{ modelValue }}</div>',
  },
  WorkbenchTerminal: { template: '<div class="stub-terminal" />' },
  WorkbenchDebugPanel: {
    template: '<div class="stub-debug" />',
    methods: { startDebug() {}, continueRun() {}, stepOver() {}, stepInto() {}, stepOut() {} },
  },
}

const sampleProblem = {
  id: 1001,
  title: 'A + B Problem',
  statement_md: 'Compute a + b.',
  input_md: 'Two integers.',
  output_md: 'Sum.',
  sample_input: '1 2\n',
  sample_output: '3\n',
  hint_md: '',
  time_limit_ms: 1000,
  memory_limit_kb: 262144,
  is_visible: true,
  is_special_judge: false,
  difficulty: 10,
  accepted_count: 10,
  submission_count: 20,
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
}

const sampleLanguages = [
  { id: 1, code: 'cpp', name: 'C++ 17', is_enabled: true },
  { id: 2, code: 'python', name: 'Python 3', is_enabled: true },
  { id: 3, code: 'rust', name: 'Rust', is_enabled: true },
]

function makeWorkbenchRouter() {
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/workbench/problem/:problemId', name: 'workbench-problem', component: WorkbenchView },
      {
        path: '/workbench/contest/:contestId/:label',
        name: 'workbench-contest-problem',
        component: WorkbenchView,
      },
      { path: '/submissions/:id', component: { template: '<div />' } },
      { path: '/login', component: { template: '<div />' } },
    ],
  })
}

describe('workbench pure helpers', () => {
  it('detects C/C++ local quoted includes and ignores standard headers or other languages', () => {
    const src = `#include <bits/stdc++.h>\n#include "helper.h"\n  #include "algo/geo.hpp"\n#include "helper.h"\n`
    expect(detectLocalIncludesClient('cpp', src)).toEqual(['helper.h', 'algo/geo.hpp'])
    expect(detectLocalIncludesClient('c', '#include "a.h"\n')).toEqual(['a.h'])
    expect(detectLocalIncludesClient('python', '#include "a.h"\n')).toEqual([])
  })

  it('diffs outputs accurately for exact, whitespace-only, and mismatch cases', () => {
    expect(diffOutputs('1 2\n3\n', '1 2\r\n3\r\n').kind).toBe('exact')
    expect(diffOutputs('1 2  \n3\n\n', '1 2\n3').kind).toBe('whitespace')
    const mismatch = diffOutputs('1 2\n4\n', '1 2\n3\n')
    expect(mismatch.kind).toBe('mismatch')
    expect(mismatch.diffCount).toBe(1)
    expect(mismatch.rows[1]).toEqual({ line: 2, actual: '4', expected: '3', same: false })
  })
})

describe('workbench router desktopOnly guard', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    delete window.__HGOJ_DESKTOP__
    const auth = useAuthStore()
    auth.initialized = true
  })

  afterEach(() => {
    delete window.__HGOJ_DESKTOP__
  })

  it('redirects /workbench/* back to web problem pages when not in desktop mode', async () => {
    await appRouter.push('/workbench/problem/1001')
    expect(appRouter.currentRoute.value.path).toBe('/problems/1001')

    await appRouter.push('/workbench/contest/7/B')
    expect(appRouter.currentRoute.value.path).toBe('/contests/7/problems/B')
  })

  it('allows /workbench/* navigation when running inside desktop runtime', async () => {
    window.__HGOJ_DESKTOP__ = { version: '3.16.0' }
    await appRouter.push('/workbench/problem/1001')
    expect(appRouter.currentRoute.value.name).toBe('workbench-problem')
  })
})

describe('WorkbenchView behavior', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    localStorage.clear()
    window.__HGOJ_DESKTOP__ = { version: '3.16.0' }
    vi.restoreAllMocks()
  })

  afterEach(() => {
    delete window.__HGOJ_DESKTOP__
    delete window.__TAURI_INTERNALS__
  })

  it('loads public problem, migrates legacy draft, and runs local diff', async () => {
    localStorage.setItem('hgoj_draft_1001_1', 'int main(){return 0;}')
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === 'wb_init_workspace') {
        return {
          workspace_id: 'p-1001',
          root_dir: '/tmp/p-1001',
          main_file: 'main.cpp',
          files: [{ name: 'main.cpp', path: 'main.cpp', size: 21, is_main: true }],
          migrated_from_legacy: true,
        }
      }
      if (cmd === 'wb_read_file') return 'int main(){return 0;}'
      if (cmd === 'wb_write_file') return undefined
      if (cmd === 'wb_run_local') {
        return {
          compile: {
            ok: true,
            command: 'g++',
            stdout: '',
            stderr: '',
            elapsed_ms: 42,
            diagnostics: [],
            binary_path: null,
            temp_dir: null,
            fallback_to_cloud: false,
            error: null,
          },
          run: {
            exit_code: 0,
            stdout: '3\n',
            stderr: '',
            stdout_truncated: false,
            stderr_truncated: false,
            timed_out: false,
            memory_exceeded: false,
            elapsed_ms: 8,
            peak_memory_kb: 2048,
          },
        }
      }
      return undefined
    })
    window.__TAURI_INTERNALS__ = { invoke }

    vi.spyOn(api, 'GET').mockImplementation((async (path: string) => {
      if (path === '/api/v1/problems/{id}') return { data: sampleProblem, error: undefined }
      if (path === '/api/v1/languages') return { data: sampleLanguages, error: undefined }
      return { data: undefined, error: undefined }
    }) as never)

    const router = makeWorkbenchRouter()
    await router.push('/workbench/problem/1001')
    await router.isReady()

    const wrapper = mount(WorkbenchView, {
      global: { plugins: [i18n, router], stubs, directives: { loading: {} } },
    })
    await flushPromises()

    expect(wrapper.find('.wb-contest-banner').exists()).toBe(false)
    expect(invoke).toHaveBeenCalledWith(
      'wb_init_workspace',
      expect.objectContaining({
        workspaceId: 'p-1001',
        langCode: 'cpp',
        legacyDraft: 'int main(){return 0;}',
      }),
    )

    // Trigger local run from the Test tab action button
    const runBtn = wrapper.findAll('.wb-test-actions button')[0]
    await runBtn.trigger('click')
    await flushPromises()

    expect(invoke).toHaveBeenCalledWith(
      'wb_run_local',
      expect.objectContaining({ workspaceId: 'p-1001', stdinText: '1 2\n' }),
    )
    expect(wrapper.text()).toContain('3')
    expect(wrapper.text()).toContain(i18n.global.t('workbench.test.diffMatch'))
  })

  it('uses contest problem API, filters allowed languages, and warns on local includes before submit', async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === 'wb_init_workspace') {
        return {
          workspace_id: 'c-5-A',
          root_dir: '/tmp/c-5-A',
          main_file: 'main.cpp',
          files: [{ name: 'main.cpp', path: 'main.cpp', size: 30, is_main: true }],
          migrated_from_legacy: false,
        }
      }
      if (cmd === 'wb_read_file') return '#include "local.h"\nint main(){}\n'
      return undefined
    })
    window.__TAURI_INTERNALS__ = { invoke }

    const auth = useAuthStore()
    auth.initialized = true
    auth.user = {
      id: 1,
      username: 'alice',
      email: 'alice@hgoj.ac',
      email_verified: true,
      nickname: 'Alice',
      school: null,
      role: 'user',
      must_change_password: false,
      points_balance: 0,
      lifetime_points: 0,
      avatar_url: null,
      bio: null,
    }

    const getSpy = vi.spyOn(api, 'GET').mockImplementation((async (path: string) => {
      if (path === '/api/v1/contests/{id}/problems/{label}') {
        return { data: { contest_id: 5, label: 'A', problem: sampleProblem }, error: undefined }
      }
      if (path === '/api/v1/contests/{id}') {
        return {
          data: {
            contest: { id: 5, title: 'Weekly #5', allowed_language_ids: [1, 3] },
            can_manage: false,
            has_access: true,
            server_time: '2026-01-01T00:00:00Z',
          },
          error: undefined,
        }
      }
      if (path === '/api/v1/languages') return { data: sampleLanguages, error: undefined }
      return { data: undefined, error: undefined }
    }) as never)

    const postSpy = vi.spyOn(api, 'POST').mockResolvedValue({
      data: { id: 999 },
      error: undefined,
    } as never)

    const confirmSpy = vi
      .spyOn(ElMessageBox, 'confirm')
      .mockResolvedValue('confirm' as never)

    const router = makeWorkbenchRouter()
    await router.push('/workbench/contest/5/A')
    await router.isReady()

    const wrapper = mount(WorkbenchView, {
      global: { plugins: [i18n, router], stubs, directives: { loading: {} } },
    })
    await flushPromises()

    // Must never leak hidden problem via /api/v1/problems/{id}
    expect(getSpy).not.toHaveBeenCalledWith('/api/v1/problems/{id}', expect.anything())
    expect(wrapper.find('.wb-contest-banner').exists()).toBe(true)

    // Language select filtered to allowed_language_ids [1, 3]
    const options = wrapper.findAll('.wb-lang-select option')
    expect(options.length).toBe(2)

    // Click submit button (last button in .wb-actions)
    const actionButtons = wrapper.findAll('.wb-actions button')
    await actionButtons[actionButtons.length - 1].trigger('click')
    await flushPromises()

    expect(confirmSpy).toHaveBeenCalled()
    expect(postSpy).toHaveBeenCalledWith('/api/v1/submissions', {
      body: expect.objectContaining({
        problem_id: 1001,
        contest_id: 5,
        language_id: 1,
      }),
    })
  })

  it('shows on-demand toolchain download banner for uninstalled non-C/C++ language and invokes wb_install_toolchain_pack', async () => {
    localStorage.setItem('hgoj_last_lang', '2')
    let pythonInstalled = false
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === 'wb_init_workspace') {
        return {
          workspace_id: 'p-1001',
          root_dir: '/tmp/p-1001',
          main_file: 'main.py',
          files: [{ name: 'main.py', path: 'main.py', size: 12, is_main: true }],
          migrated_from_legacy: false,
        }
      }
      if (cmd === 'wb_read_file') return 'print(1)\n'
      if (cmd === 'wb_get_toolchains') {
        return {
          arch: 'darwin-aarch64',
          bundled_root: '/tmp/bundled',
          writable_root: '/tmp/writable',
          clt: { required: false, installed: true, sdk_path: null, lldb_dap_path: null },
          packs: [
            {
              pack: 'gcc',
              languages: ['c', 'cpp'],
              install_mode: 'bundled',
              estimated_size_mb: 220,
              can_uninstall: false,
              available: true,
              integrity_ok: true,
              source: 'bundled',
              local_version: 'g++ 14.2.0',
              judge_version: '14.2.0',
              version_mismatch: false,
              compiler_path: '/tmp/g++',
              lsp_path: null,
              dap_path: null,
              formatter_path: null,
              license: 'GPLv3',
              source_url: 'https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/',
              message: null,
            },
            {
              pack: 'python',
              languages: ['python'],
              install_mode: 'on_demand',
              estimated_size_mb: 65,
              can_uninstall: pythonInstalled,
              available: pythonInstalled,
              integrity_ok: true,
              source: pythonInstalled ? 'downloaded' : 'missing',
              local_version: pythonInstalled ? 'Python 3.13.5' : null,
              judge_version: '3.13.5',
              version_mismatch: false,
              compiler_path: pythonInstalled ? '/tmp/python3' : null,
              lsp_path: null,
              dap_path: null,
              formatter_path: null,
              license: 'PSF-2.0',
              source_url: 'https://www.python.org/downloads/source/',
              message: null,
            },
          ],
        }
      }
      if (cmd === 'wb_install_toolchain_pack') {
        pythonInstalled = true
        return '已校验并原子更新 python 工具链包'
      }
      return undefined
    })
    window.__TAURI_INTERNALS__ = { invoke }

    vi.spyOn(api, 'GET').mockImplementation((async (path: string) => {
      if (path === '/api/v1/problems/{id}') return { data: sampleProblem, error: undefined }
      if (path === '/api/v1/languages') return { data: sampleLanguages, error: undefined }
      return { data: undefined, error: undefined }
    }) as never)

    const router = makeWorkbenchRouter()
    await router.push('/workbench/problem/1001')
    await router.isReady()

    const wrapper = mount(WorkbenchView, {
      global: { plugins: [i18n, router], stubs, directives: { loading: {} } },
    })
    await flushPromises()

    expect(wrapper.find('.wb-ondemand-banner').exists()).toBe(true)
    const downloadBtn = wrapper.find('.wb-ondemand-actions button')
    await downloadBtn.trigger('click')
    await flushPromises()

    expect(invoke).toHaveBeenCalledWith(
      'wb_install_toolchain_pack',
      expect.objectContaining({ pack: 'python' }),
    )
    expect(wrapper.find('.wb-ondemand-banner').exists()).toBe(false)
  })

  it('closes all workbench windows on desktop logout', async () => {
    const invoke = vi.fn().mockResolvedValue(undefined)
    window.__TAURI_INTERNALS__ = { invoke }
    vi.spyOn(api, 'POST').mockResolvedValue({ data: { ok: true }, error: undefined } as never)
    vi.spyOn(api, 'GET').mockResolvedValue({
      data: { user: null, csrf_token: 'tok', site: useAuthStore().site },
      error: undefined,
    } as never)

    const auth = useAuthStore()
    await auth.logout()
    expect(invoke).toHaveBeenCalledWith('close_all_workbenches', undefined)
  })

  it('connects WorkbenchTerminal with WS ticket and reactively renders PTY output & errors', async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === 'wb_issue_ws_ticket') return 'ticket-abc-123'
      return undefined
    })
    window.__TAURI_INTERNALS__ = { invoke }

    const createdSockets: Array<{
      url: string
      binaryType: string
      readyState: number
      sent: unknown[]
      onopen: (() => void) | null
      onmessage: ((ev: { data: unknown }) => void) | null
      onerror: (() => void) | null
      onclose: (() => void) | null
      send: (data: unknown) => void
      close: () => void
    }> = []

    const OrigWebSocket = globalThis.WebSocket
    class FakeWebSocket {
      static OPEN = 1
      url: string
      binaryType = ''
      readyState = 1
      sent: unknown[] = []
      onopen: (() => void) | null = null
      onmessage: ((ev: { data: unknown }) => void) | null = null
      onerror: (() => void) | null = null
      onclose: (() => void) | null = null
      constructor(url: string) {
        this.url = url
        createdSockets.push(this)
      }
      send(data: unknown) {
        this.sent.push(data)
      }
      close() {
        this.readyState = 3
      }
    }
    vi.stubGlobal('WebSocket', FakeWebSocket)

    try {
      const wrapper = mount(WorkbenchTerminal, {
        props: { workspaceId: 'p-1001' },
        global: { plugins: [i18n], stubs },
      })
      await flushPromises()

      expect(createdSockets.length).toBe(1)
      expect(createdSockets[0].url).toContain('/desktop/ws/pty?ticket=ticket-abc-123')
      expect(wrapper.find('.term-output').text()).toBe(i18n.global.t('workbench.terminal.connecting'))

      createdSockets[0].onopen?.()
      expect(createdSockets[0].sent[0]).toContain('"workspace":"p-1001"')

      createdSockets[0].onmessage?.({ data: JSON.stringify({ type: 'ready' }) })
      await flushPromises()
      expect(wrapper.find('.term-output').text()).toBe(i18n.global.t('workbench.terminal.connected'))

      const payload = new TextEncoder().encode('\x1b[32muser@hgoj % \x1b[0mhello\r\n').buffer
      createdSockets[0].onmessage?.({ data: payload })
      await flushPromises()
      expect(wrapper.find('.term-output').text()).toContain('user@hgoj % hello')
    } finally {
      vi.stubGlobal('WebSocket', OrigWebSocket)
    }
  })
})
