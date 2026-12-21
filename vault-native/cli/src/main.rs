use clap::{CommandFactory, Parser, Subcommand};

mod commands;
mod config;
mod error;
mod output;
mod repl;
mod session;

use std::path::PathBuf;

use config::CliConfig;
use output::{Output, OutputFormat};
use session::Session;

#[derive(Parser)]
#[command(name = "librecrate", version, about = "LibreCrate CLI")]
struct Cli {
    /// Output format
    #[arg(long = "format", global = true, value_enum)]
    output_format: Option<OutputFormat>,
    /// Disable colored output
    #[arg(long, global = true)]
    no_color: bool,
    /// Suppress informational messages
    #[arg(long, global = true)]
    quiet: bool,
    /// Verbose diagnostics
    #[arg(long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Option<Commands>,
}

/// Password options shared by every command that unlocks a vault.
#[derive(clap::Args, Debug, Clone)]
struct PasswordArgs {
    /// Password (insecure: visible in process listings and shell history)
    #[arg(short, long)]
    password: Option<String>,
    /// Read the password from a file
    #[arg(long, value_name = "FILE", conflicts_with = "password")]
    password_file: Option<PathBuf>,
    /// Read the password from stdin
    #[arg(long, conflicts_with_all = ["password", "password_file"])]
    password_stdin: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new vault directory
    Init(InitOneShot),
    /// Import documents into a vault
    #[command(alias = "add")]
    Import(ImportOneShot),
    /// List documents in a vault
    #[command(alias = "ls")]
    List(ListOneShot),
    /// Open a document with the system viewer
    Open(OpenOneShot),
    /// Delete a document from a vault
    #[command(alias = "rm")]
    Delete(DeleteOneShot),
    /// Full-text search across documents
    #[command(alias = "find")]
    Search(SearchOneShot),
    /// Export an encrypted backup of a vault
    Backup(BackupOneShot),
    /// Restore from a backup (merges into existing vault)
    Restore(RestoreOneShot),
    /// Manage collections
    Collection(CollectionOneShot),
    /// Manage tags
    Tag(TagOneShot),
    /// Rename a document
    Rename(RenameOneShot),
    /// Toggle a document's favorite flag
    Favorite(FavoriteOneShot),
    /// Show document metadata, collection and tags
    Info(InfoOneShot),
    /// Export a document's file
    Export(ExportOneShot),
    /// Show a document's metadata and extracted text
    Preview(PreviewOneShot),
    /// Check a vault's health
    Doctor(DoctorOneShot),
    /// Generate shell completions
    Completions {
        /// Shell to generate completions for
        shell: clap_complete::Shell,
    },
    /// Read or write CLI preferences
    Config {
        #[command(subcommand)]
        command: ConfigCmd,
    },
    /// Start interactive REPL
    Repl(ReplArgs),
}

#[derive(Subcommand)]
enum ConfigCmd {
    /// List all settings
    List,
    /// Print one setting
    Get { key: String },
    /// Change a setting (vault_dir, format, auto_lock_minutes)
    Set { key: String, value: String },
    /// Print the config file path
    Path,
}

#[derive(clap::Args)]
struct ReplArgs {
    /// Vault directory (defaults to current directory)
    dir: Option<PathBuf>,
    #[command(flatten)]
    password: PasswordArgs,
}

#[derive(clap::Args)]
struct InitOneShot {
    /// Directory to create the vault in
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    /// Optional source directory to bulk-import documents from
    #[arg(short, long)]
    from: Option<PathBuf>,
}

#[derive(clap::Args)]
struct ImportOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    #[command(flatten)]
    import: commands::import::ImportArgs,
}

#[derive(clap::Args)]
struct ListOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    #[command(flatten)]
    list: commands::list::ListArgs,
}

#[derive(clap::Args)]
struct OpenOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    name: String,
}

#[derive(clap::Args)]
struct DeleteOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    #[command(flatten)]
    delete: commands::delete::DeleteArgs,
}

#[derive(clap::Args)]
struct SearchOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    #[command(flatten)]
    search: commands::search::SearchArgs,
}

#[derive(clap::Args)]
struct BackupOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    #[arg(short, long)]
    output: PathBuf,
}

#[derive(clap::Args)]
struct RestoreOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    backup: PathBuf,
    #[arg(short = 'P', long)]
    backup_password: Option<String>,
}

#[derive(clap::Args)]
struct CollectionOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    #[command(subcommand)]
    command: commands::collection::CollectionCmd,
}

#[derive(clap::Args)]
struct TagOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    #[command(subcommand)]
    command: commands::tag::TagCmd,
}

