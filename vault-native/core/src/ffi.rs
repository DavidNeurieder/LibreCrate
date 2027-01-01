use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------------------
// DbHandle — managed SQLCipher connection
// ---------------------------------------------------------------------------

/// Atomically-held vault state. On `lock()` the connection is closed and the
/// master key zeroized, satisfying the invariant "a locked vault has no usable
/// DB encryption key and no open encrypted connection".
struct DbState {
    conn: Option<rusqlite::Connection>,
    encryption_key: Option<crate::crypto::secrets::MasterKey>,
}

#[derive(uniffi::Object)]
pub struct DbHandle {
    inner: Arc<Mutex<DbState>>,
}

#[uniffi::export]
impl DbHandle {
    #[uniffi::constructor]
    pub fn open_encrypted(path: String, master_key: Vec<u8>) -> Result<Self, crate::error::Error> {
        let conn = crate::db::schema::open_encrypted(&path, &master_key)?;
        crate::db::create_all_tables(&conn)?;
        crate::db::schema::migrate_schema(&conn)?;
        Ok(Self {
            inner: Arc::new(Mutex::new(DbState {
                conn: Some(conn),
                encryption_key: Some(crate::crypto::secrets::MasterKey(master_key)),
            })),
        })
    }

    #[uniffi::constructor]
    pub fn open_plain(path: String) -> Result<Self, crate::error::Error> {
        let conn = crate::db::schema::open_plain(&path)?;
        crate::db::create_all_tables(&conn)?;
        crate::db::schema::migrate_schema(&conn)?;
        Ok(Self {
            inner: Arc::new(Mutex::new(DbState {
                conn: Some(conn),
                encryption_key: None,
            })),
        })
    }

    #[uniffi::constructor]
    pub fn create_encrypted(
        path: String,
        master_key: Vec<u8>,
    ) -> Result<Self, crate::error::Error> {
        let conn = crate::db::schema::create_encrypted_db(&path, &master_key)?;
        Ok(Self {
            inner: Arc::new(Mutex::new(DbState {
                conn: Some(conn),
                encryption_key: Some(crate::crypto::secrets::MasterKey(master_key)),
            })),
        })
    }

    /// Lock the vault: close the SQLCipher connection and zeroize the master
    /// key. Idempotent — safe to call on an already-locked handle.
    pub fn lock(&self) -> Result<(), crate::error::Error> {
        let mut state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        if let Some(conn) = state.conn.take() {
            let _ = conn.close();
        }
        if let Some(mut key) = state.encryption_key.take() {
            use zeroize::Zeroize;
            key.zeroize();
        }
        Ok(())
    }

    pub fn is_locked(&self) -> bool {
        self.inner.lock().map(|s| s.conn.is_none()).unwrap_or(true)
    }

