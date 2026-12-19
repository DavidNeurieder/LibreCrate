use rusqlite::Connection;

/// Execute a PRAGMA statement that returns results without consuming the rows.
fn set_pragma(conn: &Connection, sql: &str) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare(sql)?;
    let _ = stmt.query([])?;
    Ok(())
}

/// Create all tables, FTS virtual table, triggers, and indexes.
pub fn create_all_tables(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS documents (
            id TEXT NOT NULL PRIMARY KEY,
            title TEXT NOT NULL,
            file_name TEXT NOT NULL,
            mime_type TEXT NOT NULL,
            file_path TEXT NOT NULL,
            file_size INTEGER NOT NULL,
            page_count INTEGER NOT NULL,
            author TEXT NOT NULL,
            description TEXT NOT NULL,
            thumbnail_path TEXT,
            imported_at INTEGER NOT NULL,
            last_opened_at INTEGER NOT NULL,
            modified_at INTEGER NOT NULL DEFAULT 0,
            is_favorite INTEGER NOT NULL DEFAULT 0,
            is_archived INTEGER NOT NULL DEFAULT 0,
            is_conflict INTEGER NOT NULL DEFAULT 0,
            conflict_with TEXT,
            collection_id TEXT,
            encryption_iv BLOB,
            barcode_format TEXT,
            barcode_value TEXT,
            current_page INTEGER NOT NULL DEFAULT 0,
            reading_position TEXT,
            content_hash TEXT,
            index_status TEXT NOT NULL DEFAULT 'pending',
            indexed_at INTEGER NOT NULL DEFAULT 0,
            index_error TEXT
        );

        CREATE TABLE IF NOT EXISTS tags (
            id TEXT NOT NULL PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            color INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS collections (
            id TEXT NOT NULL PRIMARY KEY,
            name TEXT NOT NULL,
            icon TEXT NOT NULL,
            sort_order INTEGER NOT NULL,
            parent_id TEXT
        );

        CREATE TABLE IF NOT EXISTS document_tags (
            document_id TEXT NOT NULL,
            tag_id TEXT NOT NULL,
            PRIMARY KEY (document_id, tag_id),
            FOREIGN KEY (document_id) REFERENCES documents(id) ON DELETE CASCADE,
            FOREIGN KEY (tag_id) REFERENCES tags(id) ON DELETE CASCADE
        );

        -- Metadata-only index. Full text lives once, in document_text_segments.
        CREATE VIRTUAL TABLE IF NOT EXISTS documents_meta_fts USING fts5(
            title, author, description,
            content='documents',
            content_rowid='rowid'
        );

        CREATE TABLE IF NOT EXISTS document_text_segments (
            id INTEGER PRIMARY KEY,
            document_id TEXT NOT NULL,
            format TEXT NOT NULL,
            segment_index INTEGER NOT NULL,
            location_kind TEXT NOT NULL,
            location_key TEXT NOT NULL,
            location_label TEXT NOT NULL,
            page_number INTEGER,
            text_content TEXT NOT NULL,
            content_hash TEXT NOT NULL,
            UNIQUE(document_id, segment_index),
            FOREIGN KEY (document_id) REFERENCES documents(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_segments_document_id ON document_text_segments(document_id);

        CREATE VIRTUAL TABLE IF NOT EXISTS document_segments_fts USING fts5(
            text_content,
            content='document_text_segments',
            content_rowid='id'
        );

        CREATE INDEX IF NOT EXISTS idx_document_tags_document_id
            ON document_tags(document_id);
        CREATE INDEX IF NOT EXISTS idx_document_tags_tag_id
            ON document_tags(tag_id);

        CREATE TABLE IF NOT EXISTS note_links (
            source_note_id TEXT NOT NULL,
            target_note_id TEXT,
            target_title TEXT NOT NULL,
            link_text TEXT NOT NULL,
            PRIMARY KEY (source_note_id, target_title, link_text),
            FOREIGN KEY (source_note_id) REFERENCES documents(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_note_links_source ON note_links(source_note_id);
        CREATE INDEX IF NOT EXISTS idx_note_links_target ON note_links(target_note_id);

        CREATE TABLE IF NOT EXISTS note_tasks (
            note_id TEXT NOT NULL,
            line_no INTEGER NOT NULL,
            text TEXT NOT NULL,
            is_completed INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (note_id, line_no),
            FOREIGN KEY (note_id) REFERENCES documents(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_note_tasks_note ON note_tasks(note_id);
        CREATE INDEX IF NOT EXISTS idx_note_tasks_done ON note_tasks(is_completed);

        CREATE TABLE IF NOT EXISTS note_revisions (
            id TEXT NOT NULL PRIMARY KEY,
            note_id TEXT NOT NULL,
            content TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            FOREIGN KEY (note_id) REFERENCES documents(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_note_revisions_note
            ON note_revisions(note_id, created_at DESC);

        CREATE TABLE IF NOT EXISTS note_drafts (
            note_id TEXT NOT NULL PRIMARY KEY,
            content TEXT NOT NULL,
            updated_at INTEGER NOT NULL,
            FOREIGN KEY (note_id) REFERENCES documents(id) ON DELETE CASCADE
        );

        CREATE TRIGGER IF NOT EXISTS meta_fts_after_insert AFTER INSERT ON documents BEGIN
            INSERT INTO documents_meta_fts(rowid, title, author, description)
            VALUES (new.rowid, new.title, new.author, new.description);
        END;
        CREATE TRIGGER IF NOT EXISTS meta_fts_after_delete AFTER DELETE ON documents BEGIN
            INSERT INTO documents_meta_fts(documents_meta_fts, rowid, title, author, description)
            VALUES ('delete', old.rowid, old.title, old.author, old.description);
        END;
        CREATE TRIGGER IF NOT EXISTS meta_fts_after_update AFTER UPDATE OF title, author, description ON documents BEGIN
            INSERT INTO documents_meta_fts(documents_meta_fts, rowid, title, author, description)
            VALUES ('delete', old.rowid, old.title, old.author, old.description);
            INSERT INTO documents_meta_fts(rowid, title, author, description)
            VALUES (new.rowid, new.title, new.author, new.description);
        END;

        CREATE TRIGGER IF NOT EXISTS seg_fts_after_insert AFTER INSERT ON document_text_segments BEGIN
            INSERT INTO document_segments_fts(rowid, text_content)
            VALUES (new.id, new.text_content);
        END;
        CREATE TRIGGER IF NOT EXISTS seg_fts_after_delete AFTER DELETE ON document_text_segments BEGIN
            INSERT INTO document_segments_fts(document_segments_fts, rowid, text_content)
            VALUES ('delete', old.id, old.text_content);
        END;
        CREATE TRIGGER IF NOT EXISTS seg_fts_after_update AFTER UPDATE ON document_text_segments BEGIN
            INSERT INTO document_segments_fts(document_segments_fts, rowid, text_content)
            VALUES ('delete', old.id, old.text_content);
            INSERT INTO document_segments_fts(rowid, text_content)
            VALUES (new.id, new.text_content);
        END;
        ",
    )?;

    Ok(())
}

/// Schema version history:
///   0 — initial
///   1 — add `content_hash` column
///   2 — document_text_segments FTS index + index status columns
///   3 — metadata FTS index; segment text backfilled from legacy full text
///   4 — add `is_archived` to documents
///   5 — add note_links table for wiki links/backlinks
///   6 — add note_tasks table for markdown checkbox tasks
///   7 — add note_revisions table for local revision snapshots
///   8 — add note_drafts table for encrypted draft recovery
///
/// The version written by [`create_all_tables`].
pub const CURRENT_SCHEMA_VERSION: i64 = 8;

/// Migrate the schema from an older version up to [`CURRENT_SCHEMA_VERSION`].
///
/// Runs in a single `BEGIN IMMEDIATE … COMMIT` transaction: either every step
/// commits, or the database is left exactly as it was. Idempotent — calling it
/// on an up-to-date database is a no-op.
pub fn migrate_schema(conn: &Connection) -> rusqlite::Result<()> {
    let from = get_schema_version(conn)?;
    if from >= CURRENT_SCHEMA_VERSION {
        return Ok(());
    }

    conn.execute_batch("BEGIN IMMEDIATE")?;
    match apply_migrations(conn, from) {
        Ok(()) => conn.execute_batch("COMMIT"),
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// Apply each step from `from` up to the current version (inside a transaction).
fn apply_migrations(conn: &Connection, mut version: i64) -> rusqlite::Result<()> {
    while version < CURRENT_SCHEMA_VERSION {
        match version {
            // v0 -> v1: add `content_hash` to pre-existing databases.
            0 => {
                if !column_exists(conn, "documents", "content_hash")? {
                    conn.execute_batch("ALTER TABLE documents ADD COLUMN content_hash TEXT")?;
                }
            }
            // v1 -> v2: segment-level search index + index status.
            1 => {
                if !column_exists(conn, "documents", "index_status")? {
                    conn.execute_batch(
                        "ALTER TABLE documents ADD COLUMN index_status TEXT NOT NULL DEFAULT 'pending'",
                    )?;
                }
                if !column_exists(conn, "documents", "indexed_at")? {
                    conn.execute_batch(
                        "ALTER TABLE documents ADD COLUMN indexed_at INTEGER NOT NULL DEFAULT 0",
                    )?;
                }
                if !column_exists(conn, "documents", "index_error")? {
                    conn.execute_batch("ALTER TABLE documents ADD COLUMN index_error TEXT")?;
                }
                conn.execute_batch(
                    "
                    CREATE TABLE IF NOT EXISTS document_text_segments (
                        id INTEGER PRIMARY KEY,
                        document_id TEXT NOT NULL,
                        format TEXT NOT NULL,
                        segment_index INTEGER NOT NULL,
                        location_kind TEXT NOT NULL,
                        location_key TEXT NOT NULL,
                        location_label TEXT NOT NULL,
                        page_number INTEGER,
                        text_content TEXT NOT NULL,
                        content_hash TEXT NOT NULL,
                        UNIQUE(document_id, segment_index),
                        FOREIGN KEY (document_id) REFERENCES documents(id) ON DELETE CASCADE
                    );
                    CREATE INDEX IF NOT EXISTS idx_segments_document_id ON document_text_segments(document_id);
                    CREATE VIRTUAL TABLE IF NOT EXISTS document_segments_fts USING fts5(
                        text_content,
                        content='document_text_segments',
                        content_rowid='id'
                    );
                    CREATE TRIGGER IF NOT EXISTS seg_fts_after_insert AFTER INSERT ON document_text_segments BEGIN
                        INSERT INTO document_segments_fts(rowid, text_content)
                        VALUES (new.id, new.text_content);
                    END;
                    CREATE TRIGGER IF NOT EXISTS seg_fts_after_delete AFTER DELETE ON document_text_segments BEGIN
                        INSERT INTO document_segments_fts(document_segments_fts, rowid, text_content)
                        VALUES ('delete', old.id, old.text_content);
                    END;
                    CREATE TRIGGER IF NOT EXISTS seg_fts_after_update AFTER UPDATE ON document_text_segments BEGIN
                        INSERT INTO document_segments_fts(document_segments_fts, rowid, text_content)
                        VALUES ('delete', old.id, old.text_content);
                        INSERT INTO document_segments_fts(rowid, text_content)
                        VALUES (new.id, new.text_content);
                    END;
                    ",
                )?;
            }
            // v2 -> v3: add a metadata-only FTS table and make sure every
            // legacy document has segment rows (the single stored text copy).
            2 => {
                let has_meta_cols = column_exists(conn, "documents", "author")?
                    && column_exists(conn, "documents", "description")?;
                if has_meta_cols {
                    conn.execute_batch(
                        "
                        CREATE VIRTUAL TABLE IF NOT EXISTS documents_meta_fts USING fts5(
                            title, author, description,
                            content='documents',
                            content_rowid='rowid'
                        );
                        CREATE TRIGGER IF NOT EXISTS meta_fts_after_insert AFTER INSERT ON documents BEGIN
                            INSERT INTO documents_meta_fts(rowid, title, author, description)
                            VALUES (new.rowid, new.title, new.author, new.description);
                        END;
                        CREATE TRIGGER IF NOT EXISTS meta_fts_after_delete AFTER DELETE ON documents BEGIN
                            INSERT INTO documents_meta_fts(documents_meta_fts, rowid, title, author, description)
                            VALUES ('delete', old.rowid, old.title, old.author, old.description);
                        END;
                        CREATE TRIGGER IF NOT EXISTS meta_fts_after_update AFTER UPDATE OF title, author, description ON documents BEGIN
                            INSERT INTO documents_meta_fts(documents_meta_fts, rowid, title, author, description)
                            VALUES ('delete', old.rowid, old.title, old.author, old.description);
                            INSERT INTO documents_meta_fts(rowid, title, author, description)
                            VALUES (new.rowid, new.title, new.author, new.description);
                        END;
                        ",
                    )?;
                }

                if column_exists(conn, "documents", "text_content")?
                    && column_exists(conn, "documents", "mime_type")?
                {
                    let rows: Vec<(String, String, String)> = {
                        let mut stmt = conn.prepare(
                            "SELECT d.id, d.mime_type, d.text_content
                             FROM documents d
                             WHERE d.text_content IS NOT NULL AND TRIM(d.text_content) != ''
                               AND NOT EXISTS (SELECT 1 FROM document_text_segments s
                                               WHERE s.document_id = d.id)",
                        )?;
                        let mapped =
                            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
                        mapped.filter_map(|r| r.ok()).collect()
                    };
                    for (id, mime, text) in rows {
                        crate::db::fts::backfill_segments_from_text_content(
                            conn, &id, &mime, &text,
                        )?;
                    }
                }

                // Rebuild indexes from their source tables so rows that predate
                // the triggers are indexed exactly once.
                if has_meta_cols {
                    conn.execute_batch(
                        "INSERT INTO documents_meta_fts(documents_meta_fts) VALUES('rebuild');",
                    )?;
                }
                if table_exists(conn, "document_segments_fts")? {
                    conn.execute_batch(
                        "INSERT INTO document_segments_fts(document_segments_fts) VALUES('rebuild');",
                    )?;
                }

                // Drop the legacy duplicate full-text store.
                conn.execute_batch(
                    "
                    DROP TRIGGER IF EXISTS fts_after_insert;
                    DROP TRIGGER IF EXISTS fts_after_delete;
                    DROP TRIGGER IF EXISTS fts_after_update;
                    DROP TABLE IF EXISTS documents_fts;
                    ",
                )?;
                if column_exists(conn, "documents", "text_content")? {
                    conn.execute_batch("ALTER TABLE documents DROP COLUMN text_content;")?;
                }
            }
            // v3 -> v4: archive flag for notes/documents.
            3 => {
                if !column_exists(conn, "documents", "is_archived")? {
                    conn.execute_batch(
                        "ALTER TABLE documents ADD COLUMN is_archived INTEGER NOT NULL DEFAULT 0",
                    )?;
                }
            }
            // v4 -> v5: wiki links/backlinks index.
            4 => {
                conn.execute_batch(
                    "
                    CREATE TABLE IF NOT EXISTS note_links (
                        source_note_id TEXT NOT NULL,
                        target_note_id TEXT,
                        target_title TEXT NOT NULL,
                        link_text TEXT NOT NULL,
                        PRIMARY KEY (source_note_id, target_title, link_text),
                        FOREIGN KEY (source_note_id) REFERENCES documents(id) ON DELETE CASCADE
                    );
                    CREATE INDEX IF NOT EXISTS idx_note_links_source ON note_links(source_note_id);
                    CREATE INDEX IF NOT EXISTS idx_note_links_target ON note_links(target_note_id);
                    ",
                )?;
            }
            // v5 -> v6: markdown tasks index.
            5 => {
                conn.execute_batch(
                    "
                    CREATE TABLE IF NOT EXISTS note_tasks (
                        note_id TEXT NOT NULL,
                        line_no INTEGER NOT NULL,
                        text TEXT NOT NULL,
                        is_completed INTEGER NOT NULL DEFAULT 0,
                        PRIMARY KEY (note_id, line_no),
                        FOREIGN KEY (note_id) REFERENCES documents(id) ON DELETE CASCADE
                    );
                    CREATE INDEX IF NOT EXISTS idx_note_tasks_note ON note_tasks(note_id);
                    CREATE INDEX IF NOT EXISTS idx_note_tasks_done ON note_tasks(is_completed);
                    ",
                )?;
            }
            // v6 -> v7: local note revision snapshots.
            6 => {
                conn.execute_batch(
                    "
                    CREATE TABLE IF NOT EXISTS note_revisions (
                        id TEXT NOT NULL PRIMARY KEY,
                        note_id TEXT NOT NULL,
                        content TEXT NOT NULL,
                        created_at INTEGER NOT NULL,
                        FOREIGN KEY (note_id) REFERENCES documents(id) ON DELETE CASCADE
                    );
                    CREATE INDEX IF NOT EXISTS idx_note_revisions_note
                        ON note_revisions(note_id, created_at DESC);
                    ",
                )?;
            }
            // v7 -> v8: encrypted draft recovery (stored inside SQLCipher DB).
            7 => {
                conn.execute_batch(
                    "
                    CREATE TABLE IF NOT EXISTS note_drafts (
                        note_id TEXT NOT NULL PRIMARY KEY,
                        content TEXT NOT NULL,
                        updated_at INTEGER NOT NULL,
                        FOREIGN KEY (note_id) REFERENCES documents(id) ON DELETE CASCADE
                    );
                    ",
                )?;
            }
            other => {
                return Err(rusqlite::Error::InvalidParameterName(format!(
                    "no migration path from schema version {other} to {CURRENT_SCHEMA_VERSION}"
                )));
            }
        }
        version += 1;
        set_schema_version(conn, version)?;
    }
    Ok(())
}

/// True if `table` has a column named `column` (keeps migrations idempotent).
fn column_exists(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn table_exists(conn: &Connection, table: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type IN ('table','view') AND name = ?1)",
        [table],
        |r| r.get(0),
    )
}

/// Open a SQLCipher-encrypted database.
/// Cipher settings are set BEFORE the key, as recommended by SQLCipher docs.
pub fn open_encrypted(path: &str, master_key: &[u8]) -> rusqlite::Result<Connection> {
    let hex_key = hex::encode(master_key);
    let conn = Connection::open(path)?;
    set_pragma(&conn, "PRAGMA cipher_compatibility = 4")?;
    set_pragma(&conn, "PRAGMA cipher_kdf_algorithm = sha512")?;
    set_pragma(&conn, "PRAGMA cipher_hmac_algorithm = sha512")?;
    set_pragma(&conn, "PRAGMA kdf_iter = 256000")?;
    set_pragma(&conn, "PRAGMA cipher_page_size = 4096")?;
    set_pragma(&conn, "PRAGMA cipher_default_kdf_iter = 256000")?;
    set_pragma(&conn, &format!("PRAGMA key = \"x'{hex_key}'\""))?;
    // Verify the key
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(conn)
}

pub fn open_plain(path: &str) -> rusqlite::Result<Connection> {
    Connection::open(path)
}

pub fn get_schema_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
}

pub fn set_schema_version(conn: &Connection, version: i64) -> rusqlite::Result<()> {
    conn.execute_batch(&format!("PRAGMA user_version = {version}"))
}

/// Open an encrypted DB and create all tables in one call.
/// Creates parent directories if they don't exist.
pub fn create_encrypted_db(path: &str, master_key: &[u8]) -> rusqlite::Result<Connection> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    }
    let conn = open_encrypted(path, master_key)?;
    create_all_tables(&conn)?;
    migrate_schema(&conn)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_all_tables_plain_db() {
        let conn = Connection::open_in_memory().unwrap();
        create_all_tables(&conn).unwrap();

        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        assert!(tables.contains(&"documents".into()));
        assert!(tables.contains(&"tags".into()));
        assert!(tables.contains(&"collections".into()));
        assert!(tables.contains(&"document_tags".into()));

        let fts_exists: bool = conn
            .prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name='documents_fts'")
            .unwrap()
            .exists([])
            .unwrap();
        assert!(!fts_exists, "legacy documents_fts should be removed");
        let meta_fts_exists: bool = conn
            .prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name='documents_meta_fts'")
            .unwrap()
            .exists([])
            .unwrap();
        assert!(meta_fts_exists);
        assert!(!column_exists(&conn, "documents", "text_content").unwrap());
    }

    #[test]
    fn test_open_encrypted_in_memory() {
        let master_key = (0..32).collect::<Vec<u8>>();
        let conn = Connection::open_in_memory().unwrap();
        let hex_key = hex::encode(&master_key);
        set_pragma(&conn, "PRAGMA cipher_compatibility = 4").unwrap();
        set_pragma(&conn, &format!("PRAGMA key = \"x'{hex_key}'\"")).unwrap();
        conn.execute("CREATE TABLE t (id INTEGER)", []).unwrap();
        conn.execute("INSERT INTO t VALUES (42)", []).unwrap();
        let val: i32 = conn
            .query_row("SELECT id FROM t", [], |row| row.get(0))
            .unwrap();
        assert_eq!(val, 42);
    }

    #[test]
    fn test_encrypted_db_file_roundtrip() {
        let master_key = (0..32).collect::<Vec<u8>>();
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.path().to_str().unwrap().to_string();

        {
            let conn = open_encrypted(&path, &master_key).unwrap();
            create_all_tables(&conn).unwrap();
            conn.execute(
                "INSERT INTO documents (id, title, file_name, mime_type, file_path, file_size, page_count, author, description, imported_at, last_opened_at, modified_at, is_favorite, is_conflict, current_page) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                rusqlite::params!["doc1", "Test Doc", "test.txt", "text/plain", "files/test.txt", 100i64, 1, "Author", "Desc", 1000i64, 1000i64, 1000i64, 0, 0, 0],
            ).unwrap();
        }

        {
            let conn = open_encrypted(&path, &master_key).unwrap();
            let title: String = conn
                .query_row(
                    "SELECT title FROM documents WHERE id = ?1",
                    ["doc1"],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(title, "Test Doc");
        }
    }

    #[test]
    fn test_wrong_key_fails() {
        let master_key = (0..32).collect::<Vec<u8>>();
        let wrong_key = (1..33).collect::<Vec<u8>>();
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.path().to_str().unwrap().to_string();

        {
            let conn = open_encrypted(&path, &master_key).unwrap();
            create_all_tables(&conn).unwrap();
        }

        {
            let result = open_encrypted(&path, &wrong_key);
            assert!(result.is_err());
        }
    }

    #[test]
    fn test_migrate_schema_adds_content_hash_and_is_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        // Minimal v0 schema: `documents` without content_hash, user_version 0.
        conn.execute_batch(
            "CREATE TABLE documents (id TEXT NOT NULL PRIMARY KEY, title TEXT NOT NULL);
             INSERT INTO documents (id, title) VALUES ('d1', 'Doc');",
        )
        .unwrap();
        assert_eq!(get_schema_version(&conn).unwrap(), 0);
        assert!(!column_exists(&conn, "documents", "content_hash").unwrap());

        migrate_schema(&conn).unwrap();

        assert_eq!(get_schema_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(column_exists(&conn, "documents", "content_hash").unwrap());
        let title: String = conn
            .query_row("SELECT title FROM documents WHERE id = 'd1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(title, "Doc", "migration must preserve existing rows");

        // Idempotent: re-running is a no-op, not a recursion.
        migrate_schema(&conn).unwrap();
        assert_eq!(get_schema_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_migrate_v2_backfills_segments_and_meta_index() {
        let conn = Connection::open_in_memory().unwrap();
        // Simulate a v2 database: documents has text_content + legacy FTS,
        // segments exist, but no meta FTS and no v3 cleanup.
        conn.execute_batch(
            "
            CREATE TABLE documents (
                id TEXT NOT NULL PRIMARY KEY,
                title TEXT NOT NULL,
                file_name TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                file_path TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                page_count INTEGER NOT NULL,
                author TEXT NOT NULL,
                description TEXT NOT NULL,
                thumbnail_path TEXT,
                imported_at INTEGER NOT NULL,
                last_opened_at INTEGER NOT NULL,
                modified_at INTEGER NOT NULL DEFAULT 0,
                is_favorite INTEGER NOT NULL DEFAULT 0,
                is_conflict INTEGER NOT NULL DEFAULT 0,
                conflict_with TEXT,
                collection_id TEXT,
                encryption_iv BLOB,
                text_content TEXT,
                barcode_format TEXT,
                barcode_value TEXT,
                current_page INTEGER NOT NULL DEFAULT 0,
                reading_position TEXT,
                content_hash TEXT,
                index_status TEXT NOT NULL DEFAULT 'pending',
                indexed_at INTEGER NOT NULL DEFAULT 0,
                index_error TEXT
            );
            CREATE VIRTUAL TABLE documents_fts USING fts5(title, author, description, text_content);
            CREATE TRIGGER fts_after_insert AFTER INSERT ON documents BEGIN
                INSERT INTO documents_fts(rowid, title, author, description, text_content)
                VALUES (new.rowid, new.title, new.author, new.description, new.text_content);
            END;
            CREATE TRIGGER fts_after_delete AFTER DELETE ON documents BEGIN
                DELETE FROM documents_fts WHERE rowid = old.rowid;
            END;
            CREATE TRIGGER fts_after_update AFTER UPDATE OF title, author, description, text_content ON documents BEGIN
                DELETE FROM documents_fts WHERE rowid = old.rowid;
                INSERT INTO documents_fts(rowid, title, author, description, text_content)
                VALUES (new.rowid, new.title, new.author, new.description, new.text_content);
            END;
            CREATE TABLE document_text_segments (
                id INTEGER PRIMARY KEY,
                document_id TEXT NOT NULL,
                format TEXT NOT NULL,
                segment_index INTEGER NOT NULL,
                location_kind TEXT NOT NULL,
                location_key TEXT NOT NULL,
                location_label TEXT NOT NULL,
                page_number INTEGER,
                text_content TEXT NOT NULL,
                content_hash TEXT NOT NULL,
                UNIQUE(document_id, segment_index)
            );
            CREATE VIRTUAL TABLE document_segments_fts USING fts5(
                text_content, content='document_text_segments', content_rowid='id'
            );
            CREATE TRIGGER seg_fts_after_insert AFTER INSERT ON document_text_segments BEGIN
                INSERT INTO document_segments_fts(rowid, text_content) VALUES (new.id, new.text_content);
            END;
            CREATE TRIGGER seg_fts_after_delete AFTER DELETE ON document_text_segments BEGIN
                INSERT INTO document_segments_fts(document_segments_fts, rowid, text_content)
                VALUES ('delete', old.id, old.text_content);
            END;
            CREATE TRIGGER seg_fts_after_update AFTER UPDATE ON document_text_segments BEGIN
                INSERT INTO document_segments_fts(document_segments_fts, rowid, text_content)
                VALUES ('delete', old.id, old.text_content);
                INSERT INTO document_segments_fts(rowid, text_content) VALUES (new.id, new.text_content);
            END;
            INSERT INTO documents (id, title, file_name, mime_type, file_path, file_size,
                                    page_count, author, description, imported_at, last_opened_at,
                                    text_content)
             VALUES ('old1', 'Old Book', 'old.epub', 'application/epub+zip', 'files/old1', 10,
                     1, 'Jane Doe', 'A legacy book', 0, 0,
                     'First chapter text.[SECTION=1]Second chapter text.[SECTION=2]');
            ",
        )
        .unwrap();
        set_schema_version(&conn, 2).unwrap();

        migrate_schema(&conn).unwrap();

        assert_eq!(get_schema_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
        let segments: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM document_text_segments WHERE document_id = 'old1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(segments, 2, "legacy text must be split into segments");

        let meta_hits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM documents_meta_fts WHERE documents_meta_fts MATCH 'Jane'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(meta_hits, 1, "author must be indexed in metadata FTS");

        let text_hits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM document_segments_fts WHERE document_segments_fts MATCH 'chapter'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(text_hits, 2);

        // Legacy duplicate storage removed.
        assert!(!column_exists(&conn, "documents", "text_content").unwrap());
        let legacy_fts: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'documents_fts')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!legacy_fts);
    }

    #[test]
    fn test_migrate_schema_noop_on_current_db() {
        let conn = Connection::open_in_memory().unwrap();
        create_all_tables(&conn).unwrap();
        set_schema_version(&conn, CURRENT_SCHEMA_VERSION).unwrap();

        migrate_schema(&conn).unwrap();

        assert_eq!(get_schema_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(column_exists(&conn, "documents", "content_hash").unwrap());
    }

    #[test]
    fn test_migrate_v7_to_v8_adds_note_drafts_and_preserves_data() {
        let conn = Connection::open_in_memory().unwrap();
        // Simulate a v7 database: documents + note_links + note_tasks + note_revisions.
        conn.execute_batch(
            "
            CREATE TABLE documents (
                id TEXT NOT NULL PRIMARY KEY,
                title TEXT NOT NULL,
                file_name TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                file_path TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                page_count INTEGER NOT NULL,
                author TEXT NOT NULL,
                description TEXT NOT NULL,
                imported_at INTEGER NOT NULL,
                last_opened_at INTEGER NOT NULL,
                modified_at INTEGER NOT NULL DEFAULT 0,
                is_favorite INTEGER NOT NULL DEFAULT 0,
                is_archived INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE note_links (
                source_note_id TEXT NOT NULL,
                target_note_id TEXT,
                target_title TEXT NOT NULL,
                link_text TEXT NOT NULL,
                PRIMARY KEY (source_note_id, target_title, link_text)
            );
            CREATE TABLE note_tasks (
                note_id TEXT NOT NULL,
                line_no INTEGER NOT NULL,
                text TEXT NOT NULL,
                is_completed INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (note_id, line_no)
            );
            CREATE TABLE note_revisions (
                id TEXT NOT NULL PRIMARY KEY,
                note_id TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            INSERT INTO documents (id,title,file_name,mime_type,file_path,file_size,page_count,author,description,imported_at,last_opened_at)
                VALUES ('n1','Note 1','note.md','text/markdown','files/n1',0,0,'','',0,0);
            INSERT INTO note_links (source_note_id,target_note_id,target_title,link_text)
                VALUES ('n1',NULL,'Other','Other');
            INSERT INTO note_tasks (note_id,line_no,text,is_completed)
                VALUES ('n1',0,'todo',0);
            INSERT INTO note_revisions (id,note_id,content,created_at)
                VALUES ('r1','n1','hello',123);
            ",
        )
        .unwrap();
        set_schema_version(&conn, 7).unwrap();

        migrate_schema(&conn).unwrap();

        assert_eq!(get_schema_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
        assert!(
            table_exists(&conn, "note_drafts").unwrap(),
            "note_drafts table must exist after v8 migration"
        );

        let links: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM note_links WHERE source_note_id='n1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let tasks: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM note_tasks WHERE note_id='n1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let revs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM note_revisions WHERE note_id='n1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let docs: i64 = conn
            .query_row("SELECT COUNT(*) FROM documents WHERE id='n1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(docs, 1);
        assert_eq!(links, 1);
        assert_eq!(tasks, 1);
        assert_eq!(revs, 1);

        // New table is usable.
        conn.execute(
            "INSERT INTO note_drafts (note_id, content, updated_at) VALUES ('n1','draft',1)",
            [],
        )
        .unwrap();
        let draft: String = conn
            .query_row(
                "SELECT content FROM note_drafts WHERE note_id='n1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(draft, "draft");
    }
}