#[derive(clap::Args)]
struct RenameOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    name: String,
    new_title: String,
}

#[derive(clap::Args)]
struct FavoriteOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    name: String,
}

#[derive(clap::Args)]
struct InfoOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    name: String,
}

#[derive(clap::Args)]
struct ExportOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    name: String,
    output: PathBuf,
}

#[derive(clap::Args)]
struct PreviewOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
    name: String,
}

#[derive(clap::Args)]
struct DoctorOneShot {
    dir: PathBuf,
    #[command(flatten)]
    password: PasswordArgs,
}

fn resolve_password(args: PasswordArgs) -> anyhow::Result<String> {
    if let Some(password) = args.password {
        eprintln!(
            "Warning: --password is visible in process listings and shell history; \
             prefer --password-file or the interactive prompt."
        );
        return Ok(password);
    }
    if let Some(file) = args.password_file {
        return Ok(std::fs::read_to_string(file)?
            .trim_end_matches(['\n', '\r'])
            .to_string());
    }
    if args.password_stdin {
        use std::io::Read;
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf)?;
        return Ok(buf.trim_end_matches(['\n', '\r']).to_string());
    }
    session::prompt_password()
}

fn open_session(dir: PathBuf, password: PasswordArgs, output: Output) -> anyhow::Result<Session> {
    let password = resolve_password(password)?;
    Session::open(dir, &password, output)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error:#}");
        std::process::exit(error::exit_code(&error));
    }
}

fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let cli_config = CliConfig::load();
    let output = Output::new(
        cli.output_format
            .or_else(|| cli_config.output_format())
            .unwrap_or(OutputFormat::Table),
        cli.no_color,
        cli.quiet,
    );
    let Some(command) = cli.command else {
        Cli::command().print_help()?;
        println!();
        return Ok(());
    };

    match command {
        Commands::Init(args) => {
            let password = resolve_password(args.password)?;
            commands::init::run(commands::init::InitArgs {
                dir: args.dir,
                password,
                from: args.from,
            })
        }
        Commands::Import(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::import::run(&session, args.import)
        }
        Commands::List(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::list::run(&session, args.list)
        }
        Commands::Open(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::open::run(&session, commands::open::OpenArgs { name: args.name })
        }
        Commands::Delete(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::delete::run(&session, args.delete)
        }
        Commands::Search(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::search::run(&session, args.search)
        }
        Commands::Backup(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::backup::run(
                &session,
                commands::backup::BackupArgs {
                    output: args.output,
                },
            )
        }
        Commands::Restore(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::restore::run(
                &session,
                commands::restore::RestoreArgs {
                    backup: args.backup,
                    backup_password: args.backup_password,
                },
            )
        }
        Commands::Collection(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::collection::run(&session, args.command)
        }
        Commands::Tag(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::tag::run(&session, args.command)
        }
        Commands::Rename(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::document::rename(
                &session,
                commands::document::RenameArgs {
                    name: args.name,
                    new_title: args.new_title,
                },
            )
        }
        Commands::Favorite(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::document::favorite(
                &session,
                commands::document::FavoriteArgs { name: args.name },
            )
        }
        Commands::Info(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::document::info(&session, commands::document::InfoArgs { name: args.name })
        }
        Commands::Export(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::document::export(
                &session,
                commands::document::ExportArgs {
                    name: args.name,
                    output: args.output,
                },
            )
        }
        Commands::Preview(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::document::preview(
                &session,
                commands::document::PreviewArgs { name: args.name },
            )
        }
        Commands::Doctor(args) => {
            let session = open_session(args.dir, args.password, output)?;
            commands::doctor::run(&session)
        }
        Commands::Completions { shell } => {
            let mut command = Cli::command();
            clap_complete::generate(shell, &mut command, "librecrate", &mut std::io::stdout());
            Ok(())
        }
        Commands::Config { command } => match command {
            ConfigCmd::List => {
                for (key, value) in cli_config.entries() {
                    println!("{key} = {value}");
                }
                Ok(())
            }
            ConfigCmd::Get { key } => {
                match cli_config.get(&key) {
                    Some(value) => println!("{value}"),
                    None => println!("(unset)"),
                }
                Ok(())
            }
            ConfigCmd::Set { key, value } => {
                let mut config = CliConfig::load();
                config.set(&key, &value)
            }
            ConfigCmd::Path => {
                println!("{}", CliConfig::path().display());
                Ok(())
            }
        },
        Commands::Repl(args) => {
            let dir = args
                .dir
                .or_else(|| cli_config.vault_dir())
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let password = resolve_password(args.password)?;
            repl::run(dir, &password, output, cli_config.auto_lock_minutes())
        }
    }
}
