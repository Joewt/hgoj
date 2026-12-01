export default {
  title: '代码查重 (SIM)',
  subtitle:
    '基于 Token 归一化 5-gram Dice 相似度算法自动检测疑似雷同 AC 提交（教师仅可查看自己比赛内的记录）',
  filters: {
    contestId: '比赛 ID',
    problemId: '题目 ID',
  },
  columns: {
    similarity: '相似度',
    submission: '当前提交',
    matchedSubmission: '雷同源提交',
    problemContest: '题目 / 比赛',
    detectedAt: '检测时间',
  },
  actions: {
    compare: '并排对比',
    clawback: '追回积分',
  },
  clawback: {
    title: '查重作弊追回积分 (P{problemId})',
    targetUser: '追回对象',
    extraPenalty: '附加违规罚分（可选）',
    note: '追回原因备注',
    notePlaceholder: '如：SIM 查重相似度 {pct}%，确认抄袭',
    confirm: '确认追回',
    success: '已追回可用积分 {balance}、成长值 {lifetime}',
    failed: '追回积分失败',
  },
  compare: {
    title: '代码对比',
    titleWithSimilarity: '代码雷同对比 · 相似度 {pct}%',
    noSourcePermission: '（无权查看该提交源码）',
  },
  hints: {
    loadFailed: '加载查重记录失败',
    teacherNoContests: '你还没有创建任何比赛，创建比赛后即可在此查看该比赛的代码查重记录。',
    teacherSelectContest: '请先在右上角选择一场你创建的比赛以查看查重记录。',
  },
}
