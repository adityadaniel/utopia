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

fn hash_plaintext_owners(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("PRAGMA secure_delete = ON")?;
    let owners = conn
        .prepare(
            "SELECT id, owner_id FROM graph WHERE owner_id IS NOT NULL
             AND owner_id <> 'anonymous' AND owner_id NOT LIKE 'sha256:%'",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, owner) in owners {
        conn.execute(
            "UPDATE graph SET owner_id=?1 WHERE id=?2",
            rusqlite::params![crate::token_identity(&owner), id],
        )?;
    }
    Ok(())
}

fn step(
    conn: &Connection,
    version: i64,
    change: impl FnOnce(&Connection) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
    if user_version(conn)? >= version {
        return Ok(());
    }
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let done =
        change(conn).and_then(|()| conn.execute_batch(&format!("PRAGMA user_version = {version}")));
    match done {
        Ok(()) => conn.execute_batch("COMMIT"),
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(SCHEMA)?;
    step(conn, 1, |conn| {
        if change_ids_are_global(conn)? {
            conn.execute_batch(GRAPH_SCOPED_CHANGE_IDS)?;
        }
        Ok(())
    })?;
    step(conn, 2, hash_plaintext_owners)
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

    fn file_holds(dir: &std::path::Path, needle: &[u8]) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| {
                std::fs::read(e.path())
                    .unwrap()
                    .windows(needle.len())
                    .any(|w| w == needle)
            })
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn p0_5a_an_old_plaintext_owner_becomes_a_digest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("relay.db");
        let token = "plain-token-6b1f0e";
        {
            let old = rusqlite::Connection::open(&path).unwrap();
            old.execute_batch(SCHEMA_BEFORE_VERSIONS).unwrap();
            old.execute(
                "INSERT INTO graph VALUES ('graph-a', 1, ?1), ('graph-b', 1, 'anonymous')",
                params![token],
            )
            .unwrap();
        }
        assert_eq!(file_holds(dir.path(), token.as_bytes()), vec!["relay.db"]);
        drop(Db::open(&path).unwrap());
        let conn = rusqlite::Connection::open(&path).unwrap();
        let owners: Vec<String> = conn
            .prepare("SELECT owner_id FROM graph ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            owners,
            vec![crate::token_identity(token), "anonymous".to_string()]
        );
        drop(conn);
        assert!(file_holds(dir.path(), token.as_bytes()).is_empty());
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
        assert_eq!(version, 2);
    }
}
