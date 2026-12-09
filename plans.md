# Hermes master plan

Living plan; update with every scope or status change. No completion dates promised until dependencies are verified.

| ID | Owner | Task | Depends on | Status |
|---|---|---|---|---|
| H01 | AI | Rust core and transactional outbox | — | In progress; store contract and per-message recovery helper committed; process-local coordinator committed; account-bound and generation-bound dispatch contracts committed; SQL schema hardened; five SQLite regression tests passed locally and CI workflow committed; durable encrypted backend, worker fencing and legacy migration pending; Rust tests unverified |
| H02 | AI | Encrypted storage and OS token integration | H01 | Pending |
| H03 | Human | Authorize OX test deployment and confirm MFA policy | — | Pending |
| H04 | AI | Versioned OX adapter and contract tests | H03 | Pending |
| H05 | AI | Native desktop/mobile UI | H01 | Desktop demo source only |
| H06 | Human | Samsung ARM64 and iOS real-device verification | H02,H04,H05 | Pending |
| H07 | AI + human | Security, stability, performance and release review | H02,H04,H06 | Pending |
| H09 | AI | Transactional incremental synchronization | H02,H04 | Contract source committed; backend and tests pending |
| H10 | AI | Attachment isolation and safe export | H02,H05 | Atomic export and symlink regressions committed; CI passed at 4afd04f; Unix private-directory policy implemented; race-safe access, encrypted cache and platform integration pending |
| H08 | Human | License decision | — | Pending |
| H11 | AI | Provider-neutral OAuth authentication | — | PKCE and callback binding source committed; transport, secure storage and tests pending |

See ai-plans.md for execution details. Status is evidence-based; no production release yet.

2026-11-30 — H01/A03: four file-backed SQLite 3.46.1 transaction tests passed locally (competing claims, rollback, stale completion, reopen persistence). Synthetic plaintext test only; encrypted Rust adapter and exclusive worker ownership remain pending.

2026-11-30 — H02/A03: SQLCipher adapter and filesystem lock source committed. Three acceptance tests and desktop CI workflow added; execution unverified. Production dispatch, OS key storage, independent-process lock testing and mobile verification remain pending.

2026-12-01 — H02/A03: raw SQLCipher key encoding corrected and temporary key buffer zeroization added. Independent OS-process lock contention/release regression committed (adafda5); runtime results not yet verified. Production integration and OS secure storage remain pending.

2026-12-01 — H02/A03: startup-only recovery and regression committed; storage path preflight rejects symlinks and nonregular files (5f49158), with Unix regression source. Runtime verification pending. Preflight is not race-safe and does not establish OS-private directory permissions; platform-specific enforcement remains a release blocker.

2026-12-01 — H02/A03: Unix storage preflight rejects multiply linked regular files (a90cfda); five hard-link regression cases added (6a8fbf8). Runtime verification pending. This is defense in depth, not race-safe access or private-directory enforcement. Windows equivalent and production integration remain pending.

2026-12-01 — H02/A03: new Unix lock files request mode 0600; opened lock metadata is checked against current pathname device/inode and single-link requirements (e574573). Regression for lock permissions committed (8669c8c). Runtime unverified; existing file permissions, trusted directory ownership/ancestors, race-safe database opening, Windows ACL enforcement and production integration remain pending.

2026-12-01 — H01/H02/A03: encrypted Store and core dispatch_fenced exercised together in new account-bound mock integration test (941e0de). Covers immutable payload, cross-account rejection, ambiguous submission and reopen without retry. Test source committed; runtime unverified. Production UI/provider wiring remains pending.

2026-12-01 — H11/A09: synchronized prior OAuth state and PKCE implementation (c41f839) and new exact redirect/issuer comparison wrapper with negative regression cases (3606c09). Wrapper requires trusted callback parsing and mandatory issuer profile; URL validation, duplicate parameter rejection, production wiring and secure token exchange remain pending. Rust compiler and Cargo unavailable locally; runtime unverified.

2026-12-01 — H11/A09: strict raw query-mode callback parser committed (44c7809), with exact query-free redirect matching, mandatory issuer/state/code, duplicate detection after form decoding, bounded input, strict UTF-8/percent decoding, fragment and unknown field rejection, and zeroizing code/verifier return. Regression source added; runtime unverified. This intentionally narrow profile does not establish OX compatibility; browser transport, registered URI configuration validation, token exchange and secure storage remain pending.