    pub fn list_documents(
        &self,
    ) -> Result<Vec<crate::db::queries::DocumentRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::list_documents(conn)?)
    }

    pub fn get_document(
        &self,
        id: String,
    ) -> Result<Option<crate::db::queries::DocumentRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::get_document(conn, &id)?)
    }

    pub fn find_document_by_hash(
        &self,
        hash: String,
    ) -> Result<Option<crate::db::queries::DocumentRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::find_document_by_hash(conn, &hash)?)
    }

    pub fn add_document(
        &self,
        doc: crate::db::queries::DocumentRow,
    ) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::add_document(conn, &doc)?)
    }

    pub fn delete_document(&self, id: String) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        let _ = crate::db::fts::delete_document_segments(conn, &id);
        Ok(crate::db::queries::delete_document(conn, &id)?)
    }

    pub fn update_document(
        &self,
        id: String,
        title: String,
        is_favorite: bool,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::update_document(
            conn,
            &id,
            &title,
            is_favorite,
        )?)
    }

    pub fn update_document_title(
        &self,
        id: String,
        new_title: String,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        let existing = crate::db::queries::get_document(conn, &id)?
            .ok_or_else(|| crate::error::Error::Database(format!("Document {} not found", id)))?;
        Ok(crate::db::queries::update_document(
            conn,
            &id,
            &new_title,
            existing.is_favorite,
        )?)
    }

    pub fn add_document_full(
        &self,
        doc: crate::db::queries::DocumentRow,
        text_content: Option<String>,
    ) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        crate::db::queries::add_document_full(conn, &doc, text_content.as_deref())?;
        match text_content.as_deref() {
            Some(text) if !text.trim().is_empty() => {
                let _ = crate::db::fts::backfill_segments_from_text_content(
                    conn,
                    &doc.id,
                    &doc.mime_type,
                    text,
                );
            }
            _ => {
                let _ = crate::db::fts::delete_document_segments(conn, &doc.id);
            }
        }
        Ok(())
    }

    pub fn list_collections(
        &self,
    ) -> Result<Vec<crate::db::queries::CollectionRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::list_collections(conn)?)
    }

    pub fn list_tags(&self) -> Result<Vec<crate::db::queries::TagRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::list_tags(conn)?)
    }

    /// Backfill/extend a document's indexed text after import. The FTS trigger
    /// re-indexes text_content so later searches pick up the content.
    pub fn update_document_text_content(
        &self,
        id: String,
        text_content: Option<String>,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        let updated =
            crate::db::queries::update_document_text_content(conn, &id, text_content.as_deref())?;
        if updated {
            let mime = crate::db::queries::get_document(conn, &id)?
                .map(|d| d.mime_type)
                .unwrap_or_default();
            match text_content.as_deref() {
                Some(text) if !text.trim().is_empty() => {
                    let _ =
                        crate::db::fts::backfill_segments_from_text_content(conn, &id, &mime, text);
                }
                _ => {
                    let _ = crate::db::fts::delete_document_segments(conn, &id);
                }
            }
        }
        Ok(updated)
    }

    pub fn search_documents(
        &self,
        query: String,
    ) -> Result<Vec<crate::db::fts::FtsResult>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::fts::search(conn, &query)?)
    }

    pub fn search_documents_with_snippet(
        &self,
        query: String,
    ) -> Result<Vec<crate::db::fts::FtsSnippetResult>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::fts::search_with_snippet(conn, &query)?)
    }

    pub fn search_documents_with_all_matches(
        &self,
        query: String,
    ) -> Result<Vec<crate::db::fts::MultiMatchResult>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::fts::search_grouped_matches(conn, &query)?)
    }

    pub fn search_in_document(
        &self,
        document_id: String,
        query: String,
    ) -> Result<Vec<crate::db::fts::FtsSnippetResult>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::fts::search_in_document(
            conn,
            &document_id,
            &query,
        )?)
    }

    pub fn search_library_hits(
        &self,
        query: String,
        limit: u32,
    ) -> Result<Vec<crate::db::fts::DocumentSearchHit>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::fts::search_library_hits(conn, &query, limit)?)
    }

    pub fn search_document_hits(
        &self,
        document_id: String,
        query: String,
        limit: u32,
    ) -> Result<Vec<crate::db::fts::DocumentSearchHit>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::fts::search_document_hits(
            conn,
            &document_id,
            &query,
            limit,
        )?)
    }

    pub fn get_index_status(
        &self,
        document_id: String,
    ) -> Result<crate::db::fts::IndexStatus, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::fts::get_index_status(conn, &document_id)?)
    }

    pub fn backfill_search_segments(&self) -> Result<u32, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        // Legacy path: older DBs kept full text in documents.text_content.
        let has_text_content: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('documents') WHERE name = 'text_content'",
                [],
                |r| r.get::<_, i64>(0).map(|v| v > 0),
            )
            .unwrap_or(false);
        if !has_text_content {
            return Ok(0);
        }
        let mut stmt = conn.prepare(
            "SELECT id, mime_type, text_content FROM documents
             WHERE text_content IS NOT NULL AND TRIM(text_content) != ''
               AND NOT EXISTS (SELECT 1 FROM document_text_segments s WHERE s.document_id = documents.id)",
        )?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .filter_map(|r| r.ok())
            .collect();
        let mut count: u32 = 0;
        for (id, mime, text) in rows {
            if crate::db::fts::backfill_segments_from_text_content(conn, &id, &mime, &text).is_ok()
            {
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn rebuild_fts_index(&self) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::fts::rebuild_index(conn)?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn import_document(
        &self,
        base_dir: String,
        id: String,
        title: String,
        file_data: Vec<u8>,
        mime_type: String,
        author: String,
        description: String,
        text_content: Option<String>,
    ) -> Result<String, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        let base = std::path::Path::new(&base_dir);
        Ok(crate::db::storage::import_document(
            conn,
            base,
            &id,
            &title,
            &file_data,
            &mime_type,
            &author,
            &description,
            text_content.as_deref(),
            state.encryption_key.as_ref().map(|k| k.as_slice()),
        )?)
    }

    pub fn list_note_backlinks(
        &self,
        note_id: String,
    ) -> Result<Vec<crate::db::notes::NoteLinkRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::notes::list_backlinks(conn, &note_id)?)
    }

    pub fn list_note_outgoing_links(
        &self,
        note_id: String,
    ) -> Result<Vec<crate::db::notes::NoteLinkRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::notes::list_outgoing_links(conn, &note_id)?)
    }

    pub fn list_note_tasks(
        &self,
        note_id: String,
    ) -> Result<Vec<crate::db::notes::NoteTaskRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::notes::list_note_tasks(conn, &note_id)?)
    }

    pub fn list_open_tasks(
        &self,
    ) -> Result<Vec<crate::db::notes::NoteTaskRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::notes::list_open_tasks(conn)?)
    }

    pub fn list_all_tasks(
        &self,
    ) -> Result<Vec<crate::db::notes::NoteTaskRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::notes::list_all_tasks(conn)?)
    }

    pub fn save_note_revision(
        &self,
        id: String,
        note_id: String,
        content: String,
        created_at: i64,
    ) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        crate::db::notes::save_note_revision(conn, &id, &note_id, &content, created_at, 20)?;
        Ok(())
    }

    pub fn list_note_revisions(
        &self,
        note_id: String,
        limit: u32,
    ) -> Result<Vec<crate::db::notes::NoteRevisionRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::notes::list_note_revisions(
            conn,
            &note_id,
            limit as usize,
        )?)
    }

    pub fn get_note_revision(
        &self,
        revision_id: String,
    ) -> Result<Option<crate::db::notes::NoteRevisionRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::notes::get_note_revision(conn, &revision_id)?)
    }

    pub fn save_note_draft(
        &self,
        note_id: String,
        content: String,
        updated_at: i64,
    ) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        crate::db::notes::save_note_draft(conn, &note_id, &content, updated_at)?;
        Ok(())
    }

    pub fn get_note_draft(
        &self,
        note_id: String,
    ) -> Result<Option<crate::db::notes::NoteDraftRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::notes::get_note_draft(conn, &note_id)?)
    }

    pub fn delete_note_draft(&self, note_id: String) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        crate::db::notes::delete_note_draft(conn, &note_id)?;
        Ok(())
    }

    /// Toggle the completion state of the task on `line_no` of the note
    /// `id`. The note file is rewritten with the toggled checkbox and the
    /// derived note indexes are rebuilt.
    pub fn toggle_note_task(
        &self,
        base_dir: String,
        id: String,
        line_no: i32,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::storage::toggle_note_task(
            conn,
            std::path::Path::new(&base_dir),
            &id,
            line_no,
            state.encryption_key.as_ref().map(|k| k.as_slice()),
        )?)
    }

    pub fn update_document_content(
        &self,
        base_dir: String,
        id: String,
        file_data: Vec<u8>,
        text_content: Option<String>,
        description: Option<String>,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        let base = std::path::Path::new(&base_dir);
        Ok(crate::db::storage::update_document_content(
            conn,
            base,
            &id,
            &file_data,
            text_content.as_deref(),
            description.as_deref(),
            state.encryption_key.as_ref().map(|k| k.as_slice()),
        )?)
    }

    pub fn export_document_file(
        &self,
        base_dir: String,
        id: String,
    ) -> Result<Option<Vec<u8>>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        let base = std::path::Path::new(&base_dir);
        Ok(crate::db::storage::export_document_file(
            conn,
            base,
            &id,
            state.encryption_key.as_ref().map(|k| k.as_slice()),
        ))
    }

    pub fn delete_document_full(
        &self,
        base_dir: String,
        id: String,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        let base = std::path::Path::new(&base_dir);
        Ok(crate::db::storage::delete_document_full(conn, base, &id)?)
    }

    pub fn merge_branch_a(
        &self,
        backup_db_path: String,
        backup_master_key: Vec<u8>,
        files: Vec<crate::types::KeyValue>,
        backup_key: Option<Vec<u8>>,
        local_key: Option<Vec<u8>>,
        files_dir: String,
    ) -> Result<crate::merge::MergeStats, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        crate::merge::branch_a_merge(
            &backup_db_path,
            &backup_master_key,
            conn,
            &files,
            backup_key.as_deref(),
            local_key.as_deref(),
            std::path::Path::new(&files_dir),
        )
    }

    /// Merge a backup into this open vault (Branch A), re-encrypting file blobs
    /// with the local master key. The backup is decrypted with its own password,
    /// so it may come from a vault with a different password.
    pub fn merge_backup(
        &self,
        base_dir: String,
        backup_data: Vec<u8>,
        backup_password: String,
    ) -> Result<crate::merge::MergeStats, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        crate::vault_ops::merge_backup_to_vault(
            std::path::Path::new(&base_dir),
            conn,
            state.encryption_key.as_ref().map(|k| k.as_slice()),
            &backup_data,
            &backup_password,
        )
    }

    pub fn list_documents_filtered(
        &self,
        limit: i64,
        offset: i64,
        collection_id: Option<String>,
        favorite_only: bool,
        tag_id: Option<String>,
    ) -> Result<Vec<crate::db::queries::DocumentRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::list_documents_filtered(
            conn,
            limit,
            offset,
            collection_id.as_deref(),
            favorite_only,
            tag_id.as_deref(),
        )?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_document_archived(
        &self,
        id: String,
        is_archived: bool,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::set_document_archived(
            conn,
            &id,
            is_archived,
        )?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_document_full(
        &self,
        id: String,
        title: String,
        author: String,
        description: String,
        collection_id: Option<String>,
        is_favorite: bool,
        is_conflict: bool,
        conflict_with: Option<String>,
        current_page: i32,
        reading_position: Option<String>,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::update_document_full(
            conn,
            &id,
            &title,
            &author,
            &description,
            collection_id.as_deref(),
            is_favorite,
            is_conflict,
            conflict_with.as_deref(),
            current_page,
            reading_position.as_deref(),
        )?)
    }

    pub fn set_reading_position(
        &self,
        id: String,
        position: String,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::set_reading_position(
            conn, &id, &position,
        )?)
    }

    pub fn set_current_page(&self, id: String, page: i32) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::set_current_page(conn, &id, page)?)
    }

    pub fn add_collection(
        &self,
        col: crate::db::queries::CollectionRow,
    ) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::add_collection(conn, &col)?)
    }

    pub fn get_collection(
        &self,
        id: String,
    ) -> Result<Option<crate::db::queries::CollectionRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::get_collection(conn, &id)?)
    }

    pub fn update_collection(
        &self,
        id: String,
        name: String,
        icon: String,
        sort_order: i32,
        parent_id: Option<String>,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::update_collection(
            conn,
            &id,
            &name,
            &icon,
            sort_order,
            parent_id.as_deref(),
        )?)
    }

    pub fn delete_collection(&self, id: String) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::delete_collection(conn, &id)?)
    }

    pub fn add_tag(&self, tag: crate::db::queries::TagRow) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::add_tag(conn, &tag)?)
    }

    pub fn update_tag(
        &self,
        id: String,
        name: String,
        color: i64,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::update_tag(conn, &id, &name, color)?)
    }

    pub fn delete_tag(&self, id: String) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::delete_tag(conn, &id)?)
    }

    pub fn link_document_tag(
        &self,
        document_id: String,
        tag_id: String,
    ) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::link_document_tag(
            conn,
            &document_id,
            &tag_id,
        )?)
    }

    pub fn unlink_document_tag(
        &self,
        document_id: String,
        tag_id: String,
    ) -> Result<bool, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::unlink_document_tag(
            conn,
            &document_id,
            &tag_id,
        )?)
    }

    pub fn get_tags_for_document(
        &self,
        document_id: String,
    ) -> Result<Vec<crate::db::queries::TagRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::get_tags_for_document(
            conn,
            &document_id,
        )?)
    }

    pub fn get_documents_for_tag(
        &self,
        tag_id: String,
    ) -> Result<Vec<crate::db::queries::DocumentRow>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::queries::get_documents_for_tag(conn, &tag_id)?)
    }

    pub fn store_thumbnail(
        &self,
        base_dir: String,
        id: String,
        data: Vec<u8>,
    ) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let key = state.encryption_key.as_ref().map(|k| k.as_slice());
        crate::db::storage::store_thumbnail(std::path::Path::new(&base_dir), &id, &data, key)?;
        drop(state);
        Ok(())
    }

    pub fn load_thumbnail(
        &self,
        base_dir: String,
        id: String,
    ) -> Result<Option<Vec<u8>>, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let key = state.encryption_key.as_ref().map(|k| k.as_slice());
        let result = crate::db::storage::load_thumbnail(std::path::Path::new(&base_dir), &id, key);
        drop(state);
        Ok(result)
    }

    pub fn generate_thumbnail_for_document(
        &self,
        base_dir: String,
        id: String,
    ) -> Result<bool, crate::error::Error> {
        let data = self.export_document_file(base_dir.clone(), id.clone())?;
        match data {
            Some(file_data) => {
                let thumb = {
                    let state = self
                        .inner
                        .lock()
                        .map_err(|e| crate::error::Error::Database(e.to_string()))?;
                    let conn = state
                        .conn
                        .as_ref()
                        .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
                    let doc = crate::db::queries::get_document(conn, &id)?.ok_or_else(|| {
                        crate::error::Error::Database("document not found".into())
                    })?;
                    let mime = doc.mime_type.clone();
                    drop(state);
                    let files_dir = std::path::Path::new(&base_dir).join("files");
                    crate::db::storage::generate_thumbnail_with_scratch(
                        &file_data,
                        &mime,
                        Some(&files_dir),
                    )
                };
                match thumb {
                    Some(thumb) => {
                        let result = {
                            let state = self
                                .inner
                                .lock()
                                .map_err(|e| crate::error::Error::Database(e.to_string()))?;
                            let key = state.encryption_key.as_ref().map(|k| k.as_slice());
                            crate::db::storage::store_thumbnail(
                                std::path::Path::new(&base_dir),
                                &id,
                                &thumb,
                                key,
                            )
                        };
                        result?;
                        Ok(true)
                    }
                    None => Ok(false),
                }
            }
            None => Ok(false),
        }
    }

    pub fn get_schema_version(&self) -> Result<i64, crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::schema::get_schema_version(conn)?)
    }

    pub fn set_schema_version(&self, version: i64) -> Result<(), crate::error::Error> {
        let state = self
            .inner
            .lock()
            .map_err(|e| crate::error::Error::Database(e.to_string()))?;
        let conn = state
            .conn
            .as_ref()
            .ok_or_else(|| crate::error::Error::Database("vault is locked".into()))?;
        Ok(crate::db::schema::set_schema_version(conn, version)?)
    }
}

