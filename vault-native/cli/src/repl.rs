use anyhow::Result;
use rustyline::completion::{Completer, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{Config, Context, Editor, Helper};

use std::borrow::Cow;
use std::path::PathBuf;

use crate::commands;
use crate::output::{Output, OutputFormat};
use crate::session::Session;

const COMMANDS: &[&str] = &[
    "help",
    "list",
    "import",
    "open",
    "delete",
    "search",
    "backup",
    "restore",
    "init",
    "collection",
    "tag",
    "rename",
    "favorite",
    "info",
    "export",
    "preview",
    "status",
    "history",
    "clear",
    "lock",
    "output",
    "quit",
    "exit",
];

struct ReplHelper;

impl Helper for ReplHelper {}

impl Completer for ReplHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let start = line[..pos]
            .rfind(char::is_whitespace)
            .map(|index| index + 1)
            .unwrap_or(0);
        let word = &line[start..pos];
        let candidates: Vec<&str> = if start == 0 {
            COMMANDS.to_vec()
        } else {
            match line.split_whitespace().next().unwrap_or("") {
                "collection" | "tag" => vec!["list", "create", "delete", "add", "remove"],
                "output" => vec!["table", "json"],
                _ => Vec::new(),
            }
        };
        Ok((
            start,
            candidates
                .into_iter()
                .filter(|candidate| candidate.starts_with(word))
                .map(|candidate| Pair {
                    display: candidate.to_string(),
                    replacement: candidate.to_string(),
                })
                .collect(),
        ))
    }
}

impl Highlighter for ReplHelper {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        let first = line.split_whitespace().next().unwrap_or("");
        if COMMANDS.contains(&first) {
            Cow::Owned(format!("\x1b[36m{first}\x1b[0m{}", &line[first.len()..]))
        } else {
            Cow::Borrowed(line)
        }
    }
}

impl Hinter for ReplHelper {
    type Hint = String;
}

impl Validator for ReplHelper {}

fn history_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("librecrate")
        .join("history")
}

/// Password flags must never be persisted in the REPL history.
fn is_sensitive(line: &str) -> bool {
    shlex::split(line)
        .map(|args| {
            args.iter().any(|arg| {
                let arg = arg.as_str();
                // These flags carry a path or a stream, never the secret itself.
                if arg == "--password-file"
                    || arg.starts_with("--password-file=")
                    || arg == "--password-stdin"
                {
                    return false;
                }
                arg == "-p"
                    || arg == "-P"
                    || arg.starts_with("-p")
                    || arg.starts_with("-P")
                    || arg.starts_with("--password")
                    || arg.starts_with("--backup-password")
            })
        })
        .unwrap_or(false)
}

pub fn run(
    vault_dir: PathBuf,
    password: &str,
    output: Output,
    auto_lock_minutes: u64,
) -> Result<()> {
    let mut session = Session::open(vault_dir, password, output)?;

    println!(
        "\nLibreCrate v{} - interactive mode",
        env!("CARGO_PKG_VERSION")
    );
    println!("Vault: {}", session.vault_dir.display());
    println!("Type 'help' for commands, 'quit' to exit.\n");

    let mut rl: Editor<ReplHelper, DefaultHistory> = Editor::with_config(Config::default())?;
    rl.set_helper(Some(ReplHelper));

    let history = history_path();
    if let Some(parent) = history.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = rl.load_history(&history);

    let vault_label = session
        .vault_dir
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| session.vault_dir.display().to_string());
    let prompt = format!("librecrate {vault_label} ❯ ");
    let mut last_activity = std::time::Instant::now();

    loop {
        if auto_lock_minutes > 0
            && last_activity.elapsed() >= std::time::Duration::from_secs(auto_lock_minutes * 60)
        {
            println!("Session locked after inactivity.");
            session = unlock(&session)?;
            last_activity = std::time::Instant::now();
        }

        match rl.readline(&prompt) {
            Ok(line) => {
                let line = line.trim().to_string();
                if line.is_empty() {
                    continue;
                }

                match line.as_str() {
                    "quit" | "exit" | ":q" => break,
                    "history" => {
                        for entry in rl.history().iter() {
                            println!("{entry}");
                        }
                        continue;
                    }
                    "clear" => {
                        use std::io::Write;
                        print!("\x1b[2J\x1b[H");
                        let _ = std::io::stdout().flush();
                        continue;
                    }
                    "lock" => {
                        println!("Session locked.");
                        session = unlock(&session)?;
                        last_activity = std::time::Instant::now();
                        continue;
                    }
                    _ => {}
                }

                if !is_sensitive(&line) {
                    let _ = rl.add_history_entry(&line);
                }

                last_activity = std::time::Instant::now();
                match dispatch(&mut session, &line) {
                    Ok(()) => {}
                    Err(error) => eprintln!("Error: {error:#}"),
                }
            }
            Err(ReadlineError::Interrupted) => {}
            Err(ReadlineError::Eof) => break,
            Err(error) => {
                eprintln!("Readline error: {error}");
                break;
            }
        }
    }

    let _ = rl.save_history(&history);
    Ok(())
}

