use clap::Args;

use crate::session::Session;

#[derive(Args)]
pub struct ListArgs;

pub fn run(session: &Session, _args: ListArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    let docs = vault_native::db::queries::list_documents(&conn)?;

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

fn human_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}
