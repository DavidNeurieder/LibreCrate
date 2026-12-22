use clap::Args;
use std::path::PathBuf;

use crate::commands::util;
use crate::session::Session;

#[derive(Args)]
pub struct ImportArgs {
    /// Files or directories to import
    #[arg(required = true)]
    pub files: Vec<PathBuf>,
    /// Recurse into directories
    #[arg(short, long)]
    pub recursive: bool,
    /// Only import files with this extension (e.g. pdf)
    #[arg(long = "type")]
    pub file_type: Option<String>,
    /// Show what would be imported without writing anything
    #[arg(long)]
    pub dry_run: bool,
    /// Print per-file progress to stderr
    #[arg(long)]
    pub progress: bool,
}

pub fn run(session: &Session, args: ImportArgs) -> anyhow::Result<()> {
    let files = expand_inputs(&args)?;
    if files.is_empty() {
        println!("Nothing to import");
        return Ok(());
    }

    if args.dry_run {
        for path in &files {
            println!("Would import {}", path.display());
        }
        println!("Dry run: {} file(s)", files.len());
        return Ok(());
    }

    let conn = session.open_db()?;

    let mut imported = 0u32;
    let mut errors: Vec<String> = Vec::new();

    for (index, path) in files.iter().enumerate() {
        if args.progress {
            eprintln!("[{}/{}] {}", index + 1, files.len(), path.display());
        }
        match import_one(
            &conn,
            &session.vault_dir,
            session.master_key.as_slice(),
            path,
        ) {
            Ok(_) => imported += 1,
            Err(e) => errors.push(format!("{}: {}", path.display(), e)),
        }
    }

    if imported > 0 {
        println!("Imported {} document(s)", imported);
    }
    for err in &errors {
        eprintln!("Error: {}", err);
    }
    if !errors.is_empty() {
        anyhow::bail!("{} file(s) failed to import", errors.len());
    }
    Ok(())
}

/// Expand files/directories into a deduplicated import list.
fn expand_inputs(args: &ImportArgs) -> anyhow::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for path in &args.files {
        if path.is_dir() {
            if !args.recursive {
                anyhow::bail!("{} is a directory; pass --recursive", path.display());
            }
            for (absolute, _relative) in util::walk_files(path)? {
                files.push(absolute);
            }
        } else if path.is_file() {
            files.push(path.clone());
        } else {
            anyhow::bail!("{} does not exist", path.display());
        }
    }
    if let Some(extension) = &args.file_type {
        let extension = extension.trim_start_matches('.').to_lowercase();
        files.retain(|path| {
            path.extension()
                .map(|ext| ext.to_string_lossy().to_lowercase() == extension)
                .unwrap_or(false)
        });
    }
    files.sort();
    files.dedup();
    Ok(files)
}

fn import_one(
    conn: &rusqlite::Connection,
    vault_dir: &std::path::Path,
    mk: &[u8],
    path: &std::path::Path,
) -> anyhow::Result<()> {
    let data = std::fs::read(path)?;
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let title = file_name.to_string();
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string();
    let id = uuid::Uuid::new_v4().to_string();
    let text = String::from_utf8_lossy(&data);

    vault_native::db::storage::import_document(
        conn,
        vault_dir,
        &id,
        &title,
        &data,
        &mime,
        "",
        "",
        Some(&text),
        Some(mk),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(files: Vec<PathBuf>, recursive: bool) -> ImportArgs {
        ImportArgs {
            files,
            recursive,
            file_type: None,
            dry_run: false,
            progress: false,
        }
    }

    #[test]
    fn expands_directories_only_when_recursive() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("nested")).unwrap();
        std::fs::write(dir.path().join("a.pdf"), b"a").unwrap();
        std::fs::write(dir.path().join("nested/b.txt"), b"b").unwrap();

        let flat = expand_inputs(&args(vec![dir.path().to_path_buf()], false));
        assert!(flat.is_err());

        let recursive = expand_inputs(&args(vec![dir.path().to_path_buf()], true)).unwrap();
        assert_eq!(recursive.len(), 2);
    }

    #[test]
    fn filters_by_type() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.pdf"), b"a").unwrap();
        std::fs::write(dir.path().join("b.txt"), b"b").unwrap();

        let mut import = args(vec![dir.path().to_path_buf()], true);
        import.file_type = Some("pdf".into());
        let files = expand_inputs(&import).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].extension().unwrap(), "pdf");
    }
}