/// Re-derive the session key after a lock.
fn unlock(session: &Session) -> Result<Session> {
    let password = crate::session::prompt_password()?;
    Session::open(session.vault_dir.clone(), &password, session.output)
}

fn dispatch(session: &mut Session, line: &str) -> Result<()> {
    let args = shlex::split(line).ok_or_else(|| anyhow::anyhow!("failed to parse input"))?;
    if args.is_empty() {
        return Ok(());
    }

    match args[0].as_str() {
        "help" => {
            println!("{}", commands::help::HELP_TEXT);
        }
        "list" | "ls" => {
            let mut list = commands::list::ListArgs::default();
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--type" => {
                        index += 1;
                        list.file_type = args.get(index).cloned();
                    }
                    "--favorite" => list.favorite = true,
                    "--untagged" => list.untagged = true,
                    "--since" => {
                        index += 1;
                        list.since = args.get(index).cloned();
                    }
                    "--collection" => {
                        index += 1;
                        list.collection = args.get(index).cloned();
                    }
                    "--tag" => {
                        index += 1;
                        list.tag = args.get(index).cloned();
                    }
                    "--limit" => {
                        index += 1;
                        list.limit = args.get(index).and_then(|value| value.parse().ok());
                    }
                    other => eprintln!("Unknown list option: {other}"),
                }
                index += 1;
            }
            commands::list::run(session, list)?;
        }
        "import" | "add" => {
            let mut files = Vec::new();
            let mut recursive = false;
            let mut dry_run = false;
            let mut file_type = None;
            let mut progress = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "-r" | "--recursive" => recursive = true,
                    "--dry-run" => dry_run = true,
                    "--progress" => progress = true,
                    "--type" => {
                        index += 1;
                        file_type = args.get(index).cloned();
                    }
                    other => files.push(PathBuf::from(other)),
                }
                index += 1;
            }
            if files.is_empty() {
                anyhow::bail!("usage: import <files-or-dirs...> [-r] [--type ext] [--dry-run]");
            }
            commands::import::run(
                session,
                commands::import::ImportArgs {
                    files,
                    recursive,
                    file_type,
                    dry_run,
                    progress,
                },
            )?;
        }
        "open" => {
            let name = args
                .get(1)
                .ok_or_else(|| anyhow::anyhow!("usage: open <name|id>"))?;
            commands::open::run(session, commands::open::OpenArgs { name: name.clone() })?;
        }
        "delete" | "rm" => {
            let mut delete = commands::delete::DeleteArgs {
                names: Vec::new(),
                older_than: None,
                file_type: None,
                dry_run: false,
                yes: false,
            };
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--older-than" => {
                        index += 1;
                        delete.older_than = args.get(index).cloned();
                    }
                    "--type" => {
                        index += 1;
                        delete.file_type = args.get(index).cloned();
                    }
                    "--dry-run" => delete.dry_run = true,
                    "--yes" | "-y" => delete.yes = true,
                    other => delete.names.push(other.to_string()),
                }
                index += 1;
            }
            commands::delete::run(session, delete)?;
        }
        "search" | "find" => {
            let mut search = commands::search::SearchArgs {
                query: String::new(),
                file_type: None,
                tag: None,
                collection: None,
                favorite: false,
                since: None,
                sort: commands::search::SearchSort::Relevance,
                limit: 20,
            };
            let mut query_parts = Vec::new();
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--type" => {
                        index += 1;
                        search.file_type = args.get(index).cloned();
                    }
                    "--tag" => {
                        index += 1;
                        search.tag = args.get(index).cloned();
                    }
                    "--collection" => {
                        index += 1;
                        search.collection = args.get(index).cloned();
                    }
                    "--favorite" => search.favorite = true,
                    "--since" => {
                        index += 1;
                        search.since = args.get(index).cloned();
                    }
                    "--sort" => {
                        index += 1;
                        search.sort = match args.get(index).map(String::as_str) {
                            Some("title") => commands::search::SearchSort::Title,
                            Some("imported") => commands::search::SearchSort::Imported,
                            Some("opened") => commands::search::SearchSort::Opened,
                            _ => commands::search::SearchSort::Relevance,
                        };
                    }
                    "--limit" => {
                        index += 1;
                        search.limit = args
                            .get(index)
                            .and_then(|value| value.parse().ok())
                            .unwrap_or(20);
                    }
                    other => query_parts.push(other.to_string()),
                }
                index += 1;
            }
            search.query = query_parts.join(" ");
            if search.query.is_empty() {
                anyhow::bail!("usage: search <query> [--type --tag --collection --favorite --since --sort --limit]");
            }
            commands::search::run(session, search)?;
        }
        "backup" => {
            let output = parse_flag_opt(&args, "-o")
                .or_else(|| parse_flag_opt(&args, "--output"))
                .ok_or_else(|| anyhow::anyhow!("usage: backup -o <file>"))?;
            commands::backup::run(
                session,
                commands::backup::BackupArgs {
                    output: PathBuf::from(output),
                },
            )?;
        }
        "restore" => {
            let backup = args
                .get(1)
                .ok_or_else(|| anyhow::anyhow!("usage: restore <backup-file> [-P <password>]"))?;
            let backup_password =
                parse_flag_opt(&args, "-P").or_else(|| parse_flag_opt(&args, "--backup-password"));
            commands::restore::run(
                session,
                commands::restore::RestoreArgs {
                    backup: PathBuf::from(backup),
                    backup_password,
                },
            )?;
        }
        "init" => {
            if args.len() < 3 {
                anyhow::bail!("usage: init <dir> -p <password> [--from <source>]");
            }
            let dir = PathBuf::from(&args[1]);
            let password = parse_flag(&args, "-p")?;
            let from = parse_flag_opt(&args, "--from").map(PathBuf::from);
            commands::init::run(commands::init::InitArgs {
                dir,
                password,
                from,
            })?;
            println!("Switch to the new vault by restarting LibreCrate.");
        }
        "collection" => commands::collection::run_repl(session, &args[1..])?,
        "tag" => commands::tag::run_repl(session, &args[1..])?,
        "rename" => {
            if args.len() < 3 {
                anyhow::bail!("usage: rename <name|id> <new title>");
            }
            commands::document::rename(
                session,
                commands::document::RenameArgs {
                    name: args[1].clone(),
                    new_title: args[2..].join(" "),
                },
            )?;
        }
        "favorite" => {
            let name = args
                .get(1)
                .ok_or_else(|| anyhow::anyhow!("usage: favorite <name|id>"))?;
            commands::document::favorite(
                session,
                commands::document::FavoriteArgs { name: name.clone() },
            )?;
        }
        "info" => {
            let name = args
                .get(1)
                .ok_or_else(|| anyhow::anyhow!("usage: info <name|id>"))?;
            commands::document::info(session, commands::document::InfoArgs { name: name.clone() })?;
        }
        "export" => {
            if args.len() < 3 {
                anyhow::bail!("usage: export <name|id> <output-path>");
            }
            commands::document::export(
                session,
                commands::document::ExportArgs {
                    name: args[1].clone(),
                    output: PathBuf::from(&args[2]),
                },
            )?;
        }
        "preview" => {
            let name = args
                .get(1)
                .ok_or_else(|| anyhow::anyhow!("usage: preview <name|id>"))?;
            commands::document::preview(
                session,
                commands::document::PreviewArgs { name: name.clone() },
            )?;
        }
        "status" => status(session)?,
        "output" => match args.get(1).map(String::as_str) {
            Some("json") => session.output.format = OutputFormat::Json,
            Some("table") => session.output.format = OutputFormat::Table,
            _ => println!("usage: output <table|json>"),
        },
        other => {
            eprintln!("Unknown command: '{other}'. Type 'help' for available commands.");
        }
    }

    Ok(())
}

