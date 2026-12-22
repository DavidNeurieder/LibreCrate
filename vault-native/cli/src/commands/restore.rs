use clap::Args;
use std::path::PathBuf;

use crate::session::Session;

#[derive(Args)]
pub struct RestoreArgs {
    /// Backup file to restore from
    pub backup: PathBuf,
    /// Password for the backup (defaults to vault password)
    #[arg(short = 'P', long)]
    pub backup_password: Option<String>,
}

pub fn run(session: &Session, args: RestoreArgs) -> anyhow::Result<()> {
    let backup_data = std::fs::read(&args.backup)?;
    let backup_pass = args
        .backup_password
        .as_deref()
        .unwrap_or(session.password.as_str());

    // Merge into the open vault so the backup's own password can differ from
    // this vault's password (same path as the GUI and Android app).
    let conn = session.open_db()?;
    let stats = vault_native::vault_ops::merge_backup_to_vault(
        &session.vault_dir,
        &conn,
        Some(session.master_key.as_slice()),
        &backup_data,
        backup_pass,
    )?;

    println!("Restored from backup");
    println!(
        "  docs added: {}, updated: {}, conflicts: {}, skipped: {}",
        stats.documents_added,
        stats.documents_updated,
        stats.documents_conflicted,
        stats.documents_skipped,
    );
    Ok(())
}
