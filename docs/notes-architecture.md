# Notes Architecture (current state)

Audit date: 2026-12-18 (branch `improve_notes`).

## Android (UI/editor/navigation)

- **Create/open**: `LibraryScreen.kt` FAB has "New note" -> `Routes.newNote()` (`NavGraph.kt`), which opens `viewer/{uuid}?isNewNote=true`. `ViewerScreen.kt` loads via `ViewerViewModel.loadDocument(id, isNewNote)`.
- **New note creation**: `ViewerViewModel.loadDocument` creates an empty markdown document through `VaultRepository.importDocument(...)` (`text/markdown`, "New Note", empty content) then opens a temp viewer file.
- **Draft recovery**: unsaved edits are stored in the encrypted vault DB (`note_drafts` table, schema v8, via `DbHandle.save_note_draft`/`get_note_draft`/`delete_note_draft`). The editor prompts Restore/Discard when the draft differs from the saved content. A legacy app-private draft file is still read as a fallback.
- **Editor**: `ui/viewer/NoteEditor.kt` (Compose). Loads from decrypted temp file (fallback `exportDocumentFile`), edits in-memory `TextFieldValue`, autosaves (1s debounce) and manual Save via `VaultRepository.updateDocumentContent(...)`, renders preview with CommonMark + WebView (JS disabled).
- **Editor modes**: Edit / Split / Preview; toolbar with bold/italic/heading/bullet, Undo/Redo (per-edit text history), Find (replace all in the editor text), Share (ACTION_SEND), and a Links mode.
- **Keyboard/back UX**: the editor column applies `imePadding()` so the Compose editor stays above the keyboard; the system back gesture is intercepted while the editor is dirty, showing a confirm dialog (Save and leave / Discard / Cancel).
- **Editor links/tasks panel**: the Links mode loads outgoing wiki links, backlinks and checkbox tasks for the current note. Rows are clickable: resolved links and backlinks open the target note; unresolved links create the missing note (named after the target); task rows toggle the checkbox in the note via `VaultRepository.toggleNoteTask(id, lineNo)`, which rewrites the note file and rebuilds the derived indexes.
- **Undo/redo history**: every new editor text version is recorded; Undo steps back, Redo steps forward. Undo/redo suppress history recording for the programmatically restored text.
- **Find/replace**: the Find mode dialog replaces all occurrences of the find text in the current editor text.
- **Viewer routing**: `ViewerScreen.kt` renders `NOTE` (`text/markdown`) with `NoteEditor`; other types use PDF/EPUB/image/CBZ/PKPASS viewers.
- **Viewer -> note navigation**: `ViewerScreen` takes `onOpenNote`; the NavGraph viewer route wires it to navigate to another note's editor. `NoteEditor` receives it so link rows can jump to target notes.
- **Library**: `LibraryViewModel.kt` exposes documents from `VaultRepository.documents`; search uses `searchLibraryHits()` for query >= 3 chars. Import uses `DocumentImporter`.
- **Tags**: `TagScreen` manages tags; the library shows tag chips and selecting a tag shows the documents that carry it (`LibraryViewModel.setTagFilter` / `tagFiltered`).
- **Archive**: `setDocumentArchived`; the library has an "Archived" filter chip and `showArchivedOnly`.
- **Bulk selection**: a Select mode toggles per-card selection; a bottom bar archives/deletes the selected documents.
- **Tasks screen**: `ui/tasks` with Open/Done/All filters and per-task toggles (`TasksViewModel.toggleTask` -> `VaultRepository.toggleNoteTask`), which flips the checkbox in the source note.
- **Daily screen**: `ui/daily` with today/prev/next navigation, a yyyy-mm-dd jump field, auto-creation of the daily note for the selected date, and the open tasks of that note.
- **Quick capture**: FAB "Quick note" opens `ui/quickcapture` (minimal text, Save creates a markdown note and opens it). Android share intake still creates a note from shared text.

## Storage / vault (Rust core, UniFFI)

- **Source of truth**: encrypted file blob in vault files dir + `documents` DB row (`vault-native/core/src/db/schema.rs`, `storage.rs`).
- **Note format**: normal document row with `mime_type=text/markdown` (`.md` extension mapping). No separate notes table.
- **Save path**: `DbHandle.update_document_content` / `storage::update_document_content` rewrites blob (new IV/hash/size/modified_at/description) and rebuilds FTS segments. `import_document` is for new/imported docs (hash-dedupe).
- **Search/indexing**: `documents_meta_fts` (title/author/description) + `document_text_segments` / `document_segments_fts` (single stored text copy). Markdown/text is indexed as segments; `search_library_hits`/`searchDocumentHits` are used by Android.
- **Schema versions**: 0 initial, 1 content_hash, 2 segments + index status, 3 metadata FTS, 4 is_archived, 5 note_links (wiki links/backlinks), 6 note_tasks (markdown checkbox tasks), 7 note_revisions (bounded snapshots), 8 note_drafts (encrypted draft recovery).
- **Note links/tasks**: parsed from markdown on import/save via `crate::db::notes` (`parse_wiki_links`, `parse_tasks`, `rebuild_note_links`, `rebuild_note_tasks`). Exposed via FFI (`listNoteBacklinks`, `listNoteOutgoingLinks`, `listNoteTasks`, `listOpenTasks`, `listAllTasks`) and Kotlin wrappers.
- **Task toggling**: `storage::toggle_note_task` (FFI `toggleNoteTask(baseDir, id, lineNo)`) rewrites the note file with the toggled checkbox (`notes::toggle_task_in_text`) and persists it through the standard update path, so links/tasks indexes rebuild.
- **Metadata available**: collections, tags, document_tags, favorites, conflict fields, reading position, archive, note links, note tasks.

## Remaining gaps (plan)

- No folder hierarchy for notes (tags/collections exist).
- `[[...]]` autocomplete exists in the editor (no dedicated "above keyboard" gesture target).
- Graph view is a simple screen (optional per plan).
- Editor template picker, revision snapshots, and due-date task syntax are implemented; remaining gaps are polish and device verification.
