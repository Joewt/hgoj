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
      return jsonError(
        503,
        'backend_unconfigured',
        '后端服务暂未连接（请检查 API_UPSTREAM 配置）',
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
      return jsonError(500, 'invalid_upstream_config', 'API_UPSTREAM 不是合法的 URL')
    }

    // 边缘侧校验同源 Origin，再改写为上游 Origin 以通过 hgoj-api 的 verify_csrf(Origin == Host)
    const reqOrigin = request.headers.get('Origin')
    if (reqOrigin && reqOrigin !== incomingUrl.origin) {
      return jsonError(403, 'csrf_invalid', '非法跨域请求来源')
    }

    const targetUrl = new URL(incomingUrl.pathname + incomingUrl.search, upstreamBase)
    const headers = new Headers(request.headers)
    // 移除入站 Host（避免同 Zone 下回环路由至前端域名），交由 fetch 根据 targetUrl 自动设置 Host: api.hgoj.ac
    headers.delete('host')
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
      const resp = await fetch(targetUrl.toString(), init)
      // 当后端源站尚未部署或 DNS 尚未解析时（Cloudflare 520-530 HTML 错误页），统一转为前端可识别的 JSON 错误
      if (resp.status >= 520 && resp.status <= 530) {
        console.error(
          JSON.stringify({
            level: 'warn',
            event: 'upstream_origin_unreachable',
            status: resp.status,
            upstream: upstreamBase.origin,
            path: incomingUrl.pathname,
          }),
        )
        return jsonError(
          503,
          'backend_unavailable',
          `后端服务 (${upstreamBase.host}) 尚未部署或暂不可达`,
        )
      }
      return resp
    } catch (err) {
      console.error(
        JSON.stringify({
          level: 'error',
          event: 'upstream_fetch_failed',
          method,
          upstream: upstreamBase.origin,
          path: incomingUrl.pathname,
          error: err instanceof Error ? err.message : String(err),
        }),
      )
      return jsonError(
        503,
        'backend_unavailable',
        `后端服务 (${upstreamBase.host}) 尚未部署或暂不可达`,
      )
    }
  },
}
