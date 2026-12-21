use clap::Args;
use std::collections::HashSet;

use crate::commands::util;
use crate::session::Session;

#[derive(Args, Default)]
pub struct ListArgs {
    /// Only documents of this type (pdf, epub, image, note, ...)
    #[arg(long = "type")]
    pub file_type: Option<String>,
    /// Only favorites
    #[arg(long)]
    pub favorite: bool,
    /// Only documents without tags
    #[arg(long)]
    pub untagged: bool,
    /// Only documents imported within this period (e.g. 7d)
    #[arg(long)]
    pub since: Option<String>,
    /// Only documents in this collection (name or id)
    #[arg(long)]
    pub collection: Option<String>,
    /// Only documents with this tag (name or id)
    #[arg(long)]
    pub tag: Option<String>,
    /// Maximum number of documents
    #[arg(long)]
    pub limit: Option<usize>,
}

pub fn run(session: &Session, args: ListArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;

    let collection_id = match &args.collection {
        Some(name) => Some(util::resolve_collection(&conn, name)?.id),
        None => None,
    };
    let tag_id = match &args.tag {
        Some(name) => Some(util::resolve_tag(&conn, name)?.id),
        None => None,
    };

    let mut docs = vault_native::db::queries::list_documents_filtered(
        &conn,
        100_000,
        0,
        collection_id.as_deref(),
        args.favorite,
        tag_id.as_deref(),
    )?;

    if let Some(file_type) = &args.file_type {
        docs.retain(|doc| util::matches_type(&doc.mime_type, file_type));
    }
    if let Some(since) = &args.since {
        let cutoff = now_millis() - util::parse_duration(since)? * 1000;
        docs.retain(|doc| doc.imported_at >= cutoff);
    }
    if args.untagged {
        let tagged = tagged_ids(&conn)?;
        docs.retain(|doc| !tagged.contains(&doc.id));
    }
    if let Some(limit) = args.limit {
        docs.truncate(limit);
    }

    if session.output.json() {
        let total = docs.len();
        let documents: Vec<serde_json::Value> = docs
            .iter()
            .map(|doc| {
                serde_json::json!({
                    "id": doc.id,
                    "title": doc.title,
                    "type": doc.mime_type,
                    "file_name": doc.file_name,
                    "size": doc.file_size,
                    "pages": doc.page_count,
                    "current_page": doc.current_page,
                    "favorite": doc.is_favorite,
                    "collection_id": doc.collection_id,
                    "imported_at": doc.imported_at,
                    "last_opened_at": doc.last_opened_at,
                })
            })
            .collect();
        session
            .output
            .print_json(&serde_json::json!({ "documents": documents, "total": total }));
        return Ok(());
    }

    if docs.is_empty() {
        println!("No documents");
    } else {
        println!("Documents ({}):", docs.len());
        for doc in &docs {
            let fav = if doc.is_favorite { " *" } else { "" };
            let size = human_size(doc.file_size as u64);
            println!("  {:<30} {:<20} {}{}", doc.title, doc.mime_type, size, fav);
        }
    }
    Ok(())
}

fn tagged_ids(conn: &rusqlite::Connection) -> anyhow::Result<HashSet<String>> {
    let mut stmt = conn.prepare("SELECT DISTINCT document_id FROM document_tags")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    Ok(rows.filter_map(Result::ok).collect())
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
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