impl Drop for DbHandle {
    fn drop(&mut self) {
        // Close the encrypted connection and zeroize the master key even if
        // the caller forgot to call lock() explicitly.
        let _ = self.lock();
    }
}

// ---------------------------------------------------------------------------
// Free functions — Crypto
// ---------------------------------------------------------------------------

#[uniffi::export]
pub fn generate_salt() -> Vec<u8> {
    crate::crypto::argon2::generate_salt()
}

#[uniffi::export]
pub fn derive_key(
    password: String,
    salt: Vec<u8>,
    memory_cost: u32,
    iterations: u32,
    parallelism: u32,
) -> Result<Vec<u8>, crate::error::Error> {
    let params = crate::crypto::argon2::Argon2Params::new(memory_cost, iterations, parallelism, 32);
    crate::crypto::argon2::validate_kdf_params(
        &params,
        &crate::crypto::argon2::KdfPolicy::default(),
    )?;
    crate::crypto::argon2::derive_key(&password, &salt, &params)
        .ok_or(crate::error::Error::Kdf("key derivation failed".into()))
}

#[uniffi::export]
pub fn encrypt_bytes(
    data: Vec<u8>,
    key: Vec<u8>,
) -> Result<crate::types::EncryptedData, crate::error::Error> {
    crate::crypto::aes_gcm::encrypt_bytes(&data, &key)
        .map(|(iv, ciphertext)| crate::types::EncryptedData { iv, ciphertext })
        .ok_or(crate::error::Error::Crypto("encryption failed".into()))
}

