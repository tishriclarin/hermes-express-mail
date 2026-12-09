# Hermes release TODO

Living checklist; IDs refer to [master plan](plans.md) and [agent plan](ai-plans.md). Unchecked items are release blockers, not estimates.

- [ ] H01/A03 — Wire encrypted durable outbox to actual client dispatch; verify crash recovery, ambiguous submission reconciliation, worker fencing, immutable payload binding and migration.
- [ ] H02/A03 — Integrate OS key/token stores, private platform storage, encrypted cache and account isolation; verify wrong-key, contention and recovery.
- [ ] H03/H04 — Obtain explicit authorization for an OX test deployment; confirm supported version and API lifecycle, registered public client, actual MFA/PKCE, OAuth mail operations and reconciliation contract. Keep mobile API and real provider disabled until verified; see [OX review](docs/open-xchange.md).
- [ ] H11/A09 — Complete system-browser OAuth, callback ownership, scope/audience validation, refresh/revocation, OS token storage and transport fault tests.
- [ ] H09/A07 — Implement durable transactional sync, checkpoint isolation and replay/restart tests.
- [ ] H10/A08 — Warning-preserving export API passed CI at ee138d5; fail-closed startup export session at 4048529 had a rustfmt failure (fixed at a26c716); Unix advisory directory locking and stable identity checks added at 06ebe64 (CI pending); wire session and mandatory warning handling into UI, enforce trusted ancestors and handle-relative race-safe operations, Windows ACL and directory durability; isolate and encrypt cache.
- [ ] H05 — Connect native UI to real core with explicit consent and lock enforcement; no real credentials in demo.
- [ ] H07/A06 — Integrate signed remote permits with independent local authentication, replay protection, trusted time and reboot behavior; review redaction, dependencies, security and performance.
- [ ] H06 — Verify real Samsung ARM64 and iOS devices; verify Linux, Windows and macOS packaging and operation.
- [ ] H08 — Obtain license decision; no open-source license implied by public visibility.
- [ ] H07 — Record test evidence, security review and release approvals; do not mark release ready while any gate is unresolved.

Evidence as of 2026-12-09: four push workflows passed at ee138d5. All four push workflows passed at 9d4a416; fail-closed session at 4048529 passed three of four workflows; Rust core formatting failure corrected at a26c716. Advisory lock revision 06ebe64 awaits CI and actual startup integration. Public OX documentation review is not a live compatibility test.

2026-12-09 — H10/A08: Rust core CI passed on formatting-only fix a26c716 (run 48253520677). Lock revision 06ebe64 storage regression passed (48253673022); Rust core run 48253673192 failed at rustfmt signature layout only, skipping Clippy and unit tests. Applied exact runner correction in 585121d4111cb4b74246c217d8af3636e5d21c26; new CI pending.
