export default {
  title: '批量重判',
  subtitle: '按单条提交、题目或比赛将记录重置为 queued 重新判题',
  form: {
    scope: '重判范围',
    targetId: '目标 ID',
    targetIdPlaceholder: '输入提交 ID / 题目 ID / 比赛 ID',
  },
  scope: {
    submission: '单条提交',
    problem: '整道题目',
    contest: '整场比赛',
  },
  actions: {
    submit: '立即重判',
  },
  hints: {
    invalidId: '请输入有效的正整数 ID',
    requestFailed: '重判请求失败',
    success: '已将 {count} 条提交重新加入判题队列',
    failed: '重判失败',
  },
}
