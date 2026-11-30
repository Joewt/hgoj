export interface CatalogEntry {
  /** 后端种子数据的默认中文名称，用于判断管理员是否已重命名 */
  zh: string
  /** 语言包中的键 */
  key: string
}

/** 内置题库分区（按 slug 匹配，管理端改名后回退显示原始名称）。 */
export const BANK_CATALOG: Record<string, CatalogEntry> = {
  main: { zh: '主题库', key: 'catalog.banks.main' },
  intro: { zh: '入门与课程', key: 'catalog.banks.intro' },
  contest: { zh: '竞赛真题', key: 'catalog.banks.contest' },
}

/** 内置标签大类（按中文名匹配，后台新增/改名的大类回退显示原始名称）。 */
export const TAG_GROUP_CATALOG: Record<string, CatalogEntry> = {
  基础算法: { zh: '基础算法', key: 'catalog.tagGroups.algorithms' },
  数据结构: { zh: '数据结构', key: 'catalog.tagGroups.dataStructures' },
  动态规划: { zh: '动态规划', key: 'catalog.tagGroups.dynamicProgramming' },
  搜索: { zh: '搜索', key: 'catalog.tagGroups.search' },
  图论: { zh: '图论', key: 'catalog.tagGroups.graph' },
  数学与数论: { zh: '数学与数论', key: 'catalog.tagGroups.math' },
  字符串与几何: { zh: '字符串与几何', key: 'catalog.tagGroups.stringGeometry' },
  其他: { zh: '其他', key: 'catalog.tagGroups.other' },
}

/** 内置算法标签（按 slug 匹配，管理端改名后回退显示原始名称）。 */
export const TAG_CATALOG: Record<string, CatalogEntry> = {
  simulation: { zh: '模拟', key: 'catalog.tags.simulation' },
  enumeration: { zh: '枚举', key: 'catalog.tags.enumeration' },
  sorting: { zh: '排序', key: 'catalog.tags.sorting' },
  'prefix-sum': { zh: '前缀和', key: 'catalog.tags.prefixSum' },
  difference: { zh: '差分', key: 'catalog.tags.difference' },
  'binary-search': { zh: '二分', key: 'catalog.tags.binarySearch' },
  greedy: { zh: '贪心', key: 'catalog.tags.greedy' },
  'divide-and-conquer': { zh: '分治', key: 'catalog.tags.divideAndConquer' },
  'two-pointers': { zh: '双指针', key: 'catalog.tags.twoPointers' },
  'high-precision': { zh: '高精度', key: 'catalog.tags.highPrecision' },
  stack: { zh: '栈', key: 'catalog.tags.stack' },
  'monotonic-stack': { zh: '单调栈', key: 'catalog.tags.monotonicStack' },
  'monotonic-queue': { zh: '单调队列', key: 'catalog.tags.monotonicQueue' },
  dsu: { zh: '并查集', key: 'catalog.tags.dsu' },
  'fenwick-tree': { zh: '树状数组', key: 'catalog.tags.fenwickTree' },
  'segment-tree': { zh: '线段树', key: 'catalog.tags.segmentTree' },
  heap: { zh: '堆/优先队列', key: 'catalog.tags.heap' },
  'hash-table': { zh: '哈希表', key: 'catalog.tags.hashTable' },
  dp: { zh: '动态规划', key: 'catalog.tags.dp' },
  knapsack: { zh: '背包 DP', key: 'catalog.tags.knapsack' },
  'interval-dp': { zh: '区间 DP', key: 'catalog.tags.intervalDp' },
  'sequence-dp': { zh: '序列 DP', key: 'catalog.tags.sequenceDp' },
  'string-dp': { zh: '字符串 DP', key: 'catalog.tags.stringDp' },
  bfs: { zh: 'BFS', key: 'catalog.tags.bfs' },
  dfs: { zh: 'DFS', key: 'catalog.tags.dfs' },
  backtracking: { zh: '回溯', key: 'catalog.tags.backtracking' },
  graph: { zh: '图论', key: 'catalog.tags.graph' },
  'shortest-path': { zh: '最短路', key: 'catalog.tags.shortestPath' },
  mst: { zh: '最小生成树', key: 'catalog.tags.mst' },
  'topo-sort': { zh: '拓扑排序', key: 'catalog.tags.topoSort' },
  math: { zh: '数学', key: 'catalog.tags.math' },
  'number-theory': { zh: '数论', key: 'catalog.tags.numberTheory' },
  'prime-sieve': { zh: '素数筛', key: 'catalog.tags.primeSieve' },
  'fast-pow': { zh: '快速幂', key: 'catalog.tags.fastPow' },
  matrix: { zh: '矩阵加速', key: 'catalog.tags.matrix' },
  string: { zh: '字符串', key: 'catalog.tags.string' },
  kmp: { zh: 'KMP', key: 'catalog.tags.kmp' },
  geometry: { zh: '计算几何', key: 'catalog.tags.geometry' },
}