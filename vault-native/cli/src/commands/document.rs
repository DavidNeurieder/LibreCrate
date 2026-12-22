use std::path::PathBuf;

use crate::commands::util;
use crate::session::Session;
use vault_native::db::queries::{self, DocumentRow};

pub struct RenameArgs {
    pub name: String,
    pub new_title: String,
}

pub struct FavoriteArgs {
    pub name: String,
}

pub struct InfoArgs {
    pub name: String,
}

pub struct ExportArgs {
    pub name: String,
    pub output: PathBuf,
}

pub struct PreviewArgs {
    pub name: String,
}

pub fn rename(session: &Session, args: RenameArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    let doc = util::resolve_document(&conn, &args.name)?;
    let new_title = args.new_title.trim();
    if new_title.is_empty() {
        anyhow::bail!("new title must not be empty");
    }
    queries::update_document(&conn, &doc.id, new_title, doc.is_favorite)?;
    session
        .output
        .info(format!("Renamed '{}' to '{}'", doc.title, new_title));
    Ok(())
}

pub fn favorite(session: &Session, args: FavoriteArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    let doc = util::resolve_document(&conn, &args.name)?;
    let favorite = !doc.is_favorite;
    queries::update_document(&conn, &doc.id, &doc.title, favorite)?;
    session.output.info(format!(
        "{} '{}'",
        if favorite { "Favorited" } else { "Unfavorited" },
        doc.title
    ));
    Ok(())
}

pub fn info(session: &Session, args: InfoArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    let doc = util::resolve_document(&conn, &args.name)?;
    print_info(session, &conn, &doc, false)
}

pub fn preview(session: &Session, args: PreviewArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    let doc = util::resolve_document(&conn, &args.name)?;
    print_info(session, &conn, &doc, true)
}

pub fn export(session: &Session, args: ExportArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    let doc = util::resolve_document(&conn, &args.name)?;
    let data = vault_native::db::storage::export_document_file(
        &conn,
        &session.vault_dir,
        &doc.id,
        Some(session.master_key.as_slice()),
    )
    .ok_or_else(|| anyhow::anyhow!("File data not found for '{}'", doc.title))?;

    let target = if args.output.is_dir() {
        args.output.join(&doc.file_name)
    } else {
        args.output
    };
    std::fs::write(&target, &data)?;

    if session.output.json() {
        session.output.print_json(&serde_json::json!({
            "document_id": doc.id,
            "path": target.to_string_lossy(),
            "size": data.len(),
        }));
    } else {
        session
            .output
            .info(format!("Exported '{}' to {}", doc.title, target.display()));
    }
    Ok(())
}

fn print_info(
    session: &Session,
    conn: &rusqlite::Connection,
    doc: &DocumentRow,
    include_text: bool,
) -> anyhow::Result<()> {
    let tags = queries::get_tags_for_document(conn, &doc.id).unwrap_or_default();
    let collection = doc
        .collection_id
        .as_deref()
        .and_then(|id| queries::get_collection(conn, id).ok().flatten())
        .map(|collection| collection.name);
    let progress = if doc.page_count > 0 && doc.current_page > 0 {
        Some((doc.current_page as f64 / doc.page_count as f64 * 100.0).round() as i64)
    } else {
        None
    };

    if session.output.json() {
        session.output.print_json(&serde_json::json!({
            "id": doc.id,
            "title": doc.title,
            "type": doc.mime_type,
            "file_name": doc.file_name,
            "size": doc.file_size,
            "pages": doc.page_count,
            "current_page": doc.current_page,
            "author": doc.author,
            "description": doc.description,
            "favorite": doc.is_favorite,
            "collection": collection,
            "tags": tags.iter().map(|tag| &tag.name).collect::<Vec<_>>(),
            "imported_at": doc.imported_at,
            "last_opened_at": doc.last_opened_at,
        }));
        return Ok(());
    }

    println!("{}", session.output.bold(&doc.title));
    println!("{}", "─".repeat(doc.title.chars().count().max(20)));
    println!("{:<18} {}", "ID:", doc.id);
    println!("{:<18} {}", "Type:", doc.mime_type);
    println!("{:<18} {}", "File:", doc.file_name);
    println!("{:<18} {}", "Size:", human_size(doc.file_size as u64));
    println!(
        "{:<18} {}",
        "Pages:",
        if doc.page_count > 0 {
            doc.page_count.to_string()
        } else {
            "-".into()
        }
    );
    if !doc.author.is_empty() {
        println!("{:<18} {}", "Author:", doc.author);
    }
    println!(
        "{:<18} {}",
        "Imported:",
        crate::commands::util::format_timestamp(doc.imported_at)
    );
    println!(
        "{:<18} {}",
        "Last opened:",
        crate::commands::util::format_timestamp(doc.last_opened_at)
    );
    println!(
        "{:<18} {}",
        "Favorite:",
        if doc.is_favorite { "Yes" } else { "No" }
    );
    if let Some(collection) = &collection {
        println!("{:<18} {}", "Collection:", collection);
    }
    if !tags.is_empty() {
        println!(
            "{:<18} {}",
            "Tags:",
            tags.iter()
                .map(|tag| tag.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if let Some(progress) = progress {
        println!("{:<18} {}%", "Reading progress:", progress);
    }
    if !doc.description.is_empty() {
        println!("{:<18} {}", "Description:", doc.description);
    }

    if include_text {
        let text = preview_text(conn, &doc.id)?;
        if text.is_empty() {
            println!("\n(no extracted text)");
        } else {
            println!("\nExtracted text:");
            println!("{text}");
        }
    }
    Ok(())
}

/// First few indexed text segments, truncated for terminal display.
fn preview_text(conn: &rusqlite::Connection, document_id: &str) -> anyhow::Result<String> {
    let mut stmt = conn.prepare(
        "SELECT text_content FROM document_text_segments
         WHERE document_id = ?1 ORDER BY segment_index LIMIT 5",
    )?;
    let segments = stmt.query_map(rusqlite::params![document_id], |row| {
        row.get::<_, String>(0)
    })?;
    let mut out = String::new();
    for segment in segments.filter_map(Result::ok) {
        if out.chars().count() > 1200 {
            out.push_str("\n...");
            break;
        }
        out.push_str(&segment);
        out.push('\n');
    }
    Ok(out.trim().to_string())
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}
