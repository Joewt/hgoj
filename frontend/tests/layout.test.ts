import { beforeEach, describe, expect, it } from 'vitest'
import {
  PUBLIC_NAV,
  PUBLIC_NAV_FLAT,
  isNavGroupActive,
  isNavLinkActive,
  isNavPathActive,
  type PublicNavGroup,
} from '@/constants/publicNav'
import {
  RESULT_DEFAULT,
  RESULT_HEIGHT_KEY,
  RESULT_MAX,
  RESULT_MIN,
  SIDEBAR_COLLAPSED_KEY,
  SPLIT_DEFAULT,
  SPLIT_MAX,
  SPLIT_MIN,
  SPLIT_RATIO_KEY,
  clampResultHeight,
  clampSplitRatio,
  defaultSidebarCollapsed,
  readResultHeight,
  readSidebarCollapsed,
  readSplitRatio,
  readStoredNumber,
  writeResultHeight,
  writeSidebarCollapsed,
  writeSplitRatio,
} from '@/utils/problemLayout'

function group(key: string): PublicNavGroup {
  const found = PUBLIC_NAV.find((item) => item.key === key)
  if (!found) throw new Error(`missing nav group: ${key}`)
  return found
}

describe('v3.21.0 public navigation', () => {
  it('exposes exactly four primary entries with the confirmed children', () => {
    expect(PUBLIC_NAV.map((item) => item.key)).toEqual([
      'problems',
      'contests',
      'community',
      'status',
    ])
    expect(group('problems').children.map((child) => child.to)).toEqual(['/problems', '/lists'])
    expect(group('contests').children.map((child) => child.to)).toEqual(['/contests', '/ranklist'])
    expect(group('community').children).toEqual([])
    expect(group('status').children).toEqual([])
    expect(group('problems').activePrefixes).toEqual(['/problems', '/lists'])
    expect(group('contests').activePrefixes).toEqual(['/contests', '/ranklist'])
    expect(group('status').activePrefixes).toEqual(['/status', '/submissions'])
  })

  it('exposes seven flat entries for large screens', () => {
    expect(PUBLIC_NAV_FLAT.map((item) => item.key)).toEqual([
      'home',
      'problems',
      'lists',
      'contests',
      'discussions',
      'ranklist',
      'status',
    ])
    expect(PUBLIC_NAV_FLAT.map((item) => item.to)).toEqual([
      '/',
      '/problems',
      '/lists',
      '/contests',
      '/discussions',
      '/ranklist',
      '/status',
    ])
  })

  it('highlights the flat entry for nested routes', () => {
    const flat = (key: string) => {
      const found = PUBLIC_NAV_FLAT.find((item) => item.key === key)
      if (!found) throw new Error(`missing flat nav item: ${key}`)
      return found
    }
    expect(isNavLinkActive(flat('home'), '/')).toBe(true)
    expect(isNavLinkActive(flat('home'), '/problems')).toBe(false)
    expect(isNavLinkActive(flat('problems'), '/problems/1001')).toBe(true)
    expect(isNavLinkActive(flat('lists'), '/lists/9')).toBe(true)
    expect(isNavLinkActive(flat('contests'), '/contests/12')).toBe(true)
    expect(isNavLinkActive(flat('discussions'), '/discussions/8')).toBe(true)
    expect(isNavLinkActive(flat('ranklist'), '/ranklist')).toBe(true)
    expect(isNavLinkActive(flat('status'), '/submissions/42')).toBe(true)
  })

  it('highlights the parent group for nested routes', () => {
    expect(isNavGroupActive(group('problems'), '/problems/1001')).toBe(true)
    expect(isNavGroupActive(group('problems'), '/lists/9')).toBe(true)
    expect(isNavGroupActive(group('problems'), '/contests/1')).toBe(false)
    expect(isNavGroupActive(group('contests'), '/contests/12')).toBe(true)
    expect(isNavGroupActive(group('contests'), '/ranklist')).toBe(true)
    expect(isNavGroupActive(group('community'), '/discussions/8')).toBe(true)
    expect(isNavGroupActive(group('status'), '/status')).toBe(true)
    expect(isNavGroupActive(group('status'), '/submissions/42')).toBe(true)
  })

  it('matches child paths exactly or by path prefix', () => {
    expect(isNavPathActive('/problems', '/problems')).toBe(true)
    expect(isNavPathActive('/problems', '/problems/1001')).toBe(true)
    expect(isNavPathActive('/problems', '/problemset')).toBe(false)
    expect(isNavPathActive('/status', '/submissions/42')).toBe(false)
    expect(isNavPathActive('/lists', '/lists/3')).toBe(true)
  })
})

