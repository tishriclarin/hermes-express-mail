![Hermes Express Mail — Security Is Mandatory. Speed, Always.](assets/banner.svg)

# Hermes Express Mail

**Security Is Mandatory. Speed, Always.**

[Rust core CI](https://github.com/tishriclarin/hermes-express-mail/actions/workflows/rust.yml)

Hermes Express Mail (HEM) is a security-first native email client developed by VSS-IT (Visual Security System IT Solutions). It is designed for direct, authenticated communication over HTTPS/TLS and JSON, without mandatory intermediary mail processing or dependence on a single hosting provider.

## Hermes mail platform

- **HEM — Hermes Express Mail:** native email client for mobile and desktop.
- **HEMS — Hermes Express Mail Server:** planned independent, Rust-first mail server based on a Stalwart Community Edition fork, maintained separately in [`hems`](https://github.com/tishriclarin/hems). JMAP (RFC 8620/8621) is the intended primary client interface; SMTP and IMAP provide server interoperability. HEMS fork is verified; security audit, engineering compliance and deployment are pending.

The existing Open-Xchange adapter direction remains a compatibility target; JMAP integration is planned, not implemented. No GoDaddy migration or production mail service is claimed.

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

Early development; not production-ready. The Rust core models outgoing delivery states and uncertain submission recovery. Open-Xchange HTTP API is the initial provider-neutral reference; no live OX deployment (including GoDaddy) is verified yet. See [OX compatibility](docs/open-xchange.md). No live mailbox access, production encryption or native platform release is claimed.

## Build and test

With a stable Rust toolchain installed:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

See [architecture and release gates](docs/architecture.md) and [CI results](https://github.com/tishriclarin/hermes-express-mail/actions) for further details.

## Desktop UI demo

Run the separate Rust/egui desktop application with:

```sh
cargo run --manifest-path ui/Cargo.toml
```

The UI supports sample inbox navigation, search, reading, composing, draft and outbox queues, archive/trash, themes and a simulated lock. It is intentionally offline, in-memory and not suitable for real email or credentials. Desktop compilation is checked separately by [Desktop UI CI](https://github.com/tishriclarin/hermes-express-mail/actions/workflows/desktop-ui.yml). Mobile UI and real security integration remain pending.

## Branding

![Official HEM application icon](assets/logo.svg)

- [Vector application logo](assets/logo.svg)
- [Repository banner](assets/banner.svg)

A [VSS-IT](https://www.visualsec.solutions/) product. Hermes Express Mail is a standalone productivity application and is exempt from Axion CLI management.

## License

License selection is pending. Public repository visibility does not itself grant an open-source license.


## Server development

The [HEMS repository](https://github.com/tishriclarin/hems) is now a verified Stalwart fork. See the [public development page](https://tishriclarin.github.io/hems/) for status. Independent audit and integration remain pending.
