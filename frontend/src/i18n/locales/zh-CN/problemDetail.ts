export default {
  header: {
    contestLink: '← 比赛 #{id} / {label}',
  },
  tabs: {
    statement: '题面',
    discussion: '讨论',
  },
  favorite: {
    add: '加入收藏',
    remove: '取消收藏',
    loginRequired: '请先登录后收藏题目',
    added: '已加入我的收藏',
    removed: '已取消收藏',
  },
  lists: {
    addTo: '加入题单',
    loginRequired: '请先登录后管理题单',
    addFailed: '加入失败',
    removeFailed: '移出失败',
  },
  layout: {
    stack: '切换上下布局',
    split: '切换左右分栏',
  },
  meta: {
    timeLimit: '时间限制：{value} ms',
    memoryLimit: '内存限制：{value} MB',
    accepted: '通过：{accepted} / {total}',
    specialJudge: 'Special Judge',
    source: '来源：{source}',
  },
  statement: {
    description: '题目描述',
    inputFormat: '输入格式',
    outputFormat: '输出格式',
    samples: '样例',
    sampleInput: '输入',
    sampleOutput: '输出',
    hint: '提示',
  },
  tags: {
    reveal: '点击查看算法标签 ({count})',
    label: '算法标签：',
  },
  toolbar: {
    resetTemplate: '重置模板',
    customRun: '在线自测',
    submit: '提交代码 (⌘↵)',
    submitLogin: '登录后提交',
  },
  live: {
    fetchingData: '正在同步测试数据...',
    compiling: '正在编译代码...',
    runningCase: '正在评测测试点 ({done} / {total})...',
    casesFinished: '已完成 {done} 个测试点...',
    judging: '正在判题中...',
    waiting: '正在等待判题节点实时回报...',
  },
  copy: {
    failed: '复制失败',
  },
  run: {
    noCode: '请输入代码后再运行',
    requestFailed: '自测请求失败',
    failed: '自测运行失败',
  },
  submit: {
    noCode: '请输入代码后再提交',
    failed: '提交失败',
  },
  customRun: {
    inputLabel: '自定义输入 (stdin)',
    fillSample: '填入样例',
    run: '运行自测',
    inputPlaceholder: '输入测试数据...',
    outputLabel: '程序输出 (stdout / stderr)',
    emptyHint: '点击「运行自测」将在隔离沙箱中编译并运行当前代码（不计入提交记录）。',
    running: '正在沙箱中运行自测...',
    emptyOutput: '(无标准输出)',
  },
  drawer: {
    submitResult: '提交结果',
    viewDetail: '查看完整详情 →',
    notSubmitted: '尚未提交代码，请点击右上角「提交代码」。',
  },
  listDialog: {
    title: '加入我的题单',
    empty: '暂无个人题单，请先点击星标收藏或前往题单广场新建。',
    problemCount: '{count} 题',
    manageAll: '管理全部题单',
    done: '完成',
  },
}
