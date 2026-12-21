use clap::Args;

use crate::commands::util;
use crate::session::Session;

/// Ordering of search results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum SearchSort {
    Relevance,
    Title,
    Imported,
    Opened,
}

impl std::fmt::Display for SearchSort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SearchSort::Relevance => write!(f, "relevance"),
            SearchSort::Title => write!(f, "title"),
            SearchSort::Imported => write!(f, "imported"),
            SearchSort::Opened => write!(f, "opened"),
        }
    }
}

#[derive(Args)]
pub struct SearchArgs {
    /// Search query
    pub query: String,
    /// Only documents of this type (pdf, epub, image, note, ...)
    #[arg(long = "type")]
    pub file_type: Option<String>,
    /// Only documents with this tag (name or id)
    #[arg(long)]
    pub tag: Option<String>,
    /// Only documents in this collection (name or id)
    #[arg(long)]
    pub collection: Option<String>,
    /// Only favorites
    #[arg(long)]
    pub favorite: bool,
    /// Only documents imported within this period (e.g. 7d, 24h, 30m)
    #[arg(long)]
    pub since: Option<String>,
    /// Sort order
    #[arg(long, value_enum, default_value_t = SearchSort::Relevance)]
    pub sort: SearchSort,
    /// Maximum number of results
    #[arg(long, default_value_t = 20)]
    pub limit: usize,
}

pub fn run(session: &Session, args: SearchArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;

    let collection_id = match &args.collection {
        Some(name) => Some(util::resolve_collection(&conn, name)?.id),
        None => None,
    };
    let tag_id = match &args.tag {
        Some(name) => Some(util::resolve_tag(&conn, name)?.id),
        None => None,
    };

    let docs = vault_native::db::queries::list_documents_filtered(
        &conn,
        100_000,
        0,
        collection_id.as_deref(),
        args.favorite,
        tag_id.as_deref(),
    )?;
    let doc_map: std::collections::HashMap<String, _> =
        docs.into_iter().map(|doc| (doc.id.clone(), doc)).collect();

    let mut hits = vault_native::db::fts::search_library_hits(&conn, &args.query, 1000)?;
    hits.retain(|hit| doc_map.contains_key(&hit.document_id));

    if let Some(file_type) = &args.file_type {
        hits.retain(|hit| {
            doc_map
                .get(&hit.document_id)
                .map(|doc| util::matches_type(&doc.mime_type, file_type))
                .unwrap_or(false)
        });
    }

    if let Some(since) = &args.since {
        let cutoff = now_millis() - util::parse_duration(since)? * 1000;
        hits.retain(|hit| {
            doc_map
                .get(&hit.document_id)
                .map(|doc| doc.imported_at >= cutoff)
                .unwrap_or(false)
        });
    }

    match args.sort {
        SearchSort::Relevance => {}
        SearchSort::Title => hits.sort_by_key(|hit| hit.title.to_lowercase()),
        SearchSort::Imported => hits.sort_by(|a, b| {
            doc_map
                .get(&b.document_id)
                .map(|doc| doc.imported_at)
                .cmp(&doc_map.get(&a.document_id).map(|doc| doc.imported_at))
        }),
        SearchSort::Opened => hits.sort_by(|a, b| {
            doc_map
                .get(&b.document_id)
                .map(|doc| doc.last_opened_at)
                .cmp(&doc_map.get(&a.document_id).map(|doc| doc.last_opened_at))
        }),
    }
    hits.truncate(args.limit.max(1));

    if session.output.json() {
        let results: Vec<serde_json::Value> = hits
            .iter()
            .map(|hit| {
                serde_json::json!({
                    "id": hit.document_id,
                    "title": hit.title,
                    "location": hit.location_label,
                    "page": hit.page_number,
                    "matches": hit.match_count,
                    "snippet": hit.snippet,
                })
            })
            .collect();
        session.output.print_json(&serde_json::json!({
            "query": args.query,
            "results": results,
            "total": hits.len(),
        }));
        return Ok(());
    }

    if hits.is_empty() {
        println!("No results found");
    } else {
        println!("Results ({}):", hits.len());
        for hit in &hits {
            println!(
                "  {:<12} {:<28} {:<10} {}",
                hit.document_id,
                hit.title,
                hit.location_label,
                session.output.snippet(&hit.snippet)
            );
        }
    }
    Ok(())
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
