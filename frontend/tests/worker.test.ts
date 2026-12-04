// @vitest-environment node
import { describe, expect, it, vi } from 'vitest'
import worker from '../worker/index'
import type { WorkerEnv } from '../cloudflare.config'

function makeEnv(overrides: Partial<WorkerEnv> = {}): WorkerEnv {
  return {
    API_UPSTREAM: 'https://api.hgoj.ac',
    ASSETS: {
      fetch: vi.fn(async () => new Response('<html>SPA</html>', { status: 200 })),
    },
    ...overrides,
  }
}

describe('Cloudflare Worker proxy & SPA router', () => {
  it('delegates non-/api/ requests to ASSETS', async () => {
    const env = makeEnv()
    const req = new Request('https://oj.hgoj.ac/problems/1001')
    const resp = await worker.fetch(req, env)

    expect(resp.status).toBe(200)
    expect(await resp.text()).toBe('<html>SPA</html>')
    expect(env.ASSETS.fetch).toHaveBeenCalledWith(req)
  })

  it('returns 503 backend_unconfigured when API_UPSTREAM is empty', async () => {
    const env = makeEnv({ API_UPSTREAM: '   ' })
    const resp = await worker.fetch(new Request('https://oj.hgoj.ac/api/v1/health'), env)

    expect(resp.status).toBe(503)
    const body = await resp.json()
    expect(body.error.code).toBe('backend_unconfigured')
  })

  it('returns 500 invalid_upstream_config when API_UPSTREAM is malformed', async () => {
    const errSpy = vi.spyOn(console, 'error').mockImplementation(() => {})
    const env = makeEnv({ API_UPSTREAM: 'not-a-valid-url' })
    const resp = await worker.fetch(new Request('https://oj.hgoj.ac/api/v1/health'), env)

    expect(resp.status).toBe(500)
    const body = await resp.json()
    expect(body.error.code).toBe('invalid_upstream_config')
    expect(errSpy).toHaveBeenCalled()
  })

  it('rejects cross-origin requests at the edge with 403 csrf_invalid', async () => {
    const env = makeEnv()
    const req = new Request('https://oj.hgoj.ac/api/v1/auth/login', {
      method: 'POST',
      headers: { Origin: 'https://evil.example.com' },
    })
    const resp = await worker.fetch(req, env)

    expect(resp.status).toBe(403)
    const body = await resp.json()
    expect(body.error.code).toBe('csrf_invalid')
  })

  it('proxies /api/ requests, rewrites Origin, strips Host, and forwards client IP', async () => {
    const fetchSpy = vi.spyOn(globalThis, 'fetch').mockResolvedValue(
      new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { 'content-type': 'application/json' },
      }),
    )

    const env = makeEnv({ API_UPSTREAM: 'https://api.hgoj.ac' })
    const req = new Request('https://oj.hgoj.ac/api/v1/submissions?page=2', {
      method: 'POST',
      headers: {
        Origin: 'https://oj.hgoj.ac',
        'CF-Connecting-IP': '203.0.113.42',
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({ problem_id: 1 }),
    })

    const resp = await worker.fetch(req, env)
    expect(resp.status).toBe(200)
    expect(fetchSpy).toHaveBeenCalledTimes(1)

    const [targetUrl, init] = fetchSpy.mock.calls[0]!
    expect(targetUrl).toBe('https://api.hgoj.ac/api/v1/submissions?page=2')
    expect(init?.method).toBe('POST')
    expect(init?.redirect).toBe('manual')
    const forwardedHeaders = init?.headers as Headers
    expect(forwardedHeaders.get('host')).toBeNull()
    expect(forwardedHeaders.get('origin')).toBe('https://api.hgoj.ac')
    expect(forwardedHeaders.get('x-real-ip')).toBe('203.0.113.42')
    expect(forwardedHeaders.get('x-forwarded-for')).toBe('203.0.113.42')
    expect(forwardedHeaders.get('x-forwarded-proto')).toBe('https')
  })

  it('converts Cloudflare 520-530 origin errors and network failures into 503 JSON', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    const env = makeEnv()

    vi.spyOn(globalThis, 'fetch').mockResolvedValueOnce(
      new Response('Origin unreachable', { status: 522 }),
    )
    const r1 = await worker.fetch(new Request('https://oj.hgoj.ac/api/v1/health'), env)
    expect(r1.status).toBe(503)
    expect((await r1.json()).error.code).toBe('backend_unavailable')

    vi.spyOn(globalThis, 'fetch').mockRejectedValueOnce(new Error('DNS failure'))
    const r2 = await worker.fetch(new Request('https://oj.hgoj.ac/api/v1/health'), env)
    expect(r2.status).toBe(503)
    expect((await r2.json()).error.code).toBe('backend_unavailable')
  })
})
