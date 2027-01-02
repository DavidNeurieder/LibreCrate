use super::*;
use crate::vault::tests::{make_test_vault, make_test_vault_with_dir};
#[test]
fn test_search_changed() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    let _ = state.update(Message::SearchChanged("hello".into()));
    assert_eq!(state.search_query, "hello");
}

#[test]
fn test_open_navigation_routes_viewer_documents() {
    let vault = make_test_vault();
    for (mime, expect_viewer) in [
        ("application/pdf", true),
        ("application/epub+zip", true),
        ("application/x-mobipocket-ebook", true),
        ("application/x-fictionbook+xml", true),
        ("application/x-cbr", true),
        ("application/vnd.comicbook+zip", true),
        ("image/png", false),
        ("text/plain", false),
        ("application/vnd.apple.pkpass", false),
    ] {
        let doc = DocumentRow {
            mime_type: mime.to_string(),
            ..DocumentRow::default()
        };
        let nav = open_navigation(&doc, vault.clone());
        let is_viewer = matches!(nav, Navigation::OpenViewer(..));
        assert_eq!(is_viewer, expect_viewer, "mime: {mime}");
    }
}

#[test]
fn test_documents_loaded_success() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = true;
    let _ = state.update(Message::DocumentsLoaded(Ok(Vec::new())));
    assert!(!state.loading);
    assert!(state.documents.is_empty());
}

#[test]
fn test_documents_loaded_error() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = true;
    let _ = state.update(Message::DocumentsLoaded(Err("fail".into())));
    assert!(!state.loading);
    assert_eq!(state.error, Some("fail".into()));
}

fn sample_doc(
    id: &str,
    favorite: bool,
    opened: i64,
    page: i32,
    collection: Option<&str>,
) -> DocumentRow {
    DocumentRow {
        id: id.into(),
        title: id.into(),
        is_favorite: favorite,
        last_opened_at: opened,
        current_page: page,
        page_count: 10,
        collection_id: collection.map(str::to_string),
        ..Default::default()
    }
}

#[test]
fn test_filter_selection_narrows_documents() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.documents = vec![
        sample_doc("plain", false, 0, 0, None),
        sample_doc("favorite", true, 10, 0, Some("col-1")),
        sample_doc("opened", false, 20, 3, None),
    ];

    assert_eq!(state.filtered_documents().len(), 3);

    let _ = state.update(Message::FilterSelected(LibraryFilter::Favorites));
    let favorites = state.filtered_documents();
    assert_eq!(favorites.len(), 1);
    assert_eq!(favorites[0].id, "favorite");

    let _ = state.update(Message::FilterSelected(LibraryFilter::Recent));
    assert_eq!(state.filtered_documents().len(), 2);

    let _ = state.update(Message::FilterSelected(LibraryFilter::ContinueReading));
    let continuing = state.filtered_documents();
    assert_eq!(continuing.len(), 1);
    assert_eq!(continuing[0].id, "opened");

    let _ = state.update(Message::FilterSelected(LibraryFilter::Collection {
        id: "col-1".into(),
        name: "Work".into(),
    }));
    let collection = state.filtered_documents();
    assert_eq!(collection.len(), 1);
    assert_eq!(collection[0].id, "favorite");
}

#[test]
fn test_filter_selection_tag_clears_cached_ids() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.tag_document_ids = Some(HashSet::from(["old".to_string()]));
    let _ = state.update(Message::FilterSelected(LibraryFilter::Tag {
        id: "tag-1".into(),
        name: "Important".into(),
    }));
    assert_eq!(
        state.filter,
        LibraryFilter::Tag {
            id: "tag-1".into(),
            name: "Important".into()
        }
    );
    assert!(state.tag_document_ids.is_none());
}

#[test]
fn test_tag_documents_loaded_sets_ids() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    let _ = state.update(Message::TagDocumentsLoaded(Ok(vec![sample_doc(
        "tagged", false, 0, 0, None,
    )])));
    assert!(state.tag_document_ids.as_ref().unwrap().contains("tagged"));
}

#[test]
fn test_collections_and_tags_loaded() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    let _ = state.update(Message::CollectionsLoaded(Ok(vec![CollectionRow {
        id: "c1".into(),
        name: "Work".into(),
        icon: String::new(),
        sort_order: 0,
        parent_id: None,
    }])));
    let _ = state.update(Message::TagsLoaded(Ok(vec![TagRow {
        id: "t1".into(),
        name: "Important".into(),
        color: 0,
    }])));
    assert_eq!(state.collections.len(), 1);
    assert_eq!(state.tags.len(), 1);
}

