//! Parameterized SQL for the encrypted adapter. Execute claims to completion
//! and commit before exposing payloads. Recovery requires exclusive ownership.
pub const CLAIM: &str = "UPDATE outbox_v1 SET state='submitting',generation=generation+1 WHERE account=?1 AND message_key=?2 AND state='queued' AND generation<9223372036854775807 RETURNING generation,payload";
pub const FINISH: &str = "UPDATE outbox_v1 SET state=?1 WHERE account=?2 AND message_key=?3 AND generation=?4 AND state='submitting' AND ?1 IN ('queued','uncertain','accepted','rejected')";
pub const RECOVER: &str = "UPDATE outbox_v1 SET state='uncertain' WHERE account=?1 AND state='submitting'";
pub const RECONCILE: &str = "UPDATE outbox_v1 SET state=?1 WHERE account=?2 AND message_key=?3 AND generation=?4 AND state='uncertain' AND ?1 IN ('queued','accepted')";
