use std::path::PathBuf;

use zeroize::Zeroizing;

use crate::commands::util;
use crate::error::CliError;
use crate::output::Output;

/// Holds vault state for the lifetime of a session.
/// The master key is derived once at construction and reused for all commands.
pub struct Session {
    pub vault_dir: PathBuf,
    /// Kept for backup/restore, which need the original password. Zeroized on drop.
    pub password: Zeroizing<String>,
    pub master_key: Zeroizing<Vec<u8>>,
    pub output: Output,
}

impl Session {
    /// Open an existing vault. Derives the master key once and validates the vault.
    pub fn open(vault_dir: PathBuf, password: &str, output: Output) -> anyhow::Result<Self> {
        if !vault_dir.join("databases").join("librecrate.db").exists() {
            return Err(CliError::vault_not_found(format!(
                "no vault found at {}",
                vault_dir.display()
            )));
        }
        let master_key = util::resolve_master_key(&vault_dir, password)
            .map_err(|e| CliError::auth(format!("Could not unlock vault: {e}")))?;
        Ok(Self {
            vault_dir,
            password: Zeroizing::new(password.to_string()),
            master_key: Zeroizing::new(master_key),
            output,
        })
    }

    /// Open the encrypted database using the cached master key.
    pub fn open_db(&self) -> anyhow::Result<rusqlite::Connection> {
        let db_path = self.db_path();
        let conn = vault_native::db::schema::open_encrypted(
            db_path
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("invalid vault path"))?,
            self.master_key.as_slice(),
        )?;
        Ok(conn)
    }

    /// Path to the encrypted database file.
    pub fn db_path(&self) -> PathBuf {
        self.vault_dir.join("databases").join("librecrate.db")
    }
}

/// Prompt for a password, masking input on a terminal.
pub fn prompt_password() -> anyhow::Result<String> {
    use std::io::{self, IsTerminal, Write};
    eprint!("Password: ");
    io::stderr().flush()?;
    if io::stdin().is_terminal() {
        Ok(rpassword::prompt_password("")?)
    } else {
        let mut buf = String::new();
        io::stdin().read_line(&mut buf)?;
        Ok(buf.trim_end().to_string())
    }
}
