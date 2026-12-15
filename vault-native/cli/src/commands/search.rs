use clap::Args;

use crate::session::Session;

#[derive(Args)]
pub struct SearchArgs {
    /// Search query
    pub query: String,
}

pub fn run(session: &Session, args: SearchArgs) -> anyhow::Result<()> {
    let conn = session.open_db()?;
    let hits = vault_native::db::fts::search_library_hits(&conn, &args.query, 100)?;

    if hits.is_empty() {
        println!("No results found");
    } else {
        println!("Results ({}):", hits.len());
        for h in &hits {
            println!(
                "  {:<12} {:<28} {:<10} {}",
                h.document_id,
                h.title,
                h.location_label,
                h.snippet.replace('\n', " ")
            );
        }
    }
    Ok(())
}
