export default {
  title: '站点设置',
  subtitle: '配置站点名称、注册开放开关、人机验证方式与邮箱验证策略',
  fields: {
    siteName: '站点名称',
    registrationEnabled: '开放用户自主注册',
    captchaProvider: '登录/注册人机验证方式',
    captchaProviderHint:
      '三选一互斥：不启用、图形验证码或 Cloudflare Turnstile；启用后将同时保护登录、注册与发送邮箱验证码接口。',
    emailVerificationRequired: '注册需验证邮箱',
    ranklistExcludeStaff: '全站排行榜排除管理员与教师',
    ranklistExcludeStaffHint: '开启后，全站刷题榜与竞赛 Rating 榜仅统计普通学生用户（User 角色）。',
    avatarProvider: '用户头像来源',
    avatarProviderHint: '根据用户邮箱哈希（SHA-256）从 Gravatar 兼容服务加载头像，未设置时显示本地默认图案头像；外部服务只会收到邮箱哈希。国内访问建议使用 Cravatar。',
  },
  captchaModes: {
    none: '不启用',
    image: '图形验证码',
    turnstile: 'Cloudflare Turnstile',
  },
  turnstileNotConfiguredWarning:
    '后端尚未配置 Cloudflare Turnstile 环境变量（TURNSTILE_SITE_KEY 与 TURNSTILE_SECRET_KEY，生产建议同时设置 TURNSTILE_ALLOWED_HOSTNAMES），配置完成后方可切换启用。',
  turnstileConfiguredHint: '后端已配置 Turnstile 密钥，可直接切换启用。',
  mailNotConfiguredWarning:
    '当前后端尚未配置外部发信通道（仅启用本地日志 Console 通道）。在生产环境开启注册邮箱验证前，请先配置 SMTP 或阿里云邮件推送等发信通道。',
  save: '保存配置',
  saved: '站点设置已保存',
  avatarModes: {
    cravatar: 'Cravatar（推荐）',
    gravatar: 'Gravatar',
    none: '关闭外部头像',
  },
}
