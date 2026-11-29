# Hermes Express Mail

**Security Is Mandatory. Speed, Always.**

Security > reliability > performance. Rust-first native productivity client; exempt from Axion CLI. No intermediary mail processing, legacy client authentication or paid Titan dependency. Direct provider HTTPS/TLS JSON API with official MFA and delegated tokens; do not substitute Microsoft Graph without approval. Open-Xchange HTTP API is the initial provider-neutral reference. GoDaddy is one optional deployment target; live compatibility is unverified. See [OX compatibility](open-xchange.md). Mock providers are test-only.

## Required controls

- Official system-browser authorization, PKCE where supported, no stored passwords, scoped tokens in OS secure storage.
- Encrypted local database and attachment cache, independent local authentication, remote lock cannot bypass local factors.
- Durable outbox: persist before submission, reconcile ambiguous outcomes before retry, never equate provider acceptance with recipient delivery.
- Transactional incremental sync, replay-safe checkpoints, no silent loss, redacted logs, attachment isolation.
- Provider-side restrictions require provider cooperation; client controls cannot prevent other authorized clients.

## Release gates

- Verify supported live provider and MFA, with authorized test account; no undocumented session API.
- Implement durable encrypted storage, mock provider, sync, native UI, and recovery tests.
- Run formatting, lint, unit, integration, security, stability and performance checks; report actual results.
- Verify real Samsung ARM64 Android device and iOS, Windows, Linux and macOS before claiming support.
- Document licensing, threat model, packaging and release evidence.

Current core is a state machine only, not a functional mail client. No live provider or encryption implementation yet.
