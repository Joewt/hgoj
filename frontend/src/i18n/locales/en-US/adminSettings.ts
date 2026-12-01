export default {
  title: 'Site settings',
  subtitle: 'Configure the site name, open registration, image captcha and email verification',
  fields: {
    siteName: 'Site name',
    registrationEnabled: 'Allow users to register on their own',
    captchaEnabled: 'Enable image captcha for sign-in / sign-up',
    emailVerificationRequired: 'Require email verification on sign-up',
  },
  mailNotConfiguredWarning:
    'No external mail provider is configured on the backend (currently using the local Console log provider). Configure Alibaba Cloud DirectMail or another provider before enabling this in production.',
  save: 'Save configuration',
  saved: 'Site settings saved',
}
