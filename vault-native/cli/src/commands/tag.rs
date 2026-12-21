use clap::Subcommand;

use crate::commands::util;
use crate::error::CliError;
use crate::session::Session;
use vault_native::db::queries::{self, TagRow};

#[derive(Subcommand, Debug, Clone)]
pub enum TagCmd {
    /// List tags
    List,
    /// Create a tag
    Create { name: String },
    /// Delete a tag
    Delete { name: String },
    /// Attach tags to a document
    Add {
        document: String,
        #[arg(required = true)]
        tags: Vec<String>,
    },
    /// Detach tags from a document
    Remove {
        document: String,
        #[arg(required = true)]
        tags: Vec<String>,
    },
}

pub fn run(session: &Session, command: TagCmd) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    match command {
        TagCmd::List => list(session, &conn),
        TagCmd::Create { name } => create(session, &conn, &name),
        TagCmd::Delete { name } => delete(session, &conn, &name),
        TagCmd::Add { document, tags } => add(session, &conn, &document, &tags),
        TagCmd::Remove { document, tags } => remove(session, &conn, &document, &tags),
    }
}

/// REPL entry point: `tag <list|create|delete|add|remove> ...`.
pub fn run_repl(session: &Session, args: &[String]) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    match args.first().map(String::as_str) {
        Some("list") | None => list(session, &conn),
        Some("create") => create(session, &conn, required(args, 1, "tag create <name>")?),
        Some("delete") => delete(session, &conn, required(args, 1, "tag delete <name>")?),
        Some("add") => {
            if args.len() < 3 {
                return Err(CliError::usage("usage: tag add <document> <tags...>"));
            }
            add(session, &conn, &args[1], &args[2..])
        }
        Some("remove") => {
            if args.len() < 3 {
                return Err(CliError::usage("usage: tag remove <document> <tags...>"));
            }
            remove(session, &conn, &args[1], &args[2..])
        }
        Some(other) => Err(CliError::usage(format!("unknown tag command '{other}'"))),
    }
}

fn required<'a>(args: &'a [String], index: usize, usage: &str) -> anyhow::Result<&'a str> {
    args.get(index)
        .map(String::as_str)
        .ok_or_else(|| CliError::usage(format!("usage: {usage}")))
}

fn list(session: &Session, conn: &rusqlite::Connection) -> anyhow::Result<()> {
    let tags = queries::list_tags(conn)?;
    if session.output.json() {
        let items: Vec<serde_json::Value> = tags
            .iter()
            .map(|tag| {
                serde_json::json!({
                    "id": tag.id,
                    "name": tag.name,
                    "color": tag.color,
                })
            })
            .collect();
        session
            .output
            .print_json(&serde_json::json!({ "tags": items }));
    } else if tags.is_empty() {
        println!("No tags");
    } else {
        println!("Tags ({}):", tags.len());
        for tag in &tags {
            println!("  {:<30} {}", tag.name, tag.id);
        }
    }
    Ok(())
}

fn create(session: &Session, conn: &rusqlite::Connection, name: &str) -> anyhow::Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CliError::usage("tag name must not be empty"));
    }
    if queries::list_tags(conn)?
        .iter()
        .any(|tag| tag.name.eq_ignore_ascii_case(name))
    {
        anyhow::bail!("Tag '{}' already exists", name);
    }
    let tag = TagRow {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        color: 0,
    };
    queries::add_tag(conn, &tag)?;
    session.output.info(format!("Created tag '{}'", tag.name));
    Ok(())
}

fn delete(session: &Session, conn: &rusqlite::Connection, name: &str) -> anyhow::Result<()> {
    let tag = util::resolve_tag(conn, name)?;
    queries::delete_tag(conn, &tag.id)?;
    session.output.info(format!("Deleted tag '{}'", tag.name));
    Ok(())
}

fn add(
    session: &Session,
    conn: &rusqlite::Connection,
    document: &str,
    tags: &[String],
) -> anyhow::Result<()> {
    let doc = util::resolve_document(conn, document)?;
    let mut linked = 0usize;
    for name in tags {
        let tag = util::resolve_tag(conn, name)?;
        queries::link_document_tag(conn, &doc.id, &tag.id)?;
        linked += 1;
    }
    session
        .output
        .info(format!("Added {linked} tag(s) to '{}'", doc.title));
    Ok(())
}

fn remove(
    session: &Session,
    conn: &rusqlite::Connection,
    document: &str,
    tags: &[String],
) -> anyhow::Result<()> {
    let doc = util::resolve_document(conn, document)?;
    let mut removed = 0usize;
    for name in tags {
        let tag = util::resolve_tag(conn, name)?;
        if queries::unlink_document_tag(conn, &doc.id, &tag.id)? {
            removed += 1;
        }
    }
    session
        .output
        .info(format!("Removed {removed} tag(s) from '{}'", doc.title));
    Ok(())
}
