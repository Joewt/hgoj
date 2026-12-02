export default {
  title: '站点设置',
  subtitle: '配置站点名称、注册开放开关、人机验证方式与邮箱验证策略',
  fields: {
    siteName: '站点名称',
    registrationEnabled: '开放用户自主注册',
    captchaProvider: '登录/注册人机验证方式',
    captchaProviderHint:
      '三选一互斥：不启用、图形验证码或 Cloudflare Turnstile；启用后将同时保护登录、注册与发送邮箱验证码接口。',
    emailVerificationRequired: '限制未验证邮箱用户操作',
    emailVerificationRequiredHint:
      '注册不再强制邮箱验证码，新用户默认未验证。开启后，未验证普通用户需在个人中心完成邮箱验证（+1 积分）方可进行公开题提交/自测、评论、修改资料及题单收藏（比赛核心链路始终豁免）；自助找回密码始终仅限已验证邮箱。',
    ranklistExcludeStaff: '全站排行榜排除管理员与教师',
    ranklistExcludeStaffHint: '开启后，全站刷题榜与竞赛 Rating 榜仅统计普通学生用户（User 角色）。',
    avatarProvider: '用户头像来源',
    avatarProviderHint: '根据用户邮箱哈希（SHA-256）从 Gravatar 兼容服务加载头像，未设置时显示本地默认图案头像；外部服务只会收到邮箱哈希。国内访问建议使用 Cravatar。',
    passkeyEnabled: '启用通行密钥（Passkey / WebAuthn）登录',
    passkeyEnabledHint:
      '开启后，登录页展示通行密钥一键登录入口（豁免人机验证），已验证邮箱的用户可在个人中心绑定多设备通行密钥。',
  },
  passkeySectionTitle: '通行密钥（Passkey）运行环境',
  passkeyStatusConfigured: '环境变量已就绪',
  passkeyStatusUnconfigured: '未配置环境变量',
  passkeyRpIdLabel: 'RP ID',
  passkeyOriginsLabel: '允许来源（Origins）',
  passkeyNotConfiguredWarning:
    '后端尚未配置 WEBAUTHN_RP_ID 与 WEBAUTHN_RP_ORIGINS 环境变量，通行密钥功能已自动降级隐藏。请在部署环境中配置并重启 API 后再启用。',
  passkeyRpIdImmutableTip:
    '运维提醒：用户绑定通行密钥后切勿更改 WEBAUTHN_RP_ID，否则历史已绑定的通行密钥将全部失效。',
  manageMyPasskeys: '管理我的通行密钥',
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
