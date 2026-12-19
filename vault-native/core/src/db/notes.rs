use rusqlite::{params, Connection, Result};

#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteLinkRow {
    pub source_note_id: String,
    pub target_note_id: Option<String>,
    pub target_title: String,
    pub link_text: String,
}

pub fn parse_wiki_links(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        rest = &rest[start + 2..];
        let Some(end) = rest.find("]]") else { break };
        let inner = &rest[..end];
        rest = &rest[end + 2..];
        let mut parts = inner.splitn(2, '|');
        let target = parts.next().unwrap_or("").trim();
        let label = parts.next().unwrap_or(target).trim();
        if target.is_empty() {
            continue;
        }
        out.push((
            target.to_string(),
            if label.is_empty() {
                target.to_string()
            } else {
                label.to_string()
            },
        ));
    }
    out.sort();
    out.dedup();
    out
}

pub fn rebuild_note_links(conn: &Connection, source_note_id: &str, text: &str) -> Result<usize> {
    conn.execute(
        "DELETE FROM note_links WHERE source_note_id = ?1",
        params![source_note_id],
    )?;
    let links = parse_wiki_links(text);
    let mut count = 0usize;
    for (target_title, link_text) in &links {
        let target_id: Option<String> = conn
            .query_row(
                "SELECT id FROM documents WHERE lower(title) = lower(?1) AND mime_type = 'text/markdown' ORDER BY modified_at DESC LIMIT 1",
                params![target_title],
                |r| r.get(0),
            )
            .ok();
        conn.execute(
            "INSERT OR REPLACE INTO note_links (source_note_id, target_note_id, target_title, link_text)
             VALUES (?1, ?2, ?3, ?4)",
            params![source_note_id, target_id, target_title, link_text],
        )?;
        count += 1;
    }
    // Resolve links pointing to this note's title.
    let _ = conn.execute(
        "UPDATE note_links SET target_note_id = ?1 WHERE lower(target_title) = (SELECT lower(title) FROM documents WHERE id = ?1)",
        params![source_note_id],
    );
    Ok(count)
}

