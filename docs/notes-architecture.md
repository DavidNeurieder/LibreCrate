# Notes Architecture (current state)

Audit date: 2026-12-17 (branch `improve_notes`).

## Android (UI/editor/navigation)

- **Create/open**: `LibraryScreen.kt` FAB has "New note" -> `Routes.newNote()` (`NavGraph.kt`), which opens `viewer/{uuid}?isNewNote=true`. `ViewerScreen.kt` loads via `ViewerViewModel.loadDocument(id, isNewNote)`.
- **New note creation**: `ViewerViewModel.loadDocument` creates an empty markdown document through `VaultRepository.importDocument(...)` (`text/markdown`, "New Note", empty content) then opens a temp viewer file.
- **Editor**: `ui/viewer/NoteEditor.kt` (Compose). Loads from decrypted temp file (fallback `exportDocumentFile`), edits in-memory `TextFieldValue`, autosaves (1s debounce) and manual Save via `VaultRepository.updateDocumentContent(...)`, renders preview with CommonMark + WebView (JS disabled).
- **Viewer routing**: `ViewerScreen.kt` renders `NOTE` (`text/markdown`) with `NoteEditor`; other types use PDF/EPUB/image/CBZ/PKPASS viewers.
- **Library**: `LibraryViewModel.kt` exposes documents from `VaultRepository.documents`; search uses `searchLibraryHits()` for query >= 3 chars. Import uses `DocumentImporter`.

## Storage / vault (Rust core, UniFFI)

- **Source of truth**: encrypted file blob in vault files dir + `documents` DB row (`vault-native/core/src/db/schema.rs`, `storage.rs`).
- **Note format**: normal document row with `mime_type=text/markdown` (`.md` extension mapping). No separate notes table.
- **Save path**: `DbHandle.update_document_content` / `storage::update_document_content` rewrites blob (new IV/hash/size/modified_at/description) and rebuilds FTS segments. `import_document` is for new/imported docs (hash-dedupe).
- **Search/indexing**: `documents_meta_fts` (title/author/description) + `document_text_segments` / `document_segments_fts` (single stored text copy). Markdown/text is indexed as segments; `search_library_hits`/`searchDocumentHits` are used by Android.
- **Metadata available**: collections, tags, document_tags, favorites, conflict fields, reading position. No archive/pin/note-link/task tables yet.

## Gaps to address (plan)

- No note-specific schema (folders/links/tasks/archive/daily/templates/revisions).
- Editor still missing undo/redo UI guarantees, find/replace, preview toggle, recovery snapshots, richer keyboard actions.
- No note list organization UX (folders/tags/archive/bulk actions) beyond existing generic document model.
- No wiki links/backlinks/task parsing/indexes.
