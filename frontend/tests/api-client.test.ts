import { beforeEach, describe, expect, it, vi } from 'vitest'
import {
  api,
  configureApiClient,
  createTimeoutSignal,
  extractApiError,
  isCsrfError,
  uploadMultipart,
} from '@/api/client'
import { setI18nLanguage } from '@/i18n'

describe('api/client', () => {
  beforeEach(() => {
    setI18nLanguage('zh-CN')
    configureApiClient({
      getCsrfToken: () => '',
      onUnauthorized: () => {},
      onSessionStale: () => {},
    })
  })

  it('detects csrf_invalid error envelopes via isCsrfError', () => {
    expect(isCsrfError({ error: { code: 'csrf_invalid' } })).toBe(true)
    expect(isCsrfError({ error: { code: 'forbidden' } })).toBe(false)
    expect(isCsrfError(null)).toBe(false)
    expect(isCsrfError('csrf_invalid')).toBe(false)
  })

  it('extracts localized errors by code, then raw message, then fallback key', () => {
    const localized = extractApiError({ error: { code: 'csrf_invalid', message: 'raw msg' } })
    expect(localized).not.toBe('raw msg')
    expect(localized.length).toBeGreaterThan(0)

    expect(extractApiError({ error: { code: 'unknown_custom_code', message: 'Custom server text' } })).toBe(
      'Custom server text',
    )
    expect(extractApiError({ message: 'Plain JS Error' })).toBe('Plain JS Error')
    expect(extractApiError(null, 'errors.fallback')).toBeTruthy()
  })

  it('creates an AbortSignal with timeout', () => {
    const signal = createTimeoutSignal(5000)
    expect(signal).toBeDefined()
    expect(signal?.aborted).toBe(false)
  })

  it('injects X-CSRF-Token on mutating requests and handles 401/csrf_invalid callbacks', async () => {
    const onUnauthorized = vi.fn()
    const onSessionStale = vi.fn()
    configureApiClient({
      getCsrfToken: () => 'tok-xyz',
      onUnauthorized,
      onSessionStale,
    })

    const mockFetch: typeof fetch = vi.fn(async (input) => {
      const req = input instanceof Request ? input : new Request(String(input))
      if (req.url.endsWith('/api/v1/health')) {
        expect(req.headers.get('X-CSRF-Token')).toBeNull()
        return new Response(JSON.stringify({ status: 'ok' }), {
          status: 200,
          headers: { 'content-type': 'application/json' },
        })
      }
      if (req.url.endsWith('/api/v1/auth/logout')) {
        expect(req.headers.get('X-CSRF-Token')).toBe('tok-xyz')
        return new Response(JSON.stringify({ error: { code: 'csrf_invalid', message: 'bad' } }), {
          status: 403,
          headers: { 'content-type': 'application/json' },
        })
      }
      return new Response(JSON.stringify({ error: { code: 'unauthorized', message: 'no' } }), {
        status: 401,
        headers: { 'content-type': 'application/json' },
      })
    })

    await api.GET('/api/v1/health', { baseUrl: 'http://localhost:3000', fetch: mockFetch })
    expect(onUnauthorized).not.toHaveBeenCalled()
    expect(onSessionStale).not.toHaveBeenCalled()

    await api.POST('/api/v1/auth/logout', { baseUrl: 'http://localhost:3000', fetch: mockFetch })
    expect(onSessionStale).toHaveBeenCalledTimes(1)

    await api.GET('/api/v1/points/me', { baseUrl: 'http://localhost:3000', fetch: mockFetch })
    expect(onUnauthorized).toHaveBeenCalledTimes(1)
    expect(mockFetch).toHaveBeenCalledTimes(3)
  })

  it('uploads multipart files with CSRF token and throws localized errors on failure', async () => {
    configureApiClient({ getCsrfToken: () => 'csrf-up' })
    const file = new File(['hello'], 'test.zip', { type: 'application/zip' })

    const fetchSpy = vi.spyOn(globalThis, 'fetch').mockResolvedValueOnce(
      new Response(JSON.stringify({ uploaded: true }), {
        status: 200,
        headers: { 'content-type': 'application/json' },
      }),
    )

    const res = await uploadMultipart<{ uploaded: boolean }>('/api/v1/upload', file)
    expect(res.uploaded).toBe(true)
    const [, init] = fetchSpy.mock.calls[0]!
    expect((init?.headers as Record<string, string>)['X-CSRF-Token']).toBe('csrf-up')
    expect(init?.body).toBeInstanceOf(FormData)

    fetchSpy.mockResolvedValueOnce(
      new Response(JSON.stringify({ error: { code: 'custom_err', message: 'Zip invalid' } }), {
        status: 400,
        headers: { 'content-type': 'application/json' },
      }),
    )
    await expect(uploadMultipart('/api/v1/upload', file)).rejects.toThrow('Zip invalid')
  })
})
