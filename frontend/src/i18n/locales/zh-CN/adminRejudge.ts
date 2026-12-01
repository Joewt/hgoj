export default {
  title: '批量重判',
  subtitle: '按单条提交、题目或比赛将记录重置为 queued 重新判题',
  form: {
    scope: '重判范围',
    targetId: '重判目标',
    targetIdPlaceholder: '输入提交 ID / 题目 ID / 比赛 ID',
  },
  scope: {
    submission: '单条提交',
    problem: '整道题目',
    contest: '整场比赛',
  },
  preview: {
    title: '已选重判目标预览',
    problemStats: '累计提交 {submissions} 次 · 通过 {accepted} 次',
    contestStats: '共 {count} 道赛题 · {start} ~ {end}',
    submissionMeta: "{nickname} ({'@'}{username}) · {language} · {time}",
  },
  confirm: {
    title: '高危批量重判确认',
    problemMessage: '确定要重判题目 #{id}「{title}」下的全部提交吗？该操作可能短暂占用大量判题资源。',
    contestMessage: '确定要重判比赛 #{id}「{title}」下的全部提交吗？该操作可能短暂占用大量判题资源。',
    confirmButton: '确认重判',
  },
  actions: {
    submit: '立即重判',
  },
  hints: {
    invalidId: '请先选择有效的重判目标',
    requestFailed: '重判请求失败',
    success: '已将 {count} 条提交重新加入判题队列',
    failed: '重判失败',
  },
}
