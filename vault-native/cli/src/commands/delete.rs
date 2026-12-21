use clap::Args;

use crate::commands::util;
use crate::session::Session;

#[derive(Args)]
pub struct DeleteArgs {
    /// Documents to delete (name or id)
    pub names: Vec<String>,
    /// Delete documents imported before this duration (e.g. 365d)
    #[arg(long)]
    pub older_than: Option<String>,
    /// Restrict bulk deletion to a type
    #[arg(long = "type")]
    pub file_type: Option<String>,
    /// Show what would be deleted
    #[arg(long)]
    pub dry_run: bool,
    /// Skip the confirmation for bulk deletion
    #[arg(long)]
    pub yes: bool,
}

pub fn run(session: &Session, args: DeleteArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;

    if let Some(older_than) = &args.older_than {
        let cutoff = now_millis() - util::parse_duration(older_than)? * 1000;
        let mut docs = vault_native::db::queries::list_documents(&conn)?;
        docs.retain(|doc| doc.imported_at > 0 && doc.imported_at < cutoff);
        if let Some(file_type) = &args.file_type {
            docs.retain(|doc| util::matches_type(&doc.mime_type, file_type));
        }
        if docs.is_empty() {
            println!("No matching documents");
            return Ok(());
        }
        for doc in &docs {
            println!("{}  {}", doc.id, doc.title);
        }
        if args.dry_run {
            println!("Dry run: {} document(s)", docs.len());
            return Ok(());
        }
        if !args.yes {
            anyhow::bail!(
                "refusing to delete {} document(s) without --yes",
                docs.len()
            );
        }
        for doc in docs {
            vault_native::db::storage::delete_document_full(&conn, &session.vault_dir, &doc.id)?;
            println!("Deleted {}", doc.title);
        }
        return Ok(());
    }

    if args.names.is_empty() {
        anyhow::bail!("usage: delete <name|id>... or delete --older-than <duration>");
    }
    for name in &args.names {
        let doc = util::resolve_document(&conn, name)?;
        if args.dry_run {
            println!("Would delete {} ({})", doc.title, doc.id);
            continue;
        }
        vault_native::db::storage::delete_document_full(&conn, &session.vault_dir, &doc.id)?;
        println!("Deleted {}", doc.title);
    }
    Ok(())
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
