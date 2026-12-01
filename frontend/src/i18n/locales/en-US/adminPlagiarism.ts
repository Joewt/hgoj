export default {
  title: 'Plagiarism Check (SIM)',
  subtitle:
    'Automatically flags suspiciously similar Accepted submissions using normalized token 5-gram Dice similarity (teachers can only view records from their own contests)',
  filters: {
    contestId: 'Contest ID',
    problemId: 'Problem ID',
  },
  columns: {
    similarity: 'Similarity',
    submission: 'Submission',
    matchedSubmission: 'Matched Submission',
    problemContest: 'Problem / Contest',
    detectedAt: 'Detected At',
  },
  actions: {
    compare: 'Compare Side by Side',
    clawback: 'Clawback Points',
  },
  clawback: {
    title: 'Clawback Points for Plagiarism (P{problemId})',
    targetUser: 'Target User',
    extraPenalty: 'Extra Penalty (optional)',
    note: 'Reason Note',
    notePlaceholder: 'e.g. SIM similarity {pct}%, confirmed plagiarism',
    confirm: 'Confirm Clawback',
    success: 'Clawed back {balance} balance and {lifetime} EXP',
    failed: 'Failed to clawback points',
  },
  compare: {
    title: 'Code Comparison',
    titleWithSimilarity: 'Similar Code Comparison · Similarity {pct}%',
    noSourcePermission: '(No permission to view the source of this submission)',
  },
  hints: {
    loadFailed: 'Failed to load plagiarism records',
    teacherNoContests: 'You have not created any contests yet. Create a contest to inspect plagiarism records here.',
    teacherSelectContest: 'Please select one of your contests above to view plagiarism records.',
  },
}
