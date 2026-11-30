"""Synthetic file-backed SQLite transaction tests; not encryption tests."""
import sqlite3
import tempfile
import unittest
from pathlib import Path
import sys

SCHEMA = Path(sys.argv.pop(1)) if len(sys.argv)>1 else Path(__file__).resolve().parents[1]/'storage/outbox-v1.sql'
CLAIM = "UPDATE outbox_v1 SET state='submitting',generation=generation+1 WHERE account=? AND message_key=? AND state='queued' AND generation<9223372036854775807 RETURNING generation,payload"
FINISH = "UPDATE outbox_v1 SET state=? WHERE account=? AND message_key=? AND generation=? AND state='submitting'"

class Transactions(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = Path(self.tmp.name)/'synthetic.db'
        self.a = sqlite3.connect(self.path, isolation_level=None, timeout=0)
        self.b = sqlite3.connect(self.path, isolation_level=None, timeout=0)
        self.a.executescript(SCHEMA.read_text())
        self.a.executemany('INSERT INTO outbox_v1(account,message_key,payload) VALUES(?,?,?)', [('a','m',b'a'),('b','m',b'b')])
    def tearDown(self):
        self.a.close(); self.b.close(); self.tmp.cleanup()
    def test_competing_claim(self):
        self.a.execute('BEGIN IMMEDIATE')
        self.assertEqual(self.a.execute(CLAIM,('a','m')).fetchall(),[(1,b'a')])
        with self.assertRaises(sqlite3.OperationalError) as err:
            self.b.execute(CLAIM,('a','m')).fetchall()
        self.assertEqual(err.exception.sqlite_errorcode,sqlite3.SQLITE_BUSY)
        self.a.commit()
        self.assertEqual(self.b.execute(CLAIM,('a','m')).fetchall(),[])
        self.assertEqual(self.b.execute(CLAIM,('b','m')).fetchall(),[(1,b'b')])
    def test_rollback(self):
        self.a.execute('BEGIN IMMEDIATE')
        self.a.execute(CLAIM,('a','m')).fetchall()
        self.a.rollback()
        self.assertEqual(self.b.execute(CLAIM,('a','m')).fetchall(),[(1,b'a')])
    def test_stale_completion(self):
        self.a.execute(CLAIM,('a','m')).fetchall()
        self.a.execute(FINISH,('uncertain','a','m',1))
        self.assertEqual(self.b.execute(CLAIM,('a','m')).fetchall(),[])
        # Synthetic authoritative absence, not a real provider result.
        self.a.execute("UPDATE outbox_v1 SET state='queued' WHERE account='a' AND message_key='m' AND state='uncertain' AND generation=1")
        self.assertEqual(self.b.execute(CLAIM,('a','m')).fetchall(),[(2,b'a')])
        self.assertEqual(self.a.execute(FINISH,('accepted','a','m',1)).rowcount,0)
        self.assertEqual(self.b.execute(FINISH,('accepted','a','m',2)).rowcount,1)
    def test_committed_claim_survives_reopen(self):
        self.a.execute(CLAIM,('a','m')).fetchall()
        self.a.close()
        self.a = sqlite3.connect(self.path,isolation_level=None)
        self.assertEqual(self.a.execute("SELECT state,generation FROM outbox_v1 WHERE account='a'").fetchone(),('submitting',1))
        self.assertEqual(self.a.execute(CLAIM,('a','m')).fetchall(),[])

if __name__=='__main__':
    unittest.main()