#[uniffi::export]
pub fn decrypt_bytes(
    data: crate::types::EncryptedData,
    key: Vec<u8>,
) -> Result<Vec<u8>, crate::error::Error> {
    crate::crypto::aes_gcm::decrypt_bytes(&data.ciphertext, &key, &data.iv)
        .ok_or(crate::error::Error::Crypto("decryption failed".into()))
}

#[uniffi::export]
pub fn generate_master_key() -> Vec<u8> {
    crate::crypto::aes_kw::generate_master_key()
}

#[uniffi::export]
pub fn wrap_key(kek: Vec<u8>, plaintext: Vec<u8>) -> Result<Vec<u8>, crate::error::Error> {
    crate::crypto::aes_kw::wrap(&kek, &plaintext)
        .ok_or(crate::error::Error::Crypto("key wrap failed".into()))
}

#[uniffi::export]
pub fn unwrap_key(wrapped: Vec<u8>, kek: Vec<u8>) -> Result<Vec<u8>, crate::error::Error> {
    crate::crypto::aes_kw::unwrap(&wrapped, &kek)
        .ok_or(crate::error::Error::Crypto("key unwrap failed".into()))
}

#[uniffi::export]
pub fn generate_aes_key() -> Vec<u8> {
    crate::crypto::aes_gcm::generate_key()
}

