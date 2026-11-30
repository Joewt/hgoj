export default {
  status: {
    running: '进行中',
    upcoming: '未开始',
    ended: '已结束',
  },
  badges: {
    private: '私有比赛',
    freeze: '赛末封榜 {minutes} 分钟',
    examMode: '考试防窥模式',
  },
  countdown: {
    toStart: '距离开始 {time}',
    remaining: '剩余时间 {time}',
    ended: '比赛已结束',
  },
  lock: {
    title: '该比赛需要参赛密码',
    description: '请输入管理员或授课教师提供的参赛密码以解锁赛题与提交权限。',
    placeholder: '请输入参赛密码',
    submit: '解锁进入',
  },
  join: {
    passwordRequired: '请输入参赛密码',
    wrongPassword: '参赛密码不正确',
    success: '验证通过，已进入比赛',
    failed: '进入比赛失败',
  },
  problems: {
    blocked: '比赛尚未开始，题目将在开赛后自动开放',
    label: '编号',
    acceptedSubmissions: '通过 / 提交',
  },
  tabs: {
    problems: '题目列表',
    scoreboard: '实时排行榜',
    submissions: '赛内提交',
  },
  scoreboard: {
    frozen: '当前榜单已封榜（仅显示封榜前提交）',
    exportCsv: '导出 CSV',
    refresh: '刷新榜单',
    rank: '排名',
    solved: '解题',
    totalScore: '总分',
    penalty: '罚时 (分)',
    empty: '暂无评测提交',
  },
  fields: {
    contestant: '选手',
  },
}
