export default {
  actions: {
    rejudge: 'Rejudge This Submission',
  },
  metrics: {
    submitter: 'Submitter',
    codeLength: 'Code Length',
  },
  progress: {
    title: 'Live Judging Progress',
    fetchingData: 'Syncing test data...',
    compiling: 'Compiling...',
    runningCase: 'Running test cases ({done} / {total})',
    casesDone: '{done} test cases completed',
    judging: 'Judging...',
    queued: 'Waiting in queue for a judge node...',
  },
  compileOutput: {
    title: 'Compile Output',
  },
  runtimeDiagnostics: {
    title: 'Runtime Diagnostics',
  },
  testcases: {
    title: 'Test Case Details ({count})',
  },
  subtasks: {
    group: 'Subtask',
    dependencySkipped: 'Skipped: dependency not satisfied',
    score: 'Score',
    summaryTitle: 'Subtask Scores',
  },
  source: {
    title: 'Submitted Source Code',
  },
  hints: {
    loadFailed: 'Failed to load submission',
    rejudgeFailed: 'Failed to rejudge',
    rejudgeQueued: 'Requeued for judging',
    sourceCopied: 'Source code copied',
  },
}
