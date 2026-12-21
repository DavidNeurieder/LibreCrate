use rusqlite::{params, Connection, Result};

pub fn rebuild_index(conn: &Connection) -> Result<()> {
    // Rebuild metadata FTS if present.
    let has_meta: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'documents_meta_fts')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if has_meta {
        conn.execute(
            "INSERT INTO documents_meta_fts(documents_meta_fts) VALUES('rebuild')",
            [],
        )?;
    }
    // Legacy full-text FTS (kept during migration window).
    let has_legacy: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'documents_fts')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if has_legacy {
        conn.execute(
            "INSERT INTO documents_fts(documents_fts) VALUES('rebuild')",
            [],
        )?;
    }
    conn.execute(
        "INSERT INTO document_segments_fts(document_segments_fts) VALUES('rebuild')",
        [],
    )?;
    Ok(())
}

#[derive(Debug, uniffi::Record)]
pub struct FtsResult {
    pub rank: f64,
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FtsSnippetResult {
    pub rank: f64,
    pub id: String,
    pub title: String,
    pub snippet: String,
}

#[derive(Debug, uniffi::Record)]
pub struct FtsAllMatchesResult {
    pub rank: f64,
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub highlighted: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PageMatch {
    pub snippet: String,
    pub page_number: i32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MultiMatchResult {
    pub rank: f64,
    pub id: String,
    pub title: String,
    pub first_snippet: String,
    pub additional_matches: Vec<PageMatch>,
}

/// Search documents using FTS5. Returns document id/title ordered by relevance.
/// Matches metadata (title/author/description) and/or indexed text segments.
pub fn search(conn: &Connection, query: &str) -> Result<Vec<FtsResult>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, MIN(rank) AS rank FROM (
             SELECT d.id AS id, d.title AS title, f.rank AS rank
             FROM documents_meta_fts f
             JOIN documents d ON d.rowid = f.rowid
             WHERE documents_meta_fts MATCH ?1
             UNION ALL
             SELECT d.id AS id, d.title AS title, f.rank AS rank
             FROM document_segments_fts f
             JOIN document_text_segments s ON s.id = f.rowid
             JOIN documents d ON d.id = s.document_id
             WHERE document_segments_fts MATCH ?1
         )
         GROUP BY id
         ORDER BY rank
         LIMIT 100",
    )?;
    let results = stmt
        .query_map(params![query], |row| {
            Ok(FtsResult {
                id: row.get(0)?,
                title: row.get(1)?,
                rank: row.get(2)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(results)
}

/// Search documents using FTS5 with snippet() highlight. Returns snippet text alongside rank/id/title.
pub fn search_with_snippet(conn: &Connection, query: &str) -> Result<Vec<FtsSnippetResult>> {
    let mut seen = std::collections::HashSet::new();
    let mut results = Vec::new();

    // Prefer content snippet from segments.
    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, f.rank,
                snippet(document_segments_fts, 0, '<b>', '</b>', '...', 64)
         FROM document_segments_fts f
         JOIN document_text_segments s ON s.id = f.rowid
         JOIN documents d ON d.id = s.document_id
         WHERE document_segments_fts MATCH ?1
         ORDER BY f.rank
         LIMIT 100",
    )?;
    let segs = stmt
        .query_map(params![query], |row| {
            Ok(FtsSnippetResult {
                id: row.get(0)?,
                title: row.get(1)?,
                rank: row.get(2)?,
                snippet: row.get(3)?,
            })
        })?
        .filter_map(|r| r.ok());
    for r in segs {
        if seen.insert(r.id.clone()) {
            results.push(r);
        }
    }

    // Also match metadata (title/author/description).
    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, f.rank,
                snippet(documents_meta_fts, 0, '<b>', '</b>', '...', 64)
         FROM documents_meta_fts f
         JOIN documents d ON d.rowid = f.rowid
         WHERE documents_meta_fts MATCH ?1
         ORDER BY f.rank
         LIMIT 100",
    )?;
    let metas = stmt
        .query_map(params![query], |row| {
            Ok(FtsSnippetResult {
                id: row.get(0)?,
                title: row.get(1)?,
                rank: row.get(2)?,
                snippet: row.get(3)?,
            })
        })?
        .filter_map(|r| r.ok());
    for r in metas {
        if seen.insert(r.id.clone()) {
            results.push(r);
        }
    }

    results.sort_by(|a, b| {
        a.rank
            .partial_cmp(&b.rank)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    results.truncate(100);
    Ok(results)
}

/// Search documents using FTS5 with both snippet() and highlight().
/// Returns one result per document with the primary snippet and all
/// page-level matches extracted from the full highlighted text.
pub fn search_with_all_matches(conn: &Connection, query: &str) -> Result<Vec<FtsAllMatchesResult>> {
    // Use segment content as the highlighted source; fall back to metadata.
    let mut seen = std::collections::HashSet::new();
    let mut results = Vec::new();
    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, f.rank,
                snippet(document_segments_fts, 0, '<b>', '</b>', '...', 64),
                highlight(document_segments_fts, 0, '<b>', '</b>')
         FROM document_segments_fts f
         JOIN document_text_segments s ON s.id = f.rowid
         JOIN documents d ON d.id = s.document_id
         WHERE document_segments_fts MATCH ?1
         ORDER BY f.rank
         LIMIT 100",
    )?;
    let rows = stmt
        .query_map(params![query], |row| {
            Ok(FtsAllMatchesResult {
                id: row.get(0)?,
                title: row.get(1)?,
                rank: row.get(2)?,
                snippet: row.get(3)?,
                highlighted: row.get(4)?,
            })
        })?
        .filter_map(|r| r.ok());
    for r in rows {
        if seen.insert(r.id.clone()) {
            results.push(r);
        }
    }

    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, f.rank,
                snippet(documents_meta_fts, 0, '<b>', '</b>', '...', 64),
                highlight(documents_meta_fts, 0, '<b>', '</b>')
         FROM documents_meta_fts f
         JOIN documents d ON d.rowid = f.rowid
         WHERE documents_meta_fts MATCH ?1
         ORDER BY f.rank
         LIMIT 100",
    )?;
    let rows = stmt
        .query_map(params![query], |row| {
            Ok(FtsAllMatchesResult {
                id: row.get(0)?,
                title: row.get(1)?,
                rank: row.get(2)?,
                snippet: row.get(3)?,
                highlighted: row.get(4)?,
            })
        })?
        .filter_map(|r| r.ok());
    for r in rows {
        if seen.insert(r.id.clone()) {
            results.push(r);
        }
    }
    results.sort_by(|a, b| {
        a.rank
            .partial_cmp(&b.rank)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    results.truncate(100);
    Ok(results)
}

/// Group all matching text segments by document, keeping each segment's page.
///
/// Unlike [`search_with_all_matches`], this does not collapse a document to its
/// first matching row, so every matching page is reported with its stored
/// location metadata instead of parsing `[PAGE=]` markers out of the text.
pub fn search_grouped_matches(conn: &Connection, query: &str) -> Result<Vec<MultiMatchResult>> {
    let mut results: Vec<MultiMatchResult> = Vec::new();
    let mut index_by_id: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();

    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, f.rank, s.page_number,
                snippet(document_segments_fts, 0, '<b>', '</b>', '...', 64),
                highlight(document_segments_fts, 0, '<b>', '</b>')
         FROM document_segments_fts f
         JOIN document_text_segments s ON s.id = f.rowid
         JOIN documents d ON d.id = s.document_id
         WHERE document_segments_fts MATCH ?1
         ORDER BY f.rank
         LIMIT 500",
    )?;
    let rows = stmt.query_map(params![query], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, f64>(2)?,
            row.get::<_, Option<i32>>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
        ))
    })?;
    for row in rows.filter_map(|r| r.ok()) {
        let (id, title, rank, page_number, snippet, highlighted) = row;
        match index_by_id.get(&id) {
            Some(&index) => {
                let entry: &mut MultiMatchResult = &mut results[index];
                entry.additional_matches.push(PageMatch {
                    page_number: page_number.unwrap_or(0),
                    snippet: truncate_around_match(&highlighted, 80),
                });
            }
            None => {
                index_by_id.insert(id.clone(), results.len());
                results.push(MultiMatchResult {
                    rank,
                    id,
                    title,
                    first_snippet: snippet,
                    additional_matches: Vec::new(),
                });
            }
        }
    }

