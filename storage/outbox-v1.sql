-- Outbox schema v1. Apply only to an authenticated encrypted database.
-- No plaintext database fallback is permitted. One exclusive worker owner
-- must remain alive throughout claim, remote submission and completion.
CREATE TABLE outbox_v1 (
 account TEXT NOT NULL CHECK(length(account)>0),
 message_key TEXT NOT NULL CHECK(length(message_key)>0),
 payload BLOB NOT NULL CHECK(length(payload)>0),
 generation INTEGER NOT NULL DEFAULT 0 CHECK(generation>=0),
 state TEXT NOT NULL DEFAULT 'queued' CHECK(state IN ('queued','submitting','uncertain','accepted','rejected')),
 PRIMARY KEY(account,message_key)
) STRICT, WITHOUT ROWID;
CREATE TRIGGER outbox_immutable BEFORE UPDATE OF account,message_key,payload ON outbox_v1
BEGIN SELECT RAISE(ABORT,'immutable outbox identity'); END;
CREATE TRIGGER outbox_no_delete BEFORE DELETE ON outbox_v1
BEGIN SELECT RAISE(ABORT,'outbox retention required'); END;
CREATE TRIGGER outbox_transition BEFORE UPDATE ON outbox_v1
WHEN NOT (
 (OLD.state='queued' AND NEW.state='submitting' AND OLD.generation<9223372036854775807 AND NEW.generation=OLD.generation+1)
 OR (OLD.state='submitting' AND NEW.state IN ('queued','uncertain','accepted','rejected') AND NEW.generation=OLD.generation)
 OR (OLD.state='uncertain' AND NEW.state IN ('queued','accepted') AND NEW.generation=OLD.generation)
)
BEGIN SELECT RAISE(ABORT,'invalid outbox transition'); END;
CREATE TRIGGER outbox_insert_guard BEFORE INSERT ON outbox_v1
WHEN NEW.state!='queued' OR NEW.generation!=0 OR EXISTS (
 SELECT 1 FROM outbox_v1 WHERE account=NEW.account AND message_key=NEW.message_key
)
BEGIN SELECT RAISE(ABORT,'invalid initial state or duplicate identity'); END;
