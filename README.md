![Hermes Express Mail — Security Is Mandatory. Speed, Always.](assets/banner.svg)

# Hermes Express Mail

**Security Is Mandatory. Speed, Always.**

[![Rust core CI](https://github.com/tishriclarin/hermes-express-mail/actions/workflows/rust.yml/badge.svg)](https://github.com/tishriclarin/hermes-express-mail/actions/workflows/rust.yml)

A security-first native email client developed by VSS-IT (Visual Security System IT Solutions). Designed for direct, authenticated provider communication over HTTPS/TLS and JSON, with no intermediary mail processing.

## Engineering priorities

1. Security is mandatory.
2. Reliability: never silently discard a message under the client's control.
3. Speed: optimize without weakening security or reliability.

## Planned capabilities

- Official provider login with MFA and scoped delegated authentication.
- Encrypted local storage and OS-backed token protection.
- Independent local authentication and fail-closed application locking.
- Durable outbox, safe reconciliation and incremental synchronization.
- Native Android, iOS, Windows, Linux and macOS interfaces.
- No SMTP AUTH, IMAP or POP3 client fallback.

## Current status

Early development; not production-ready. The Rust core models outgoing delivery states and uncertain submission recovery. Direct GoDaddy mailbox API support is not verified. No live mailbox access, production encryption or native platform release is claimed.

## Build and test

With a stable Rust toolchain installed:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

See [architecture and release gates](docs/architecture.md) and [CI results](https://github.com/tishriclarin/hermes-express-mail/actions) for further details.

## Branding

- [Vector application logo](assets/logo.svg)
- [Repository banner](assets/banner.svg)

A [VSS-IT](https://www.visualsec.solutions/) product. Hermes Express Mail is a standalone productivity application and is exempt from Axion CLI management.

## License

License selection is pending. Public repository visibility does not itself grant an open-source license.