2026-12-01 — H11/A09: reject query/fragment and whitespace in redirect/issuer binding configuration; add malformed callback value regression cases (552c769). Source reviewed; runtime unverified. Full HTTPS endpoint validation and transport remain pending.

2026-12-01 — H11/A09: bound public-client authorization query builder committed (6efba12), with percent encoding, scope syntax validation, PKCE S256 and injection regression source. No verifier or client secret included. Source reviewed; Rust/Cargo unavailable locally, runtime unverified. HTTPS endpoint validation, browser transport and provider-specific scope approval remain pending.

2026-12-02 — H11/A09: HTTPS endpoint policy prototype exposed as core module (9eada73), with URL parser dependency (61200cd), port-zero rejection and regression source. Rust/Cargo unavailable locally; compile and test execution unverified. Authentication call-site enforcement, trusted profile binding, redirect policy, browser and token transport remain pending. No live OX verification.

2026-12-02 — H11/A09: issuer HTTPS validation enforced at binding; browser URL builder requires validated same-origin authorization endpoint and includes negative regression cases (b29bc77). Source only; Rust/Cargo unavailable, runtime unverified. Trusted versioned profile, actual browser wiring, redirect URI registration, token transport and OX compatibility remain pending.

2026-12-02 — H11/A09: immutable versioned same-origin OAuth profile, profile-bound authorization attempt and single-use account-bound token request form source committed (b6b41c9). Negative endpoint and form regression source added. Rust/Cargo unavailable locally; compile/runtime unverified. Actual TLS transport with redirects disabled, OS browser and secure storage, profile provisioning and OX verification remain pending.

2026-12-02 — H11/A09: token response metadata policy committed (7296bc5): reject redirects, non-200 status, non-JSON media types, empty and oversized responses; regression source covers boundaries. Actual TLS adapter must disable redirects before sending and enforce 64 KiB streaming limit; JSON credential validation and runtime tests remain pending. No live provider access.

2026-12-02 — H11/A09: bounded decoded token body reader and four regression tests committed (bc492d1). Rejects invalid metadata before reading, caps consumed bytes at 64 KiB plus sentinel, zeroizes response buffer on drop and redacts I/O errors. Source only; Rust/Cargo unavailable locally. Actual TLS transport, deadline enforcement, JSON validation and runtime verification pending.

2026-12-03 — H11/A09: bearer syntax validation (a28181b), serde dependencies (90a8869) and typed credential parser (c26a757) committed. CI for c26a757: desktop UI, storage regression and encrypted outbox workflows succeeded; Rust core run 47051813242 failed at rustfmt, skipping Clippy and tests. Applied exact CI rustfmt hunks with matching source context to seven files, ending at dcca07b. Formatting-only changes; fresh CI verification pending. Scope enforcement, full error-path zeroization, TLS and secure storage remain pending; no live OX verification.

2026-12-03 — H11/A09, H02/A03: all four workflows passed at 3560b2b. Scope enforcement committed at 6355131; Rust core run 47108353404 failed only at formatting, with Clippy/tests skipped. Applied all three exact rustfmt hunks at e11ef80; fresh verification pending. Encrypted outbox run 47108353181 passed Windows/Linux; macOS compiled but encrypted_reopen_and_wrong_key failed at storage.rs:24 with Io on correct-key reopen after wrong-key attempt. Root cause unconfirmed; requested isolated macOS job rerun to assess reproducibility. No lock or encryption checks relaxed. Scope enforcement, production transport, OS storage, OX and physical device release gates remain open.

2026-12-04 — H11/A09: commit 52ed8cf wraps access and refresh tokens in Zeroizing<String> immediately after field deserialization, so successfully decoded secret fields are wiped on later parse errors (including duplicate fields). Explicit null refresh token rejected; omission remains supported. Added negative regression cases. Source reviewed; compilation and CI pending. Serde JSON internal scratch buffers and caller-owned response bytes are not covered by this change; complete zeroization, production transport and secure storage remain open. No live provider access.

