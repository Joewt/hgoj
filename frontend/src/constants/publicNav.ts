export interface PublicNavChild {
  key: string
  labelKey: string
  to: string
}

export interface PublicNavGroup {
  key: string
  labelKey: string
  to: string
  children: PublicNavChild[]
  activePrefixes: string[]
}

export interface PublicNavLink {
  key: string
  labelKey: string
  to: string
  activePrefixes: string[]
}

/**
 * 大屏（>= 1280px）使用的 7 个扁平入口。
 * 小屏收为 PUBLIC_NAV 的 4 个主入口，移动端抽屉按 4 组展示。
 */
export const PUBLIC_NAV_FLAT: PublicNavLink[] = [
  { key: 'home', labelKey: 'nav.home', to: '/', activePrefixes: ['/'] },
  { key: 'problems', labelKey: 'nav.problems', to: '/problems', activePrefixes: ['/problems'] },
  { key: 'lists', labelKey: 'nav.lists', to: '/lists', activePrefixes: ['/lists'] },
  { key: 'contests', labelKey: 'nav.contests', to: '/contests', activePrefixes: ['/contests'] },
  {
    key: 'discussions',
    labelKey: 'nav.discussions',
    to: '/discussions',
    activePrefixes: ['/discussions'],
  },
  { key: 'ranklist', labelKey: 'nav.ranklist', to: '/ranklist', activePrefixes: ['/ranklist'] },
  {
    key: 'status',
    labelKey: 'nav.status',
    to: '/status',
    activePrefixes: ['/status', '/submissions'],
  },
]

/**
 * 公共顶部导航的 4 个主入口。
 * 子项文案复用现有 nav 命名空间；新增分组文案必须 zh-CN / en-US 同步。
 */
export const PUBLIC_NAV: PublicNavGroup[] = [
  {
    key: 'problems',
    labelKey: 'nav.problems',
    to: '/problems',
    children: [
      { key: 'problems', labelKey: 'nav.problems', to: '/problems' },
      { key: 'lists', labelKey: 'nav.lists', to: '/lists' },
    ],
    activePrefixes: ['/problems', '/lists'],
  },
  {
    key: 'contests',
    labelKey: 'nav.contests',
    to: '/contests',
    children: [
      { key: 'contests', labelKey: 'nav.contests', to: '/contests' },
      { key: 'ranklist', labelKey: 'nav.ranklist', to: '/ranklist' },
    ],
    activePrefixes: ['/contests', '/ranklist'],
  },
  {
    key: 'community',
    labelKey: 'nav.community',
    to: '/discussions',
    children: [],
    activePrefixes: ['/discussions'],
  },
  {
    key: 'status',
    labelKey: 'nav.status',
    to: '/status',
    children: [],
    activePrefixes: ['/status', '/submissions'],
  },
]

function matchesPrefix(path: string, prefix: string): boolean {
  return path === prefix || path.startsWith(`${prefix}/`)
}

/** 父项是否高亮：题库包含题单，比赛包含排名，提交包含提交详情。 */
export function isNavGroupActive(group: PublicNavGroup, path: string): boolean {
  return group.activePrefixes.some((prefix) => matchesPrefix(path, prefix))
}

/** 子项 / 移动端链接是否精确或前缀命中当前路由。 */
export function isNavPathActive(to: string, path: string): boolean {
  return matchesPrefix(path, to)
}

/** 大屏扁平入口是否命中当前路由。 */
export function isNavLinkActive(link: PublicNavLink, path: string): boolean {
  return link.activePrefixes.some((prefix) => matchesPrefix(path, prefix))
}