#[test]
fn test_clear_search_resets_results() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.search_query = "rust".into();
    state.search_results = Some(Vec::new());
    let _ = state.update(Message::ClearSearch);
    assert!(state.search_query.is_empty());
    assert!(state.search_results.is_none());
}

#[test]
fn test_selection_mode_toggle_and_selection() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    assert!(!state.selection_mode);

    let _ = state.update(Message::ToggleSelectionMode);
    assert!(state.selection_mode);

    let _ = state.update(Message::ToggleSelected("a".into()));
    let _ = state.update(Message::ToggleSelected("b".into()));
    assert_eq!(state.selected.len(), 2);
    let _ = state.update(Message::ToggleSelected("a".into()));
    assert_eq!(state.selected.len(), 1);
    assert!(state.selected.contains("b"));

    let _ = state.update(Message::ToggleSelectionMode);
    assert!(!state.selection_mode);
    assert!(state.selected.is_empty());
}

#[test]
fn test_batch_favorite_updates_documents() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.documents = vec![
        sample_doc("a", false, 0, 0, None),
        sample_doc("b", false, 0, 0, None),
    ];
    state.selected = HashSet::from(["a".to_string()]);
    let _ = state.update(Message::BatchFavorite);
    assert!(state.documents[0].is_favorite);
    assert!(!state.documents[1].is_favorite);
}

#[test]
fn test_batch_assign_collection_updates_documents() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.documents = vec![sample_doc("a", false, 0, 0, None)];
    state.selected = HashSet::from(["a".to_string()]);
    let _ = state.update(Message::BatchAssignCollection(CollectionOption {
        id: "col-1".into(),
        name: "Work".into(),
    }));
    assert_eq!(state.documents[0].collection_id.as_deref(), Some("col-1"));
}

#[test]
fn test_batch_delete_flow() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.documents = vec![
        sample_doc("a", false, 0, 0, None),
        sample_doc("b", false, 0, 0, None),
    ];
    state.selected = HashSet::from(["a".to_string()]);

    let _ = state.update(Message::BatchDelete);
    assert!(state.pending_delete_selected);

    let _ = state.update(Message::ConfirmDeleteSelected);
    assert!(!state.pending_delete_selected);
    assert_eq!(state.documents.len(), 1);
    assert_eq!(state.documents[0].id, "b");
    assert!(state.selected.is_empty());
}

#[test]
fn test_view_mode_changed() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    assert_eq!(state.view_mode, ViewMode::Grid);
    let _ = state.update(Message::ViewModeChanged(ViewMode::List));
    assert_eq!(state.view_mode, ViewMode::List);
}

#[test]
fn test_navigation_messages_no_panic() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    let _ = state.update(Message::NavigateToSettings);
    let _ = state.update(Message::NavigateToExport);
}

#[test]
fn test_view_loading() {
    let vault = make_test_vault();
    let (state, _task) = State::new(vault);
    let _view = state.view();
}

#[test]
fn test_view_empty_documents() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let _view = state.view();
}

#[test]
fn test_view_with_error() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    state.error = Some("Database error".into());
    let _view = state.view();
}

#[test]
fn test_view_with_search_query() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    state.search_query = "test query".into();
    let _view = state.view();
}

#[test]
fn test_ui_library_loading_shows_text() {
    let vault = make_test_vault();
    let (state, _task) = State::new(vault);
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("Loading documents...").is_ok());
}

#[test]
fn test_ui_library_empty_shows_hint() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("No documents").is_ok());
}

#[test]
fn test_ui_library_error_shown() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    state.error = Some("Database error".into());
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("Database error").is_ok());
}

#[test]
fn test_ui_library_settings_button() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let mut ui = iced_test::simulator(state.view());
    ui.click("Settings").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(!msgs.is_empty());
    assert!(msgs
        .iter()
        .any(|m| matches!(m, Message::NavigateToSettings)));
}

#[test]
fn test_imported_ok_triggers_reload() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let _ = state.update(Message::Imported(Ok(ImportReport {
        imported: 1,
        failed: vec![],
    })));
    assert!(state.loading);
    assert!(matches!(
        state.import_status,
        Some(ImportStatus::Finished(_))
    ));
}