// ---------------------------------------------------------------------------
// Free functions — KDF
// ---------------------------------------------------------------------------

#[uniffi::export]
pub fn verify_password(
    password: String,
    salt: Vec<u8>,
    wrapped_key: Vec<u8>,
    memory_cost: u32,
    iterations: u32,
    parallelism: u32,
) -> bool {
    let params = crate::crypto::argon2::Argon2Params::new(memory_cost, iterations, parallelism, 32);
    // A password can never be verified if its parameters would be rejected at
    // derivation time — refuse rather than spend CPU on hostile inputs.
    if crate::crypto::argon2::validate_kdf_params(
        &params,
        &crate::crypto::argon2::KdfPolicy::default(),
    )
    .is_err()
    {
        return false;
    }
    crate::kdf::verify_password(&password, &salt, &wrapped_key, &params)
}

#[uniffi::export]
pub fn derive_backup_master_key(
    wrapped_key: Vec<u8>,
    password: String,
    salt: Vec<u8>,
    memory_cost: u32,
    iterations: u32,
    parallelism: u32,
) -> Result<Vec<u8>, crate::error::Error> {
    let params = crate::crypto::argon2::Argon2Params::new(memory_cost, iterations, parallelism, 32);
    crate::crypto::argon2::validate_kdf_params(
        &params,
        &crate::crypto::argon2::KdfPolicy::default(),
    )?;
    crate::kdf::derive_backup_master_key(&wrapped_key, &password, &salt, &params)
}

