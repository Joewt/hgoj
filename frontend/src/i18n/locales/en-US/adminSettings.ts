export default {
  title: 'Site settings',
  subtitle: 'Configure the site name, open registration, human verification mode and email verification',
  fields: {
    siteName: 'Site name',
    registrationEnabled: 'Allow users to register on their own',
    captchaProvider: 'Human verification for sign-in / sign-up',
    captchaProviderHint:
      'Mutually exclusive: disabled, image captcha, or Cloudflare Turnstile. When enabled, it protects sign-in, sign-up, and sending email verification codes.',
    emailVerificationRequired: 'Restrict unverified email accounts',
    emailVerificationRequiredHint:
      'Sign-up no longer requires an email code and starts unverified. When enabled, unverified standard users must verify their email in Profile Settings (+1 point) before practice submissions/runs, comments, profile edits, or problem lists (active contests are always exempted). Password recovery always requires a verified email.',
    ranklistExcludeStaff: 'Exclude admins and teachers from global ranklists',
    ranklistExcludeStaffHint: 'When enabled, both practice and rating leaderboards only include standard student accounts (User role).',
    avatarProvider: 'Avatar source',
    avatarProviderHint: 'Avatars are loaded from a Gravatar-compatible service using a SHA-256 hash of the user email; users without one get a local default avatar. The service only receives the email hash. Cravatar is recommended for mainland China.',
    passkeyEnabled: 'Enable Passkey (WebAuthn) sign-in',
    passkeyEnabledHint:
      'When enabled, the sign-in page shows a passwordless Passkey button (captcha-free), and users with verified emails can register multiple passkeys in Profile Security.',
  },
  passkeySectionTitle: 'Passkey (WebAuthn) Environment',
  passkeyStatusConfigured: 'Configured',
  passkeyStatusUnconfigured: 'Not configured',
  passkeyRpIdLabel: 'RP ID',
  passkeyOriginsLabel: 'Allowed Origins',
  passkeyNotConfiguredWarning:
    'WEBAUTHN_RP_ID and WEBAUTHN_RP_ORIGINS are not configured on the backend, so Passkeys are automatically hidden. Configure them and restart the API before enabling.',
  passkeyRpIdImmutableTip:
    'Operations note: Never change WEBAUTHN_RP_ID after users have registered passkeys, or all existing passkeys will stop working.',
  manageMyPasskeys: 'Manage my passkeys',
  captchaModes: {
    none: 'Disabled',
    image: 'Image captcha',
    turnstile: 'Cloudflare Turnstile',
  },
  turnstileNotConfiguredWarning:
    'Cloudflare Turnstile environment variables (TURNSTILE_SITE_KEY and TURNSTILE_SECRET_KEY, plus TURNSTILE_ALLOWED_HOSTNAMES in production) are not configured on the backend yet. Configure them before enabling Turnstile.',
  turnstileConfiguredHint: 'Turnstile credentials are configured on the backend and ready to enable.',
  mailNotConfiguredWarning:
    'No external mail provider is configured on the backend (currently using the local Console log provider). Configure SMTP or another mail provider before enabling this in production.',
  save: 'Save configuration',
  saved: 'Site settings saved',
  avatarModes: {
    cravatar: 'Cravatar (recommended)',
    gravatar: 'Gravatar',
    none: 'Disable external avatars',
  },
}