#[test]
fn test_imported_ok_zero_does_nothing() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let _ = state.update(Message::Imported(Ok(ImportReport::default())));
    assert!(!state.loading);
    assert!(state.error.is_none());
    assert!(state.import_status.is_none());
}

#[test]
fn test_imported_error_sets_error() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let _ = state.update(Message::Imported(Err("import failed".into())));
    assert_eq!(state.error, Some("The file could not be imported.".into()));
    assert!(!state.loading);
}

#[test]
fn test_drop_result_ok_triggers_reload() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let _ = state.update(Message::DropResult(Ok(ImportReport {
        imported: 3,
        failed: vec![],
    })));
    assert!(state.loading);
}

#[test]
fn test_drop_result_error_sets_state() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let _ = state.update(Message::DropResult(Err("drop failed".into())));
    assert_eq!(state.error, Some("The file could not be imported.".into()));
    assert!(!state.loading);
}

#[test]
fn test_ui_library_import_button_present() {
    let vault = make_test_vault();
    let (state, _task) = State::new(vault);
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("+ Import").is_ok());
}

#[test]
fn test_ui_library_header_subtitle() {
    let vault = make_test_vault();
    let (state, _task) = State::new(vault);
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("Library").is_ok());
    assert!(ui.find("All documents · 0 documents").is_ok());
}

#[test]
fn test_ui_library_export_button() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    let mut ui = iced_test::simulator(state.view());
    ui.click("Backup and restore").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Message::NavigateToExport)));
}

#[test]
fn test_ui_search_placeholder() {
    let vault = make_test_vault();
    let (state, _task) = State::new(vault);
    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("Search your library...").is_ok());
}

#[test]
fn test_ui_search_with_imported_documents() {
    let (vault, _dir) = crate::vault::tests::make_test_vault_with_dir();
    let file_path = _dir.path().join("hello.txt");
    std::fs::write(&file_path, b"Hello, world!").unwrap();
    vault.import_file(&file_path).unwrap();

    let docs = vault.list_documents().unwrap();

    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    state.documents = docs;

    let mut ui = iced_test::simulator(state.view());
    assert!(ui.find("hello.txt").is_ok());
}

#[test]
fn test_search_finds_documents_by_title_and_content() {
    let (vault, _dir) = crate::vault::tests::make_test_vault_with_dir();

    vault
        .db
        .add_document_full(
            DocumentRow {
                id: "doc_search_1".into(),
                title: "Rust Programming".into(),
                file_name: "rust.txt".into(),
                mime_type: "text/plain".into(),
                file_path: "files/doc_search_1".into(),
                file_size: 50,
                ..Default::default()
            },
            Some("Learn Rust ownership and borrowing".into()),
        )
        .unwrap();

    vault
        .db
        .add_document_full(
            DocumentRow {
                id: "doc_search_2".into(),
                title: "Italian Cooking".into(),
                file_name: "cooking.txt".into(),
                mime_type: "text/plain".into(),
                file_path: "files/doc_search_2".into(),
                file_size: 100,
                ..Default::default()
            },
            Some("Pasta recipes and pizza dough".into()),
        )
        .unwrap();

    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;

    // Search by title
    state.search_query = "Rust".into();
    let results = state.vault.search_library_hits("Rust").unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].document_id, "doc_search_1");

    let _ = state.update(Message::SearchResultsLoaded(results));
    assert_eq!(state.search_results.as_ref().unwrap().len(), 1);

    // Search by content (FTS text_content match)
    state.search_query = "pizza".into();
    let results = state.vault.search_library_hits("pizza").unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].document_id, "doc_search_2");
    assert!(
        results[0].snippet.to_lowercase().contains("pizza"),
        "snippet should contain 'pizza', got: {}",
        results[0].snippet
    );

    let _ = state.update(Message::SearchResultsLoaded(results));
    assert_eq!(state.search_results.as_ref().unwrap().len(), 1);

    // No matches for nonexistent term
    state.search_query = "nonexistent".into();
    let results = state.vault.search_library_hits("nonexistent").unwrap();
    assert!(results.is_empty());

    let _ = state.update(Message::SearchResultsLoaded(results));
    assert_eq!(state.search_results.as_ref().unwrap().len(), 0);

    // Empty query does not dispatch
    let _task = state.update(Message::Search);
}

