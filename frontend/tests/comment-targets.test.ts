import { describe, expect, it } from 'vitest'
import type { CommentTargetType, DiscussionChannelItem } from '@/api/client'
import {
  commentTargetAccentBg,
  commentTargetAccentColor,
  commentTargetCommentHref,
  commentTargetDisplayName,
  commentTargetHref,
  commentTargetLabelKey,
  localizedChannelDescription,
  localizedChannelName,
  type CommentTargetRef,
} from '@/utils/commentTargets'

const ALLOWED_ACCENTS = ['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan']

function makeChannel(overrides: Partial<DiscussionChannelItem> = {}): DiscussionChannelItem {
  return {
    id: 2,
    slug: 'help',
    name: '算法求助',
    name_en: 'Q&A Help',
    description: '通用算法思想探讨与调试排错。',
    description_en: 'Algorithm concepts and debugging help.',
    accent: 'emerald',
    sort_order: 20,
    is_visible: true,
    comments_locked: false,
    comment_count: 12,
    today_count: 3,
    ...overrides,
  }
}

const channelTarget: CommentTargetRef = {
  targetType: 'global',
  targetId: 2,
  targetSlug: 'help',
  targetAccent: 'emerald',
}

describe('commentTargetHref', () => {
  it('deep-links global discussions to the channel query while keeping URL encoding', () => {
    expect(commentTargetHref(channelTarget)).toBe('/discussions?channel=help')
    expect(commentTargetHref({ ...channelTarget, targetSlug: 'a b&c' })).toBe(
      '/discussions?channel=a%20b%26c',
    )
  })

  it('falls back to the plaza root when a global target has no channel slug', () => {
    expect(commentTargetHref({ targetType: 'global', targetId: 2, targetSlug: null })).toBe('/discussions')
    expect(commentTargetHref({ targetType: 'global', targetId: 2 })).toBe('/discussions')
  })

  it('links problem and contest targets to their discussion tab', () => {
    expect(commentTargetHref({ targetType: 'problem', targetId: 1001 })).toBe(
      '/problems/1001?tab=discussion',
    )
    expect(commentTargetHref({ targetType: 'contest', targetId: 6 })).toBe('/contests/6?tab=discussion')
  })

  it('falls back to the plaza for unknown target types', () => {
    const unknown = { targetType: 'album' as unknown as CommentTargetType, targetId: 3 }
    expect(commentTargetHref(unknown)).toBe('/discussions')
  })
})

describe('commentTargetCommentHref', () => {
  it('appends the #comment-{id} anchor to the target link', () => {
    expect(commentTargetCommentHref(channelTarget, 42)).toBe('/discussions?channel=help#comment-42')
    expect(commentTargetCommentHref({ targetType: 'problem', targetId: 1001 }, 7)).toBe(
      '/problems/1001?tab=discussion#comment-7',
    )
    expect(commentTargetCommentHref({ targetType: 'contest', targetId: 6 }, 8)).toBe(
      '/contests/6?tab=discussion#comment-8',
    )
  })

  it('always anchors after the query string', () => {
    const href = commentTargetCommentHref(channelTarget, 5)
    expect(href.indexOf('?')).toBeLessThan(href.indexOf('#'))
  })
})

describe('commentTargetLabelKey', () => {
  it('maps each target type onto the comments.targets namespace', () => {
    expect(commentTargetLabelKey('problem')).toBe('comments.targets.problem')
    expect(commentTargetLabelKey('contest')).toBe('comments.targets.contest')
    expect(commentTargetLabelKey('global')).toBe('comments.targets.global')
  })
})

describe('commentTargetDisplayName', () => {
  const t = (key: string, named?: Record<string, unknown>) =>
    named ? `${key}:${JSON.stringify(named)}` : key

  it('shows the localized target label plus the real title', () => {
    expect(commentTargetDisplayName({ targetType: 'problem', targetId: 1001, targetTitle: 'A + B' }, t)).toBe(
      'P1001 · A + B',
    )
    expect(commentTargetDisplayName({ targetType: 'contest', targetId: 6, targetTitle: '11 月月赛' }, t)).toBe(
      'C6 · 11 月月赛',
    )
  })

  it('uses the #channel tag for global targets and the plain label otherwise', () => {
    expect(commentTargetDisplayName(channelTarget, t, '算法求助')).toBe(
      'comments.targets.channelTag:{"name":"算法求助"}',
    )
    expect(commentTargetDisplayName(channelTarget, t)).toBe('comments.targets.global')
    expect(commentTargetDisplayName({ targetType: 'problem', targetId: 1 }, t)).toBe('P1')
  })

  it('never leaks the title of an inaccessible target', () => {
    expect(
      commentTargetDisplayName(
        { targetType: 'problem', targetId: 1001, targetTitle: 'Secret Problem', targetAccessible: false },
        t,
      ),
    ).toBe('comments.targets.hidden')
    expect(
      commentTargetDisplayName(
        { ...channelTarget, targetAccessible: false },
        t,
        '算法求助',
      ),
    ).toBe('comments.targets.hidden')
  })
})

describe('commentTargetAccent', () => {
  it('maps every whitelisted accent onto its design token', () => {
    for (const accent of ALLOWED_ACCENTS) {
      expect(commentTargetAccentColor(accent)).toBe(`var(--accent-${accent})`)
      expect(commentTargetAccentBg(accent)).toBe(`var(--accent-${accent}-bg)`)
    }
  })

  it('falls back to the brand token for unknown or unsafe accents', () => {
    for (const accent of ['magenta', 'BLUE', 'blue; color: red', '#ff0000', '']) {
      expect(commentTargetAccentColor(accent)).toBe('var(--brand-primary)')
      expect(commentTargetAccentBg(accent)).not.toContain('--accent-')
    }
  })

  it('falls back for missing accents', () => {
    expect(commentTargetAccentColor(null)).toBe('var(--brand-primary)')
    expect(commentTargetAccentColor(undefined)).toBe('var(--brand-primary)')
    expect(commentTargetAccentBg(null)).not.toContain('--accent-')
  })
})

describe('localizedChannelName', () => {
  it('returns the bilingual name by locale', () => {
    const channel = makeChannel()
    expect(localizedChannelName(channel, 'zh-CN')).toBe('算法求助')
    expect(localizedChannelName(channel, 'en-US')).toBe('Q&A Help')
    expect(localizedChannelName(channel, 'en')).toBe('Q&A Help')
    expect(localizedChannelName(channel, 'en-GB')).toBe('Q&A Help')
  })

  it('falls back to the Chinese name when name_en is missing or blank', () => {
    expect(localizedChannelName(makeChannel({ name_en: '' }), 'en-US')).toBe('算法求助')
    expect(localizedChannelName(makeChannel({ name_en: '   ' }), 'en-US')).toBe('算法求助')
    expect(localizedChannelName(makeChannel(), 'fr-FR')).toBe('算法求助')
  })

  it('localizes descriptions with the same fallback rules', () => {
    const channel = makeChannel()
    expect(localizedChannelDescription(channel, 'zh-CN')).toBe('通用算法思想探讨与调试排错。')
    expect(localizedChannelDescription(channel, 'en-US')).toBe('Algorithm concepts and debugging help.')
    expect(localizedChannelDescription(makeChannel({ description_en: '' }), 'en-US')).toBe(
      '通用算法思想探讨与调试排错。',
    )
    expect(localizedChannelDescription(makeChannel(), 'ja-JP')).toBe('通用算法思想探讨与调试排错。')
  })
})