pub fn list_backlinks(conn: &Connection, note_id: &str) -> Result<Vec<NoteLinkRow>> {
    let mut stmt = conn.prepare(
        "SELECT source_note_id, target_note_id, target_title, link_text
         FROM note_links WHERE target_note_id = ?1 ORDER BY source_note_id",
    )?;
    let rows = stmt
        .query_map(params![note_id], |r| {
            Ok(NoteLinkRow {
                source_note_id: r.get(0)?,
                target_note_id: r.get(1)?,
                target_title: r.get(2)?,
                link_text: r.get(3)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

pub fn list_outgoing_links(conn: &Connection, note_id: &str) -> Result<Vec<NoteLinkRow>> {
    let mut stmt = conn.prepare(
        "SELECT source_note_id, target_note_id, target_title, link_text
         FROM note_links WHERE source_note_id = ?1 ORDER BY target_title",
    )?;
    let rows = stmt
        .query_map(params![note_id], |r| {
            Ok(NoteLinkRow {
                source_note_id: r.get(0)?,
                target_note_id: r.get(1)?,
                target_title: r.get(2)?,
                link_text: r.get(3)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema::create_all_tables;

    #[test]
    fn parse_links_basic() {
        let links = parse_wiki_links("see [[Roadmap]] and [[Daily|today]]");
        assert_eq!(
            links,
            vec![
                ("Daily".into(), "today".into()),
                ("Roadmap".into(), "Roadmap".into())
            ]
        );
    }

    #[test]
    fn list_all_tasks_returns_open_and_done() {
        let conn = Connection::open_in_memory().unwrap();
        create_all_tables(&conn).unwrap();
        crate::db::schema::migrate_schema(&conn).unwrap();
        conn.execute("INSERT INTO documents (id,title,file_name,mime_type,file_path,file_size,page_count,author,description,imported_at,last_opened_at) VALUES ('a','A','a.md','text/markdown','files/a',0,0,'','',0,0)", []).unwrap();
        let text = "- [ ] open task\n- [x] done task\n".to_string();
        rebuild_note_tasks(&conn, "a", &text).unwrap();
        let all = list_all_tasks(&conn).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|t| !t.is_completed));
        assert!(all.iter().any(|t| t.is_completed));
        let open = list_open_tasks(&conn).unwrap();
        assert_eq!(open.len(), 1);
        assert!(!open[0].is_completed);
    }

    #[test]
    fn rebuild_and_list_links() {
        let conn = Connection::open_in_memory().unwrap();
        create_all_tables(&conn).unwrap();
        conn.execute("INSERT INTO documents (id,title,file_name,mime_type,file_path,file_size,page_count,author,description,imported_at,last_opened_at) VALUES ('a','A','a.md','text/markdown','files/a',0,0,'','',0,0)", []).unwrap();
        conn.execute("INSERT INTO documents (id,title,file_name,mime_type,file_path,file_size,page_count,author,description,imported_at,last_opened_at) VALUES ('b','Roadmap','b.md','text/markdown','files/b',0,0,'','',0,0)", []).unwrap();
        rebuild_note_links(&conn, "a", "Link to [[Roadmap]]").unwrap();
        let out = list_outgoing_links(&conn, "a").unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].target_note_id.as_deref(), Some("b"));
        let back = list_backlinks(&conn, "b").unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].source_note_id, "a");
    }

    #[test]
    fn save_list_and_get_note_revision() {
        let conn = Connection::open_in_memory().unwrap();
        create_all_tables(&conn).unwrap();
        conn.execute("INSERT INTO documents (id,title,file_name,mime_type,file_path,file_size,page_count,author,description,imported_at,last_opened_at) VALUES ('a','A','a.md','text/markdown','files/a',0,0,'','',0,0)", []).unwrap();
        save_note_revision(&conn, "r1", "a", "hello", 1000, 20).unwrap();
        save_note_revision(&conn, "r2", "a", "hello world", 2000, 20).unwrap();
        let list = list_note_revisions(&conn, "a", 10).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "r2");
        assert_eq!(list[0].content, "hello world");
        let got = get_note_revision(&conn, "r1").unwrap().unwrap();
        assert_eq!(got.content, "hello");
    }

    #[test]
    fn save_note_revision_prunes_old_entries() {
        let conn = Connection::open_in_memory().unwrap();
        create_all_tables(&conn).unwrap();
        conn.execute("INSERT INTO documents (id,title,file_name,mime_type,file_path,file_size,page_count,author,description,imported_at,last_opened_at) VALUES ('a','A','a.md','text/markdown','files/a',0,0,'','',0,0)", []).unwrap();
        for i in 0..5 {
            save_note_revision(&conn, &format!("r{i}"), "a", &format!("v{i}"), i as i64, 3)
                .unwrap();
        }
        let list = list_note_revisions(&conn, "a", 10).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].id, "r4");
        assert_eq!(list[2].id, "r2");
    }

    #[test]
    fn save_get_delete_note_draft() {
        let conn = Connection::open_in_memory().unwrap();
        create_all_tables(&conn).unwrap();
        conn.execute("INSERT INTO documents (id,title,file_name,mime_type,file_path,file_size,page_count,author,description,imported_at,last_opened_at) VALUES ('a','A','a.md','text/markdown','files/a',0,0,'','',0,0)", []).unwrap();
        assert!(get_note_draft(&conn, "a").unwrap().is_none());
        save_note_draft(&conn, "a", "draft text", 123).unwrap();
        let draft = get_note_draft(&conn, "a").unwrap().unwrap();
        assert_eq!(draft.content, "draft text");
        save_note_draft(&conn, "a", "newer", 124).unwrap();
        let draft = get_note_draft(&conn, "a").unwrap().unwrap();
        assert_eq!(draft.content, "newer");
        delete_note_draft(&conn, "a").unwrap();
        assert!(get_note_draft(&conn, "a").unwrap().is_none());
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteTaskRow {
    pub note_id: String,
    pub line_no: i32,
    pub text: String,
    pub is_completed: bool,
}

pub fn parse_tasks(text: &str) -> Vec<(i32, bool, String)> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let (done, rest) = if let Some(r) = trimmed.strip_prefix("- [x] ") {
            (true, r)
        } else if let Some(r) = trimmed.strip_prefix("- [X] ") {
            (true, r)
        } else if let Some(r) = trimmed.strip_prefix("- [ ] ") {
            (false, r)
        } else {
            continue;
        };
        let t = rest.trim();
        if !t.is_empty() {
            out.push((i as i32, done, t.to_string()));
        }
    }
    out
}

pub fn rebuild_note_tasks(conn: &Connection, note_id: &str, text: &str) -> Result<usize> {
    conn.execute(
        "DELETE FROM note_tasks WHERE note_id = ?1",
        params![note_id],
    )?;
    let mut count = 0usize;
    for (line_no, done, task_text) in parse_tasks(text) {
        conn.execute(
            "INSERT OR REPLACE INTO note_tasks (note_id, line_no, text, is_completed) VALUES (?1, ?2, ?3, ?4)",
            params![note_id, line_no, task_text, done as i32],
        )?;
        count += 1;
    }
    Ok(count)
}

