export default {
  title: 'Avatar review',
  subtitle: 'Review user-uploaded avatars. Approved avatars apply site-wide immediately.',
  status: { pending: 'Pending', approved: 'Approved', rejected: 'Rejected', canceled: 'Canceled', all: 'All' },
  filters: { search: 'Search username or nickname' },
  columns: { preview: 'Preview', user: 'User', status: 'Status', submittedAt: 'Submitted', reviewedAt: 'Reviewed', note: 'Note' },
  actions: { approve: 'Approve', reject: 'Reject' },
  reject: { title: 'Reject avatar', reason: 'Reason (optional)' },
  messages: {
    approved: 'Approved and applied site-wide',
    approveFailed: 'Review failed',
    rejected: 'Rejected and user notified',
    rejectFailed: 'Rejection failed',
  },
}