// ---------------------------------------------------------------------------
// Free functions — Vault format
// ---------------------------------------------------------------------------

#[uniffi::export]
pub fn export_vault(
    files: Vec<crate::types::KeyValue>,
    db_file: Option<Vec<u8>>,
    vault_password: String,
    keys: Vec<crate::types::KeyValue>,
    kdf_params: crate::crypto::argon2::Argon2Params,
) -> Result<Vec<u8>, crate::error::Error> {
    let exported = crate::format::export::export(
        &files,
        db_file.as_deref(),
        &vault_password,
        &keys,
        &kdf_params,
    )?;

    Ok(exported.data)
}

#[uniffi::export]
pub fn import_vault(
    vault_data: Vec<u8>,
    vault_password: String,
) -> Result<crate::format::import::ImportedContents, crate::error::Error> {
    let default_params = crate::crypto::argon2::Argon2Params::default();
    crate::format::import::import(&vault_data, &vault_password, &default_params)
}

/// Export a vault from explicit key/database/files directories.
///
/// The same implementation the desktop GUI uses (`vault_ops::export_vault_dir`),
/// so Android backups are byte-for-byte the same format.
#[uniffi::export]
pub fn export_vault_dir(
    encryption_dir: String,
    database_dir: String,
    files_dir: String,
    vault_password: String,
) -> Result<Vec<u8>, crate::error::Error> {
    crate::vault_ops::export_vault_dirs(
        std::path::Path::new(&encryption_dir),
        std::path::Path::new(&database_dir),
        std::path::Path::new(&files_dir),
        &vault_password,
    )
}

