CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

CREATE TABLE announce (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  agent TEXT NOT NULL CHECK (length(agent) > 0),
  kind TEXT NOT NULL DEFAULT 'info'
    CHECK (kind IN ('goal','rule','decision','warning','stop','resume','info')),
  body TEXT NOT NULL CHECK (length(body) > 0)
);

CREATE TABLE subtasks (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  agent TEXT NOT NULL CHECK (length(agent) > 0),
  parent_id INTEGER REFERENCES subtasks(id),
  title TEXT NOT NULL CHECK (length(title) > 0),
  spec TEXT NOT NULL DEFAULT '',
  scope TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(scope) AND json_type(scope) = 'array'),
  depends_on TEXT NOT NULL DEFAULT '[]'
    CHECK (json_valid(depends_on) AND json_type(depends_on) = 'array'),
  priority INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'open'
    CHECK (status IN ('open','assigned','landed','blocked','cancelled'))
);

CREATE TABLE assign (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  subtask_id INTEGER NOT NULL REFERENCES subtasks(id),
  agent TEXT NOT NULL CHECK (length(agent) > 0),
  assigned_by TEXT NOT NULL CHECK (length(assigned_by) > 0),
  at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  heartbeat_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  released_at TEXT,
  release_reason TEXT
);
CREATE INDEX subtasks_by_parent ON subtasks(parent_id);
CREATE UNIQUE INDEX assign_one_active ON assign(subtask_id) WHERE released_at IS NULL;
CREATE INDEX assign_by_agent ON assign(agent) WHERE released_at IS NULL;

CREATE TABLE notes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  agent TEXT NOT NULL CHECK (length(agent) > 0),
  subtask_id INTEGER REFERENCES subtasks(id),
  kind TEXT NOT NULL DEFAULT 'finding'
    CHECK (kind IN ('finding','decision','question','answer','blocker','handoff')),
  body TEXT NOT NULL CHECK (length(body) > 0),
  refs TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(refs) AND json_type(refs) = 'array')
);
CREATE INDEX notes_by_subtask ON notes(subtask_id);

CREATE TABLE landed (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  subtask_id INTEGER NOT NULL UNIQUE REFERENCES subtasks(id),
  agent TEXT NOT NULL CHECK (length(agent) > 0),
  branch TEXT NOT NULL CHECK (length(branch) > 0),
  commit_sha TEXT NOT NULL CHECK (length(commit_sha) >= 7),
  pr TEXT,
  summary TEXT NOT NULL CHECK (length(summary) > 0),
  checks TEXT NOT NULL CHECK (length(checks) > 0)
);

CREATE TRIGGER assign_guard BEFORE INSERT ON assign
BEGIN
  SELECT RAISE(ABORT, 'subtask does not exist')
    WHERE NOT EXISTS (SELECT 1 FROM subtasks WHERE id = NEW.subtask_id);
  SELECT RAISE(ABORT, 'subtask is already assigned')
    WHERE EXISTS (SELECT 1 FROM assign WHERE subtask_id = NEW.subtask_id AND released_at IS NULL);
  SELECT RAISE(ABORT, 'subtask is not open')
    WHERE (SELECT status FROM subtasks WHERE id = NEW.subtask_id) <> 'open';
  SELECT RAISE(ABORT, 'dependencies have not landed')
    WHERE EXISTS (
      SELECT 1 FROM subtasks s, json_each(s.depends_on) d
      LEFT JOIN subtasks dep ON dep.id = d.value
      WHERE s.id = NEW.subtask_id AND (dep.id IS NULL OR dep.status <> 'landed'));
END;

CREATE TRIGGER assign_marks AFTER INSERT ON assign
BEGIN
  UPDATE subtasks SET status = 'assigned' WHERE id = NEW.subtask_id;
END;

CREATE TRIGGER assign_release_once BEFORE UPDATE OF released_at ON assign
WHEN OLD.released_at IS NOT NULL
BEGIN
  SELECT RAISE(ABORT, 'assignment is already released');
END;

CREATE TRIGGER assign_release AFTER UPDATE OF released_at ON assign
WHEN OLD.released_at IS NULL AND NEW.released_at IS NOT NULL
BEGIN
  UPDATE subtasks SET status = 'open' WHERE id = NEW.subtask_id AND status = 'assigned';
END;

CREATE TRIGGER assign_keep BEFORE DELETE ON assign
BEGIN
  SELECT RAISE(ABORT, 'assign rows are released, never deleted');
END;

CREATE TRIGGER subtasks_parent_guard BEFORE INSERT ON subtasks
WHEN NEW.parent_id IS NOT NULL
BEGIN
  SELECT RAISE(ABORT, 'parent subtask does not exist')
    WHERE NOT EXISTS (SELECT 1 FROM subtasks WHERE id = NEW.parent_id);
  SELECT RAISE(ABORT, 'parent subtask is landed or cancelled')
    WHERE (SELECT status FROM subtasks WHERE id = NEW.parent_id) IN ('landed','cancelled');
