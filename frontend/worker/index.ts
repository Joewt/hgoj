import type { WorkerEnv } from '../cloudflare.config'

function jsonError(status: number, code: string, message: string): Response {
  return new Response(JSON.stringify({ error: { code, message } }), {
    status,
    headers: {
      'content-type': 'application/json; charset=utf-8',
      'cache-control': 'no-store',
    },
  })
}

export default {
  async fetch(request: Request, env: WorkerEnv): Promise<Response> {
    const incomingUrl = new URL(request.url)

    // 非 /api/* 请求交由 Workers Static Assets 托管（含 SPA history fallback）
    if (!incomingUrl.pathname.startsWith('/api/')) {
      return env.ASSETS.fetch(request)
    }

    const upstreamRaw = env.API_UPSTREAM?.trim() ?? ''
    if (!upstreamRaw) {
      console.log(
        JSON.stringify({
          level: 'warn',
          event: 'api_upstream_unconfigured',
          method: request.method,
          path: incomingUrl.pathname,
        }),
      )
      return jsonError(
        503,
        'backend_unconfigured',
        '后端服务暂未连接（请在 Cloudflare 环境变量中设置 API_UPSTREAM）',
      )
    }

    let upstreamBase: URL
    try {
      upstreamBase = new URL(upstreamRaw)
    } catch {
      console.error(
        JSON.stringify({
          level: 'error',
          event: 'invalid_api_upstream',
          upstream: upstreamRaw,
        }),
      )
      return jsonError(500, 'invalid_upstream_config', 'API_UPSTREAM 环境变量不是合法的 URL')
    }

    // 边缘侧校验同源 Origin，再改写为上游 Origin 以通过 hgoj-api 的 verify_csrf(Origin == Host)
    const reqOrigin = request.headers.get('Origin')
    if (reqOrigin && reqOrigin !== incomingUrl.origin) {
      return jsonError(403, 'csrf_invalid', '非法跨域请求来源')
    }

    const targetUrl = new URL(incomingUrl.pathname + incomingUrl.search, upstreamBase)
    const headers = new Headers(request.headers)
    if (reqOrigin) {
      headers.set('Origin', upstreamBase.origin)
    }

    const clientIp = request.headers.get('CF-Connecting-IP')
    if (clientIp) {
      headers.set('X-Real-IP', clientIp)
      headers.set('X-Forwarded-For', clientIp)
    }
    headers.set('X-Forwarded-Proto', incomingUrl.protocol.replace(':', ''))

    const method = request.method.toUpperCase()
    const hasBody = method !== 'GET' && method !== 'HEAD'
    const init: RequestInit & { duplex?: 'half' } = {
      method,
      headers,
      redirect: 'manual',
    }
    if (hasBody && request.body) {
      init.body = request.body
      init.duplex = 'half'
    }

    try {
      return await fetch(targetUrl.toString(), init)
    } catch (err) {
      console.error(
        JSON.stringify({
          level: 'error',
          event: 'upstream_fetch_failed',
          method,
          path: incomingUrl.pathname,
          error: err instanceof Error ? err.message : String(err),
        }),
      )
      return jsonError(502, 'bad_gateway', '无法连接后端服务，请检查 API_UPSTREAM 是否可达')
    }
  },
}
