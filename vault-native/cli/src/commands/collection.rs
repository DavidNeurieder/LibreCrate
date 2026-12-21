use clap::Subcommand;

use crate::commands::util;
use crate::error::CliError;
use crate::session::Session;
use vault_native::db::queries::{self, CollectionRow};

#[derive(Subcommand, Debug, Clone)]
pub enum CollectionCmd {
    /// List collections
    List,
    /// Create a collection
    Create { name: String },
    /// Delete a collection
    Delete { name: String },
    /// Add documents to a collection
    Add {
        collection: String,
        #[arg(required = true)]
        documents: Vec<String>,
    },
    /// Remove documents from their collection
    Remove {
        #[arg(required = true)]
        documents: Vec<String>,
    },
}

pub fn run(session: &Session, command: CollectionCmd) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    match command {
        CollectionCmd::List => list(session, &conn),
        CollectionCmd::Create { name } => create(session, &conn, &name),
        CollectionCmd::Delete { name } => delete(session, &conn, &name),
        CollectionCmd::Add {
            collection,
            documents,
        } => add(session, &conn, &collection, &documents),
        CollectionCmd::Remove { documents } => remove(session, &conn, &documents),
    }
}

/// REPL entry point: `collection <list|create|delete|add|remove> ...`.
pub fn run_repl(session: &Session, args: &[String]) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    match args.first().map(String::as_str) {
        Some("list") | None => list(session, &conn),
        Some("create") => create(
            session,
            &conn,
            required(args, 1, "collection create <name>")?,
        ),
        Some("delete") => delete(
            session,
            &conn,
            required(args, 1, "collection delete <name>")?,
        ),
        Some("add") => {
            let collection = required(args, 1, "collection add <collection> <documents...>")?;
            if args.len() < 3 {
                return Err(CliError::usage(
                    "usage: collection add <collection> <documents...>",
                ));
            }
            add(session, &conn, collection, &args[2..])
        }
        Some("remove") => {
            if args.len() < 2 {
                return Err(CliError::usage("usage: collection remove <documents...>"));
            }
            remove(session, &conn, &args[1..])
        }
        Some(other) => Err(CliError::usage(format!(
            "unknown collection command '{other}'"
        ))),
    }
}

fn required<'a>(args: &'a [String], index: usize, usage: &str) -> anyhow::Result<&'a str> {
    args.get(index)
        .map(String::as_str)
        .ok_or_else(|| CliError::usage(format!("usage: {usage}")))
}

fn list(session: &Session, conn: &rusqlite::Connection) -> anyhow::Result<()> {
    let collections = queries::list_collections(conn)?;
    if session.output.json() {
        let items: Vec<serde_json::Value> = collections
            .iter()
            .map(|collection| {
                serde_json::json!({
                    "id": collection.id,
                    "name": collection.name,
                    "icon": collection.icon,
                    "sort_order": collection.sort_order,
                    "parent_id": collection.parent_id,
                })
            })
            .collect();
        session
            .output
            .print_json(&serde_json::json!({ "collections": items }));
    } else if collections.is_empty() {
        println!("No collections");
    } else {
        println!("Collections ({}):", collections.len());
        for collection in &collections {
            println!("  {:<30} {}", collection.name, collection.id);
        }
    }
    Ok(())
}

fn create(session: &Session, conn: &rusqlite::Connection, name: &str) -> anyhow::Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CliError::usage("collection name must not be empty"));
    }
    if queries::list_collections(conn)?
        .iter()
        .any(|collection| collection.name.eq_ignore_ascii_case(name))
    {
        anyhow::bail!("Collection '{}' already exists", name);
    }
    let collection = CollectionRow {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        icon: String::new(),
        sort_order: 0,
        parent_id: None,
    };
    queries::add_collection(conn, &collection)?;
    session
        .output
        .info(format!("Created collection '{}'", collection.name));
    Ok(())
}

fn delete(session: &Session, conn: &rusqlite::Connection, name: &str) -> anyhow::Result<()> {
    let collection = util::resolve_collection(conn, name)?;
    queries::delete_collection(conn, &collection.id)?;
    session
        .output
        .info(format!("Deleted collection '{}'", collection.name));
    Ok(())
}

fn add(
    session: &Session,
    conn: &rusqlite::Connection,
    collection: &str,
    documents: &[String],
) -> anyhow::Result<()> {
    let collection = util::resolve_collection(conn, collection)?;
    let mut moved = 0usize;
    for name in documents {
        let doc = util::resolve_document(conn, name)?;
        queries::update_document_full(
            conn,
            &doc.id,
            &doc.title,
            &doc.author,
            &doc.description,
            Some(&collection.id),
            doc.is_favorite,
            doc.is_conflict,
            doc.conflict_with.as_deref(),
            doc.current_page,
            doc.reading_position.as_deref(),
        )?;
        moved += 1;
    }
    session.output.info(format!(
        "Added {moved} document(s) to '{}'",
        collection.name
    ));
    Ok(())
}

fn remove(
    session: &Session,
    conn: &rusqlite::Connection,
    documents: &[String],
) -> anyhow::Result<()> {
    let mut removed = 0usize;
    for name in documents {
        let doc = util::resolve_document(conn, name)?;
        queries::update_document_full(
            conn,
            &doc.id,
            &doc.title,
            &doc.author,
            &doc.description,
            None,
            doc.is_favorite,
            doc.is_conflict,
            doc.conflict_with.as_deref(),
            doc.current_page,
            doc.reading_position.as_deref(),
        )?;
        removed += 1;
    }
    session
        .output
        .info(format!("Removed {removed} document(s) from collections"));
    Ok(())
}
