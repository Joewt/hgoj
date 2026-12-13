import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { i18n, setI18nLanguage } from '@/i18n'
import { assetMarkdown, assetThumbUrl, assetUrl, formatBytes } from '@/api/assets'
import { useAuthStore } from '@/stores/auth'
import MarkdownEditor from '@/components/MarkdownEditor.vue'

describe('v3.19.0 asset helpers', () => {
  it('builds public-id URLs and markdown only', () => {
    const id = '0f8fad5b-d9cb-469f-a165-70867728950e'
    expect(assetUrl(id)).toBe(`/api/v1/assets/${id}`)
    expect(assetThumbUrl(id)).toBe(`/api/v1/assets/${id}/thumb`)
    expect(
      assetMarkdown({ public_id: id, kind: 'image', original_name: 'a.png' }),
    ).toBe(`![a.png](/api/v1/assets/${id})`)
    expect(
      assetMarkdown({ public_id: id, kind: 'attachment', original_name: 'a.zip' }),
    ).toBe(`[a.zip](/api/v1/assets/${id})`)
  })

  it('formats byte sizes across units', () => {
    expect(formatBytes(0)).toBe('0 B')
    expect(formatBytes(512)).toBe('512 B')
    expect(formatBytes(2048)).toBe('2.0 KB')
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.0 MB')
    expect(formatBytes(50 * 1024 ** 3)).toBe('50.0 GB')
  })
})

describe('MarkdownEditor', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setI18nLanguage('zh-CN')
    const auth = useAuthStore()
    auth.csrfToken = 'csrf'
    auth.user = null
  })

  function mountEditor() {
    return mount(MarkdownEditor, {
      props: { modelValue: '', purpose: 'problem', scopeId: 1 },
      global: { plugins: [ElementPlus, i18n] },
    })
  }

  it('renders a textarea with the current value', () => {
    const wrapper = mountEditor()
    const textarea = wrapper.find('textarea')
    expect(textarea.exists()).toBe(true)
    expect(wrapper.find('.editor').exists()).toBe(true)
    expect(wrapper.find('.hint').exists()).toBe(true)
  })

  it('wraps selected text with bold markers and emits model updates', async () => {
    const wrapper = mountEditor()
    const textarea = wrapper.find('textarea').element as HTMLTextAreaElement
    textarea.value = 'hello'
    textarea.setSelectionRange(0, 5)
    await wrapper.findAll('button').find((b) => b.text() === 'B')!.trigger('click')
    const emitted = wrapper.emitted('update:modelValue')
    expect(emitted).toBeTruthy()
    expect(emitted![emitted!.length - 1][0]).toContain('**')
  })

  it('switches to preview mode', async () => {
    const wrapper = mountEditor()
    const preview = wrapper.findAll('button').find((b) => b.text().includes('预览'))
    expect(preview).toBeTruthy()
    await preview!.trigger('click')
    expect(wrapper.find('textarea').exists()).toBe(false)
  })

  it('updates file input accept synchronously when switching image/attachment pickers', async () => {
    const wrapper = mountEditor()
    const input = wrapper.find('input[type="file"]').element as HTMLInputElement
    const clickSpy = vi.spyOn(input, 'click').mockImplementation(() => {})
    const attachBtn = wrapper.find('button[title="上传附件"]')
    expect(attachBtn.exists()).toBe(true)
    await attachBtn.trigger('click')
    expect(input.accept).toContain('.zip')
    expect(clickSpy).toHaveBeenCalled()
  })
})