describe('v3.21.0 problem layout preferences', () => {
  beforeEach(() => {
    localStorage.clear()
  })

  it('clamps split ratio to 28–70 with a 52 default', () => {
    expect(clampSplitRatio(52)).toBe(52)
    expect(clampSplitRatio(10)).toBe(SPLIT_MIN)
    expect(clampSplitRatio(90)).toBe(SPLIT_MAX)
    expect(clampSplitRatio(Number.NaN)).toBe(SPLIT_DEFAULT)
  })

  it('clamps result height to 20–44 with a 32 default', () => {
    expect(clampResultHeight(32)).toBe(32)
    expect(clampResultHeight(1)).toBe(RESULT_MIN)
    expect(clampResultHeight(90)).toBe(RESULT_MAX)
    expect(clampResultHeight(Number.NaN)).toBe(RESULT_DEFAULT)
  })

  it('reads and writes split / result preferences with clamping', () => {
    writeSplitRatio(80)
    expect(localStorage.getItem(SPLIT_RATIO_KEY)).toBe(String(SPLIT_MAX))
    expect(readSplitRatio()).toBe(SPLIT_MAX)

    writeSplitRatio(10)
    expect(readSplitRatio()).toBe(SPLIT_MIN)

    writeResultHeight(10)
    expect(localStorage.getItem(RESULT_HEIGHT_KEY)).toBe(String(RESULT_MIN))
    expect(readResultHeight()).toBe(RESULT_MIN)

    writeResultHeight(90)
    expect(readResultHeight()).toBe(RESULT_MAX)
  })

  it('falls back to the default when storage is missing or invalid', () => {
    expect(readSplitRatio()).toBe(SPLIT_DEFAULT)
    expect(readResultHeight()).toBe(RESULT_DEFAULT)

    localStorage.setItem(SPLIT_RATIO_KEY, 'not-a-number')
    localStorage.setItem(RESULT_HEIGHT_KEY, '')
    expect(readSplitRatio()).toBe(SPLIT_DEFAULT)
    expect(readResultHeight()).toBe(RESULT_DEFAULT)

    expect(readStoredNumber('missing-key', 12, 0, 100)).toBe(12)
    localStorage.setItem('bounded-key', '120')
    expect(readStoredNumber('bounded-key', 12, 0, 100)).toBe(100)
  })
})

describe('v3.22.0 problem sidebar preference', () => {
  beforeEach(() => {
    localStorage.clear()
  })

  it('defaults to expanded at >=1280px and collapsed below', () => {
    expect(defaultSidebarCollapsed(1440)).toBe(false)
    expect(defaultSidebarCollapsed(1280)).toBe(false)
    expect(defaultSidebarCollapsed(1279)).toBe(true)
    expect(defaultSidebarCollapsed(1024)).toBe(true)
    expect(defaultSidebarCollapsed(768)).toBe(true)
    expect(defaultSidebarCollapsed(Number.NaN)).toBe(true)
  })

  it('prefers an explicit stored value over the viewport default', () => {
    expect(readSidebarCollapsed(1440)).toBe(false)
    expect(readSidebarCollapsed(1024)).toBe(true)

    localStorage.setItem(SIDEBAR_COLLAPSED_KEY, '1')
    expect(readSidebarCollapsed(1440)).toBe(true)

    localStorage.setItem(SIDEBAR_COLLAPSED_KEY, '0')
    expect(readSidebarCollapsed(1024)).toBe(false)
  })

  it('ignores invalid stored values and falls back to the viewport default', () => {
    localStorage.setItem(SIDEBAR_COLLAPSED_KEY, 'yes')
    expect(readSidebarCollapsed(1440)).toBe(false)
    expect(readSidebarCollapsed(1024)).toBe(true)
  })

  it('writes only explicit 1 / 0 flags', () => {
    writeSidebarCollapsed(true)
    expect(localStorage.getItem(SIDEBAR_COLLAPSED_KEY)).toBe('1')
    writeSidebarCollapsed(false)
    expect(localStorage.getItem(SIDEBAR_COLLAPSED_KEY)).toBe('0')
  })
})
