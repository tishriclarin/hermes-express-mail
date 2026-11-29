# Hermes threat model

Status: design baseline, not an audit or assurance claim.

## Assets and boundaries

Mailbox content, attachments, delegated tokens, encryption keys, account identities, outbox state and synchronization cursors are sensitive. Trust boundaries include the OS secure store, local authentication, encrypted database, provider HTTPS origin, system browser OAuth flow, remote authorization service and attachment viewer. The remote service must never receive mail or independently unlock the application.

| Threat | Required mitigation | Verification |
|---|---|---|
| Malicious provider configuration or redirect | Explicit approved HTTPS origins, exact issuer binding, certificate validation, no cross-origin token forwarding | Negative URL and redirect tests |
| OAuth interception or account mix-up | Authorization code PKCE S256, unpredictable state, exact redirect and issuer checks, account binding | Mock OAuth adversarial tests |
| Stolen device or database | OS-backed keys, encrypted database, independent local authentication, no plaintext cache | Locked-device and wrong-key tests |
| Remote permit replay or bypass | Signed device-bound expiring permits, replay resistance, trusted time, local factors mandatory | Replay, denial, expiry and reboot tests |
| Cross-account data access | Account-scoped immutable identifiers, storage and token isolation | Concurrent multi-account tests |
| Duplicate or lost outgoing mail | Durable claim before submit, immutable payload binding, uncertain outcome reconciliation | Crash injection before and after acceptance |
| Malicious attachment or HTML | Isolated rendering, no automatic remote resources, no execution, bounded downloads | Malformed content and resource-limit tests |
| Sensitive logs | Allowlisted event codes; no tokens, addresses, bodies, URLs or cursors | Redaction regression tests |

## Residual risks and release gates

A compromised OS or authorized provider may access plaintext during legitimate operation. Provider-side MFA and restriction of other clients depend on provider policy. No live provider compatibility, OS secure storage, encrypted persistence, cryptographic permit verification or production lock enforcement has been demonstrated. Mock UI must not accept real credentials. Require independent review, dependency audit, platform testing and evidence for each mitigation before release.
