use rusqlite::Connection;

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
CREATE TABLE IF NOT EXISTS graph (id TEXT PRIMARY KEY, created_at INTEGER, owner_id TEXT);
CREATE TABLE IF NOT EXISTS page_log (
  graph_id TEXT NOT NULL, page_id TEXT NOT NULL,
  seq INTEGER NOT NULL, change_id TEXT NOT NULL,
  client_id TEXT, client_seq INTEGER,
  frontier TEXT, payload BLOB NOT NULL, received_at INTEGER NOT NULL,
  PRIMARY KEY (graph_id, page_id, seq),
  UNIQUE (graph_id, change_id)
);
CREATE TABLE IF NOT EXISTS page_snapshot (
  graph_id TEXT NOT NULL, page_id TEXT NOT NULL,
  seq INTEGER NOT NULL, frontier TEXT, payload BLOB NOT NULL,
  PRIMARY KEY (graph_id, page_id)
);
CREATE TABLE IF NOT EXISTS graph_rev (graph_id TEXT PRIMARY KEY, rev INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS relay_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS blob (
  graph_id TEXT NOT NULL, hash TEXT NOT NULL,
  payload BLOB NOT NULL, received_at INTEGER NOT NULL,
  PRIMARY KEY (graph_id, hash)
);
"#;

const GRAPH_SCOPED_CHANGE_IDS: &str = r#"
CREATE TABLE page_log_v1 (
  graph_id TEXT NOT NULL, page_id TEXT NOT NULL,
  seq INTEGER NOT NULL, change_id TEXT NOT NULL,
  client_id TEXT, client_seq INTEGER,
  frontier TEXT, payload BLOB NOT NULL, received_at INTEGER NOT NULL,
  PRIMARY KEY (graph_id, page_id, seq),
  UNIQUE (graph_id, change_id)
);
INSERT INTO page_log_v1(graph_id, page_id, seq, change_id, client_id, client_seq,
  frontier, payload, received_at)
SELECT graph_id, page_id, seq, change_id, client_id, client_seq, frontier, payload, received_at
FROM page_log;
DROP TABLE page_log;
ALTER TABLE page_log_v1 RENAME TO page_log;
"#;

fn user_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
}

fn change_ids_are_global(conn: &Connection) -> rusqlite::Result<bool> {
    let sql: String = conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type='table' AND name='page_log'",
        [],
        |r| r.get(0),
    )?;
    Ok(sql.contains("change_id TEXT NOT NULL UNIQUE"))
}

pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(SCHEMA)?;
    if user_version(conn)? < 1 {
        conn.execute_batch("BEGIN IMMEDIATE")?;
        let step = (|| {
            if change_ids_are_global(conn)? {
                conn.execute_batch(GRAPH_SCOPED_CHANGE_IDS)?;
            }
            conn.execute_batch("PRAGMA user_version = 1")
        })();
        match step {
            Ok(()) => conn.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rusqlite::params;
    use utopia_proto::{PushRequest, UpdateIn};

    use crate::{Db, DEFAULT_QUOTA_BYTES};

    const SCHEMA_BEFORE_VERSIONS: &str = r#"
PRAGMA journal_mode = WAL;
CREATE TABLE graph (id TEXT PRIMARY KEY, created_at INTEGER, owner_id TEXT);
CREATE TABLE page_log (
  graph_id TEXT NOT NULL, page_id TEXT NOT NULL,
  seq INTEGER NOT NULL, change_id TEXT NOT NULL UNIQUE,
  client_id TEXT, client_seq INTEGER,
  frontier TEXT, payload BLOB NOT NULL, received_at INTEGER NOT NULL,
  PRIMARY KEY (graph_id, page_id, seq)
);
CREATE TABLE page_snapshot (
  graph_id TEXT NOT NULL, page_id TEXT NOT NULL,
  seq INTEGER NOT NULL, frontier TEXT, payload BLOB NOT NULL,
  PRIMARY KEY (graph_id, page_id)
);
CREATE TABLE graph_rev (graph_id TEXT PRIMARY KEY, rev INTEGER NOT NULL);
CREATE TABLE relay_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE blob (
  graph_id TEXT NOT NULL, hash TEXT NOT NULL,
  payload BLOB NOT NULL, received_at INTEGER NOT NULL,
  PRIMARY KEY (graph_id, hash)
);
INSERT INTO relay_meta(key, value) VALUES ('instance', 'old-instance');
"#;

    fn push(db: &Db, graph: &str, id: &str, payload: &[u8]) -> (usize, usize) {
        let r = db
            .push(
                graph,
                "page-a",
                "anonymous",
                PushRequest {
                    updates: vec![UpdateIn {
                        id: id.into(),
                        client_seq: 1,
                        frontier: String::new(),
                        payload: payload.to_vec(),
                    }],
                },
                DEFAULT_QUOTA_BYTES,
            )
            .unwrap();
        (r.accepted, r.duplicate)
    }

    #[test]
    fn p0_3_a_relay_database_from_before_versions_keeps_its_rows_and_scopes_change_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("relay.db");
        {
            let old = rusqlite::Connection::open(&path).unwrap();
            old.execute_batch(SCHEMA_BEFORE_VERSIONS).unwrap();
            old.execute(
                "INSERT INTO page_log VALUES ('graph-a', 'page-a', 1, 'dev:1', 'dev', 1, 'f', ?1, 5)",
                params![b"from graph a".to_vec()],
            )
            .unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(push(&db, "graph-b", "dev:1", b"from graph b"), (1, 0));
        assert_eq!(push(&db, "graph-a", "dev:1", b"again"), (0, 1));
        assert_eq!(push(&db, "graph-b", "dev:1", b"again"), (0, 1));
        let a = db.pull("graph-a", "page-a", 0).unwrap();
        let b = db.pull("graph-b", "page-a", 0).unwrap();
        assert_eq!(a.updates.len(), 1);
        assert_eq!(a.updates[0].payload, b"from graph a");
        assert_eq!(b.updates[0].payload, b"from graph b");
        assert_eq!(db.manifest("graph-a").unwrap().instance, "old-instance");
        drop(db);
        let again = Db::open(&path).unwrap();
        assert_eq!(again.pull("graph-a", "page-a", 0).unwrap().updates.len(), 1);
        let conn = rusqlite::Connection::open(&path).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 1);
    }
}
