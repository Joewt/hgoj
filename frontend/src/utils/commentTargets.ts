import type { CommentTargetType, DiscussionChannelItem } from '@/api/client'

/** Minimal shape shared by feed items, personal comments and admin rows. */
export interface CommentTargetRef {
  targetType: CommentTargetType
  targetId: number
  targetTitle?: string | null
  targetSlug?: string | null
  targetAccent?: string | null
  targetAccessible?: boolean
}

export function commentTargetHref(target: CommentTargetRef): string {
  switch (target.targetType) {
    case 'global':
      return target.targetSlug
        ? `/discussions?channel=${encodeURIComponent(target.targetSlug)}`
        : '/discussions'
    case 'problem':
      return `/problems/${target.targetId}?tab=discussion`
    case 'contest':
      return `/contests/${target.targetId}?tab=discussion`
    default:
      return '/discussions'
  }
}

/** Deep link that also carries the comment anchor. */
export function commentTargetCommentHref(target: CommentTargetRef, commentId: number): string {
  return `${commentTargetHref(target)}#comment-${commentId}`
}

export function commentTargetLabelKey(type: CommentTargetType): string {
  return `comments.targets.${type}`
}

export function commentTargetDisplayName(
  target: CommentTargetRef,
  t: (key: string, named?: Record<string, unknown>) => string,
  channelName?: string | null,
): string {
  if (target.targetAccessible === false) return t('comments.targets.hidden')
  const fallback = t(commentTargetLabelKey(target.targetType))
  if (target.targetType === 'global') {
    return channelName ? t('comments.targets.channelTag', { name: channelName }) : fallback
  }
  const prefix = target.targetType === 'problem' ? 'P' : 'C'
  return target.targetTitle ? `${prefix}${target.targetId} · ${target.targetTitle}` : `${prefix}${target.targetId}`
}

export function commentTargetAccentColor(accent?: string | null): string {
  const allowed = ['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan']
  return accent && allowed.includes(accent) ? `var(--accent-${accent})` : 'var(--brand-primary)'
}

export function commentTargetAccentBg(accent?: string | null): string {
  const allowed = ['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan']
  return accent && allowed.includes(accent) ? `var(--accent-${accent}-bg)` : 'var(--bg-subtle)'
}

export function localizedChannelName(channel: DiscussionChannelItem, locale: string): string {
  if (locale.toLowerCase().startsWith('en') && channel.name_en.trim()) return channel.name_en
  return channel.name
}

export function localizedChannelDescription(channel: DiscussionChannelItem, locale: string): string {
  if (locale.toLowerCase().startsWith('en') && channel.description_en.trim()) {
    return channel.description_en
  }
  return channel.description
}
