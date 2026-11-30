import sqlite3
import unittest
from pathlib import Path
import sys

SCHEMA = Path(sys.argv.pop(1)) if len(sys.argv)>1 else Path(__file__).resolve().parents[1]/'storage/outbox-v1.sql'

class OutboxTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(':memory:')
        self.db.executescript(SCHEMA.read_text())
        self.db.execute("INSERT INTO outbox_v1(account,message_key,payload) VALUES('a','m',X'01')")
    def tearDown(self):
        self.db.close()
    def reject(self, sql):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(sql)
    def test_initial_state(self):
        self.reject("INSERT INTO outbox_v1 VALUES('a','n',X'01',1,'accepted')")
    def test_replace(self):
        self.reject("INSERT OR REPLACE INTO outbox_v1(account,message_key,payload) VALUES('a','m',X'02')")
    def test_immutable(self):
        self.reject("UPDATE outbox_v1 SET payload=X'02'")
        self.reject("DELETE FROM outbox_v1")
    def test_transition(self):
        self.reject("UPDATE outbox_v1 SET state='accepted'")
        self.db.execute("UPDATE outbox_v1 SET state='submitting',generation=1")
        self.reject("UPDATE outbox_v1 SET state='accepted',generation=2")
        self.db.execute("UPDATE outbox_v1 SET state='uncertain'")
        self.db.execute("UPDATE outbox_v1 SET state='accepted'")
        self.reject("UPDATE outbox_v1 SET state='queued'")
    def test_account_scope(self):
        self.db.execute("INSERT INTO outbox_v1(account,message_key,payload) VALUES('b','m',X'02')")
        self.assertEqual(self.db.execute("SELECT payload FROM outbox_v1 WHERE account='a' AND message_key='m'").fetchone(),(b'\x01',))

if __name__ == '__main__':
    unittest.main()
