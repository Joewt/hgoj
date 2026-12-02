import {
  browserSupportsWebAuthn,
  startAuthentication,
  startRegistration,
  type AuthenticationResponseJSON,
  type PublicKeyCredentialCreationOptionsJSON,
  type PublicKeyCredentialRequestOptionsJSON,
  type RegistrationResponseJSON,
} from '@simplewebauthn/browser'

/**
 * Returns true when the current browsing context supports WebAuthn / Passkeys.
 * Automatically returns false on non-HTTPS origins (except localhost) or legacy browsers.
 */
export function isPasskeySupported(): boolean {
  if (typeof window === 'undefined') return false
  if (!window.isSecureContext) return false
  return browserSupportsWebAuthn()
}

/**
 * Returns true when the error indicates the user dismissed or cancelled the OS/browser
 * WebAuthn prompt (e.g. pressing Esc or closing Apple Passwords / 1Password sheet).
 */
export function isUserCancelledPasskeyError(err: unknown): boolean {
  if (!err || typeof err !== 'object') return false
  const e = err as {
    name?: string
    code?: string
    message?: string
    cause?: { name?: string }
  }
  const names = [e.name, e.cause?.name]
  if (names.includes('NotAllowedError') || names.includes('AbortError')) {
    return true
  }
  if (e.code === 'ERROR_CEREMONY_ABORTED') {
    return true
  }
  return false
}

function unwrapPublicKeyOptions<T>(envelope: unknown): T {
  if (envelope && typeof envelope === 'object' && 'publicKey' in envelope) {
    return (envelope as { publicKey: T }).publicKey
  }
  return envelope as T
}

export async function runPasskeyRegistration(
  optionsEnvelope: unknown,
): Promise<RegistrationResponseJSON> {
  const optionsJSON = unwrapPublicKeyOptions<PublicKeyCredentialCreationOptionsJSON>(optionsEnvelope)
  return startRegistration({ optionsJSON })
}

export async function runPasskeyAuthentication(
  optionsEnvelope: unknown,
): Promise<AuthenticationResponseJSON> {
  const optionsJSON = unwrapPublicKeyOptions<PublicKeyCredentialRequestOptionsJSON>(optionsEnvelope)
  return startAuthentication({
    optionsJSON,
    useBrowserAutofill: false,
  })
}

export function formatPasskeyEnvironment(deviceOs: string, deviceBrowser: string): string {
  const parts = [deviceOs.trim(), deviceBrowser.trim()].filter(Boolean)
  return parts.join(' · ')
}