END;

CREATE TRIGGER subtasks_parent_fixed BEFORE UPDATE OF parent_id ON subtasks
BEGIN
  SELECT RAISE(ABORT, 'a subtask keeps its parent');
END;

CREATE TRIGGER subtasks_keep BEFORE DELETE ON subtasks
BEGIN
  SELECT RAISE(ABORT, 'subtasks are cancelled, never deleted');
END;

CREATE TRIGGER subtasks_landed_final BEFORE UPDATE OF status ON subtasks
WHEN OLD.status = 'landed' AND NEW.status <> 'landed'
BEGIN
  SELECT RAISE(ABORT, 'a landed subtask stays landed; add a new subtask');
END;

CREATE TRIGGER subtasks_assigned_needs_row BEFORE UPDATE OF status ON subtasks
WHEN NEW.status = 'assigned' AND NOT EXISTS (
  SELECT 1 FROM assign WHERE subtask_id = NEW.id AND released_at IS NULL)
BEGIN
  SELECT RAISE(ABORT, 'insert into assign instead of setting status');
END;

CREATE TRIGGER subtasks_landed_needs_row BEFORE UPDATE OF status ON subtasks
WHEN NEW.status = 'landed' AND NOT EXISTS (SELECT 1 FROM landed WHERE subtask_id = NEW.id)
BEGIN
  SELECT RAISE(ABORT, 'insert into landed instead of setting status');
END;

CREATE TRIGGER notes_guard BEFORE INSERT ON notes
WHEN NEW.subtask_id IS NOT NULL
BEGIN
  SELECT RAISE(ABORT, 'subtask does not exist')
    WHERE NOT EXISTS (SELECT 1 FROM subtasks WHERE id = NEW.subtask_id);
END;

CREATE TRIGGER landed_guard BEFORE INSERT ON landed
BEGIN
  SELECT RAISE(ABORT, 'only the agent that holds the assignment can land a subtask')
    WHERE NOT EXISTS (
      SELECT 1 FROM assign
      WHERE subtask_id = NEW.subtask_id AND agent = NEW.agent AND released_at IS NULL);
  SELECT RAISE(ABORT, 'child subtasks have not landed')
    WHERE EXISTS (
      SELECT 1 FROM subtasks
      WHERE parent_id = NEW.subtask_id AND status NOT IN ('landed','cancelled'));
END;

CREATE TRIGGER landed_marks AFTER INSERT ON landed
BEGIN
  UPDATE subtasks SET status = 'landed' WHERE id = NEW.subtask_id;
  UPDATE assign SET released_at = (strftime('%Y-%m-%dT%H:%M:%SZ','now')), release_reason = 'landed'
    WHERE subtask_id = NEW.subtask_id AND released_at IS NULL;
END;

CREATE VIEW ready AS
SELECT s.id, s.parent_id, s.priority, s.title, s.scope, s.depends_on
FROM subtasks s
WHERE s.status = 'open' AND NOT EXISTS (
  SELECT 1 FROM json_each(s.depends_on) d
  LEFT JOIN subtasks dep ON dep.id = d.value
  WHERE dep.id IS NULL OR dep.status <> 'landed')
ORDER BY s.priority DESC, s.id;

CREATE VIEW active AS
SELECT a.subtask_id, s.parent_id, s.title, a.agent, a.assigned_by, a.at, a.heartbeat_at, s.scope,
  CAST((julianday('now') - julianday(a.heartbeat_at)) * 1440 AS INTEGER) AS idle_min
FROM assign a JOIN subtasks s ON s.id = a.subtask_id
WHERE a.released_at IS NULL
ORDER BY a.subtask_id;

CREATE TRIGGER announce_no_update BEFORE UPDATE ON announce
BEGIN
  SELECT RAISE(ABORT, 'announce is append-only');
END;

CREATE TRIGGER announce_no_delete BEFORE DELETE ON announce
BEGIN
  SELECT RAISE(ABORT, 'announce is append-only');
END;

CREATE TRIGGER notes_no_update BEFORE UPDATE ON notes
BEGIN
  SELECT RAISE(ABORT, 'notes is append-only');
END;

CREATE TRIGGER notes_no_delete BEFORE DELETE ON notes
BEGIN
  SELECT RAISE(ABORT, 'notes is append-only');
END;

CREATE TRIGGER landed_no_update BEFORE UPDATE ON landed
BEGIN
  SELECT RAISE(ABORT, 'landed is append-only');
END;

CREATE TRIGGER landed_no_delete BEFORE DELETE ON landed
BEGIN
  SELECT RAISE(ABORT, 'landed is append-only');
END;
