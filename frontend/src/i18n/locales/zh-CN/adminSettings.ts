export default {
  title: '站点设置',
  subtitle: '配置站点名称、注册开放开关、图形验证码与邮箱验证策略',
  fields: {
    siteName: '站点名称',
    registrationEnabled: '开放用户自主注册',
    captchaEnabled: '登录/注册启用图形验证码',
    emailVerificationRequired: '注册需验证邮箱',
  },
  mailNotConfiguredWarning:
    '当前后端尚未配置外部发信通道（仅启用本地日志 Console 通道）。在生产环境开启注册邮箱验证前，请先配置 SMTP 或阿里云邮件推送等发信通道。',
  save: '保存配置',
  saved: '站点设置已保存',
}