    for result in &mut results {
        result.additional_matches.sort_by_key(|m| m.page_number);
    }

    // Documents matched only through their metadata still show up.
    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, f.rank,
                snippet(documents_meta_fts, 0, '<b>', '</b>', '...', 64)
         FROM documents_meta_fts f
         JOIN documents d ON d.rowid = f.rowid
         WHERE documents_meta_fts MATCH ?1
         ORDER BY f.rank
         LIMIT 100",
    )?;
    let rows = stmt.query_map(params![query], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, f64>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    for row in rows.filter_map(|r| r.ok()) {
        let (id, title, rank, snippet) = row;
        if !index_by_id.contains_key(&id) {
            index_by_id.insert(id.clone(), results.len());
            results.push(MultiMatchResult {
                rank,
                id,
                title,
                first_snippet: snippet,
                additional_matches: Vec::new(),
            });
        }
    }

    results.sort_by(|a, b| {
        a.rank
            .partial_cmp(&b.rank)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    results.truncate(100);
    Ok(results)
}

/// Extract per-page matches from FTS5 highlight() output.
/// Splits by [PAGE=N] and [SECTION=N] markers, keeping only
/// segments that contain `<b>` highlighted terms.
pub fn extract_page_matches(highlighted: &str) -> Vec<PageMatch> {
    const MAX_MATCHES: usize = 50;
    let mut result = Vec::new();
    let mut pos = 0;
    let mut current_page: i32 = 0;

    while pos < highlighted.len() && result.len() < MAX_MATCHES {
        let rest = &highlighted[pos..];

        let page_start = rest.find("[PAGE=");
        let section_start = rest.find("[SECTION=");

        let (marker_offset, marker_len) = match (page_start, section_start) {
            (Some(p), Some(s)) if p < s => (p, 6),
            (Some(_), Some(s)) => (s, 9),
            (Some(p), None) => (p, 6),
            (None, Some(s)) => (s, 9),
            (None, None) => {
                let segment = rest;
                if segment.contains("<b>") {
                    result.push(PageMatch {
                        page_number: current_page,
                        snippet: truncate_around_match(segment, 80),
                    });
                }
                break;
            }
        };

        let segment = &rest[..marker_offset];
        if !segment.is_empty() && segment.contains("<b>") {
            result.push(PageMatch {
                page_number: current_page,
                snippet: truncate_around_match(segment, 80),
            });
        }

        let num_start = marker_offset + marker_len;
        let num_end = rest[num_start..]
            .find(']')
            .unwrap_or(rest.len() - num_start);
        current_page = rest[num_start..num_start + num_end]
            .parse()
            .unwrap_or(current_page);

        pos += num_start + num_end + 1;
    }

    result
}

fn truncate_around_match(text: &str, context: usize) -> String {
    if let Some(pos) = text.find("<b>") {
        let start = text.floor_char_boundary(pos.saturating_sub(context));
        let end = text.ceil_char_boundary((pos + 200).min(text.len()));
        let mut s = String::new();
        if start > 0 {
            s.push_str("...");
        }
        s.push_str(&text[start..end]);
        if end < text.len() {
            s.push_str("...");
        }
        s
    } else {
        let len = text.len().min(context + 100);
        let mut s: String = text.chars().take(len).collect();
        if len < text.len() {
            s.push_str("...");
        }
        s
    }
}

/// Search within a single document using FTS5.
/// Returns matching snippet(s) from indexed text segments.
pub fn search_in_document(
    conn: &Connection,
    document_id: &str,
    query: &str,
) -> Result<Vec<FtsSnippetResult>> {
    let _ = ensure_segments_for_document(conn, document_id);
    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, f.rank,
                snippet(document_segments_fts, 0, '<b>', '</b>', '...', 64)
         FROM document_segments_fts f
         JOIN document_text_segments s ON s.id = f.rowid
         JOIN documents d ON d.id = s.document_id
         WHERE s.document_id = ?1 AND document_segments_fts MATCH ?2
         ORDER BY s.segment_index
         LIMIT 20",
    )?;
    let results = stmt
        .query_map(params![document_id, query], |row| {
            Ok(FtsSnippetResult {
                id: row.get(0)?,
                title: row.get(1)?,
                rank: row.get(2)?,
                snippet: row.get(3)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(results)
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct DocumentSegmentRow {
    pub document_id: String,
    pub format: String,
    pub segment_index: i32,
    pub location_kind: String,
    pub location_key: String,
    pub location_label: String,
    pub page_number: Option<i32>,
    pub text_content: String,
    pub content_hash: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct DocumentSearchHit {
    pub document_id: String,
    pub title: String,
    pub format: String,
    pub rank: f64,
    pub snippet: String,
    pub location_kind: String,
    pub location_key: String,
    pub location_label: String,
    pub page_number: Option<i32>,
    pub match_count: u32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct IndexStatus {
    pub document_id: String,
    pub status: String,
    pub indexed_at: i64,
    pub index_error: Option<String>,
    pub segment_count: u32,
}

fn hash_text(text: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn delete_document_segments(conn: &Connection, document_id: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM document_text_segments WHERE document_id = ?1",
        params![document_id],
    )?;
    Ok(())
}

pub fn upsert_document_segments(
    conn: &Connection,
    document_id: &str,
    segments: &[DocumentSegmentRow],
) -> Result<()> {
    delete_document_segments(conn, document_id)?;
    let mut stmt = conn.prepare(
        "INSERT INTO document_text_segments
            (document_id, format, segment_index, location_kind, location_key, location_label, page_number, text_content, content_hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    for seg in segments {
        stmt.execute(params![
            document_id,
            seg.format,
            seg.segment_index,
            seg.location_kind,
            seg.location_key,
            seg.location_label,
            seg.page_number,
            seg.text_content,
            seg.content_hash,
        ])?;
    }
    Ok(())
}

/// Parse legacy stored text_content containing [PAGE=N]/[SECTION=N] markers into segments.
/// Used for lazy backfill without re-extracting files.
pub fn segments_from_text_content(
    document_id: &str,
    mime_type: &str,
    text_content: &str,
) -> Vec<DocumentSegmentRow> {
    let format = if mime_type.contains("pdf") {
        "pdf"
    } else if mime_type.contains("epub") {
        "epub"
    } else if mime_type.starts_with("text/") || mime_type.contains("markdown") {
        "text"
    } else {
        "other"
    };
    let mut segments = Vec::new();
    let mut pos = 0;
    let mut current_page: i32 = 0;
    let mut segment_index: i32 = 0;
    let bytes = text_content;

    while pos < bytes.len() {
        let rest = &bytes[pos..];
        let page_start = rest.find("[PAGE=");
        let section_start = rest.find("[SECTION=");
        let (marker_offset, marker_len, kind) = match (page_start, section_start) {
            (Some(p), Some(s)) if p < s => (p, 6, "page"),
            (Some(_), Some(s)) => (s, 9, "section"),
            (Some(p), None) => (p, 6, "page"),
            (None, Some(s)) => (s, 9, "section"),
            (None, None) => {
                let tail = rest.trim();
                if !tail.is_empty() {
                    let page_number = if current_page > 0 {
                        Some(current_page)
                    } else {
                        None
                    };
                    let (location_kind, location_key, location_label) = if let Some(p) = page_number
                    {
                        ("page".to_string(), format!("page:{p}"), format!("Page {p}"))
                    } else {
                        (
                            "doc".to_string(),
                            "doc:0".to_string(),
                            "Document".to_string(),
                        )
                    };
                    segments.push(DocumentSegmentRow {
                        document_id: document_id.to_string(),
                        format: format.to_string(),
                        segment_index,
                        location_kind,
                        location_key,
                        location_label,
                        page_number,
                        text_content: tail.to_string(),
                        content_hash: hash_text(tail),
                    });
                }
                break;
            }
        };

        let before = rest[..marker_offset].trim();
        let num_start = marker_offset + marker_len;
        let num_end_rel = rest[num_start..]
            .find(']')
            .unwrap_or(rest.len() - num_start);
        let num_str = &rest[num_start..num_start + num_end_rel];
        let marker_num: i32 = num_str.parse().unwrap_or(current_page.max(1));
        // The marker follows the text it belongs to: "text...[PAGE=N]".
        if !before.is_empty() {
            let page_number = Some(marker_num.max(1));
            let (location_kind, location_key, location_label) = if kind == "section" {
                (
                    "section".to_string(),
                    format!("section:{marker_num}"),
                    format!("Section {marker_num}"),
                )
            } else {
                (
                    "page".to_string(),
                    format!("page:{marker_num}"),
                    format!("Page {marker_num}"),
                )
            };
            segments.push(DocumentSegmentRow {
                document_id: document_id.to_string(),
                format: format.to_string(),
                segment_index,
                location_kind,
                location_key,
                location_label,
                page_number,
                text_content: before.to_string(),
                content_hash: hash_text(before),
            });
            segment_index += 1;
        }
        current_page = marker_num;
        pos += num_start + num_end_rel + 1;
        // skip following newline
        if bytes[pos..].starts_with('\n') {
            pos += 1;
        }
    }

    // No markers at all: single segment
    if segments.is_empty() {
        let trimmed = text_content.trim();
        if !trimmed.is_empty() {
            segments.push(DocumentSegmentRow {
                document_id: document_id.to_string(),
                format: format.to_string(),
                segment_index: 0,
                location_kind: "doc".to_string(),
                location_key: "doc:0".to_string(),
                location_label: "Document".to_string(),
                page_number: None,
                text_content: trimmed.to_string(),
                content_hash: hash_text(trimmed),
            });
        }
    }
    segments
}

pub fn backfill_segments_from_text_content(
    conn: &Connection,
    document_id: &str,
    mime_type: &str,
    text_content: &str,
) -> Result<usize> {
    let segments = segments_from_text_content(document_id, mime_type, text_content);
    let count = segments.len();
    upsert_document_segments(conn, document_id, &segments)?;
    conn.execute(
        "UPDATE documents SET index_status = 'indexed', indexed_at = strftime('%s','now')*1000, index_error = NULL WHERE id = ?1",
        params![document_id],
    )?;
    Ok(count)
}

pub fn ensure_segments_for_document(conn: &Connection, document_id: &str) -> Result<()> {
    let existing: i64 = conn.query_row(
        "SELECT COUNT(*) FROM document_text_segments WHERE document_id = ?1",
        params![document_id],
        |r| r.get(0),
    )?;
    if existing > 0 {
        return Ok(());
    }
    // Legacy migration path: older DBs stored full text on documents.text_content.
    let has_text_content: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('documents') WHERE name = 'text_content'",
            [],
            |r| r.get::<_, i64>(0).map(|v| v > 0),
        )
        .unwrap_or(false);
    if !has_text_content {
        return Ok(());
    }
    let row: Option<(String, Option<String>)> = conn
        .query_row(
            "SELECT mime_type, text_content FROM documents WHERE id = ?1",
            params![document_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    if let Some((mime_type, Some(text_content))) = row {
        if !text_content.trim().is_empty() {
            let _ =
                backfill_segments_from_text_content(conn, document_id, &mime_type, &text_content);
        }
    }
    Ok(())
}

pub fn search_library_hits(
    conn: &Connection,
    query: &str,
    limit: u32,
) -> Result<Vec<DocumentSearchHit>> {
    let mut results: Vec<DocumentSearchHit> = Vec::new();

    // Content matches from indexed segments.
    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, COALESCE(d.mime_type, ''), f.rank,
                snippet(document_segments_fts, 0, '<b>', '</b>', '...', 48),
                s.location_kind, s.location_key, s.location_label, s.page_number,
                (SELECT COUNT(*) FROM document_segments_fts f2
                 JOIN document_text_segments s2 ON s2.id = f2.rowid
                 WHERE s2.document_id = d.id AND f2.document_segments_fts MATCH ?1) as match_count
         FROM document_segments_fts f
         JOIN document_text_segments s ON s.id = f.rowid
         JOIN documents d ON d.id = s.document_id
         WHERE document_segments_fts MATCH ?1
         ORDER BY f.rank
         LIMIT ?2",
    )?;
    let segs = stmt
        .query_map(params![query, limit as i64], |row| {
            Ok(DocumentSearchHit {
                document_id: row.get(0)?,
                title: row.get(1)?,
                format: row.get(2)?,
                rank: row.get(3)?,
                snippet: row.get(4)?,
                location_kind: row.get(5)?,
                location_key: row.get(6)?,
                location_label: row.get(7)?,
                page_number: row.get(8)?,
                match_count: row.get::<_, i64>(9)? as u32,
            })
        })?
        .filter_map(|r| r.ok());
    results.extend(segs);

    // Metadata matches (title/author/description). Only include docs not
    // already returned by content search, so we don't duplicate hits.
    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, COALESCE(d.mime_type, ''), f.rank,
                snippet(documents_meta_fts, -1, '<b>', '</b>', '...', 48)
         FROM documents_meta_fts f
         JOIN documents d ON d.rowid = f.rowid
         WHERE documents_meta_fts MATCH ?1
         ORDER BY f.rank
         LIMIT ?2",
    )?;
    let metas = stmt
        .query_map(params![query, limit as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, f64>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?
        .filter_map(|r| r.ok());
    let seen: std::collections::HashSet<String> =
        results.iter().map(|h| h.document_id.clone()).collect();
    for (id, title, format, rank, snippet) in metas {
        if seen.contains(&id) {
            continue;
        }
        results.push(DocumentSearchHit {
            document_id: id,
            title,
            format,
            rank,
            snippet,
            location_kind: "metadata".to_string(),
            location_key: "metadata".to_string(),
            location_label: "Metadata".to_string(),
            page_number: None,
            match_count: 1,
        });
    }

    results.sort_by(|a, b| {
        a.rank
            .partial_cmp(&b.rank)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    results.truncate(limit as usize);
    Ok(results)
}

pub fn search_document_hits(
    conn: &Connection,
    document_id: &str,
    query: &str,
    limit: u32,
) -> Result<Vec<DocumentSearchHit>> {
    let _ = ensure_segments_for_document(conn, document_id);
    let mut stmt = conn.prepare(
        "SELECT d.id, d.title, COALESCE(d.mime_type, ''), f.rank,
                snippet(document_segments_fts, 0, '<b>', '</b>', '...', 48),
                s.location_kind, s.location_key, s.location_label, s.page_number,
                (SELECT COUNT(*) FROM document_segments_fts f2
                 JOIN document_text_segments s2 ON s2.id = f2.rowid
                 WHERE s2.document_id = d.id AND f2.document_segments_fts MATCH ?2) as match_count
         FROM document_segments_fts f
         JOIN document_text_segments s ON s.id = f.rowid
         JOIN documents d ON d.id = s.document_id
         WHERE s.document_id = ?1 AND f.document_segments_fts MATCH ?2
         ORDER BY s.segment_index
         LIMIT ?3",
    )?;
    let results = stmt
        .query_map(params![document_id, query, limit as i64], |row| {
            Ok(DocumentSearchHit {
                document_id: row.get(0)?,
                title: row.get(1)?,
                format: row.get(2)?,
                rank: row.get(3)?,
                snippet: row.get(4)?,
                location_kind: row.get(5)?,
                location_key: row.get(6)?,
                location_label: row.get(7)?,
                page_number: row.get(8)?,
                match_count: row.get::<_, i64>(9)? as u32,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(results)
}

pub fn get_index_status(conn: &Connection, document_id: &str) -> Result<IndexStatus> {
    let (status, indexed_at, index_error): (String, i64, Option<String>) = conn.query_row(
        "SELECT COALESCE(index_status, 'pending'), COALESCE(indexed_at, 0), index_error FROM documents WHERE id = ?1",
        params![document_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let segment_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM document_text_segments WHERE document_id = ?1",
            params![document_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(IndexStatus {
        document_id: document_id.to_string(),
        status,
        indexed_at,
        index_error,
        segment_count: segment_count as u32,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema::create_all_tables;

    fn setup_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        create_all_tables(&conn).unwrap();
        conn
    }

    fn insert_doc(conn: &Connection, id: &str, title: &str, text: &str) {
        conn.execute(
            "INSERT INTO documents (id, title, file_name, mime_type, file_path, file_size, page_count, author, description, imported_at, last_opened_at, modified_at, is_favorite, is_conflict, current_page)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, '', '', 0, 0, 0, 0, 0, 0)",
            params![id, title, "file.txt", "text/plain", ""],
        ).unwrap();
        if !text.trim().is_empty() {
            let _ = backfill_segments_from_text_content(conn, id, "text/plain", text);
        }
    }

    #[test]
    fn test_fts_search() {
        let conn = setup_db();
        insert_doc(
            &conn,
            "doc1",
            "The quick brown fox",
            "This is a document about the quick brown fox",
        );
        insert_doc(&conn, "doc2", "Lazy dog", "The lazy dog sleeps all day");
        // FTS index is populated automatically by the fts_after_insert trigger

        let results = search(&conn, "fox").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "doc1");
        assert_eq!(results[0].title, "The quick brown fox");
        assert!(results[0].rank.is_finite());
    }

    #[test]
    fn test_extract_page_matches_single() {
        let text = "Some intro text <b>fox</b> here.[PAGE=1]Page one <b>fox</b> content.[PAGE=2]No match here.";
        let matches = extract_page_matches(text);
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].page_number, 0);
        assert!(matches[0].snippet.contains("fox"));
        assert_eq!(matches[1].page_number, 1);
        assert!(matches[1].snippet.contains("fox"));
    }

    #[test]
    fn test_extract_page_matches_no_markers() {
        let text = "Just a plain <b>fox</b> sighting.";
        let matches = extract_page_matches(text);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].page_number, 0);
    }

    #[test]
    fn test_extract_page_matches_with_sections() {
        let text = "[SECTION=1]First section with <b>fox</b>.[SECTION=2]Second section <b>fox</b> here.[SECTION=3]No match.";
        let matches = extract_page_matches(text);
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].page_number, 1);
        assert_eq!(matches[1].page_number, 2);
    }

    #[test]
    fn test_extract_page_matches_with_multibyte_chars() {
        let text = "[PAGE=1]It was three o\u{2019} clock. Bond <b>felt</b> tired.[PAGE=2]The\u{2019} next chapter had no match.";
        let matches = extract_page_matches(text);
        assert_eq!(matches.len(), 1);
        assert!(matches[0].snippet.contains("felt"));
    }

    #[test]
    fn test_search_with_all_matches() {
        let conn = setup_db();
        insert_doc(
            &conn,
            "doc1",
            "Animal Facts",
            "The quick brown fox jumps.[PAGE=1]\nThe lazy fox sleeps.[PAGE=2]\n",
        );

        let results = search_with_all_matches(&conn, "fox").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "doc1");
        assert!(results[0].snippet.contains("<b>"));
        assert!(results[0].highlighted.contains("<b>fox</b>"));
    }

    #[test]
    fn test_search_grouped_matches_reports_every_page() {
        let conn = setup_db();
        insert_doc(&conn, "doc1", "Doc", "");
        backfill_segments_from_text_content(
            &conn,
            "doc1",
            "application/pdf",
            "alpha one\n[PAGE=1]\nalpha two\n[PAGE=2]\nalpha three\n[PAGE=3]\n",
        )
        .unwrap();

        let results = search_grouped_matches(&conn, "alpha").unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[0].first_snippet.contains("<b>alpha</b>"));
        let pages: Vec<i32> = results[0]
            .additional_matches
            .iter()
            .map(|m| m.page_number)
            .collect();
        assert_eq!(pages, vec![2, 3]);
    }

    #[test]
    fn test_search_grouped_matches_epub_sections() {
        let conn = setup_db();
        insert_doc(&conn, "epub1", "Book", "");
        backfill_segments_from_text_content(
            &conn,
            "epub1",
            "application/epub+zip",
            "chapter one alpha\n[SECTION=1]\nchapter two alpha\n[SECTION=2]\n",
        )
        .unwrap();

        let results = search_grouped_matches(&conn, "alpha").unwrap();
        assert_eq!(results.len(), 1);
        let pages: Vec<i32> = results[0]
            .additional_matches
            .iter()
            .map(|m| m.page_number)
            .collect();
        assert_eq!(pages, vec![2]);
    }

    #[test]
    fn test_truncate_around_match_adds_ellipses() {
        let text = format!("{} <b>needle</b> {}", "a".repeat(200), "b".repeat(300));
        let out = truncate_around_match(&text, 80);
        assert!(out.starts_with("..."), "got: {out}");
        assert!(out.contains("<b>needle</b>"));
        assert!(out.ends_with("..."), "got: {out}");
    }

    #[test]
    fn test_search_grouped_matches_includes_metadata_only() {
        let conn = setup_db();
        insert_doc(&conn, "doc1", "Rust Handbook", "");

        let results = search_grouped_matches(&conn, "Rust").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "doc1");
        assert!(results[0].additional_matches.is_empty());
    }

    #[test]
    fn test_segments_from_text_content_pages() {
        let segs = segments_from_text_content(
            "d1",
            "application/pdf",
            "Hello page one\n[PAGE=1]\nSecond page text\n[PAGE=2]\n",
        );
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].page_number, Some(1));
        assert_eq!(segs[0].location_label, "Page 1");
        assert!(segs[0].text_content.contains("Hello page one"));
        assert_eq!(segs[1].page_number, Some(2));
        assert!(segs[1].text_content.contains("Second page text"));
    }

    #[test]
    fn test_search_library_hits_returns_location() {
        let conn = setup_db();
        insert_doc(
            &conn,
            "doc1",
            "Contract",
            "The Kuendigungsfrist is three months.\n[PAGE=3]\n",
        );
        // backfill segments from stored text_content
        let count = backfill_segments_from_text_content(
            &conn,
            "doc1",
            "application/pdf",
            "The Kuendigungsfrist is three months.\n[PAGE=3]\n",
        )
        .unwrap();
        assert_eq!(count, 1);
        let hits = search_library_hits(&conn, "Kuendigungsfrist", 20).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].document_id, "doc1");
        assert_eq!(hits[0].page_number, Some(3));
        assert_eq!(hits[0].location_label, "Page 3");
        assert!(hits[0].snippet.contains("<b>"));
    }

    #[test]
    fn test_search_document_hits_orders_by_segment() {
        let conn = setup_db();
        insert_doc(&conn, "doc1", "Doc", "");
        backfill_segments_from_text_content(
            &conn,
            "doc1",
            "application/pdf",
            "first alpha\n[PAGE=1]\nsecond alpha\n[PAGE=2]\n",
        )
        .unwrap();
        let hits = search_document_hits(&conn, "doc1", "alpha", 20).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].page_number, Some(1));
        assert_eq!(hits[1].page_number, Some(2));
    }

    #[test]
    fn test_search_document_hits_epub_sections() {
        // Reproduce the exact text_content format produced by EpubParser.readSpineContent:
        // each spine item is appended on its own line, followed immediately by a
        // [SECTION=N] marker (no newline after the marker).
        let conn = setup_db();
        insert_doc(&conn, "epub1", "An EPUB Book", "");
        conn.execute(
            "UPDATE documents SET mime_type = 'application/epub+zip' WHERE id = 'epub1'",
            [],
        )
        .unwrap();
        let text = "The first chapter introduces Alice.\n\
                    [SECTION=1]The second chapter mentions a zebra.\n\
                    [SECTION=2]The third chapter has another zebra.\n\
                    [SECTION=3]";
        let count =
            backfill_segments_from_text_content(&conn, "epub1", "application/epub+zip", text)
                .unwrap();
        assert_eq!(count, 3, "expected one segment per spine item");

        let hits = search_document_hits(&conn, "epub1", "zebra", 20).unwrap();
        assert_eq!(
            hits.len(),
            2,
            "both sections containing 'zebra' should match"
        );
        assert_eq!(hits[0].location_kind, "section");
        assert_eq!(hits[0].page_number, Some(2));
        assert_eq!(hits[1].page_number, Some(3));
        assert!(hits[0].snippet.contains("<b>zebra</b>"));
    }

    #[test]
    fn test_truncate_around_match_with_multibyte_chars() {
        let prefix = "a".repeat(80);
        let text = format!(
            "{prefix} It was three o\u{2019} clock in the morning. The noise of the traffic had died. Bond didn\u{2019}t feel tired. <b>fox</b> is here. Extra padding to push the match far enough that byte arithmetic lands inside a multi-byte char. Some more text to fill. Even more filler text goes here to make sure the end offset also lands mid-character because the text is long enough.",
            prefix = prefix,
        );
        let result = truncate_around_match(&text, 80);
        assert!(result.contains("fox"));
    }
}
