export default {
  title: '比赛',
  subtitle: '支持 ACM / ICPC、LeetCode 积分计时与 OI / IOI 多赛制实时榜单',
  table: {
    name: '比赛名称',
    duration: '时长',
    problemCount: '题数',
  },
  status: {
    notStarted: '未开始',
    running: '进行中',
    ended: '已结束',
  },
  virtual: {
    column: '虚拟赛',
    open: '开虚拟局',
    title: '虚拟赛场次',
    hint: '虚拟赛使用原赛时长，开局后 15 分钟内可加入；榜单独立且不影响正式成绩。',
    empty: '暂无场次，点击下方开启第一局。',
    members: '{count} 人',
    joined: '已加入',
    enter: '进入',
    join: '加入',
    create: '开启新局',
    createFailed: '开启虚拟局失败',
    joinFailed: '加入虚拟局失败',
  },
}