pub fn list_note_tasks(conn: &Connection, note_id: &str) -> Result<Vec<NoteTaskRow>> {
    let mut stmt = conn.prepare("SELECT note_id, line_no, text, is_completed FROM note_tasks WHERE note_id = ?1 ORDER BY line_no")?;
    let rows = stmt
        .query_map(params![note_id], |r| {
            Ok(NoteTaskRow {
                note_id: r.get(0)?,
                line_no: r.get(1)?,
                text: r.get(2)?,
                is_completed: r.get::<_, i32>(3)? != 0,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

pub fn toggle_task_in_text(text: &str, line_no: i32) -> Option<String> {
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    let idx = line_no as usize;
    let line = lines.get(idx)?.clone();
    let trimmed = line.trim_start();
    let prefix_len = line.len() - trimmed.len();
    let prefix = &line[..prefix_len];
    let new_trimmed = if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
        format!("- [x] {}", rest)
    } else if let Some(rest) = trimmed.strip_prefix("- [x] ") {
        format!("- [ ] {}", rest)
    } else if let Some(rest) = trimmed.strip_prefix("- [X] ") {
        format!("- [ ] {}", rest)
    } else {
        return None;
    };
    lines[idx] = format!("{}{}", prefix, new_trimmed);
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

pub fn list_all_tasks(conn: &Connection) -> Result<Vec<NoteTaskRow>> {
    let mut stmt = conn.prepare(
        "SELECT t.note_id, t.line_no, t.text, t.is_completed
         FROM note_tasks t
         JOIN documents d ON d.id = t.note_id
         WHERE d.is_archived = 0
         ORDER BY d.modified_at DESC, t.line_no ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(NoteTaskRow {
                note_id: r.get(0)?,
                line_no: r.get(1)?,
                text: r.get(2)?,
                is_completed: r.get::<_, i32>(3)? != 0,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

pub fn list_open_tasks(conn: &Connection) -> Result<Vec<NoteTaskRow>> {
    let mut stmt = conn.prepare(
        "SELECT t.note_id, t.line_no, t.text, t.is_completed
         FROM note_tasks t
         JOIN documents d ON d.id = t.note_id
         WHERE t.is_completed = 0 AND d.is_archived = 0
         ORDER BY d.modified_at DESC, t.line_no ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(NoteTaskRow {
                note_id: r.get(0)?,
                line_no: r.get(1)?,
                text: r.get(2)?,
                is_completed: r.get::<_, i32>(3)? != 0,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NoteRevisionRow {
    pub id: String,
    pub note_id: String,
    pub content: String,
    pub created_at: i64,
}

pub fn save_note_revision(
    conn: &Connection,
    id: &str,
    note_id: &str,
    content: &str,
    created_at: i64,
    max_keep: usize,
) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO note_revisions (id, note_id, content, created_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![id, note_id, content, created_at],
    )?;
    // Prune old revisions beyond max_keep.
    let mut stmt = conn.prepare(
        "SELECT id FROM note_revisions WHERE note_id = ?1 ORDER BY created_at DESC, id DESC",
    )?;
    let ids: Vec<String> = stmt
        .query_map([note_id], |r| r.get(0))?
        .filter_map(|r| r.ok())
        .collect();
    for old_id in ids.into_iter().skip(max_keep.max(1)) {
        conn.execute("DELETE FROM note_revisions WHERE id = ?1", [old_id])?;
    }
    Ok(())
}

pub fn list_note_revisions(
    conn: &Connection,
    note_id: &str,
    limit: usize,
) -> Result<Vec<NoteRevisionRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, note_id, content, created_at
         FROM note_revisions
         WHERE note_id = ?1
         ORDER BY created_at DESC, id DESC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(rusqlite::params![note_id, limit as i64], |r| {
        Ok(NoteRevisionRow {
            id: r.get(0)?,
            note_id: r.get(1)?,
            content: r.get(2)?,
            created_at: r.get(3)?,
        })
    })?;
    rows.collect()
}

pub fn get_note_revision(conn: &Connection, revision_id: &str) -> Result<Option<NoteRevisionRow>> {
    let mut stmt =
        conn.prepare("SELECT id, note_id, content, created_at FROM note_revisions WHERE id = ?1")?;
    let mut rows = stmt.query_map([revision_id], |r| {
        Ok(NoteRevisionRow {
            id: r.get(0)?,
            note_id: r.get(1)?,
            content: r.get(2)?,
            created_at: r.get(3)?,
        })
    })?;
    match rows.next() {
        Some(row) => Ok(Some(row?)),
        None => Ok(None),
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteDraftRow {
    pub note_id: String,
    pub content: String,
    pub updated_at: i64,
}

pub fn save_note_draft(
    conn: &Connection,
    note_id: &str,
    content: &str,
    updated_at: i64,
) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO note_drafts (note_id, content, updated_at) VALUES (?1, ?2, ?3)",
        rusqlite::params![note_id, content, updated_at],
    )?;
    Ok(())
}

pub fn get_note_draft(conn: &Connection, note_id: &str) -> Result<Option<NoteDraftRow>> {
    let mut stmt =
        conn.prepare("SELECT note_id, content, updated_at FROM note_drafts WHERE note_id = ?1")?;
    let mut rows = stmt.query_map([note_id], |r| {
        Ok(NoteDraftRow {
            note_id: r.get(0)?,
            content: r.get(1)?,
            updated_at: r.get(2)?,
        })
    })?;
    match rows.next() {
        Some(row) => Ok(Some(row?)),
        None => Ok(None),
    }
}

pub fn delete_note_draft(conn: &Connection, note_id: &str) -> Result<()> {
    conn.execute("DELETE FROM note_drafts WHERE note_id = ?1", [note_id])?;
    Ok(())
}