#[test]
fn test_duplicate_filter_groups_by_content_hash() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.documents = vec![
        DocumentRow {
            content_hash: Some("same".into()),
            ..sample_doc("a", false, 0, 0, None)
        },
        DocumentRow {
            content_hash: Some("same".into()),
            ..sample_doc("b", false, 0, 0, None)
        },
        DocumentRow {
            content_hash: Some("other".into()),
            ..sample_doc("c", false, 0, 0, None)
        },
    ];
    let _ = state.update(Message::FilterSelected(LibraryFilter::Duplicates));
    let duplicates = state.filtered_documents();
    assert_eq!(duplicates.len(), 2);
    assert!(duplicates.iter().all(|d| d.id == "a" || d.id == "b"));
}

#[test]
fn test_context_menu_opens_and_action_closes() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.documents = vec![sample_doc("a", false, 0, 0, None)];

    let _ = state.update(Message::ContextMenu("a".into()));
    assert_eq!(state.context_menu_id.as_deref(), Some("a"));

    let _ = state.update(Message::ContextAction("a".into(), ContextAction::Details));
    assert!(state.context_menu_id.is_none());
}

#[test]
fn test_delete_can_be_undone_before_commit() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.documents = vec![
        sample_doc("a", false, 0, 0, None),
        sample_doc("b", false, 0, 0, None),
    ];
    state.selected = HashSet::from(["a".to_string()]);

    let _ = state.update(Message::BatchDelete);
    let _ = state.update(Message::ConfirmDeleteSelected);
    assert_eq!(state.documents.len(), 1);
    let token = state.last_deletion.as_ref().unwrap().token;

    let _ = state.update(Message::UndoDelete);
    assert_eq!(state.documents.len(), 2);
    assert!(state.last_deletion.is_none());

    // A stale commit token must not delete anything after undo.
    let _ = state.update(Message::CommitDelete(token));
    assert_eq!(state.documents.len(), 2);
}

#[test]
fn test_escape_clears_state_progressively() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.search_query = "rust".into();
    state.search_results = Some(Vec::new());

    let _ = state.update(Message::Escape);
    assert!(state.search_query.is_empty());
    assert!(state.search_results.is_none());

    state.context_menu_id = Some("a".into());
    let _ = state.update(Message::Escape);
    assert!(state.context_menu_id.is_none());

    state.selection_mode = true;
    state.selected.insert("a".into());
    let _ = state.update(Message::Escape);
    assert!(!state.selection_mode);
    assert!(state.selected.is_empty());
}

#[test]
fn test_saved_search_add_run_remove() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());

    let _ = state.update(Message::SaveSearch);
    assert!(state.saved_searches.is_empty(), "empty query is not saved");

    state.search_query = "rust ownership".into();
    let _ = state.update(Message::SaveSearch);
    assert_eq!(state.saved_searches.len(), 1);

    let _ = state.update(Message::SaveSearch);
    assert_eq!(state.saved_searches.len(), 1, "duplicates are ignored");

    let _ = state.update(Message::RunSavedSearch("pizza".into()));
    assert_eq!(state.search_query, "pizza");

    let _ = state.update(Message::RemoveSavedSearch("rust ownership".into()));
    assert!(state.saved_searches.is_empty());
}

#[test]
fn test_keep_newest_duplicates_stages_older_copies() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.documents = vec![
        DocumentRow {
            content_hash: Some("same".into()),
            imported_at: 100,
            ..sample_doc("old", false, 0, 0, None)
        },
        DocumentRow {
            content_hash: Some("same".into()),
            imported_at: 300,
            ..sample_doc("new", false, 0, 0, None)
        },
        DocumentRow {
            content_hash: Some("same".into()),
            imported_at: 200,
            ..sample_doc("middle", false, 0, 0, None)
        },
        DocumentRow {
            content_hash: Some("other".into()),
            ..sample_doc("unique", false, 0, 0, None)
        },
    ];

    let _ = state.update(Message::KeepNewestDuplicates);
    let remaining: Vec<&str> = state.documents.iter().map(|d| d.id.as_str()).collect();
    assert!(remaining.contains(&"new"));
    assert!(remaining.contains(&"unique"));
    assert_eq!(remaining.len(), 2);
    let batch = state.last_deletion.as_ref().unwrap();
    assert_eq!(batch.documents.len(), 2);
}