fn status(session: &Session) -> Result<()> {
    let conn = session.open_db()?;
    let documents = vault_native::db::queries::list_documents(&conn)?;
    let collections = vault_native::db::queries::list_collections(&conn)?;
    let tags = vault_native::db::queries::list_tags(&conn)?;
    let favorites = documents.iter().filter(|doc| doc.is_favorite).count();
    let storage: i64 = documents.iter().map(|doc| doc.file_size).sum();

    if session.output.json() {
        session.output.print_json(&serde_json::json!({
            "vault": session.vault_dir.to_string_lossy(),
            "status": "unlocked",
            "documents": documents.len(),
            "collections": collections.len(),
            "tags": tags.len(),
            "favorites": favorites,
            "storage": storage,
            "encryption": "AES-256-GCM",
        }));
    } else {
        println!("{:<13} {}", "Vault:", session.vault_dir.display());
        println!("{:<13} Unlocked", "Status:");
        println!("{:<13} {}", "Documents:", documents.len());
        println!("{:<13} {}", "Collections:", collections.len());
        println!("{:<13} {}", "Tags:", tags.len());
        println!("{:<13} {}", "Favorites:", favorites);
        println!("{:<13} {}", "Storage:", human_size(storage as u64));
        println!("{:<13} AES-256-GCM", "Encryption:");
    }
    Ok(())
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn parse_flag(args: &[String], flag: &str) -> Result<String> {
    parse_flag_opt(args, flag).ok_or_else(|| anyhow::anyhow!("missing required flag '{flag}'"))
}

fn parse_flag_opt(args: &[String], flag: &str) -> Option<String> {
    let pos = args.iter().position(|arg| arg == flag)?;
    args.get(pos + 1).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_flags_are_sensitive() {
        assert!(is_sensitive("init /tmp/v -p secret"));
        assert!(is_sensitive("restore b.bak -P secret"));
        assert!(is_sensitive("list /tmp/v --password secret"));
        assert!(is_sensitive("init /tmp/v --password=secret"));
        assert!(is_sensitive("init /tmp/v -psecret"));
        assert!(is_sensitive("restore b.bak -P=secret"));
        assert!(!is_sensitive("list /tmp/v"));
        assert!(!is_sensitive("list /tmp/v --password-file /tmp/pw"));
        assert!(!is_sensitive("list /tmp/v --password-stdin"));
        assert!(!is_sensitive("search password management"));
    }
}
