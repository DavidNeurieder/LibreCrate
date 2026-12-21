pub const HELP_TEXT: &str = "\
Commands:
  list | ls                       List all documents
  import | add <paths...>         Import files or directories [-r] [--type ext] [--dry-run]
  open <name|id>                  Open a document with the system viewer
  delete | rm <name|id>           Delete a document
  search | find <query> [opts]    Full-text search (--type --tag --collection
                                 --favorite --since --sort --limit)
  rename <name|id> <new title>    Rename a document
  favorite <name|id>              Toggle a document's favorite flag
  info <name|id>                  Show document metadata, collection and tags
  preview <name|id>              Show metadata and extracted text
  export <name|id> <path>         Export a document's file
  collection <cmd>               list | create | delete | add | remove
  tag <cmd>                      list | create | delete | add | remove
  backup -o <file>               Export an encrypted backup
  restore <file> [-P pw]          Restore from a backup (merges into vault)
  init <dir> -p <pw> [--from dir] Create a new vault
  status                         Show vault information
  history                        Show command history
  clear                          Clear the screen
  lock                           Lock and re-unlock the session
  output <table|json>            Change output format
  help                           Show this help
  quit | exit                    Exit";