#[test]
fn test_ui_sidebar_filters_emit_messages() {
    for (label, expected) in [
        ("Favorites", LibraryFilter::Favorites),
        ("Unread", LibraryFilter::Unread),
        ("Duplicates", LibraryFilter::Duplicates),
    ] {
        let vault = make_test_vault();
        let (mut state, _task) = State::new(vault.clone());
        state.loading = false;
        let mut ui = iced_test::simulator(state.view());
        ui.click(label).unwrap();
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert!(
            msgs.iter()
                .any(|m| matches!(m, Message::FilterSelected(f) if *f == expected)),
            "no filter message for {label}"
        );
    }
}

#[test]
fn test_ui_view_mode_and_selection_toggle() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;

    let mut ui = iced_test::simulator(state.view());
    ui.click("List").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(msgs
        .iter()
        .any(|m| matches!(m, Message::ViewModeChanged(ViewMode::List))));

    let mut ui = iced_test::simulator(state.view());
    ui.click("Select").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(msgs
        .iter()
        .any(|m| matches!(m, Message::ToggleSelectionMode)));
}

#[test]
fn test_ui_batch_bar_emits_messages() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    state.documents = vec![sample_doc("a", false, 0, 0, None)];
    state.selected = HashSet::from(["a".to_string()]);

    let mut ui = iced_test::simulator(state.view());
    ui.click("Favorite").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Message::BatchFavorite)));

    let mut ui = iced_test::simulator(state.view());
    ui.click("Clear").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Message::ClearSelection)));
}

#[test]
fn test_ui_undo_bar_emits_undo() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    state.last_deletion = Some(DeletionBatch {
        token: 1,
        documents: vec![sample_doc("a", false, 0, 0, None)],
        thumbnails: Vec::new(),
    });

    let mut ui = iced_test::simulator(state.view());
    ui.click("Undo").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Message::UndoDelete)));
}

#[test]
fn test_ui_save_search_button() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    state.search_query = "rust".into();

    let mut ui = iced_test::simulator(state.view());
    ui.click("Save search").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Message::SaveSearch)));
}

#[test]
fn test_ui_card_click_opens_document() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.loading = false;
    state.documents = vec![sample_doc("doc-1", false, 0, 0, None)];

    let mut ui = iced_test::simulator(state.view());
    ui.click("doc-1").unwrap();
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert!(msgs
        .iter()
        .any(|m| matches!(m, Message::OpenDocument(id) if id == "doc-1")));
}

#[test]
fn test_card_icon_actions_emit_their_own_messages() {
    let doc = sample_doc("doc-1", false, 0, 0, None);
    for element in [
        crate::widgets::document_card::view(&doc, None, false, false),
        crate::widgets::document_card::list_row(&doc, None, false, false),
    ] {
        let mut ui = iced_test::simulator(element);
        ui.click("☆").unwrap();
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert!(
            msgs.iter()
                .any(|m| matches!(m, Message::ToggleFavorite(id) if id == "doc-1")),
            "card quick action should emit ToggleFavorite, got {msgs:?}"
        );
        assert!(
            !msgs.iter().any(|m| matches!(m, Message::OpenDocument(_))),
            "quick action must not also open the document"
        );
    }
}

#[test]
fn test_sort_options_cover_spec_fields() {
    let mut docs = vec![
        sample_doc("a", false, 0, 0, None),
        sample_doc("b", false, 0, 0, None),
    ];
    docs[0].author = "Zoe".into();
    docs[1].author = "Amy".into();
    docs[0].mime_type = "application/pdf".into();
    docs[1].mime_type = "application/epub+zip".into();
    docs[0].current_page = 2;
    docs[1].current_page = 8;

    State::sorted_documents(&mut docs, SortOption::Author);
    assert_eq!(docs[0].id, "b");
    State::sorted_documents(&mut docs, SortOption::FileType);
    assert_eq!(docs[0].id, "b");
    State::sorted_documents(&mut docs, SortOption::ReadingProgress);
    assert_eq!(docs[0].id, "b");
    for sort in SortOption::ALL {
        assert_eq!(*sort, SortOption::from_config(sort.to_config()));
    }
}

#[test]
fn test_start_name_edit_new_collection_opens_dialog() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    let _ = state.update(Message::StartNameEdit(NameEdit::NewCollection));
    assert!(matches!(state.name_edit, Some(NameEdit::NewCollection)));
    assert_eq!(state.name_edit_text, "New collection");
}