2026-12-04 — H02/A03: inspected OwnerLock implementation and added repeated_failed_open_releases_owner regression (9e555c0): 32 wrong-key rejection/correct-key reopen/exclusive contention cycles followed by durable payload verification. Source committed; new test execution not verified. No lock checks relaxed. Production private directory enforcement, OS key storage and provider/device verification remain open.


2026-12-04 — H11/A09: account/issuer/profile-version bound OAuth credential handoff and synthetic mismatch regression added (c83aea6). Source committed; compilation and CI pending. Existing unbound exchange remains for compatibility; production callers must use bound handoff and enforce unique profile revisions. HTTPS transport, secure storage and authorized OX verification remain pending.

2026-12-04 — H11/A09: all four push workflows passed at 52cbc7f. Opt-in reqwest 0.12 Rustls blocking HTTPS token adapter committed (a299152): HTTPS-only, no redirects or proxies, 10-second connect and 30-second request timeout, duplicate Content-Type rejection, existing bounded body parser and account-bound credential handoff. Feature compilation and TLS integration tests pending; request body copy is not guaranteed zeroized, dependency lock and platform trust behavior require review. No live OX access. Production activation remains gated.

2026-12-04 — H11/A09: all four push workflows passed at fdd2ab4; Rust core workflow includes all-feature Clippy and tests, including native-https compilation. Explicit TLS 1.2 minimum added at b2329f1; fresh CI pending. No live TLS fault tests or authorized OX verification yet. TLS 1.3 remains permitted; older versions rejected by policy. Production activation remains gated.

2026-12-04 — H11/A09: all four push workflows passed at c2e7b8f. Explicit reqwest retry prohibition added at 19e78e2 to prevent automatic replay of single-use authorization code requests. New revision compilation and fault testing pending; reqwest resolved version must expose retry API. No live provider access. OS secure storage and authorized OX/device verification remain open.

2026-12-05 — H11/A09: authorization query state temporary wrapped in Zeroizing<String> (126508f). Existing query encoding and PKCE behavior preserved; compilation and CI pending. URL parser and browser copies remain outside this protection. Authorized OX interoperability, native secure storage and device verification remain open.

2026-12-05 — H11/A09: all four push workflows passed at 3f08e49 (native callback allowlist). Commit 36060e7 requires the literal Hermes native callback URI rather than accepting parser-normalized aliases; adds three negative regression cases. New revision CI pending. OS registration, secure storage, authorized OX contract/MFA/PKCE and physical device verification remain release blockers.

2026-12-06 — H11/A09: commit 572bc45 applies existing strict HTTPS endpoint policy to OAuth callback bases, rejecting empty userinfo, malformed authority, percent-encoded host and uppercase scheme aliases; four negative regression cases added. Source reviewed; CI and compilation pending. OS callback ownership and authorized OX compatibility remain unverified.

2026-12-06 — H07/A06: all four push workflows passed at 2918c5b (remote permit expiration/invalid renewal clears local authentication). Commit c84390c adds a monotonic time high-water mark to lock policy, clearing both factors and rejecting backward clock observations; regression source added. New CI pending. Policy is process-local and still requires trusted platform authentication, cryptographic permit verification, replay protection and lifecycle enforcement. No live mailbox access.

2026-12-06 — H07/A06: all four push workflows passed at d8f4252. Commit 06359c4 treats a shortened remote permit as a local authentication boundary and adds a regression test. New CI pending. This conservative policy is not cryptographic replay protection; platform authentication, trusted permit validation and lifecycle enforcement remain required. No live mailbox access.

2026-12-06 — H09/A07: d9e7138 bounds sync pages to 10,000 changes and opaque cursors to 16,384 bytes, rejects empty expected checkpoints before storage, and adds regression coverage. Limits are provisional pending authorized provider contract verification; transport must separately bound decoded bytes before allocation. Source committed; compilation and CI pending. No live mailbox access.

2026-12-06 — H10/A08: bounded decoded attachment preview reader (3333147) and control/bidirectional formatting character rejection (d03b983) committed. New regression covers terminal escape, NUL, direction override/isolate and permitted newline/tab. New revision CI unverified; strict preview policy may exclude legitimate bidirectional text, which remains download-only. Inert rendering, encrypted cache and exclusive export integration remain pending.