/// Import a backup and restore it to explicit key/database/files directories.
///
/// The same implementation the desktop GUI uses (`vault_ops::restore_backup_to_dir`),
/// so Android restore matches the GUI import path exactly.
#[uniffi::export]
pub fn restore_backup_to_dir(
    backup_data: Vec<u8>,
    vault_password: String,
    encryption_dir: String,
    database_dir: String,
    files_dir: String,
) -> Result<(), crate::error::Error> {
    crate::vault_ops::restore_backup_to_dirs(
        &backup_data,
        &vault_password,
        std::path::Path::new(&encryption_dir),
        std::path::Path::new(&database_dir),
        std::path::Path::new(&files_dir),
    )
}

#[uniffi::export]
pub fn create_vault_layout(dir: String, password: String) -> Result<Vec<u8>, crate::error::Error> {
    crate::format::export::create_vault_layout(std::path::Path::new(&dir), &password)
}

#[uniffi::export]
pub fn restore_to_layout(
    contents: crate::format::import::ImportedContents,
    db_data: Vec<u8>,
    encryption_dir: String,
    database_dir: String,
    files_dir: String,
) -> Result<(), crate::error::Error> {
    crate::merge::branch_b_fresh_install(
        &contents,
        "",
        &db_data,
        std::path::Path::new(&encryption_dir),
        std::path::Path::new(&database_dir),
        std::path::Path::new(&files_dir),
    )
}

#[uniffi::export]
pub fn branch_b_fresh_install(
    contents: crate::format::import::ImportedContents,
    password: String,
    db_data: Vec<u8>,
    encryption_dir: String,
    database_dir: String,
    files_dir: String,
) -> Result<(), crate::error::Error> {
    crate::merge::branch_b_fresh_install(
        &contents,
        &password,
        &db_data,
        std::path::Path::new(&encryption_dir),
        std::path::Path::new(&database_dir),
        std::path::Path::new(&files_dir),
    )
}