#[test]
fn test_start_name_edit_rename_collection_prefills_name() {
    let (vault, _dir) = make_test_vault_with_dir();
    let (mut state, _task) = State::new(vault.clone());
    let col = CollectionRow {
        id: "c1".into(),
        name: "Work".into(),
        icon: String::new(),
        sort_order: 0,
        parent_id: None,
    };
    vault.create_collection(&col).unwrap();
    state.collections = vec![col];
    let _ = state.update(Message::StartNameEdit(NameEdit::RenameCollection(
        "c1".into(),
    )));
    assert!(matches!(
        state.name_edit,
        Some(NameEdit::RenameCollection(ref id)) if id == "c1"
    ));
    assert_eq!(state.name_edit_text, "Work");
}

#[test]
fn test_confirm_name_edit_creates_collection_and_tag() {
    let (vault, _dir) = make_test_vault_with_dir();
    let (mut state, _task) = State::new(vault.clone());
    let _ = state.update(Message::StartNameEdit(NameEdit::NewCollection));
    state.name_edit_text = "Work".into();
    let _ = state.update(Message::ConfirmNameEdit);
    let collections = vault.list_collections().unwrap();
    assert!(collections.iter().any(|c| c.name == "Work"));

    let _ = state.update(Message::StartNameEdit(NameEdit::NewTag));
    state.name_edit_text = "urgent".into();
    let _ = state.update(Message::ConfirmNameEdit);
    let tags = vault.list_tags().unwrap();
    assert!(tags.iter().any(|t| t.name == "urgent"));
}

#[test]
fn test_confirm_name_edit_rename_collection() {
    let (vault, _dir) = make_test_vault_with_dir();
    let (mut state, _task) = State::new(vault.clone());
    let col = CollectionRow {
        id: "c1".into(),
        name: "Work".into(),
        icon: String::new(),
        sort_order: 0,
        parent_id: None,
    };
    vault.create_collection(&col).unwrap();
    state.collections = vec![col];
    let _ = state.update(Message::StartNameEdit(NameEdit::RenameCollection(
        "c1".into(),
    )));
    state.name_edit_text = "Projects".into();
    let _ = state.update(Message::ConfirmNameEdit);
    let collections = vault.list_collections().unwrap();
    assert!(collections.iter().any(|c| c.name == "Projects"));
}

#[test]
fn test_confirm_name_edit_with_empty_name_keeps_dialog_open() {
    let (vault, _dir) = make_test_vault_with_dir();
    let (mut state, _task) = State::new(vault.clone());
    let _ = state.update(Message::StartNameEdit(NameEdit::NewTag));
    state.name_edit_text = "   ".into();
    let _ = state.update(Message::ConfirmNameEdit);
    assert!(state.name_edit.is_some());
    assert!(state.name_edit_text.trim().is_empty());
}

#[test]
fn test_delete_tag_removes_tag() {
    let (vault, _dir) = make_test_vault_with_dir();
    let (mut state, _task) = State::new(vault.clone());
    state.tags = vec![TagRow {
        id: "t1".into(),
        name: "urgent".into(),
        color: 0,
    }];
    let _ = state.update(Message::StartDeleteTarget(DeleteTarget::Tag("t1".into())));
    assert!(matches!(state.delete_target, Some(DeleteTarget::Tag(ref id)) if id == "t1"));
    let _ = state.update(Message::ConfirmDeleteTarget);
    let tags = vault.list_tags().unwrap();
    assert!(tags.is_empty());
}

#[test]
fn test_delete_collection_removes_collection() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.collections = vec![CollectionRow {
        id: "c1".into(),
        name: "Work".into(),
        icon: String::new(),
        sort_order: 0,
        parent_id: None,
    }];
    let _ = state.update(Message::StartDeleteTarget(DeleteTarget::Collection(
        "c1".into(),
    )));
    let _ = state.update(Message::ConfirmDeleteTarget);
    let collections = vault.list_collections().unwrap();
    assert!(collections.is_empty());
}

#[test]
fn test_load_more_increases_list_visible() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    let before = state.list_visible;
    let _ = state.update(Message::LoadMoreList);
    assert_eq!(state.list_visible, before + LIST_VISIBLE_CAP);
}

#[test]
fn test_documents_loaded_resets_list_visible() {
    let vault = make_test_vault();
    let (mut state, _task) = State::new(vault.clone());
    state.list_visible = 5;
    let _ = state.update(Message::DocumentsLoaded(Ok(vec![])));
    assert_eq!(state.list_visible, LIST_VISIBLE_CAP);
}
