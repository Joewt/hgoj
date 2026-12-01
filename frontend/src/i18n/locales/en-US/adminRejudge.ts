export default {
  title: 'Batch Rejudge',
  subtitle: 'Reset records to queued and rejudge by submission, problem, or contest',
  form: {
    scope: 'Rejudge Scope',
    targetId: 'Rejudge Target',
    targetIdPlaceholder: 'Enter submission ID / problem ID / contest ID',
  },
  scope: {
    submission: 'Single Submission',
    problem: 'Entire Problem',
    contest: 'Entire Contest',
  },
  preview: {
    title: 'Selected Target Preview',
    problemStats: '{submissions} submissions · {accepted} accepted',
    contestStats: '{count} problems · {start} ~ {end}',
    submissionMeta: "{nickname} ({'@'}{username}) · {language} · {time}",
  },
  confirm: {
    title: 'Confirm Batch Rejudge',
    problemMessage: 'Rejudge ALL submissions for problem #{id} “{title}”? This may temporarily consume significant judge capacity.',
    contestMessage: 'Rejudge ALL submissions for contest #{id} “{title}”? This may temporarily consume significant judge capacity.',
    confirmButton: 'Confirm Rejudge',
  },
  actions: {
    submit: 'Rejudge Now',
  },
  hints: {
    invalidId: 'Please select a valid rejudge target first',
    requestFailed: 'Rejudge request failed',
    success: 'Re-queued {count} submissions for judging',
    failed: 'Rejudge failed',
  },
}
