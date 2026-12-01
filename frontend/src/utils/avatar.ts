/** Session-wide memo of avatar URLs that failed to load (Gravatar `d=404`), avoiding repeated requests. */
export const failedAvatarUrls = new Set<string>()

/** Mask an email for display, e.g. `zhangsan@hnit.edu.cn` → `zhan***@hnit.edu.cn`. */
export function maskEmail(email: string): string {
  const at = email.indexOf('@')
  if (at <= 0) return email
  const name = email.slice(0, at)
  const keep = name.length <= 2 ? name.slice(0, 1) : name.slice(0, Math.min(4, name.length - 1))
  return `${keep}***${email.slice(at)}`
}