2026-12-06 — H10/A08: exclusive bounded attachment export committed at 9339df6; formatting correction 92538f2 passed storage regression but Rust core, desktop UI (all three OS jobs) and encrypted outbox (all three OS jobs) failed with E0507 at attachment.rs:94. Commit 4de1d0c explicitly reborrows reader using Read::take, preserving size bound and trailing-byte check. Local Rust toolchain unavailable; fresh CI pending. Partial files on failure, trusted directory enforcement, atomic publication, Windows ACLs, encrypted cache and UI consent integration remain open. No live mailbox access.

2026-12-07 — H10/A08: staged exclusive attachment publication at bd9c667; CI storage regression, desktop UI and encrypted outbox passed, Rust core run 47686273311 failed at rustfmt (Clippy/tests skipped). Applied exact rustfmt correction at fb6d783f886fd7f525ff79a011d5aa38ba820686. Fresh CI pending. Hard-link publication requires trusted directory and filesystem support; cleanup is best effort, crash remnants, directory durability, Windows ACLs, encrypted cache and UI integration remain open. No live mailbox access.

2026-12-07 — H10/A08: directory and destination symlink rejection regression source present. All four push workflows passed for 65fa2c49ec23d49c9df38d18e8d514d727bbef3a: Rust core 47724216978, Desktop UI 47724216922, Encrypted outbox 47724217009, Storage regression 47724216973. This verifies CI only, not physical devices or production readiness. Trusted ancestor directories, race-safe handles, Windows ACL/reparse-point enforcement, crash remnants, encrypted cache and UI consent integration remain open.

2026-12-07 — H10/A08: Unix export directory policy rejects all group/public permission bits (9db5ce3); private test fixture creation corrected at 4afd04f. All four push workflows succeeded for 4afd04f2ed122047c16f14123779e76a97ad0d56: Rust core 47822445888, Desktop UI 47822445935, Encrypted outbox 47822445810, Storage regression 47822445910. CI evidence only; no physical-device or live OX verification. Directory ownership, race-safe handles, Windows ACLs, plaintext staging cleanup/recovery and encrypted cache remain release blockers.

2026-12-09 — H10/A08: all four push workflows passed for 247b94dfaa6336d19d82dde6301e69aae4d7e290 (Rust core 48096130165, Desktop UI 48096130133, Encrypted outbox 48096129942, Storage regression 48096130161). Structured reconciliation errors, deprecated lossy export wrapper and must-use outcome are present. Code search for export_exclusive returned only src/attachment.rs; this is not exhaustive caller verification. Release remains blocked by mandatory cleanup handling, crash recovery, race-safe directory handles, Windows ACLs, encrypted cache, authorized OX and physical mobile verification. No live mailbox access.

2026-12-09 — H10/A08: all four push workflows passed for 248ecc300d7a646f8293ae760ae5fd1f84bf3edd (Rust core 48222071765, Desktop UI 48222071819, Encrypted outbox 48222071769, Storage regression 48222071778). Commit ee138d5fa39351d6fb1f8e345fe39ba0c0f65fa2 changes the deprecated export_exclusive alias from a path-only result to ExportOutcome so publication, cleanup and durability warnings are preserved. Added a four-case warning classification regression and actual deprecated-alias export regression. This is an intentional source compatibility change in the unpublished 0.1.0 core; repository code search identified no other Rust callers but is not exhaustive. New revision CI pending; local Rust/Cargo unavailable. Mandatory UI handling, crash recovery, race-safe handles, Windows ACL/directory durability, encrypted attachment cache, authorized OX and physical mobile verification remain release gates. No live mailbox access.

2026-12-09 — H10/A08: all four push workflows passed for ee138d5fa39351d6fb1f8e345fe39ba0c0f65fa2. Commit 9d4a416db754881e8251d14b6f4d92328b0d4b0a adds explicit startup staging recovery: canonical 16-byte nonce names only, regular files only, preservation of published hard links and unrelated names, idempotent removal, per-error reporting and directory sync warning even on repeated recovery. Two regression tests added; local Rust/Cargo unavailable and fresh CI not yet verified. Caller must enforce exclusive ownership of a dedicated private directory and trusted ancestors before startup recovery; this is not automatic integration, secure erasure, or race-safe handle enforcement. Windows ACL/reparse protection and directory sync remain unresolved. No live mailbox access.