// ---------------------------------------------------------------------------
// Idle lock policy — shared state machine exposed to Android via UniFFI
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum IdleLockActionKind {
    None,
    ShowWarning,
    HideWarning,
    LockNow,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct IdleLockDecision {
    pub action: IdleLockActionKind,
    pub seconds_remaining: Option<u64>,
    pub reason: Option<String>,
}

#[derive(uniffi::Object)]
pub struct IdleLockPolicy {
    inner: std::sync::Mutex<crate::security::idle_lock::IdleLockState>,
}

#[uniffi::export]
impl IdleLockPolicy {
    #[uniffi::constructor]
    pub fn new(
        timeout_seconds: Option<u64>,
        lock_on_suspend: bool,
        pause_while_reading: bool,
        now_ms: u64,
    ) -> Self {
        let config = crate::security::idle_lock::IdleLockConfig {
            timeout_seconds,
            lock_on_suspend,
            pause_while_reading,
        };
        Self {
            inner: std::sync::Mutex::new(crate::security::idle_lock::IdleLockState::new(
                config, now_ms,
            )),
        }
    }

    pub fn set_config(
        &self,
        timeout_seconds: Option<u64>,
        lock_on_suspend: bool,
        pause_while_reading: bool,
        now_ms: u64,
    ) -> IdleLockDecision {
        let cfg = crate::security::idle_lock::IdleLockConfig {
            timeout_seconds,
            lock_on_suspend,
            pause_while_reading,
        };
        let action = self.inner.lock().unwrap().handle_event(
            crate::security::idle_lock::IdleLockEvent::ConfigChanged(cfg),
            now_ms,
        );
        into_decision(action)
    }

    pub fn record_activity(&self, now_ms: u64) -> IdleLockDecision {
        let action = self.inner.lock().unwrap().handle_event(
            crate::security::idle_lock::IdleLockEvent::Activity(
                crate::security::idle_lock::ActivityKind::ReadingInteraction,
            ),
            now_ms,
        );
        into_decision(action)
    }

    pub fn set_reading(&self, active: bool, now_ms: u64) -> IdleLockDecision {
        let event = crate::security::idle_lock::IdleLockEvent::Reading(if active {
            crate::security::idle_lock::ReadingEvent::Started
        } else {
            crate::security::idle_lock::ReadingEvent::Stopped
        });
        into_decision(self.inner.lock().unwrap().handle_event(event, now_ms))
    }

    pub fn set_foreground(&self, foreground: bool, now_ms: u64) -> IdleLockDecision {
        let event = crate::security::idle_lock::IdleLockEvent::Lifecycle(if foreground {
            crate::security::idle_lock::LifecycleEvent::AppForegrounded
        } else {
            crate::security::idle_lock::LifecycleEvent::AppBackgrounded
        });
        into_decision(self.inner.lock().unwrap().handle_event(event, now_ms))
    }

    pub fn set_screen_on(&self, on: bool, now_ms: u64) -> IdleLockDecision {
        let event = crate::security::idle_lock::IdleLockEvent::Lifecycle(if on {
            crate::security::idle_lock::LifecycleEvent::ScreenOn
        } else {
            crate::security::idle_lock::LifecycleEvent::ScreenOff
        });
        into_decision(self.inner.lock().unwrap().handle_event(event, now_ms))
    }

    pub fn manual_lock(&self, now_ms: u64) -> IdleLockDecision {
        into_decision(self.inner.lock().unwrap().handle_event(
            crate::security::idle_lock::IdleLockEvent::ManualLock,
            now_ms,
        ))
    }

    pub fn mark_unlocked(&self, now_ms: u64) {
        self.inner.lock().unwrap().mark_unlocked(now_ms);
    }

    pub fn evaluate(&self, now_ms: u64) -> IdleLockDecision {
        into_decision(self.inner.lock().unwrap().evaluate(now_ms))
    }

    pub fn warning_visible(&self) -> bool {
        self.inner.lock().unwrap().warning_visible()
    }

    pub fn next_deadline_ms(&self) -> Option<u64> {
        self.inner.lock().unwrap().next_deadline_ms()
    }
}

fn into_decision(action: crate::security::idle_lock::IdleLockAction) -> IdleLockDecision {
    match action {
        crate::security::idle_lock::IdleLockAction::None => IdleLockDecision {
            action: IdleLockActionKind::None,
            seconds_remaining: None,
            reason: None,
        },
        crate::security::idle_lock::IdleLockAction::ShowWarning { seconds_remaining } => {
            IdleLockDecision {
                action: IdleLockActionKind::ShowWarning,
                seconds_remaining: Some(seconds_remaining),
                reason: None,
            }
        }
        crate::security::idle_lock::IdleLockAction::HideWarning => IdleLockDecision {
            action: IdleLockActionKind::HideWarning,
            seconds_remaining: None,
            reason: None,
        },
        crate::security::idle_lock::IdleLockAction::LockNow { reason } => IdleLockDecision {
            action: IdleLockActionKind::LockNow,
            seconds_remaining: None,
            reason: Some(format!("{reason:?}")),
        },
    }
}
