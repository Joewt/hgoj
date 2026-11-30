export default {
  title: 'Batch Rejudge',
  subtitle: 'Reset records to queued and rejudge by submission, problem, or contest',
  form: {
    scope: 'Rejudge Scope',
    targetId: 'Target ID',
    targetIdPlaceholder: 'Enter submission ID / problem ID / contest ID',
  },
  scope: {
    submission: 'Single Submission',
    problem: 'Entire Problem',
    contest: 'Entire Contest',
  },
  actions: {
    submit: 'Rejudge Now',
  },
  hints: {
    invalidId: 'Please enter a valid positive integer ID',
    requestFailed: 'Rejudge request failed',
    success: 'Re-queued {count} submissions for judging',
    failed: 'Rejudge failed',
  },
}
