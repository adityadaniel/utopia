#!/usr/bin/env python3
import importlib.machinery
import importlib.util
import os
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

COORD = Path(__file__).resolve().with_name("coord")


def load_module():
    loader = importlib.machinery.SourceFileLoader("coord_module", str(COORD))
    spec = importlib.util.spec_from_loader("coord_module", loader)
    module = importlib.util.module_from_spec(spec)
    sys.dont_write_bytecode = True
    loader.exec_module(module)
    return module


class Board(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.db = Path(self.dir.name) / "coord.db"
        self.run_as("lead", "init")

    def tearDown(self):
        self.dir.cleanup()

    def call(self, agent, *args, stdin=None):
        env = dict(os.environ, COORD_DB=str(self.db))
        env.pop("COORD_AGENT", None)
        command = [sys.executable, str(COORD)]
        if agent:
            command += ["--agent", agent]
        return subprocess.run(command + [str(a) for a in args], capture_output=True, text=True, env=env, input=stdin)

    def run_as(self, agent, *args, stdin=None):
        done = self.call(agent, *args, stdin=stdin)
        self.assertEqual(done.returncode, 0, done.stderr + done.stdout)
        return done.stdout

    def fails(self, agent, *args, code=1):
        done = self.call(agent, *args)
        self.assertEqual(done.returncode, code, done.stderr + done.stdout)
        return done.stderr + done.stdout

    def raw(self, sql, params=()):
        conn = sqlite3.connect(str(self.db))
        try:
            with conn:
                return conn.execute(sql, params).fetchall()
        finally:
            conn.close()

    def status(self, subtask_id):
        return self.raw("SELECT status FROM subtasks WHERE id = ?", (subtask_id,))[0][0]

    def land(self, agent, subtask_id):
        return self.run_as(
            agent, "land", subtask_id, "done", "--branch", "feat/x", "--commit", "abcdef1234", "--checks", "make check: ok"
        )

    def test_init_creates_the_five_tables(self):
        names = {row[0] for row in self.raw("SELECT name FROM sqlite_master WHERE type = 'table'")}
        self.assertTrue({"announce", "assign", "notes", "subtasks", "landed"} <= names)
        self.assertEqual(self.raw("PRAGMA journal_mode")[0][0], "wal")
        self.assertEqual(self.raw("SELECT value FROM meta WHERE key = 'lead'")[0][0], "lead")

    def test_init_twice_keeps_the_data(self):
        self.run_as("lead", "add", "one")
        self.assertIn("exists", self.run_as("lead", "init"))
        self.assertEqual(self.raw("SELECT COUNT(*) FROM subtasks")[0][0], 1)

    def test_init_fresh_archives_the_old_board(self):
        self.run_as("lead", "add", "one")
        self.run_as("lead", "init", "--fresh")
        self.assertEqual(self.raw("SELECT COUNT(*) FROM subtasks")[0][0], 0)
        self.assertEqual(len(list(Path(self.dir.name).glob("coord-*.db"))), 1)

    def test_claim_then_land_moves_the_status(self):
        self.run_as("lead", "add", "one", "--scope", "crates/a")
        self.assertEqual(self.status(1), "open")
        self.run_as("w1", "claim", 1)
        self.assertEqual(self.status(1), "assigned")
        self.land("w1", 1)
        self.assertEqual(self.status(1), "landed")
        self.assertEqual(self.raw("SELECT release_reason FROM assign WHERE subtask_id = 1")[0][0], "landed")

    def test_second_claim_is_refused(self):
        self.run_as("lead", "add", "one")
        self.run_as("w1", "claim", 1)
        self.assertIn("already assigned", self.fails("w2", "claim", 1))

    def test_many_agents_racing_for_one_subtask_give_one_owner(self):
        self.run_as("lead", "add", "one")
        with ThreadPoolExecutor(max_workers=16) as pool:
            results = list(pool.map(lambda n: self.call(f"w{n}", "claim", 1).returncode, range(16)))
        self.assertEqual(results.count(0), 1, results)
        self.assertEqual(self.raw("SELECT COUNT(*) FROM assign WHERE released_at IS NULL")[0][0], 1)

    def test_many_agents_claiming_next_get_different_subtasks(self):
        for n in range(8):
            self.run_as("lead", "add", f"task {n}", "--scope", f"crates/c{n}")
        with ThreadPoolExecutor(max_workers=8) as pool:
            results = list(pool.map(lambda n: self.call(f"w{n}", "claim").returncode, range(8)))
        self.assertEqual(results, [0] * 8)
        self.assertEqual(self.raw("SELECT COUNT(DISTINCT subtask_id) FROM assign")[0][0], 8)

    def test_dependencies_must_land_first(self):
        self.run_as("lead", "add", "first")
        self.run_as("lead", "add", "second", "--after", 1)
        self.assertIn("dependencies have not landed", self.fails("w1", "claim", 2))
        self.assertIn("#1", self.run_as("w1", "claim"))
        self.assertIn("ready now: #2", self.land("w1", 1))
        self.run_as("w2", "claim", 2)

    def test_overlapping_scope_is_refused_and_skipped(self):
        self.run_as("lead", "add", "wide", "--scope", "crates/utopia-ui/src/page_view")
        self.run_as("lead", "add", "narrow", "--scope", "crates/utopia-ui/src/page_view/scroll*.rs")
        self.run_as("lead", "add", "elsewhere", "--scope", "crates/utopia-store")
        self.run_as("w1", "claim", 1)
        self.assertIn("scope overlap", self.fails("w2", "claim", 2, code=3))
        self.assertIn("#3", self.run_as("w2", "claim"))
        self.assertIn("nothing to claim", self.fails("w3", "claim", code=3))
        self.run_as("w3", "claim", 2, "--allow-overlap")

    def test_a_piece_does_not_collide_with_the_subtask_it_was_split_from(self):
        self.run_as("lead", "add", "whole", "--scope", "crates/utopia-ui")
        self.run_as("w1", "claim", 1)
        self.run_as("w1", "add", "piece", "--parent", 1, "--scope", "crates/utopia-ui/src/a.rs")
        self.run_as("w2", "claim", 2)
        self.assertIn("child subtasks have not landed", self.fails("w1", "land", 1, "x", "--commit", "abcdef1", "--branch", "b", "--checks", "ok"))
        self.land("w2", 2)
        self.land("w1", 1)

    def test_a_helper_holds_one_subtask_at_a_time(self):
        self.run_as("lead", "add", "one", "--scope", "crates/a")
        self.run_as("lead", "add", "two", "--scope", "crates/b")
        self.run_as("w1", "claim", 1)
        self.assertIn("already hold #1", self.fails("w1", "claim", 2, code=3))
        self.assertIn("already hold #1", self.fails("w1", "claim", code=3))
        self.run_as("w1", "add", "piece", "--parent", 1, "--scope", "crates/a/x.rs")
        self.run_as("w1", "claim", 3)
        self.land("w1", 3)
        self.land("w1", 1)
        self.run_as("w1", "claim", 2)

    def test_cancelling_a_subtask_cancels_its_open_pieces(self):
        self.run_as("lead", "add", "whole")
        self.run_as("lead", "add", "piece", "--parent", 1)
        self.run_as("lead", "add", "piece of piece", "--parent", 2)
        self.run_as("lead", "add", "done piece", "--parent", 1)
        self.run_as("w1", "claim", 3)
        self.run_as("w2", "claim", 4)
        self.land("w2", 4)
        self.assertIn("pieces cancelled too: #2, #3", self.run_as("lead", "cancel", 1, "out of scope"))
        self.assertEqual([self.status(i) for i in (1, 2, 3, 4)], ["cancelled", "cancelled", "cancelled", "landed"])
        self.assertEqual(self.raw("SELECT COUNT(*) FROM assign WHERE released_at IS NULL")[0][0], 0)
        self.assertIn("nothing to claim", self.fails("w3", "claim", code=3))

    def test_a_blocked_git_directory_points_to_the_fallback(self):
        target = Path(self.dir.name) / "locked"
        target.mkdir(mode=0o555)
        env = dict(os.environ, COORD_DB=str(target / "inner" / "coord.db"))
        done = subprocess.run(
            [sys.executable, str(COORD), "--agent", "lead", "init"], capture_output=True, text=True, env=env
        )
        target.chmod(0o755)
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn("init --tmp", done.stderr)
        self.assertNotIn("Traceback", done.stderr)

    def test_only_the_holder_lands(self):
        self.run_as("lead", "add", "one")
        self.run_as("w1", "claim", 1)
        self.assertIn("holds the assignment", self.fails("w2", "land", 1, "x", "--commit", "abcdef1", "--branch", "b", "--checks", "ok"))

    def test_release_reopens_and_force_is_for_the_lead(self):
        self.run_as("lead", "add", "one")
        self.run_as("w1", "claim", 1)
        self.assertIn("only the lead", self.fails("w2", "release", 1, "--force"))
        self.run_as("lead", "release", 1, "--force", "--reason", "stale")
        self.assertEqual(self.status(1), "open")
        self.run_as("w2", "claim", 1)

    def test_block_and_reopen(self):
        self.run_as("lead", "add", "one")
        self.run_as("w1", "claim", 1)
        self.assertIn("only the lead", self.fails("w2", "block", 1, "no"))
        self.run_as("w1", "block", 1, "needs a decision on the wire format")
        self.assertEqual(self.status(1), "blocked")
        self.assertIn("not open", self.fails("w2", "claim", 1))
        self.assertIn("only the lead", self.fails("w1", "reopen", 1))
        self.run_as("lead", "reopen", 1)
        self.run_as("w2", "claim", 1)
        self.assertEqual(self.raw("SELECT COUNT(*) FROM notes WHERE kind = 'blocker'")[0][0], 1)

    def test_orders_come_from_the_lead_only(self):
        self.assertIn("only the lead", self.fails("w1", "announce", "do this"))
        self.run_as("lead", "add", "one")
        self.assertIn("only the lead", self.fails("w1", "assign", 1, "w2"))
        self.run_as("lead", "assign", 1, "w2")
        self.assertEqual(self.raw("SELECT agent, assigned_by FROM assign")[0], ("w2", "lead"))

    def test_raw_sql_cannot_break_the_rules(self):
        self.run_as("lead", "announce", "--kind", "goal", "ship it")
        self.run_as("lead", "add", "one")
        self.run_as("w1", "claim", 1)
        self.run_as("w1", "note", "--subtask", 1, "found it")
        for sql in (
            "INSERT INTO assign (subtask_id, agent, assigned_by) VALUES (1, 'x', 'x')",
            "INSERT INTO landed (subtask_id, agent, branch, commit_sha, summary, checks) VALUES (1, 'x', 'b', 'abcdef1', 's', 'c')",
            "UPDATE subtasks SET status = 'landed' WHERE id = 1",
            "UPDATE notes SET body = 'changed'",
            "DELETE FROM announce",
            "DELETE FROM subtasks",
            "DELETE FROM assign",
        ):
            with self.assertRaises(sqlite3.IntegrityError, msg=sql):
                self.raw(sql)

    def test_brief_shows_orders_work_and_a_stop(self):
        self.run_as("lead", "announce", "--kind", "goal", "fix drag select")
        self.run_as("lead", "add", "one", "--scope", "crates/a")
        self.run_as("lead", "add", "two", "--scope", "crates/b")
        self.run_as("w1", "claim", 1)
        self.run_as("w1", "note", "--subtask", 1, "--ref", "crates/a/x.rs", "-", stdin="the anchor moves\non every event\n")
        text = self.run_as("w2", "brief")
        for expected in ("fix drag select", "READY", "#2", "HELD BY OTHERS", "#1 w1", "the anchor moves", "cursor a1,n1"):
            self.assertIn(expected, text)
        self.assertNotIn("STOP", text)
        self.run_as("lead", "announce", "--kind", "stop", "main is broken")
        self.assertIn("STOP in effect", self.run_as("w2", "brief", "--since", "a1,n1"))
        self.assertNotIn("the anchor moves", self.run_as("w2", "brief", "--since", "a1,n1"))
        self.run_as("lead", "announce", "--kind", "resume", "fixed")
        self.assertNotIn("STOP in effect", self.run_as("w2", "brief"))

    def test_sql_command_is_read_only(self):
        self.run_as("lead", "add", "one")
        self.assertIn("one", self.run_as(None, "sql", "SELECT id, title FROM subtasks"))
        self.assertIn("readonly", self.fails(None, "sql", "DELETE FROM assign"))

    def test_export_has_every_part(self):
        self.run_as("lead", "announce", "--kind", "goal", "ship it")
        self.run_as("lead", "add", "one", "--spec", "do the thing")
        self.run_as("w1", "claim", 1)
        self.run_as("w1", "note", "--subtask", 1, "found it")
        self.land("w1", 1)
        text = self.run_as(None, "export")
        for expected in ("ship it", "#1 one (landed)", "do the thing", "found it", "abcdef1234", "make check: ok"):
            self.assertIn(expected, text)

    def test_a_name_is_required_to_write(self):
        self.assertIn("who are you", self.fails(None, "add", "one"))


class Overlap(unittest.TestCase):
    def test_paths_and_globs(self):
        overlaps = load_module().overlaps
        self.assertTrue(overlaps("crates/a", "crates/a/src/x.rs"))
        self.assertTrue(overlaps("crates/a/src/x.rs", "crates/a"))
        self.assertTrue(overlaps("crates/a/", "./crates/a"))
        self.assertTrue(overlaps("crates/*/tests", "crates/b/src"))
        self.assertTrue(overlaps("crates/a/src/page_*.rs", "crates/a/src/page_view.rs"))
        self.assertFalse(overlaps("crates/a", "crates/ab"))
        self.assertFalse(overlaps("crates/a/src/x.rs", "crates/a/src/y.rs"))
        self.assertFalse(overlaps("docs", "crates"))
        self.assertTrue(overlaps("*", "docs"))


if __name__ == "__main__":
    unittest.main()
