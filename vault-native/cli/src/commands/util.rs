use std::path::Path;
use vault_native::crypto::argon2::Argon2Params;
use vault_native::kdf;

/// Resolve the master key from a vault directory and password.
pub fn resolve_master_key(vault_dir: &Path, password: &str) -> anyhow::Result<Vec<u8>> {
    let enc = vault_dir.join("encryption");
    let salt = std::fs::read(enc.join("salt"))?;
    let wrapped = std::fs::read(enc.join("wrapped_master_key"))
        .or_else(|_| std::fs::read(enc.join("master_key")))?;
    let params = match std::fs::read_to_string(enc.join("params.toml")) {
        Ok(s) => {
            let p: toml::Value = toml::from_str(&s)?;
            Argon2Params {
                memory_cost: p
                    .get("memory_cost")
                    .and_then(|v| v.as_integer())
                    .unwrap_or(19456) as u32,
                iterations: p
                    .get("iterations")
                    .and_then(|v| v.as_integer())
                    .unwrap_or(2) as u32,
                parallelism: p
                    .get("parallelism")
                    .and_then(|v| v.as_integer())
                    .unwrap_or(2) as u32,
                hash_length: p
                    .get("hash_length")
                    .and_then(|v| v.as_integer())
                    .unwrap_or(32) as i32,
            }
        }
        Err(_) => Argon2Params::default(),
    };
    let mk = kdf::derive_backup_master_key(&wrapped, password, &salt, &params)?;
    Ok(mk)
}

/// Recursively walk a directory, returning (absolute, relative) pairs.
pub fn walk_files(dir: &Path) -> anyhow::Result<Vec<(std::path::PathBuf, std::path::PathBuf)>> {
    let mut files = Vec::new();
    if !dir.exists() {
        return Ok(files);
    }
    walk_dir_recursive(dir, dir, &mut files)?;
    Ok(files)
}

fn walk_dir_recursive(
    base: &Path,
    dir: &Path,
    files: &mut Vec<(std::path::PathBuf, std::path::PathBuf)>,
) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() {
            let rel = path.strip_prefix(base).unwrap_or(&path).to_path_buf();
            files.push((path, rel));
        } else if path.is_dir() {
            walk_dir_recursive(base, &path, files)?;
        }
    }
    Ok(())
}

/// Resolve a document by id, exact title or title substring.
/// Returns an error if ambiguous or not found.
pub fn resolve_document(
    conn: &rusqlite::Connection,
    name: &str,
) -> anyhow::Result<vault_native::db::queries::DocumentRow> {
    if let Some(doc) = vault_native::db::queries::get_document(conn, name)? {
        return Ok(doc);
    }
    let matches = vault_native::db::queries::find_documents_by_name(conn, name)?;
    match matches.len() {
        0 => Err(crate::error::CliError::document_not_found(format!(
            "No document matching '{}'",
            name
        ))),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => {
            eprintln!("Found multiple matches:");
            for doc in &matches {
                eprintln!("  {}  ({})", doc.title, doc.mime_type);
            }
            anyhow::bail!("Please use a more specific name")
        }
    }
}

/// Resolve a collection by exact id, then exact (case-insensitive) name.
pub fn resolve_collection(
    conn: &rusqlite::Connection,
    name_or_id: &str,
) -> anyhow::Result<vault_native::db::queries::CollectionRow> {
    let collections = vault_native::db::queries::list_collections(conn)?;
    if let Some(collection) = collections.iter().find(|c| c.id == name_or_id) {
        return Ok(collection.clone());
    }
    let matches: Vec<_> = collections
        .iter()
        .filter(|c| c.name.eq_ignore_ascii_case(name_or_id))
        .cloned()
        .collect();
    match matches.len() {
        0 => anyhow::bail!("No collection matching '{}'", name_or_id),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => anyhow::bail!("Multiple collections matching '{}'", name_or_id),
    }
}

/// Resolve a tag by exact id, then exact (case-insensitive) name.
pub fn resolve_tag(
    conn: &rusqlite::Connection,
    name_or_id: &str,
) -> anyhow::Result<vault_native::db::queries::TagRow> {
    let tags = vault_native::db::queries::list_tags(conn)?;
    if let Some(tag) = tags.iter().find(|t| t.id == name_or_id) {
        return Ok(tag.clone());
    }
    let matches: Vec<_> = tags
        .iter()
        .filter(|t| t.name.eq_ignore_ascii_case(name_or_id))
        .cloned()
        .collect();
    match matches.len() {
        0 => anyhow::bail!("No tag matching '{}'", name_or_id),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => anyhow::bail!("Multiple tags matching '{}'", name_or_id),
    }
}

/// Whether a document MIME type matches a user-supplied type filter.
pub fn matches_type(mime: &str, wanted: &str) -> bool {
    let mime = mime.to_lowercase();
    let wanted = wanted.trim_start_matches('.').to_lowercase();
    match wanted.as_str() {
        "pdf" => mime.contains("pdf"),
        "epub" | "book" => {
            mime.contains("epub") || mime.contains("mobipocket") || mime.contains("fictionbook")
        }
        "cbz" | "cbr" | "comic" => mime.contains("comicbook") || mime.contains("cbr"),
        "image" | "img" => mime.starts_with("image/"),
        "note" | "md" | "markdown" => mime.contains("markdown") || mime.contains("text/plain"),
        "txt" | "text" => mime.starts_with("text/"),
        "pkpass" | "pass" => mime.contains("pkpass"),
        other => mime.contains(other),
    }
}

/// Format a Unix timestamp (milliseconds) as a short relative age.
pub fn format_timestamp(ts: i64) -> String {
    if ts <= 0 {
        return "Never".into();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let diff = (now - ts) / 1000;
    if diff < 0 {
        return "Just now".into();
    }
    if diff < 60 {
        format!("{diff}s ago")
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86400 {
        format!("{}h ago", diff / 3600)
    } else if diff < 604800 {
        format!("{}d ago", diff / 86400)
    } else {
        format!("{}w ago", diff / 604800)
    }
}

/// Parse a duration like `7d`, `24h`, `30m` or `2w` into seconds.
pub fn parse_duration(value: &str) -> anyhow::Result<i64> {
    let value = value.trim();
    if value.len() < 2 {
        anyhow::bail!("invalid duration '{value}' (use e.g. 7d, 24h, 30m)");
    }
    let (number, unit) = value.split_at(value.len() - 1);
    let amount: i64 = number
        .trim()
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid duration '{value}' (use e.g. 7d, 24h, 30m)"))?;
    let seconds = match unit.to_lowercase().as_str() {
        "m" => 60,
        "h" => 3600,
        "d" => 86400,
        "w" => 604800,
        _ => anyhow::bail!("invalid duration unit in '{value}' (use m, h, d or w)"),
    };
    Ok(amount * seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_document_types() {
        assert!(matches_type("text/plain", "txt"));
        assert!(matches_type("text/markdown", "note"));
        assert!(matches_type("application/pdf", "pdf"));
        assert!(matches_type("application/epub+zip", "epub"));
        assert!(matches_type("image/png", "image"));
        assert!(!matches_type("image/png", "pdf"));
    }

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration("30m").unwrap(), 1800);
        assert_eq!(parse_duration("24h").unwrap(), 86400);
        assert_eq!(parse_duration("7d").unwrap(), 7 * 86400);
        assert_eq!(parse_duration("2w").unwrap(), 14 * 86400);
        assert!(parse_duration("7").is_err());
        assert!(parse_duration("7y").is_err());
        assert!(parse_duration("xd").is_err());
    }
}
