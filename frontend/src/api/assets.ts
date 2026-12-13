import { api, extractApiError, type Schemas } from './client'

export type AssetUploadResult = Schemas['AssetUploadResponse']
export type AvatarStatus = Schemas['AvatarStatusResponse']
export type AdminAssetItem = Schemas['AdminAssetItem']
export type AssetUsageResponse = Schemas['AssetUsageResponse']

export type AssetPurpose = 'problem' | 'announcement' | 'contest' | 'global'

function errorFromBody(body: unknown, fallback: string): Error {
  const envelope = body as { error?: { code?: string; message?: string } } | null
  if (envelope?.error?.code) {
    return new Error(extractApiError(envelope as never, fallback))
  }
  return new Error(fallback)
}

/** Multipart upload with progress via XHR (openapi-fetch does not expose upload progress). */
export function uploadAsset(
  file: File,
  options: { purpose?: AssetPurpose; scopeId?: number | null; csrfToken: string; onProgress?: (percent: number) => void },
  fallbackMessage = 'upload failed',
): Promise<AssetUploadResult> {
  return new Promise((resolve, reject) => {
    const form = new FormData()
    form.append('file', file, file.name)
    if (options.purpose) form.append('purpose', options.purpose)
    if (options.scopeId != null) form.append('scope_id', String(options.scopeId))

    const xhr = new XMLHttpRequest()
    xhr.open('POST', '/api/v1/assets')
    xhr.withCredentials = true
    xhr.setRequestHeader('X-CSRF-Token', options.csrfToken)
    xhr.upload.onprogress = (event) => {
      if (event.lengthComputable && options.onProgress) {
        options.onProgress(Math.round((event.loaded / event.total) * 100))
      }
    }
    xhr.onerror = () => reject(new Error(fallbackMessage))
    xhr.onload = () => {
      let body: unknown = null
      try {
        body = JSON.parse(xhr.responseText)
      } catch {
        body = null
      }
      if (xhr.status >= 200 && xhr.status < 300) {
        resolve(body as AssetUploadResult)
      } else {
        reject(errorFromBody(body, fallbackMessage))
      }
    }
    xhr.send(form)
  })
}

export function uploadAvatar(
  file: File,
  csrfToken: string,
  fallbackMessage = 'profile.avatar.uploadFailed',
): Promise<Schemas['AvatarUploadResponse']> {
  return new Promise((resolve, reject) => {
    const form = new FormData()
    form.append('file', file, file.name)
    const xhr = new XMLHttpRequest()
    xhr.open('POST', '/api/v1/users/me/avatar')
    xhr.withCredentials = true
    xhr.setRequestHeader('X-CSRF-Token', csrfToken)
    xhr.onerror = () => reject(new Error(fallbackMessage))
    xhr.onload = () => {
      let body: unknown = null
      try {
        body = JSON.parse(xhr.responseText)
      } catch {
        body = null
      }
      if (xhr.status >= 200 && xhr.status < 300) {
        resolve(body as Schemas['AvatarUploadResponse'])
      } else {
        reject(errorFromBody(body, fallbackMessage))
      }
    }
    xhr.send(form)
  })
}

export function assetUrl(publicId: string): string {
  return `/api/v1/assets/${publicId}`
}

export function assetThumbUrl(publicId: string): string {
  return `/api/v1/assets/${publicId}/thumb`
}

export function assetMarkdown(item: Pick<AssetUploadResult, 'public_id' | 'kind' | 'original_name'>): string {
  const label = item.original_name.replace(/[[\]]/g, '')
  const url = assetUrl(item.public_id)
  return item.kind === 'image' ? `![${label}](${url})` : `[${label}](${url})`
}

export async function fetchAssetUsage(): Promise<AssetUsageResponse> {
  const { data, error } = await api.GET('/api/v1/admin/assets/usage')
  if (error || !data) throw new Error(extractApiError(error, 'common.hints.loadFailed'))
  return data
}

export function formatBytes(bytes: number | null | undefined): string {
  const value = Math.max(0, bytes ?? 0)
  if (value < 1024) return `${value} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let size = value / 1024
  let index = 0
  while (size >= 1024 && index < units.length - 1) {
    size /= 1024
    index += 1
  }
  return `${size.toFixed(size >= 100 ? 0 : 1)} ${units[index]}`
}
