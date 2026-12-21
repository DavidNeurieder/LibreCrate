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

    if let Some(extension) = &args.file_type {
        let extension = extension.trim_start_matches('.').to_lowercase();
        hits.retain(|hit| {
            doc_map
                .get(&hit.document_id)
                .map(|doc| doc.mime_type.to_lowercase().contains(&extension))
                .unwrap_or(false)
        });
    }

    if let Some(since) = &args.since {
        let cutoff = now_seconds() - parse_since(since)?;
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

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Parse a duration like `7d`, `24h`, `30m` or `2w` into seconds.
fn parse_since(value: &str) -> anyhow::Result<i64> {
    let value = value.trim();
    if value.len() < 2 {
        anyhow::bail!("invalid --since value '{value}' (use e.g. 7d, 24h, 30m)");
    }
    let (number, unit) = value.split_at(value.len() - 1);
    let amount: i64 = number
        .trim()
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid --since value '{value}' (use e.g. 7d, 24h, 30m)"))?;
    let seconds = match unit.to_lowercase().as_str() {
        "m" => 60,
        "h" => 3600,
        "d" => 86400,
        "w" => 604800,
        _ => anyhow::bail!("invalid --since unit in '{value}' (use m, h, d or w)"),
    };
    Ok(amount * seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_since_durations() {
        assert_eq!(parse_since("30m").unwrap(), 1800);
        assert_eq!(parse_since("24h").unwrap(), 86400);
        assert_eq!(parse_since("7d").unwrap(), 7 * 86400);
        assert_eq!(parse_since("2w").unwrap(), 14 * 86400);
        assert!(parse_since("7").is_err());
        assert!(parse_since("7y").is_err());
        assert!(parse_since("xd").is_err());
    }
}
