export default {
  title: '头像审核',
  subtitle: '审核用户上传的自定义头像；通过后立即在全站生效。',
  status: { pending: '待审核', approved: '已通过', rejected: '已驳回', canceled: '已取消', all: '全部' },
  filters: { search: '搜索用户名或昵称' },
  columns: { preview: '预览', user: '用户', status: '状态', submittedAt: '提交时间', reviewedAt: '审核时间', note: '理由' },
  actions: { approve: '通过', reject: '驳回' },
  reject: { title: '驳回头像', reason: '驳回理由（可选）' },
  messages: {
    approved: '已通过并全站生效',
    approveFailed: '审核失败',
    rejected: '已驳回并通知用户',
    rejectFailed: '驳回失败',
  },
}
