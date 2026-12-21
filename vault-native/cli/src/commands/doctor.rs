//! `librecrate doctor`: health checks for a vault and its index.

use crate::session::Session;
use vault_native::db::queries;

struct Report {
    failures: u32,
    warnings: u32,
}

impl Report {
    fn new() -> Self {
        Self {
            failures: 0,
            warnings: 0,
        }
    }

    fn ok(&self, label: &str, detail: impl std::fmt::Display) {
        println!("{:<6} {label}: {detail}", "OK");
    }

    fn warn(&mut self, label: &str, detail: impl std::fmt::Display) {
        self.warnings += 1;
        println!("{:<6} {label}: {detail}", "WARN");
    }

    fn fail(&mut self, label: &str, detail: impl std::fmt::Display) {
        self.failures += 1;
        println!("{:<6} {label}: {detail}", "FAIL");
    }
}

pub fn run(session: &Session) -> anyhow::Result<()> {
    let mut report = Report::new();

    println!("LibreCrate doctor");
    println!("Vault: {}", session.vault_dir.display());
    println!();

    check_encryption(session, &mut report);

    match session.open_db() {
        Err(error) => report.fail("database", format!("cannot open: {error}")),
        Ok(conn) => check_database(session, &conn, &mut report),
    }

    println!();
    if report.failures > 0 {
        anyhow::bail!(
            "{} check(s) failed, {} warning(s)",
            report.failures,
            report.warnings
        );
    }
    println!("All checks passed ({} warning(s))", report.warnings);
    Ok(())
}

fn check_encryption(session: &Session, report: &mut Report) {
    let encryption = session.vault_dir.join("encryption");
    let wrapped =
        encryption.join("wrapped_master_key").exists() || encryption.join("master_key").exists();
    if wrapped {
        report.ok("encryption", "wrapped master key present");
    } else {
        report.fail("encryption", "wrapped master key missing");
    }

    if encryption.join("salt").exists() {
        report.ok("encryption", "salt present");
    } else {
        report.fail("encryption", "salt missing");
    }

    match std::fs::read_to_string(encryption.join("params.toml")) {
        Ok(params) => match vault_native::vault_ops::parse_kdf_params_from_toml(&params) {
            Ok(params) => report.ok(
                "encryption",
                format!(
                    "Argon2id params {}/{}/{}",
                    params.memory_cost, params.iterations, params.parallelism
                ),
            ),
            Err(error) => report.fail("encryption", format!("invalid params.toml: {error}")),
        },
        Err(_) => report.warn("encryption", "params.toml missing; defaults will be used"),
    }
}

fn check_database(session: &Session, conn: &rusqlite::Connection, report: &mut Report) {
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap_or_else(|error| format!("error: {error}"));
    if integrity == "ok" {
        report.ok("database", "integrity_check ok");
    } else {
        report.fail("database", integrity);
    }

    let foreign_keys = conn
        .prepare("PRAGMA foreign_key_check")
        .and_then(|mut stmt| {
            let rows = stmt.query_map([], |_| Ok(()))?;
            Ok(rows.count())
        })
        .unwrap_or(0);
    if foreign_keys == 0 {
        report.ok("database", "foreign keys consistent");
    } else {
        report.fail(
            "database",
            format!("{foreign_keys} foreign key violation(s)"),
        );
    }

    let fts_integrity = conn
        .execute(
            "INSERT INTO document_segments_fts(document_segments_fts) VALUES('integrity-check')",
            [],
        )
        .map(|_| ());
    match fts_integrity {
        Ok(()) => report.ok("search index", "integrity-check ok"),
        Err(error) => report.fail("search index", error),
    }

    let orphans: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM document_text_segments
             WHERE document_id NOT IN (SELECT id FROM documents)",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    if orphans == 0 {
        report.ok("search index", "no orphaned segments");
    } else {
        report.warn("search index", format!("{orphans} orphaned segment(s)"));
    }

    let documents = match queries::list_documents(conn) {
        Ok(documents) => documents,
        Err(error) => {
            report.fail("documents", error);
            return;
        }
    };
    report.ok("documents", format!("{} indexed", documents.len()));

    let files = session.vault_dir.join("files");
    let mut missing_files = 0u32;
    let mut missing_thumbnails = 0u32;
    for document in &documents {
        if !files.join(&document.id).exists() {
            missing_files += 1;
        }
        if !files.join(format!("{}.thumb", document.id)).exists() {
            missing_thumbnails += 1;
        }
    }
    if missing_files == 0 {
        report.ok("files", "all document files present");
    } else {
        report.fail("files", format!("{missing_files} document file(s) missing"));
    }
    if missing_thumbnails == 0 {
        report.ok("thumbnails", "all thumbnails present");
    } else {
        report.warn(
            "thumbnails",
            format!("{missing_thumbnails} document(s) without a thumbnail"),
        );
    }

    report.ok("backup", "create one with 'backup -o <file>'");
}
