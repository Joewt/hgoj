export default {
  actions: {
    rejudge: '重判此提交',
  },
  metrics: {
    submitter: '提交者',
    codeLength: '代码长度',
  },
  progress: {
    title: '实时判题进度',
    fetchingData: '正在同步测试数据...',
    compiling: '正在编译代码...',
    runningCase: '正在评测测试点 ({done} / {total})',
    casesDone: '已完成 {done} 个测试点',
    judging: '正在评测中...',
    queued: '排队等待判题节点...',
  },
  compileOutput: {
    title: '编译输出',
  },
  runtimeDiagnostics: {
    title: '运行诊断',
  },
  testcases: {
    title: '测试点明细 ({count})',
  },
  subtasks: {
    group: '子任务',
    dependencySkipped: '依赖未满足，未执行',
    score: '得分',
    summaryTitle: '子任务得分',
  },
  source: {
    title: '提交源码',
  },
  hints: {
    loadFailed: '加载提交记录失败',
    rejudgeFailed: '重判失败',
    rejudgeQueued: '已重新入队判题',
    sourceCopied: '源码已复制',
  },
}
